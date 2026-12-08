//! Records a real adapter's conversation, for the replay tests to play back.
//!
//! A proxy between a client and an adapter: what the client writes goes to
//! the adapter, what the adapter writes comes back, and every line either way
//! is also written to the recording as `{"from": "client"|"agent", "msg": …}`.
//! The adapter's stderr passes through untouched.
//!
//! Run under the smoke test, in a scratch folder, with the adapter as the
//! agent's preset pins it (the `pin` in `crates/core/src/config/agent.rs`):
//!
//! ```text
//! cargo build -p onehand-core --example acp_record --example acp_smoke
//! cd "$(mktemp -d)" && T="$OLDPWD/target/debug/examples" \
//!   ACP_CMD="$T/acp_record $PWD/rec.ndjson npx -y @agentclientprotocol/codex-acp@2.2.2" \
//!   "$T/acp_smoke" "Reply with exactly the word: hello"
//! ```
//!
//! **Trimmed as it is written**, so what is kept can be committed: the
//! folder it runs in reads `/tmp/replay`, an account's `email` reads
//! `someone@example.com`, and the commands an adapter lists keep only a few
//! built-ins, the rest being the recorder's own installed skills. Read it
//! anyway before it becomes a fixture: what the agent saw is in it too.

use serde_json::{json, Value};
use std::process::Stdio;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::Mutex;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(out), Some(command)) = (args.next(), args.next()) else {
        eprintln!("usage: acp_record <recording.ndjson> <adapter> [args…]");
        std::process::exit(2);
    };
    let mut child = tokio::process::Command::new(&command)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .unwrap_or_else(|e| panic!("spawn {command}: {e}"));
    let recording = Arc::new(Mutex::new(
        tokio::fs::File::create(&out)
            .await
            .unwrap_or_else(|e| panic!("create {out}: {e}")),
    ));

    let to_agent = pipe(
        "client",
        tokio::io::stdin(),
        child.stdin.take().unwrap(),
        recording.clone(),
    );
    let to_client = pipe(
        "agent",
        child.stdout.take().unwrap(),
        tokio::io::stdout(),
        recording.clone(),
    );
    // Either side closing ends the conversation; the child goes with it.
    tokio::select! {
        _ = to_agent => {}
        _ = to_client => {}
    }
    recording.lock().await.flush().await.unwrap();
}

/// Copy `from` to `to` a line at a time, recording each line as `who` said it.
async fn pipe(
    who: &str,
    from: impl tokio::io::AsyncRead + Unpin,
    mut to: impl AsyncWrite + Unpin,
    recording: Arc<Mutex<tokio::fs::File>>,
) {
    let here = std::env::current_dir()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let mut lines = BufReader::new(from).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if to.write_all(format!("{line}\n").as_bytes()).await.is_err() || to.flush().await.is_err()
        {
            break;
        }
        // A line that is not JSON is kept as text, so the recording shows it
        // rather than losing it.
        let mut msg = serde_json::from_str::<Value>(&line).unwrap_or(Value::String(line));
        trim(&mut msg, &here);
        let entry = json!({"from": who, "msg": msg}).to_string() + "\n";
        recording
            .lock()
            .await
            .write_all(entry.as_bytes())
            .await
            .unwrap();
    }
}

/// The built-in commands a fixture keeps of an adapter's list.
const KEPT_COMMANDS: [&str; 5] = ["compact", "init", "review", "plan", "status"];

/// Take out of `value` what belongs to the machine that recorded it.
fn trim(value: &mut Value, here: &str) {
    match value {
        Value::String(text) => {
            if text.contains(here) {
                *text = text.replace(here, "/tmp/replay");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| trim(item, here)),
        Value::Object(fields) => {
            if let Some(Value::Array(commands)) = fields.get_mut("availableCommands") {
                commands.retain(|c| KEPT_COMMANDS.contains(&c["name"].as_str().unwrap_or("")));
            }
            if let Some(email) = fields.get_mut("email") {
                *email = Value::String("someone@example.com".into());
            }
            fields.values_mut().for_each(|field| trim(field, here));
        }
        _ => {}
    }
}
