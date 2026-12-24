//! An issue on a project's page: what a session sent from it works. It rides
//! on a chip over the card, never in the field, so what is written there is
//! the person's own; the issue, the rules of the place and those words are
//! joined into the prompt at *Send*, and can be read before it.

use super::{Carried, ChatPane, ChatPaneEvent, FromIssue, StartIn};
use crate::controls::{Quiet as _, Short as _};
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use onehand_core::issues::LocalIssue;
use onehand_core::issues::prompt::{Place, branch_for, work_prompt};
use onehand_ui::{Layout as _, Locked as _, Overlays as _, Refuses as _, ShortIcon as _};
use std::path::{Path, PathBuf};

/// How tall the prompt stands before it scrolls.
const PROMPT_SHOWN_H: gpui::Rems = gpui::rems(28.);

impl FromIssue {
    /// Where a session started in `start` works the issue: a worktree cut for
    /// it stays the issue's when its first session never came up. `branch_of`
    /// names a worktree by its folder.
    pub(crate) fn place(&self, start: &StartIn, branch_of: impl Fn(&Path) -> String) -> Place {
        match start {
            StartIn::Project => Place::Folder,
            StartIn::NewWorktree => Place::Cut,
            StartIn::Folder(folder) if self.cut.as_ref() == Some(folder) => Place::Cut,
            StartIn::Folder(folder) => Place::Worktree {
                branch: branch_of(folder),
            },
        }
    }
}

impl ChatPane {
    /// Put `issue` on the page on screen, in place of whatever it carried,
    /// starting in `start` when given: what is written, staged and picked
    /// stays. While the page is sending, that is said and nothing changes.
    pub(crate) fn work_on_page(
        &mut self,
        issue: LocalIssue,
        start: Option<StartIn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.page_to_change(window, cx) else {
            return;
        };
        let kept = self.page_drafts.entry(root).or_default();
        // The same issue again keeps the worktree cut for it.
        let cut = match &kept.carried {
            Some(Carried::Issue(had)) if had.issue.number() == issue.number() => had.cut.clone(),
            Some(Carried::Issue(_) | Carried::Conversation(_)) | None => None,
        };
        kept.carried = Some(Carried::Issue(FromIssue {
            issue: Box::new(issue),
            cut,
        }));
        kept.failure = None;
        if let Some(start) = start {
            kept.start = start;
        }
        self.carried_changed(window, cx);
        self.composer
            .read(cx)
            .state
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// What the page on screen carries changed: the field asks for what goes
    /// with it, and the branch suggested follows it, while the field holds
    /// nothing or still the last suggestion.
    pub(super) fn carried_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.page_root() else {
            return;
        };
        let issue = self.page_issue(&root, cx).map(|on| on.issue);
        let words = match &issue {
            Some(_) => "Add instructions, or send as it is",
            None => crate::chat::composer::PLACEHOLDER,
        };
        self.composer
            .update(cx, |composer, cx| composer.ask_for(words, window, cx));
        let written = self.page_branch.value(cx).to_string();
        let kept = self.page_drafts.entry(root).or_default();
        if written.is_empty() || written == kept.suggested {
            let offered = issue.as_deref().map(branch_for).unwrap_or_default();
            kept.suggested = offered.clone();
            if offered != written {
                self.page_branch.set_value(offered, window, cx);
            }
        }
    }

    /// The issue `root`'s page carries, as it reads now: as it was put there
    /// once its file no longer holds it, or is not read yet.
    pub(super) fn page_issue(&self, root: &Path, cx: &App) -> Option<FromIssue> {
        let mut on = match self.page_drafts.get(root)?.carried.as_ref()? {
            Carried::Issue(on) => on.clone(),
            Carried::Conversation(_) => return None,
        };
        if let Some(now) = self.issue_now(root, on.issue.number(), cx) {
            *on.issue = now.clone();
        }
        Some(on)
    }

    /// `root`'s page starts in `folder` next, the worktree its last send cut,
    /// which stays its issue's.
    pub(crate) fn page_starts_in(&mut self, root: &Path, folder: PathBuf, cx: &mut Context<Self>) {
        let kept = self.page_drafts.entry(root.to_path_buf()).or_default();
        match &mut kept.carried {
            Some(Carried::Issue(on)) => on.cut = Some(folder.clone()),
            Some(Carried::Conversation(_)) | None => {}
        }
        kept.start = StartIn::Folder(folder);
        cx.notify();
    }

