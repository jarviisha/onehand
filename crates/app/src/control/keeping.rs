//! What a lead keeps of its workers, written beside its conversation, and
//! each session's conversation and prompts said to the tools' drive.
//!
//! What is kept, when, in which folder, and which old file goes when a
//! lead's conversation moved, is the drive's (`Effect::Keep`); this writes
//! there off the UI thread.
//!
//! **The last write asked for is the one that stays.** Writes run on the
//! background executor in any order, so each is numbered as it is asked
//! for, and one overtaken by a later one for the same folder writes nothing.

use super::{carry, drive};
use crate::chat::session::ChatSession;
use gpui::{App, Entity, Global, Subscription};
use onehand_core::chat::model::{LastSaid, Link};
use onehand_core::control::answer::question_note;
use onehand_core::control::drive::{Input, NOTE_TAIL};
use onehand_core::control::kept::{self, Kept};
use onehand_core::control::state::turn_over;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

#[derive(Default)]
struct Keeping {
    /// The watch on each session, and what it last said.
    watches: HashMap<u64, (Subscription, Option<Said>)>,
}

impl Global for Keeping {}

/// What a session last said: its conversation, its prompts sent, whether
/// its turn is over, whether one runs, whether a card waits on a person,
/// whether its link is lost, what its first question asks and the end of
/// its last message once its turn is over.
type Said = (
    String,
    usize,
    bool,
    bool,
    bool,
    bool,
    Option<String>,
    Option<String>,
);

/// The newest write asked for, by the folder it goes to, held across the
/// write itself: by folder rather than by lead, since a lead closed alone
/// and its conversation opened again are two leads writing the same file.
/// Numbered from one count for every folder, so a number is never asked for
/// twice.
static NEWEST: LazyLock<Mutex<(u64, HashMap<PathBuf, u64>)>> = LazyLock::new(Mutex::default);

fn newest() -> std::sync::MutexGuard<'static, (u64, HashMap<PathBuf, u64>)> {
    NEWEST.lock().unwrap_or_else(|e| e.into_inner())
}

/// Say session `uid`'s conversation, prompts sent and whether its turn is
/// over or running to the drive whenever any of them changes, from
/// `session` on: each new session of `uid` replaces the watch on the one
/// before.
pub(crate) fn watch(uid: u64, session: &Entity<ChatSession>, cx: &mut App) {
    let watch = cx.observe(session, move |session, cx| said(uid, &session, cx));
    cx.default_global::<Keeping>()
        .watches
        .insert(uid, (watch, None));
}

fn said(uid: u64, session: &Entity<ChatSession>, cx: &mut App) {
    let (session_id, prompts_sent, turn_over, busy, waiting, lost, asking, tail, dir) = {
        let chat = session.read(cx).chat();
        let Some(id) = chat.conversation_key().map(String::from) else {
            return;
        };
        let over = turn_over(chat);
        (
            id,
            chat.prompts_sent,
            over,
            chat.busy,
            chat.awaiting_permission(),
            chat.link == Link::Lost,
            question_note(chat),
            over.then(|| chat.last_said(NOTE_TAIL))
                .flatten()
                .map(LastSaid::labelled),
            chat.conversation_dir(),
        )
    };
    let now = (
        session_id.clone(),
        prompts_sent,
        turn_over,
        busy,
        waiting,
        lost,
        asking.clone(),
        tail.clone(),
    );
    match cx.default_global::<Keeping>().watches.get_mut(&uid) {
        Some((_, last)) if last.as_ref() != Some(&now) => *last = Some(now),
        Some(_) | None => return,
    }
    let fx = drive().handle(Input::Conversation {
        uid,
        session_id,
        prompts_sent,
        turn_over,
        busy,
        waiting,
        lost,
        asking,
        tail,
        dir,
    });
    carry(fx, cx);
}

/// Session `uid` closed: its watch goes.
pub(super) fn closed(uid: u64, cx: &mut App) {
    cx.default_global::<Keeping>().watches.remove(&uid);
}

/// Write `kept` in `dir`, beside a lead's conversation, emptying
/// `moved_from` first; `last` says nothing is numbered for that folder again
/// unless asked anew.
pub(super) fn keep(
    kept: Kept,
    dir: PathBuf,
    moved_from: Option<PathBuf>,
    last: bool,
    cx: &mut App,
) {
    let asked = {
        let mut newest = newest();
        newest.0 += 1;
        let asked = newest.0;
        newest.1.insert(dir.clone(), asked);
        asked
    };
    cx.background_executor()
        .spawn(async move {
            let mut newest = newest();
            if let Some(before) = moved_from {
                let _ = kept::write_blocking(&before, &Kept::default());
            }
            if newest.1.get(&dir) != Some(&asked) {
                return;
            }
            if let Err(why) = kept::write_blocking(&dir, &kept) {
                eprintln!("onehand: cannot keep workers in {}: {why}", dir.display());
            }
            if last {
                newest.1.remove(&dir);
            }
        })
        .detach();
}
