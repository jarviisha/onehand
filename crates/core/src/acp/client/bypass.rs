//! A routed program the agent names by its path: seen in the commands it
//! runs, and said in the transcript when the command would have gone to a
//! build host.

use super::{Conn, HostOf};
use crate::host::route::bypass::{named_by_path, Bypass};
use serde_json::Value;

impl Conn {
    /// The routed program the command of `update` names by its path, once
    /// per command, and only once the session is open, so a conversation
    /// loaded back says nothing of its old commands.
    pub(super) fn bypass_in(&mut self, update: &Value) -> Option<Bypass> {
        let routes = self.opts.routes.as_ref().filter(|_| self.ready)?;
        let id = update.get("toolCallId").and_then(Value::as_str)?;
        let field = |key: &str| update.get(key).and_then(Value::as_str);
        match field("sessionUpdate")? {
            "tool_call" if field("kind") == Some("execute") => {
                self.unsaid.insert(id.to_string());
            }
            "tool_call_update" if self.unsaid.contains(id) => {}
            _ => return None,
        }
        let bypass = command_of(update).and_then(|c| named_by_path(&c, &routes.programs));
        if bypass.is_some() || matches!(field("status"), Some("completed" | "failed")) {
            self.unsaid.remove(id);
        }
        bypass
    }
}

/// What the transcript says of `bypass`: where the command would have gone,
/// as the project stands now, when it would have gone anywhere. Free of the
/// connection, which is not shared across the wait.
pub(super) async fn notice(bypass: Bypass, host_of: HostOf) -> Option<String> {
    let program = bypass.program.clone();
    let host =
        tokio::task::spawn_blocking(move || host_of(&bypass.program, bypass.args.as_deref()))
            .await
            .ok()??;
    Some(format!(
        "`{program}` named by its path skips onehand's routing: this command runs on this \
         machine, not on {host}"
    ))
}

/// The command line a tool call runs: the agent's own words when it gives
/// them, a line or a program and its arguments, else its title.
fn command_of(update: &Value) -> Option<String> {
    let given = update
        .get("rawInput")
        .and_then(|input| input.get("command"));
    match given {
        Some(Value::String(line)) => Some(line.clone()),
        Some(Value::Array(words)) => Some(
            words
                .iter()
                .filter_map(Value::as_str)
                .map(|word| match word.contains(char::is_whitespace) {
                    true => format!("'{word}'"),
                    false => word.to_string(),
                })
                .collect::<Vec<_>>()
                .join(" "),
        ),
        _ => update
            .get("title")
            .and_then(Value::as_str)
            .map(String::from),
    }
}
