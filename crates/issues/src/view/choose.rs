//! Choosing several issues to queue at once, on the tab's list and the
//! page's alike. While the list chooses, a row's press chooses it or lets it
//! go rather than picking it, each row says what keeps it from being chosen,
//! and a bar over the rows chooses every row shown, stops, or queues what is
//! chosen among the rows shown, in their order: a chosen issue a filter or a
//! switch of project hides is neither counted nor queued while hidden. Esc
//! stops; ↑ and ↓ still pick, and x chooses the row picked.

use super::IssuesView;
use crate::IssuesEvent;
use gpui::{
    AnyElement, App, ClickEvent, Context, IntoElement, ParentElement, SharedString, Styled, Window,
    div,
};
use onehand_core::issues::LocalIssue;
use onehand_ui::Layout;
use onehand_ui::Quiet as _;
use onehand_ui::Refuses as _;
use onehand_ui::Short as _;
use onehand_ui::action;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The issues chosen to queue, by project and number.
pub(super) type Chosen = BTreeSet<(PathBuf, u64)>;

/// What *Queue several* does, said where it is offered.
const QUEUE_SEVERAL: &str = "Choose issues, then queue them to run on their boards at once";

impl IssuesView {
    /// Whether the list is choosing issues to queue.
    pub(super) fn choosing(&self) -> bool {
        self.chosen.is_some()
    }

    /// Whether `root`'s project has a board here, so its issues may be
    /// queued.
    pub(super) fn has_board(&self, root: &Path, cx: &App) -> bool {
        (self.files.get(root)).is_some_and(|kept| (self.board_of)(&kept.file, cx).is_some())
    }

    /// Whether `issue` of `root` may be chosen: why not, when it may not.
    /// What refuses its *Queue* refuses it, and so does nothing to queue.
    pub(super) fn choosable(
        &self,
        root: &Path,
        issue: &LocalIssue,
        cx: &App,
    ) -> Result<(), String> {
        if !self.has_board(root, cx) {
            return Err("Its project has no board".into());
        }
        match self.queue_offer(root, issue, cx) {
            Some(offer) => offer,
            None if !issue.open() => Err("It is closed".into()),
            None if issue.held().is_some() => Err("It is being worked".into()),
            None => Err("It is accepted already".into()),
        }
    }

    /// Whether issue `number` of `root` is chosen, and why it may not be,
    /// while the list chooses: what its row draws.
    pub(super) fn choice_of(
        &self,
        root: &Path,
        issue: &LocalIssue,
        cx: &App,
    ) -> Option<(bool, Result<(), String>)> {
        let chosen = self.chosen.as_ref()?;
        let key = (root.to_path_buf(), issue.number());
        Some((chosen.contains(&key), self.choosable(root, issue, cx)))
    }

    /// Start choosing issues to queue, none chosen yet.
    pub(super) fn start_choosing(&mut self, cx: &mut Context<Self>) {
        self.chosen = Some(Chosen::new());
        cx.notify();
    }

    /// Stop choosing, queueing nothing.
    pub(super) fn stop_choosing(&mut self, cx: &mut Context<Self>) {
        self.chosen = None;
        cx.notify();
    }

    /// Choose issue `number` of `root`, or let it go when it is chosen; one
    /// that may not be chosen is left alone, its row saying why.
    pub(super) fn choose(&mut self, root: PathBuf, number: u64, cx: &mut Context<Self>) {
        let can = (self
            .issues_of(&root, cx)
            .and_then(|issues| issues.get(number)))
        .is_some_and(|issue| self.choosable(&root, issue, cx).is_ok());
        let Some(chosen) = self.chosen.as_mut() else {
            return;
        };
        let key = (root, number);
        if !chosen.remove(&key) && can {
            chosen.insert(key);
        }
        cx.notify();
    }

