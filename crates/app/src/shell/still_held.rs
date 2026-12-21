//! Saying that an issue is still held by a conversation just left: closing a
//! session keeps the issue it works, and nothing on the way out asks.

use super::Shell;
use gpui::{Context, Window};
use onehand_core::issues::LocalIssue;
use onehand_core::workbench::KeptIssues;
use onehand_ui::Overlays as _;
use std::path::PathBuf;

/// The conversation of a session, and where its project keeps the issue it
/// may hold.
pub(super) struct Leaving {
    root: PathBuf,
    kept: KeptIssues,
    conversation: String,
}

/// How a conversation was left, for the notice to say.
#[derive(Clone, Copy)]
pub(super) enum Left {
    /// Its session closed.
    Closed,
    /// Its session went on to a fresh one.
    ForANewOne,
}

/// What is said of `issue`, by the name its views give it.
fn said(how: Left, issue: &LocalIssue) -> String {
    let named = issue.reference().unwrap_or("its draft issue");
    let how = match how {
        Left::Closed => "Session closed",
        Left::ForANewOne => "Conversation left",
    };
    format!("{how}; {named} is still held")
}

impl Shell {
    /// What session `uid` leaves behind if it closes or leaves conversation
    /// `conversation`: none without a named one, or where its project keeps
    /// no issues here.
    pub(super) fn leaving(
        &self,
        uid: u64,
        conversation: Option<String>,
        cx: &Context<Self>,
    ) -> Option<Leaving> {
        let root = self.session_project(uid)?;
        Some(Leaving {
            conversation: conversation?,
            kept: self.issues_file(&root, cx)?,
            root,
        })
    }

    /// Say it if the conversation `left` still holds an issue, with the way
    /// to it: the file read off the UI thread, as it stands now. A file that
    /// cannot be read is the Issues view's to say.
    pub(super) fn say_still_held(
        &mut self,
        left: Option<Leaving>,
        how: Left,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Leaving {
            root,
            kept,
            conversation,
        }) = left
        else {
            return;
        };
        cx.spawn_in(window, async move |shell, cx| {
            let issues = cx
                .background_executor()
                .spawn(async move { onehand_core::issues::load_blocking(&kept.file) })
                .await;
            let Ok(issues) = issues else { return };
            let Some(issue) = issues.held_by_conversation(&conversation) else {
                return;
            };
            if !issue.open() {
                return;
            }
            let (said, number) = (said(how, issue), issue.number());
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                shell.toast_still_held(said, root, number, window, cx)
            });
        })
        .detach();
    }

    fn toast_still_held(
        &mut self,
        said: String,
        root: PathBuf,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        #[cfg(test)]
        self.refused.push(said.clone());
        let shell = cx.entity().downgrade();
        let show = move |window: &mut Window, cx: &mut gpui::App| {
            let _ = shell.update(cx, |shell, cx| shell.open_issue(&root, number, window, cx));
        };
        // One at a time: closing several in a row leaves the last standing.
        let note = crate::toast::warning_then("still-held", said, "Show issue", show);
        window.toast(note, cx);
    }
}

#[cfg(test)]
mod tests;
