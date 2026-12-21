//! The conversations open in every window, each with where its session
//! stands: what an issue says of the session holding it, wherever that one is.
//!
//! Each window's shell files its own as they change, and every shell observes
//! the whole to tell its Issues views. The global changes only when a standing
//! does, so a turn's stream moves nothing here.

use gpui::{App, EntityId, Global};
use onehand_core::issues::standing::Live;
use std::collections::HashMap;

/// Each window's, by its shell.
#[derive(Default)]
pub(crate) struct LiveSessions(HashMap<EntityId, Live>);

impl Global for LiveSessions {}

/// The window of `shell` has `live` open.
pub(crate) fn set(shell: EntityId, live: Live, cx: &mut App) {
    let kept = (cx.try_global::<LiveSessions>()).and_then(|all| all.0.get(&shell));
    if kept != Some(&live) {
        cx.default_global::<LiveSessions>().0.insert(shell, live);
    }
}

/// The window of `shell` has gone, its sessions with it.
pub(crate) fn forget(shell: EntityId, cx: &mut App) {
    let kept = (cx.try_global::<LiveSessions>()).is_some_and(|all| all.0.contains_key(&shell));
    if kept {
        cx.default_global::<LiveSessions>().0.remove(&shell);
    }
}

/// Every window's together.
pub(crate) fn all(cx: &App) -> Live {
    let mut every = Live::default();
    for live in cx
        .try_global::<LiveSessions>()
        .iter()
        .flat_map(|all| all.0.values())
    {
        every.merge(live);
    }
    every
}

#[cfg(test)]
mod tests;