    /// Choose every issue of `shown` that may be chosen.
    pub(super) fn choose_all(&mut self, shown: &[(PathBuf, u64)], cx: &mut Context<Self>) {
        let can: Vec<(PathBuf, u64)> = (shown.iter())
            .filter(|(root, number)| {
                (self
                    .issues_of(root, cx)
                    .and_then(|issues| issues.get(*number)))
                .is_some_and(|issue| self.choosable(root, issue, cx).is_ok())
            })
            .cloned()
            .collect();
        if let Some(chosen) = self.chosen.as_mut() {
            chosen.extend(can);
        }
        cx.notify();
    }

    /// The issues of `shown` that are chosen, in its order.
    fn chosen_of(&self, shown: &[(PathBuf, u64)]) -> Vec<(PathBuf, u64)> {
        let Some(chosen) = self.chosen.as_ref() else {
            return Vec::new();
        };
        (shown.iter())
            .filter(|key| chosen.contains(*key))
            .cloned()
            .collect()
    }

    /// Queue every issue chosen among `shown`, in its order, as each reads
    /// now, and stop choosing.
    pub(super) fn queue_chosen(
        &mut self,
        shown: &[(PathBuf, u64)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.chosen_of(shown);
        self.chosen = None;
        cx.notify();
        let items: Vec<(PathBuf, u64, (String, String))> = (chosen.into_iter())
            .filter_map(|(root, number)| {
                let issue = self.issues_of(&root, cx)?.get(number)?;
                let seen = (issue.title().to_string(), issue.body().to_string());
                Some((root, number, seen))
            })
            .collect();
        if items.is_empty() {
            return;
        }
        // Told once this view is no longer being updated: the shell reaches
        // back into it.
        let tell = self.tell.clone();
        window.defer(cx, move |window, cx| {
            tell(IssuesEvent::QueueAll(items), window, cx)
        });
    }

    /// x on the list: choose the row picked, or let it go, while choosing;
    /// else the key is left to whatever holds the list.
    pub(super) fn choose_picked(&mut self, cx: &mut Context<Self>) {
        let picked = (self.root.clone()).zip(
            (self.root.as_deref())
                .and_then(|root| self.roots.get(root))
                .and_then(|state| state.selected),
        );
        match picked.filter(|_| self.choosing()) {
            Some((root, number)) => self.choose(root, number, cx),
            None => cx.propagate(),
        }
    }

    /// What starts choosing, offered while a project listed has a board; the
    /// caller gives it the variant its place takes.
    pub(super) fn choose_button(&self, cx: &mut Context<Self>) -> onehand_ui::Action {
        action("issues-choose")
            .short()
            .label("Queue several")
            .tooltip(QUEUE_SEVERAL)
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.start_choosing(cx)))
    }

    /// The bar over the rows while choosing: *Choose all* of the rows
    /// `shown`, *Cancel*, and *Queue*, counting what is chosen among them and
    /// refusing while none is.
    pub(super) fn choose_bar(
        &self,
        shown: Vec<(PathBuf, u64)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let n = self.chosen_of(&shown).len();
        let queue: SharedString = match n {
            0 => "Queue".into(),
            n => format!("Queue {n}").into(),
        };
        let all = std::rc::Rc::new(shown);
        let to_queue = all.clone();
        div()
            .w_full()
            .h_flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap_2()
            .child(
                action("issues-choose-all")
                    .short()
                    .quiet(cx)
                    .label("Choose all")
                    .tooltip("Choose every issue shown that can be queued")
                    .on_click(
                        cx.listener(move |view, _: &ClickEvent, _, cx| view.choose_all(&all, cx)),
                    ),
            )
            .child(
                action("issues-choose-cancel")
                    .short()
                    .quiet(cx)
                    .label("Cancel")
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.stop_choosing(cx))),
            )
            .child(
                action("issues-queue-chosen")
                    .short()
                    .secondary()
                    .label(queue)
                    .refuses((n == 0).then_some("Choose the issues to queue first"))
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        view.queue_chosen(&to_queue, window, cx)
                    })),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
