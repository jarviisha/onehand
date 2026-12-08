//! Opening a lead's worker: what the open does next against the worker's
//! live session, and the handle it answers with.
//!
//! **A worker is ready only on what it was asked to run.** The mode and the
//! model go in before the first prompt, one pick at a time, each answered
//! before the next. An agent that refuses one puts its old value back, so
//! "every pick answered" is not enough: the open is ready only when what is
//! in force is what was wanted, and refused otherwise. A worker never runs
//! silently on another model.

use crate::acp::Role;
use crate::chat::model::Link;
use crate::chat::{Chat, ChatItem, Permissions};
use crate::workflow::{next, Next, Pick, Settings};

/// What an open does next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The agent is starting, or a pick is still unanswered.
    Wait,
    /// Send this pick.
    Pick(Pick),
    /// The open fails, and why.
    Refused(String),
    /// The worker runs in the mode and on the model asked for.
    Ready,
}

/// The next step of an open wanting `level` (without plan) and `model` on
/// `chat`, the groups in `picked` already sent. A level is never refused:
/// the chat falls back where the agent lacks its mode.
pub fn step(
    chat: &Chat,
    level: Option<Permissions>,
    model: Option<&str>,
    picked: &[String],
) -> Step {
    match chat.link {
        Link::Connecting => return Step::Wait,
        Link::Lost => return Step::Refused(format!("the agent did not start: {}", lost(chat))),
        Link::Connected => {}
    }
    if chat.picks_waiting() {
        return Step::Wait;
    }
    let mut want = Settings {
        permissions: level,
        plan: level.map(|_| false),
        ..Settings::default()
    };
    if let Some(model) = model {
        let Some(option) = chat
            .config_options
            .iter()
            .find(|option| option.role() == Some(Role::Model))
        else {
            return Step::Refused("the agent offers no models".to_string());
        };
        want.options.insert(option.id.clone(), model.to_string());
    }
    let named: Vec<String> = level
        .iter()
        .map(|_| crate::chat::PERMISSIONS_SELECTOR.to_string())
        .chain(want.options.keys().cloned())
        .collect();
    match next(&want, &named, &chat.offer(), &chat.in_force(), picked) {
        Next::Pick(pick) => Step::Pick(pick),
        Next::Refused(why) => Step::Refused(why),
        Next::Done => match missed(&want, &chat.in_force()) {
            Some(missed) => Step::Refused(format!("the agent did not take {missed}")),
            None => Step::Ready,
        },
    }
}

/// The level a lead's worker opens at: the one the lead `named`, refused
/// above the `lead`'s own, else *Allow edits*, lowered to the lead's own.
pub fn worker_level(named: Option<Permissions>, lead: Permissions) -> Result<Permissions, String> {
    let rank = |level: Permissions| Permissions::ALL.iter().position(|at| *at == level);
    match named {
        Some(level) if rank(level) > rank(lead) => Err(format!(
            "permissions {} reach past your own: {}",
            level.id(),
            lead.id()
        )),
        Some(level) => Ok(level),
        None => Ok(std::cmp::min_by_key(Permissions::AllowEdits, lead, |l| {
            rank(*l)
        })),
    }
}

/// What of `want` is not in force, as a refusal names it.
fn missed(want: &Settings, in_force: &Settings) -> Option<String> {
    if let Some(mode) = want
        .mode
        .as_ref()
        .filter(|mode| in_force.mode.as_ref() != Some(*mode))
    {
        return Some(format!("mode `{mode}`"));
    }
    want.options
        .iter()
        .find(|(id, value)| in_force.options.get(*id) != Some(*value))
        .map(|(id, value)| format!("`{value}` for `{id}`"))
}

/// Why the link was lost, in the agent's own words where it gave any.
fn lost(chat: &Chat) -> String {
    chat.failure()
        .map(str::to_string)
        .or_else(|| {
            chat.items.iter().rev().find_map(|item| match item {
                ChatItem::Notice { text, .. } => Some(text.clone()),
                _ => None,
            })
        })
        .unwrap_or_else(|| "its link was lost".to_string())
}

/// What a stable handle starts with: never the start of an earlier run's
/// `<run>-<uid>`, whose run is hex.
const STABLE: &str = "w-";

/// What a handle names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Handle {
    /// A worker, by the handle minted when it opened, the same in every run.
    Stable(String),
}

/// A handle for a worker opening now: its own for good, so it names the same
/// worker in a later run, whatever uid its session has then.
pub(crate) fn mint_handle() -> String {
    format!("{STABLE}{}", super::new_token())
}

/// A branch for a worktree cut for a worker: onehand's, and fresh for each
/// open, so a retried open never meets the branch of the one that failed.
pub(crate) fn worker_branch() -> String {
    let minted = mint_handle();
    format!("onehand/worker-{}", &minted[STABLE.len()..STABLE.len() + 8])
}

/// What `text` names, `run` being this run of the app. A handle in the
/// shape earlier builds gave, a run and a uid, is refused as an earlier
/// run's: uids count from 1 again in every run, so its number may belong to
/// another session now.
pub(crate) fn parse_handle(text: &str, run: &str) -> Result<Handle, String> {
    let text = text.trim();
    let minted = text
        .strip_prefix(STABLE)
        .is_some_and(|id| id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()));
    if minted {
        return Ok(Handle::Stable(text.to_string()));
    }
    let refused = || format!("{text} is not a session's handle");
    let (from, uid) = text.rsplit_once('-').ok_or_else(refused)?;
    uid.parse::<u64>().map_err(|_| refused())?;
    // Only something shaped like a run's id is called an earlier run's.
    if from.len() != run.len() || !from.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(refused());
    }
    Err(format!(
        "{text} is from an earlier run of onehand; its worker is gone"
    ))
}

#[cfg(test)]
mod tests;
