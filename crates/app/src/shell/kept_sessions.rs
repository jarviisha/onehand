//! The open sessions across launches: listed again as the window opens, and
//! what each says of itself told to the workspace's drive, which decides what
//! the file holds and when it is written.

use super::Shell;
use crate::state::Shared;
use gpui::{BorrowAppContext as _, Context, Window};
use onehand_core::workspace::drive::Told;

impl Shell {
    /// List again the sessions that were open, none of them started: showing
    /// one is what does. Before anything is shown.
    pub(super) fn reopen_sessions(&mut self, cx: &mut Context<Self>) {
        let agents = Shared::global(cx).settings.agents.clone();
        let open = crate::windows::others(cx.entity_id(), cx)
            .into_iter()
            .flat_map(|(_, shell)| shell.read(cx).chat.read(cx).open_ids(cx))
            .collect();
        let resuming = cx.update_global::<Shared, _>(|shared, _| {
            (self.window.workspace).reopen(&agents, open, || shared.next_uid())
        });
        self.chat.update(cx, |pane, cx| {
            for (uid, conversation) in resuming {
                pane.hold(uid, Vec::new(), conversation, cx);
            }
        });
        // A project nobody has folded is drawn folded until it is arrived
        // at, which would hide what was just listed.
        for root in &self.window.workspace.roots {
            if !root.sessions.is_empty() {
                self.folds.insert(root.path.clone(), true);
            }
        }
    }

    /// Tell the drive what each session says of itself.
    pub(super) fn keep_open_sessions(&mut self, cx: &mut Context<Self>) {
        let told = (self.session_uids().into_iter())
            .map(|uid| {
                let session = self.session_entity(uid, cx);
                let chat = session.as_ref().map(|session| session.read(cx).chat());
                Told {
                    uid,
                    conversation: chat.and_then(|c| c.conversation_key().map(String::from)),
                    title: chat.and_then(|c| c.conversation_title()),
                    held: crate::control::lead_of(uid).is_some()
                        || crate::task::lane_at_work(uid, cx),
                }
            })
            .collect();
        let fx = self.window.workspace.sessions_told(told);
        self.carry_workspace_quietly(fx, cx);
    }

    /// Do `act` once session `uid`, just shown, is up: at once when it is,
    /// else when its conversation has been read. One such wait at a time.
    pub(super) fn once_up(
        &mut self,
        uid: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.session_entity(uid, cx).is_some() {
            self._once_up = None;
            return act(self, window, cx);
        }
        let mut act = Some(act);
        let chat = self.chat.clone();
        self._once_up = Some(cx.observe_in(&chat, window, move |shell, _, window, cx| {
            if shell.session_entity(uid, cx).is_some()
                && let Some(act) = act.take()
            {
                act(shell, window, cx);
            }
        }));
    }
}

#[cfg(test)]
mod tests;
