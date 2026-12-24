//! A session's turns from the composer: what Enter sends or queues, a
//! queued prompt taken back, a turn stopped, and a failed one sent again.

use super::ChatPane;
use crate::chat::composer::Composer;
use crate::chat::session::ChatSession;
use gpui::{App, Context, Entity, Window};
use onehand_core::chat::drive::{Intake, Origin};
use onehand_core::completion::OwnCommand;

impl ChatPane {
    /// What Enter does, which depends on whether the popup is open.
    pub(super) fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            // A highlighted row of the page's list is taken before it sends.
            if let Some(lists) = self.page_lists_on_screen(cx) {
                let accepted = self
                    .composer
                    .update(cx, |composer, cx| composer.commit(&lists, window, cx));
                if accepted {
                    return;
                }
            }
            self.submit_page(cx);
            return;
        };
        let accepted = self.composer.update(cx, |composer, cx| {
            composer.commit(
                &crate::chat::composer::Lists::Session(session.clone()),
                window,
                cx,
            )
        });
        if !accepted {
            self.submit(window, cx);
        }
    }

    pub(super) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            self.submit_page(cx);
            return;
        };
        // `/clear` alone is the composer's own, not a prompt: the session
        // starts over, and the field is emptied only once it has.
        let own = (self.composer.read(cx)).own_command(&session.read(cx).chat().commands, cx);
        match own {
            Some(OwnCommand::NewConversation) => {
                let uid = session.read(cx).chat().uid;
                drop(session);
                if self.new_conversation(uid, cx) {
                    self.composer
                        .update(cx, |composer, cx| composer.clear(window, cx));
                }
            }
            // `/agent <name>` is emptied only once the name finds its entry:
            // a mistyped one keeps its words, and the shell says why.
            Some(OwnCommand::SwitchAgent(to)) => {
                let uid = session.read(cx).chat().uid;
                let agents = &crate::state::Shared::global(cx).settings.agents;
                let to = match super::entry_named(agents, &to) {
                    Some(spec) => {
                        let name = spec.name.clone();
                        self.composer
                            .update(cx, |composer, cx| composer.clear(window, cx));
                        name
                    }
                    None => to,
                };
                cx.emit(super::ChatPaneEvent::SwitchAgent { uid, to });
            }
            None => Self::submit_from(&session, &self.composer.clone(), window, cx),
        }
    }

    /// Send what `composer` holds to `session`, or queue it behind the turn
    /// that runs.
    pub(super) fn submit_from(
        session: &Entity<ChatSession>,
        composer: &Entity<Composer>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (text, staged) = {
            let composer = composer.read(cx);
            (composer.text(cx), composer.attachments.clone())
        };
        // An offloaded project's code goes up before its prompt, and the
        // prompt waits in the composer meanwhile: sent once the host holds
        // the code, kept there when it could not get it.
        let code = Self::code_at(session, cx);
        let prompted = session.update(cx, |session, cx| {
            session.prompt(&text, &staged, Origin::Person, code, cx)
        });
        // Clear only on a prompt that went somewhere -- sent, or queued behind
        // the turn that is running. A refused one (no agent yet, an unreadable
        // attachment) must not silently eat what the user typed or staged.
        match prompted.intake {
            Intake::Sent | Intake::Queued => {
                composer.update(cx, |composer, cx| composer.clear(window, cx))
            }
            Intake::Held
            | Intake::Waiting
            | Intake::CodeFirst
            | Intake::HandoffFirst
            | Intake::Refused(_) => {}
        }
        if let Some(token) = prompted.write_handoff {
            Self::write_handoff(session, composer, text.clone(), token, window, cx);
        }
        Self::carry(session, composer, text, prompted.send_code, window, cx);
    }

    /// Write out the conversation before its last hand-off, off the UI loop,
    /// then tell the session, and send the words `text` again when the
    /// composer still holds them.
    pub(super) fn write_handoff(
        session: &Entity<ChatSession>,
        composer: &Entity<Composer>,
        text: String,
        token: u64,
        window: &mut Window,
        cx: &mut App,
    ) {
        let chat = session.read(cx).chat();
        let (kept, folder) = (chat.conversation_dir(), chat.root.clone());
        // Held weakly: a session closed or restarted meanwhile is let go of,
        // and its words are never sent to it.
        // The draft it was written for, not words alike in another's.
        let mark = (composer.read(cx).mark(cx).0, text);
        let (session, composer) = (session.downgrade(), composer.downgrade());
        window
            .spawn(cx, async move |cx| {
                let result = match kept {
                    Some(kept) => {
                        cx.background_executor()
                            .spawn(async move {
                                onehand_core::chat::handoff::write_prefix_blocking(&kept, &folder)
                            })
                            .await
                    }
                    None => Err("the conversation is not kept anywhere".to_string()),
                };
                let _ = cx.update(|window, cx| {
                    let (Some(session), Some(composer)) = (session.upgrade(), composer.upgrade())
                    else {
                        return;
                    };
                    Self::handoff_written(&session, &composer, &mark, token, result, window, cx);
                });
            })
            .detach();
    }

    /// Tell the session its hand-off was written, and send the draft it was
    /// written for again when the composer still holds that draft, `mark`.
    pub(super) fn handoff_written(
        session: &Entity<ChatSession>,
        composer: &Entity<Composer>,
        mark: &(u64, String),
        token: u64,
        result: Result<std::path::PathBuf, String>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let still = &composer.read(cx).mark(cx) == mark;
        let again = session.update(cx, |session, cx| {
            session.handoff_written(token, result, still, cx)
        });
        if again {
            Self::submit_from(session, composer, window, cx);
        }
    }

    /// Put the queued prompt back in the composer.
    ///
    /// Taking it back rather than discarding it: the user wrote it, and a
    /// cancel that throws the words away is a worse answer than one that hands
    /// them back to be edited.
    pub(super) fn unqueue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        let Some(pending) = session.update(cx, |session, cx| {
            session.drive(cx, |chat, _| (chat.unqueue(), Vec::new()))
        }) else {
            return;
        };
        self.composer.update(cx, |composer, cx| {
            composer.restore_queued(pending, window, cx);
        });
    }

    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(uid) = self.active {
            self.stop_turn(uid, cx);
        }
    }

    /// Stop session `uid`'s turn, from its row in the rail: the person's
    /// stop, which stops the turns it handed its workers too.
    pub fn stop_turn(&mut self, uid: u64, cx: &mut Context<Self>) {
        if let Some(session) = self.session_of(uid).cloned() {
            Self::cancel(&session, cx);
            crate::control::lead_stopped(uid, cx);
        }
    }

    pub(super) fn cancel(session: &Entity<ChatSession>, cx: &mut App) {
        session.update(cx, |session, cx| session.stop(cx));
    }

    /// Whether session `uid` has a failed turn whose prompt can go again:
    /// not while its agent is still owed the conversation, nor while its
    /// checkout is being changed.
    pub fn can_resend(&self, uid: u64, cx: &App) -> bool {
        self.session_of(uid).is_some_and(|session| {
            let chat = session.read(cx).chat();
            chat.resend_text().is_some() && chat.carrying_on_waits().is_none()
        })
    }

    /// Send session `uid`'s last prompt again, after a turn that failed.
    pub fn resend_last_prompt(&mut self, uid: u64, cx: &mut Context<Self>) {
        let Some(session) = self.session_of(uid).cloned() else {
            return;
        };
        session.update(cx, |session, cx| session.resend(cx));
    }
}
