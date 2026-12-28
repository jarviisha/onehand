//! A session's switch to another agent, as its carrier: the adapter let go
//! of, the next one started on the same drive, the switch's commit and the
//! hand-off written off the UI loop. What happens next is the drive's.

use super::ChatSession;
use gpui::{Context, Task};
use onehand_core::Now;
use onehand_core::acp::Opening;
use onehand_core::chat::drive::{Effect, Input};
use onehand_core::config::AgentSpec;

impl ChatSession {
    /// The agent entry the session runs on.
    pub(crate) fn agent(&self) -> &AgentSpec {
        &self.agent
    }

    /// Let go of the adapter: its pump goes, and with it the receiver, which
    /// ends the process, before anything else starts.
    pub(super) fn let_go_of_adapter(&mut self) {
        self.stream += 1;
        self.events.borrow_mut().take();
        self._pump = Task::ready(());
        self._token = None;
    }

    /// Start `spec`'s adapter, opened as `opening`, on this session: the
    /// drive and everything on screen stay as they are.
    pub(crate) fn reconnect(&mut self, spec: &AgentSpec, opening: Opening, cx: &mut Context<Self>) {
        let (uid, root) = (self.chat.uid, self.chat.root.clone());
        let (events, started, token) =
            super::local_events(uid, root, spec, opening, self.dirs.clone(), cx);
        self.stream += 1;
        self.agent = spec.clone();
        self.started = started;
        self._token = Some(token);
        let (pump, events) = Self::pump(super::Source::Local(events), self.stream, cx);
        (self._pump, self.events) = (pump, events);
    }

    /// Write the switch's commit, off the UI loop as a save is, and tell the
    /// drive how it went.
    pub(super) fn commit_switch(
        &mut self,
        write: Box<onehand_core::chat::store::SwitchWrite>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |session, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::chat::commit_switch(&write).map_err(|e| e.to_string())
                })
                .await;
            let _ = session.update(cx, |session: &mut Self, cx| {
                let fx = session
                    .chat
                    .handle(Input::SwitchCommitted { result }, Now::read());
                session.carry(fx, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The hand-off a prompt waited on (`token`) written, or why not, and
    /// whether the composer `still` holds its words: whether the pane is to
    /// send the prompt again from the composer.
    #[must_use]
    pub(crate) fn handoff_written(
        &mut self,
        token: u64,
        result: Result<std::path::PathBuf, String>,
        still: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let fx = self
            .chat
            .handle(Input::HandoffWritten { token, result }, Now::read());
        let again = self.perform(fx, cx).into_iter().any(|effect| match effect {
            Effect::PromptAgain => true,
            Effect::Signal(_)
            | Effect::Changed
            | Effect::OfferChanged
            | Effect::Save(_)
            | Effect::Arm { .. }
            | Effect::Disarm
            | Effect::Request(_)
            | Effect::SaveTitle { .. }
            | Effect::Look(_)
            | Effect::SendCode { .. }
            | Effect::WriteHandoff { .. }
            | Effect::ReadStart
            | Effect::ReadEarlier { .. }
            | Effect::Unsent(_)
            | Effect::Tell { .. }
            | Effect::Disconnect
            | Effect::Connect { .. }
            | Effect::CommitSwitch(_) => {
                debug_assert!(false, "not a hand-off's to hand back");
                false
            }
        });
        cx.notify();
        again && still
    }
}
