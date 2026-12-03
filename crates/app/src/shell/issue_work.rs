//! An issue worked by hand in the checkout its project is open on.

use super::Shell;
use crate::chat::session::ChatEvent;
use gpui::{Context, Window};
use onehand_core::chat::drive::Origin;
use onehand_core::issues::Holder;
use onehand_core::issues::link::{NotHere, TakenUp, work_here};
use onehand_ui::kit::WindowExt as _;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

impl Shell {
    /// Start a session on project `root` with `prompt` as its first message,
    /// and say on issue `number` which session took it up.
    ///
    /// **No worktree, no branch, no run.** This is the checkout the person is
    /// working in: it is an ordinary session that was handed its first
    /// message. The prompt goes once the agent is up, since
    /// a session refuses one before; it is not sent at all if somebody typed
    /// into the session first, which makes it theirs. The issue hears about it
    /// once the agent has named the conversation, which is what lets the issue
    /// open it again after a restart.
    pub(super) fn work_issue_here(
        &mut self,
        root: &Path,
        number: u64,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kept = self.issues_file(root, cx);
        // The note is written as from the project's own folder.
        let place = kept
            .as_ref()
            .map_or(root.to_path_buf(), |kept| kept.home.clone());
        let (_, file) = match work_here(self.root_index(root), kept.map(|kept| kept.file)) {
            Ok(here) => here,
            Err(why) => {
                let said = not_here(why);
                #[cfg(test)]
                self.refused.push(said.into());
                window.push_notification(crate::toast::warning(said), cx);
                return;
            }
        };
        // Taken first, as a session whose conversation is named once heard:
        // held by other work, nothing is started. Taken, and then no session
        // to hold it, it is given back.
        let by = Holder::Session { conversation: None };
        let (prompt, root) = (prompt.to_string(), root.to_path_buf());
        cx.spawn_in(window, async move |shell, cx| {
            let taken = crate::holds::take_in(&place, file.clone(), number, by, cx).await;
            let owed = TakenUp::new(file.clone(), number);
            let refused = taken.as_ref().err().cloned();
            let given = shell.update_in(cx, |shell: &mut Self, window, cx| match taken {
                Ok(()) => shell.work_taken_issue(&root, place.clone(), owed, &prompt, window, cx),
                Err(why) => {
                    #[cfg(test)]
                    shell.refused.push(why.clone());
                    window.push_notification(crate::toast::warning(why), cx);
                }
            });
            // Taken, and the window went before a session could be started.
            if given.is_err() && refused.is_none() {
                let back = onehand_core::issues::link::give_back_unnamed(number);
                gpui::AsyncApp::update(cx, |cx| give_back(&place, file, back, cx));
            }
        })
        .detach();
    }

    /// Start a session on the project at `root`, kept at `place`, with
    /// `prompt`, the issue `owed` names being taken for it: what is still
    /// owed if no session comes of it, or it closes before its conversation is
    /// named, given back.
    fn work_taken_issue(
        &mut self,
        root: &Path,
        place: PathBuf,
        owed: TakenUp,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = self.start_issue_session(root, prompt, window, cx);
        let Some(session) = session else {
            if let Some((file, back)) = owed.gone() {
                give_back(&place, file, back, cx);
            }
            return;
        };
        let at = self.chat.read(cx).window_handle();
        let owed = Rc::new(RefCell::new(owed));
        let heard = (owed.clone(), place.clone());
        cx.subscribe(&session, move |_, session, _: &ChatEvent, cx| {
            let (owed, place) = &heard;
            let Some((file, named, note)) = owed.borrow_mut().heard(session.read(cx).chat()) else {
                return;
            };
            // Through the file's drive, which every view of it shares, in
            // order: the take naming the conversation, then the note, which
            // lands only if the take went through. Each said once: written
            // once per session.
            let said = move |done: Result<_, String>, cx: &mut gpui::App, note: bool| {
                let Err(why) = done else {
                    return;
                };
                let _ = at.update(cx, |_, window, cx| {
                    // A refused take is the issue handed on meanwhile: the
                    // session works on, holding nothing.
                    let toast = match note {
                        true => crate::toast::failed("Noting the session on the issue", why),
                        false => crate::toast::warning(why),
                    };
                    window.push_notification(toast, cx)
                });
            };
            for (change, note) in [(named, false), (note, true)] {
                onehand_issues::write(
                    place,
                    file.clone(),
                    change,
                    crate::features::connectors(),
                    move |done, cx| said(done, cx, note),
                    cx,
                );
            }
        })
        .detach();
        // Closed before its conversation was named: nothing will ever name
        // the hold, so it is given back. Observed by the app, not the shell:
        // a closing window lets its shell go before its sessions.
        gpui::App::observe_release(cx, &session, move |_, cx| {
            if let Some((file, back)) = owed.borrow().gone() {
                give_back(&place, file, back, cx);
            }
        })
        .detach();
    }

    /// Start a session on the project at `root`, in the window, with
    /// `prompt` sent once its agent is up: the session, or none, said.
    fn start_issue_session(
        &mut self,
        root: &Path,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Entity<crate::chat::session::ChatSession>> {
        // Looked up again: the project may have left the window meanwhile.
        let Some(idx) = self.root_index(root) else {
            let said = not_here(NotHere::ProjectGone);
            #[cfg(test)]
            self.refused.push(said.into());
            window.push_notification(crate::toast::warning(said), cx);
            return None;
        };
        self.select_root(idx, window, cx);
        let uid = self.start_session(None, None, window, cx)?;
        let Some(session) = self.chat.read(cx).session_entity(uid) else {
            window.push_notification(
                crate::toast::error("Starting the session for this issue failed"),
                cx,
            );
            return None;
        };
        // Sent once the agent is up, unless a person prompted it first.
        session.update(cx, |session, cx| {
            session.prompt_when_up(prompt, &[], Origin::Issue, cx)
        });
        Some(session)
    }

    /// Tell the pages that list projects which projects this window has:
    /// asked when the git sweep lands, which is also when the projects have
    /// changed.
    pub(super) fn tell_pages_projects(&mut self, cx: &mut Context<Self>) {
        self.tell_issues_page_projects(cx);
        self.tell_workflows_page_projects(cx);
    }

    /// An issues file of this window's was written outside its views: what
    /// reads the file itself, the workspace page, reads it again while it is
    /// what is showing. The Issues views share the file's drive, which shows
    /// the write already.
    pub(crate) fn issues_written(&mut self, cx: &mut Context<Self>) {
        if self.workspace_shown(cx) {
            self.workspace_page.update(cx, |page, cx| page.reload(cx));
        }
    }
}

/// Write `back`, giving an issue a session took back, in `file` of the
/// project at `place`, a failure said in a window holding it.
fn give_back(
    place: &Path,
    file: PathBuf,
    back: onehand_core::issues::drive::Change,
    cx: &mut gpui::App,
) {
    crate::holds::write_in(place, file, back, "Giving the issue back", cx);
}

/// Why an issue cannot be worked by hand here, in the words the window says.
fn not_here(why: NotHere) -> &'static str {
    match why {
        NotHere::ProjectGone => super::carry::PROJECT_GONE,
        NotHere::NoIssuesFile => {
            "That folder's project keeps no issues here, so that issue cannot be noted"
        }
    }
}

#[cfg(test)]
mod tests;
