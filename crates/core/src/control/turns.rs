//! When a lead may give its worker the next turn, or cancel the one running.
//!
//! **A send is never queued, and never sent twice.** A worker busy, still
//! connecting or lost refuses it in the composer's own words; the lead waits
//! for the turn to end. Each turn number goes once: a lead that lost the
//! answer sends the same turn and text again and hears it already went,
//! even while that turn still runs, so the retry is checked before anything
//! else. The same number with other text is a mistake, not a retry.
//!
//! **No tool answers a card.** A cancel or a close is refused while a
//! permission or a question waits, so a lead never cuts off what a person is
//! about to answer.

use crate::chat::Chat;
use crate::control::workers::Cut;
use crate::git::worktree::removal::Removed;

/// What the lead last sent its worker, as the relation keeps it.
pub struct Last {
    pub turn: Option<u64>,
    pub text: Option<String>,
    /// The worker's prompts sent once that turn went.
    pub sent: usize,
    /// The person holds it, as it was kept across a restart, whatever its
    /// prompts sent say now.
    pub person: bool,
}

/// What a send does.
#[derive(Debug, PartialEq, Eq)]
pub enum Send {
    /// Send it: the next turn.
    Go,
    /// That turn already went, with that text: send nothing.
    AlreadySent(u64),
    /// Keep it, and send it once the turn running ends.
    Queue,
}

/// When a lead's turn goes, as `send_prompt`'s `when` says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum When {
    /// Now, or refused while a turn runs.
    #[default]
    Now,
    /// Once the turn running ends.
    Queue,
    /// Once the turn running is stopped.
    Steer,
}

impl When {
    /// The value `send_prompt`'s `when` names.
    pub fn parse(said: Option<&str>) -> Result<Self, String> {
        match said {
            None | Some("now") => Ok(When::Now),
            Some("queue") => Ok(When::Queue),
            Some("steer") => Ok(When::Steer),
            Some(_) => Err("`when` is \"now\", \"queue\" or \"steer\"".to_string()),
        }
    }
}

/// Whether turn `turn`, `text`, goes to the worker on `chat`.
pub fn send(chat: &Chat, last: &Last, turn: u64, text: &str) -> Result<Send, String> {
    send_when(chat, last, turn, text, When::Now)
}

/// Whether turn `turn`, `text`, goes to the worker on `chat` now, or is
/// kept for when the turn running ends, as `when` asks. A steer stops that
/// turn, which no card may hold.
pub fn send_when(
    chat: &Chat,
    last: &Last,
    turn: u64,
    text: &str,
    when: When,
) -> Result<Send, String> {
    held_by_lead(chat, last)?;
    match last.turn {
        Some(sent) if sent == turn => {
            return match last.text.as_deref() == Some(text) {
                true => Ok(Send::AlreadySent(turn)),
                false => Err(format!("turn {turn} was already sent with other text")),
            };
        }
        Some(sent) if sent > turn => {
            return Err(format!(
                "turn {turn} is below turn {sent}, the last you sent"
            ));
        }
        _ => {}
    }
    let card = !chat.pending_permissions().is_empty() || !chat.pending_asks().is_empty();
    match when {
        When::Steer if chat.busy && card => {
            return Err("a card waits on a person; only they answer it".to_string());
        }
        When::Queue | When::Steer if chat.busy => return Ok(Send::Queue),
        When::Now | When::Queue | When::Steer => {}
    }
    match chat.submit_blocker(text, &[]) {
        Some(why) => Err(why.hint()),
        None => Ok(Send::Go),
    }
}

/// Whether the turn running on `chat` may be cancelled: the lead's last
/// turn number when it may.
pub fn cancel(chat: &Chat, last: &Last) -> Result<u64, String> {
    held_by_lead(chat, last)?;
    if !chat.pending_permissions().is_empty() || !chat.pending_asks().is_empty() {
        return Err("a card waits on a person; only they answer it".to_string());
    }
    if !chat.busy {
        return Err("no turn is running".to_string());
    }
    Ok(last.turn.unwrap_or(0))
}

/// The worktree a close removes: the one cut for the worker, when `remove`
/// asks for it; asking of a worker nothing was cut for is refused before
/// anything closes.
pub fn removal(remove: bool, cut: Option<Cut>) -> Result<Option<Cut>, String> {
    match (remove, cut) {
        (false, _) => Ok(None),
        (true, Some(cut)) => Ok(Some(cut)),
        (true, None) => Err(
            "this worker's folder was not cut for it: close it without remove_worktree".to_string(),
        ),
    }
}

/// What removing a worker's worktree came to, one fact per line, as
/// `close_worker` answers it after `closed`.
pub fn removal_said(removed: &Result<Removed, String>) -> String {
    match removed {
        Ok(Removed { branch_kept: None }) => "worktree: removed\nbranch: removed".to_string(),
        Ok(Removed {
            branch_kept: Some(why),
        }) => format!("worktree: removed\nbranch: kept: {why}"),
        Err(why) => format!("worktree: kept: {why}"),
    }
}

/// Whether the lead may close the worker on `chat`: never one the person
/// holds or a card waits on, which are the person's, nor while a turn runs.
pub fn close(chat: &Chat, last: &Last) -> Result<(), String> {
    held_by_lead(chat, last)?;
    if !chat.pending_permissions().is_empty() || !chat.pending_asks().is_empty() {
        return Err("a card waits on a person; only they answer it".to_string());
    }
    if chat.busy {
        return Err("a turn is running; cancel it first".to_string());
    }
    Ok(())
}

/// Whether the lead may wait on the worker on `chat`, and whether its turn
/// is over already, which answers at once: never one the person holds, nor
/// with no turn of the lead's to wait for.
pub fn wait(chat: &Chat, last: &Last) -> Result<bool, String> {
    held_by_lead(chat, last)?;
    if last.turn.is_none() {
        return Err("you have sent it no turn to wait for".to_string());
    }
    Ok(crate::control::state::turn_over(chat))
}

/// Refused once a prompt of the person's has gone since the lead's last.
pub(crate) fn held_by_lead(chat: &Chat, last: &Last) -> Result<(), String> {
    match last.person || chat.prompted_since(last.sent) {
        true => Err(
            "the person holds this worker: they have prompted it since your last turn".to_string(),
        ),
        false => Ok(()),
    }
}

#[cfg(test)]
mod tests;
