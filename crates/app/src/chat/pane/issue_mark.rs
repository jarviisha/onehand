//! The header's way back to the issue the conversation on screen holds.
//!
//! Read off the project's issues file, which every view of it shares, and
//! kept nowhere in the session: handed on or finished, the issue no longer
//! names the conversation and the mark goes with it.

use super::{ChatPane, ChatPaneEvent};
use crate::controls::{Quiet as _, Short as _};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Subscription, div,
};
use onehand_core::workbench::KeptIssues;
use std::path::PathBuf;

/// The issues of the project on screen, as every view of them holds them.
pub(super) struct ProjectIssues {
    root: PathBuf,
    kept: KeptIssues,
    held: onehand_issues::Held,
    _seen: Subscription,
}

impl ChatPane {
    /// The project on screen, at `root`, keeps its issues in this file; none
    /// for one that keeps none here.
    pub fn keep_issues(&mut self, kept: Option<(PathBuf, KeptIssues)>, cx: &mut Context<Self>) {
        let same = match (&self.issues, &kept) {
            (Some(had), Some((root, kept))) => had.root == *root && had.kept == *kept,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        if same {
            return;
        }
        self.issues = kept.map(|(root, kept)| {
            let connectors = crate::features::connectors();
            let held = onehand_issues::Held::new(&kept.home, kept.file.clone(), connectors, cx);
            ProjectIssues {
                root,
                _seen: held.observe(|_: &mut Self, cx| cx.notify(), cx),
                kept,
                held,
            }
        });
        cx.notify();
    }

    /// The issue the conversation on screen holds, named as its views name
    /// it: a press shows it in the Workbench.
    pub(super) fn issue_mark(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let conversation = self.active_chat(cx)?.conversation_key()?;
        let project = self.issues.as_ref()?;
        let issues = project.held.kept(cx).issues.as_ref()?;
        let issue = issues.held_by_conversation(conversation)?;
        let (root, number) = (project.root.clone(), issue.number());
        let named = issue.reference().unwrap_or("Draft").to_string();
        let whole = format!("Show issue: {}", issue.title());
        Some(
            div()
                .id("session-issue")
                .debug_selector(|| "session-issue".into())
                .flex_none()
                // The title has no bound, so its tooltip wraps.
                .tooltip(onehand_ui::wrapping_tip(whole.clone()))
                .child(
                    crate::controls::action(("session-issue", number))
                        .quiet(cx)
                        .short()
                        .label(named)
                        .accessibility_label(whole)
                        .on_click(cx.listener(move |_: &mut Self, _, _, cx| {
                            let root = root.clone();
                            cx.emit(ChatPaneEvent::ShowIssue { root, number });
                        })),
                )
                .into_any_element(),
        )
    }

    /// Issue `number` as the file of the project at `root` holds it, while
    /// that project is on screen and its file read.
    pub(super) fn issue_now<'a>(
        &self,
        root: &std::path::Path,
        number: u64,
        cx: &'a gpui::App,
    ) -> Option<&'a onehand_core::issues::LocalIssue> {
        let project = self
            .issues
            .as_ref()
            .filter(|project| project.root == root)?;
        project.held.kept(cx).issues.as_ref()?.get(number)
    }

    /// The issue the header leads to, for a test.
    #[cfg(test)]
    pub(crate) fn issue_marked(&self, cx: &gpui::App) -> Option<u64> {
        let conversation = self.active_chat(cx)?.conversation_key()?;
        let issues = self.issues.as_ref()?.held.kept(cx).issues.as_ref()?;
        Some(issues.held_by_conversation(conversation)?.number())
    }
}

#[cfg(test)]
mod tests;
