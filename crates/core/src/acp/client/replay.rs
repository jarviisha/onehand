//! The client and the chat model, played conversations recorded from real
//! adapters, and held to the transcript each one made.
//!
//! **What a real adapter says, not what we think ACP says.** The scripted
//! agents in the tests beside this one, and the mock agents under `examples/`,
//! agree with our own reading of the protocol by construction. A recording is
//! the adapter's own bytes: the fields it adds, the order it sends them in,
//! the updates it repeats. A change to how the client or the model reads any of
//! that moves the transcript here, against an adapter as it really spoke.
//!
//! **Each fixture is two files in `replay/<agent>/`**: `<scenario>.ndjson`, one
//! line per message as `examples/acp_record.rs` writes them (`from` is
//! `client` or `agent`), and `<scenario>.txt`, the transcript the conversation
//! made, as an export writes it. The recorder trims what belonged to its
//! machine as it writes; a recording is still read before it is kept.
//!
//! **Played, not mocked.** The agent's side writes the agent's lines in order;
//! each client line of the recording waits for the client's next message and
//! checks its method, so a client that asks something else, or in another order,
//! fails here by name. The ids the client picks are matched to the recorded ones,
//! so the agent's answers reach the requests they answered. What the client
//! answers to the agent is taken, not compared: it reads this machine's files,
//! not the recorder's.
//!
//! A transcript meant to change is written back by running the tests with
//! `ONEHAND_BLESS=1`, and read in the diff.

use super::{connect_over, SessionOpts, Transport};
use crate::acp::{AcpEvent, AcpRequest, Opening};
use crate::chat::model::Chat;
use futures::StreamExt as _;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};

/// One message of a recording, and whether the agent sent it.
struct Line {
    from_agent: bool,
    msg: Value,
}

fn fixture(agent: &str, scenario: &str, ext: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src/acp/client/replay")
        .join(agent)
        .join(format!("{scenario}.{ext}"))
}

fn recording(agent: &str, scenario: &str) -> Vec<Line> {
    let path = fixture(agent, scenario, "ndjson");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    text.lines()
        .map(|line| {
            let entry: Value = serde_json::from_str(line).expect("a recording line is JSON");
            Line {
                from_agent: entry["from"] == "agent",
                msg: entry["msg"].clone(),
            }
        })
        .collect()
}

/// The prompt the recorded client sent, to be sent again through the model.
fn prompt_of(lines: &[Line]) -> String {
    lines
        .iter()
        .find(|line| !line.from_agent && line.msg["method"] == "session/prompt")
        .and_then(|line| line.msg["params"]["prompt"][0]["text"].as_str())
        .expect("the recording sends a prompt")
        .to_string()
}

/// Play the agent's side of `lines` into `theirs`, then hold the pipe open, so
/// the client never reads the end of a recording as the adapter going away.
async fn play_agent(lines: Vec<Line>, theirs: tokio::io::DuplexStream) {
    let (read, mut out) = tokio::io::split(theirs);
    let mut heard = BufReader::new(read).lines();
    // A recorded client request's id, as text, to the id the client used now.
    let mut ids: HashMap<String, Value> = HashMap::new();
    for Line { from_agent, msg } in lines {
        if !from_agent {
            let line = heard
                .next_line()
                .await
                .expect("read the client")
                .unwrap_or_else(|| panic!("the client stopped before {msg}"));
            let live: Value = serde_json::from_str(&line).expect("the client writes JSON");
            if let Some(method) = msg.get("method") {
                assert_eq!(
                    &live["method"], method,
                    "the client sent {live} where the recording has {msg}"
                );
                if let Some(id) = msg.get("id") {
                    ids.insert(id.to_string(), live["id"].clone());
                }
            }
            continue;
        }
        let mut msg = msg;
        // An answer to the client carries the id the client asked under now.
        if msg.get("method").is_none() {
            if let Some(live) = msg.get("id").and_then(|id| ids.get(&id.to_string())) {
                msg["id"] = live.clone();
            }
        }
        let mut line = msg.to_string();
        line.push('\n');
        out.write_all(line.as_bytes())
            .await
            .expect("write to the client");
    }
    std::future::pending::<()>().await;
}

/// Play `agent`'s `scenario` through the client into a chat, and return the
/// transcript it made once the turn ends.
async fn replay(agent: &str, scenario: &str) -> String {
    let lines = recording(agent, scenario);
    let prompt = prompt_of(&lines);
    let (transport, theirs) = Transport::scripted();
    let player = tokio::spawn(play_agent(lines, theirs));
    let stream = connect_over(
        transport,
        SessionOpts {
            cwd: PathBuf::from("/tmp/replay"),
            opening: Opening::Fresh,
            mcp_servers: Vec::new(),
            dirs: Vec::new(),
            term_env: Vec::new(),
            routes: None,
        },
    );
    futures::pin_mut!(stream);
    let mut chat = Chat::new(1, PathBuf::from("/tmp/replay"), agent.into(), None, None);
    let ended = tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while let Some(event) = stream.next().await {
            let connected = matches!(event, AcpEvent::Connected { .. });
            // Every permission is allowed, as the recorder's smoke run allowed it.
            let allow = match &event {
                AcpEvent::Permission(request) => Some(AcpRequest::PermissionResponse {
                    rpc_id: request.rpc_id.clone(),
                    option_id: request
                        .options
                        .iter()
                        .find(|o| o.kind.starts_with("allow"))
                        .map(|o| o.id.clone()),
                }),
                _ => None,
            };
            let outcome = chat.apply(event);
            if connected {
                assert!(chat.submit(&prompt, &[]), "the chat takes the prompt");
            }
            // Nothing is sent before the client says it is connected.
            if let Some(tx) = chat.agent_channel().cloned() {
                for request in chat.take_requests().into_iter().chain(allow) {
                    tx.send(request).expect("the client is serving");
                }
            }
            if outcome.turn_ended {
                return;
            }
        }
        panic!("the stream ended before the turn did");
    })
    .await;
    // A player that failed says why; otherwise it is still holding the pipe.
    if player.is_finished() {
        player.await.expect("the agent's side played through");
    }
    ended.expect("the turn ends within the recording");
    crate::chat::export_markdown(&chat)
}

/// Hold `agent`'s `scenario` to its transcript, or write it with `ONEHAND_BLESS`.
async fn check(agent: &str, scenario: &str) {
    let actual = replay(agent, scenario).await;
    let path = fixture(agent, scenario, "txt");
    if std::env::var_os("ONEHAND_BLESS").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path:?}: {e}; run with ONEHAND_BLESS=1 to write it"));
    assert_eq!(actual, expected, "{agent}/{scenario}: the transcript moved");
}

#[tokio::test]
async fn claude_plain_turn() {
    check("claude", "plain_turn").await;
}

#[tokio::test]
async fn claude_shell_command() {
    check("claude", "shell_command").await;
}

#[tokio::test]
async fn codex_plain_turn() {
    check("codex", "plain_turn").await;
}

#[tokio::test]
async fn codex_shell_command() {
    check("codex", "shell_command").await;
}