    /// The chip over the page's card for the issue it works: the issue, its
    /// whole prompt to read, and the way to drop it.
    pub(super) fn issue_chip(&self, root: &Path, cx: &mut Context<Self>) -> Option<AnyElement> {
        let on = self.page_issue(root, cx)?;
        let number = on.issue.number();
        let title = on.issue.title().to_string();
        let words = match on.issue.reference() {
            Some(reference) => format!("Works {reference} “{title}”"),
            None => format!("Works “{title}”"),
        };
        let busy = self
            .page_drafts
            .get(root)
            .and_then(|kept| Some(kept.busy.clone()?.said));
        let (show_at, read_at, drop_at) =
            (root.to_path_buf(), root.to_path_buf(), root.to_path_buf());
        Some(
            div()
                .debug_selector(|| "page-issue".into())
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .id("page-issue-words")
                        .debug_selector(|| "page-issue-words".into())
                        .min_w_0()
                        .flex_shrink_1()
                        .tooltip(onehand_ui::lines_tip(vec![
                            title.into(),
                            "Show the issue".into(),
                        ]))
                        .child(
                            crate::controls::action("page-issue-show")
                                .link()
                                .beside_meta()
                                .flex_shrink_1()
                                .min_w_0()
                                .max_w_full()
                                .label(words)
                                .on_click(cx.listener(move |_: &mut Self, _, _, cx| {
                                    let root = show_at.clone();
                                    cx.emit(ChatPaneEvent::ShowIssue { root, number });
                                })),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "page-issue-prompt".into())
                        .flex_none()
                        .child(
                            crate::controls::action("page-issue-prompt")
                                .quiet(cx)
                                .short()
                                .label("Show prompt")
                                .tooltip("Read the whole prompt as it would be sent now")
                                .on_click(cx.listener(move |pane: &mut Self, _, window, cx| {
                                    if let Some(prompt) = pane.page_prompt(&read_at, cx) {
                                        show_prompt(prompt, window, cx);
                                    }
                                })),
                        ),
                )
                .child(
                    div()
                        .debug_selector(|| "page-issue-drop".into())
                        .flex_none()
                        .child(
                            crate::controls::action("page-issue-drop")
                                .short_icon()
                                .quiet(cx)
                                .icon(onehand_ui::glyph(onehand_ui::Icon::Close))
                                .tooltip("Start without the issue")
                                .refuses(busy)
                                .on_click(cx.listener(move |pane: &mut Self, _, window, cx| {
                                    pane.drop_page_issue(&drop_at, window, cx)
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Take the issue off `root`'s page, what is written there kept.
    fn drop_page_issue(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(kept) = self.page_drafts.get_mut(root) {
            kept.carried = None;
        }
        self.carried_changed(window, cx);
        cx.notify();
    }

    /// The prompt `root`'s page would send now, while it carries an issue.
    pub(crate) fn page_prompt(&self, root: &Path, cx: &App) -> Option<String> {
        let on = self.page_issue(root, cx)?;
        let start = &self.page_drafts.get(root)?.start;
        let words = self.composer.read(cx).text(cx);
        // A worktree's branch is said on the page, not in the prompt.
        let place = on.place(start, |folder| folder.display().to_string());
        Some(work_prompt(&on.issue, &place, &words))
    }
}

#[cfg(test)]
impl ChatPane {
    /// The issue `root`'s page works, by its number.
    pub(crate) fn page_works(&self, root: &Path, cx: &App) -> Option<u64> {
        Some(self.page_issue(root, cx)?.issue.number())
    }

    /// What `root`'s page says is under way.
    pub(crate) fn page_says(&self, root: &Path) -> Option<String> {
        Some(self.page_drafts.get(root)?.busy.clone()?.said)
    }
}

/// Put `prompt` up whole, to be read and copied from.
fn show_prompt(prompt: String, window: &mut Window, cx: &mut App) {
    let text = onehand_ui::TextArea::new(window, cx, |b| b.default_value(prompt));
    let field = text.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let text = text.clone();
        dialog
            .size(onehand_ui::DialogSize::Viewer, window)
            .close_button(false)
            .titled(SharedString::from("Prompt"), cx)
            .child(
                crate::controls::text_area(&text, cx)
                    .h(PROMPT_SHOWN_H)
                    .locked(true),
            )
            .actions(onehand_ui::dialog_actions(
                crate::controls::action("page-prompt-close")
                    .short()
                    .quiet(cx)
                    .label("Close")
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            ))
    });
    // Once the dialog is up, so the keyboard goes back where it was.
    field.focus(window, cx);
}

#[cfg(test)]
mod tests;
