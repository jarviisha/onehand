//! The Markdown mode's own state: which project it is looking at, what the
//! walk found, and what is being read.

use crate::document::{RootDocs, list, reader};
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div,
};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Named as _;
use onehand_ui::Paint;
use onehand_ui::h_resizable;
use onehand_ui::kit::resizable_panel;
use onehand_ui::{
    ListWidths, back_link, hint, list_detail, measure_width, status_ink, status_line,
};
use onehand_workbench::{Ask, Asker};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the open document's file is asked whether it has changed.
///
/// One `stat` at this rate, and only while a document is actually open — the
/// re-read and the re-parse happen on the ticks where the answer moved, which
/// for a file nobody is writing is none of them. Fast enough that a document
/// the agent is editing reads as live rather than as stale.
const DOC_POLL: Duration = Duration::from_millis(750);

/// The document list's width before anybody drags it, and the range a drag may
/// take it through, in rems so they follow the panel's zoom. This column holds
/// file names inside a dock the user has already sized, so the floor is what a
/// name needs to be readable at and the ceiling is the point past which the
/// list is taking the room the document was opened for.
const DOC_LIST: ListWidths = ListWidths::new(13.75, 8.75, 26.25).last();

pub(crate) struct MarkdownView {
    root: Option<PathBuf>,
    /// The index and the document being read, per root.
    docs: HashMap<PathBuf, RootDocs>,
    /// Whether the document list is drawn beside the document.
    ///
    /// Per window rather than per root, unlike everything else here: how much
    /// room the reading gets is a preference about this panel, and one that
    /// reset itself on every project switch would be the odd one out. Not
    /// persisted either, for the reason the rail's own visibility is not: a
    /// panel that came back with its list gone reads as one that lost it.
    list_shown: bool,
    /// Whether the document shows rather than the list, while the two are too
    /// narrow to sit side by side. Opening a document sets it and the way back
    /// clears it; what is open is kept either way.
    detail: bool,
    /// The mode's width in rems as last laid out. Infinite until measured, so
    /// the first frame draws the two side by side.
    width: onehand_ui::Measured,
    /// The reader's own width, as last laid out: the document is centred in
    /// it, so it is measured apart from the mode's.
    reader_width: onehand_ui::Measured,
    /// Where the drag between the list and the document sits.
    ///
    /// Held here rather than left to the element, for the reason the window's
    /// rail split is held by the shell: a width has to outlive the frames its
    /// panel is not drawn in, and this one is not drawn whenever the list is
    /// hidden. Kept out of the split entirely while the list is hidden, so the
    /// group never renders holding one panel — that truncates the state to one
    /// size and loses the width the user chose.
    split: Entity<onehand_ui::kit::ResizableState>,
    /// Whether the index needs walking again before it is next drawn.
    ///
    /// The walk is the whole project, so it is deliberately not run when the
    /// root changes or a turn ends — only when this mode is about to be *seen*
    /// after one of those. A workspace with a dozen roots must not walk a dozen
    /// projects for a mode nobody has opened, and the render is the one moment
    /// that is known not to be the case.
    stale: bool,
    /// The document walk in flight, held only so that starting another drops
    /// it.
    ///
    /// Underscored because nothing reads it and nothing should: what it is for
    /// is its `Drop`, which cancels a walk whose answer is already out of date.
    _scan: Option<gpui::Task<()>>,
    /// The `stat` loop behind the live reload.
    ///
    /// Held rather than detached, and that is what stops it: the task ends when
    /// this is cleared, which is how a document being closed or a root being
    /// removed takes its polling with it. One for the mode and not one per
    /// document, because only the active root's document is on screen.
    watch: Option<gpui::Task<()>>,
    /// A document that could not be read, shown as a line under the reading.
    ///
    /// **Deliberately not a notification**, unlike the rest of the app's
    /// transient status. A file that has outgrown the read's size bound or gone
    /// missing is a standing condition rather than news, and a toast that fades
    /// leaves the reader believing the document on screen is current. Cleared
    /// by a read that works.
    status: Option<String>,
    /// How the header's *Edit source* reaches the mode that edits files.
    ask: Asker,
}

impl MarkdownView {
    pub(crate) fn new(ask: Asker, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            root: None,
            docs: HashMap::new(),
            list_shown: true,
            detail: false,
            width: onehand_ui::unmeasured(),
            reader_width: onehand_ui::unmeasured(),
            split: cx.new(|_| onehand_ui::kit::ResizableState::default()),
            stale: false,
            _scan: None,
            watch: None,
            status: None,
            ask,
        })
    }

    pub(crate) fn set_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        self.root = Some(root.to_path_buf());
        // The document being watched belonged to the root being left. Whether
        // the arriving one has one of its own is decided by the poll itself,
        // once its state is in hand.
        self.watch = None;
        self.watch_doc(cx);
        self.stale = true;
        cx.notify();
    }

    pub(crate) fn forget_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.docs.remove(root);
        if self.root.as_deref() == Some(root) {
            // The document that was being watched belonged to this root, and
            // the poll would otherwise go on asking about a file in a project
            // no longer in the workspace.
            self.watch = None;
            self.root = None;
        }
        cx.notify();
    }

    /// Note that the index is out of date. A turn has ended and the agent has
    /// been writing since the walk, and a file it just wrote is exactly what
    /// somebody switches to this mode to read.
    pub(crate) fn mark_stale(&mut self, cx: &mut Context<Self>) {
        self.stale = true;
        cx.notify();
    }

    /// Walk the active root for markdown documents.
    ///
    /// Re-walked rather than merged into what is there: a document deleted
    /// since the last walk has to leave the list, and a walk that only ever
    /// added would keep a row that opens nothing.
    ///
    /// The state is made **here**, while the root is known to be active, and
    /// the walk that lands later only fills it in. An entry created on the way
    /// back would resurrect a root the workspace had removed in the meantime,
    /// and leave its index and its parsed document alive for as long as the
    /// window is.
    ///
    /// The task is **held**, so starting a walk drops whichever was still
    /// running. Two walks of one project cost twice for one answer, and the
    /// slower of them can land last and put a staler index on screen.
    fn index(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        self.docs.entry(root.clone()).or_default();
        self._scan = Some(cx.spawn(async move |view, cx| {
            let index = cx
                .background_executor()
                .spawn({
                    let root = root.clone();
                    async move { crate::index::scan_blocking(&root) }
                })
                .await;
            let _ = view.update(cx, |view: &mut Self, cx| {
                let Some(docs) = view.docs.get_mut(&root) else {
                    return;
                };
                docs.index = Some(index);
                cx.notify();
            });
        }));
    }

    /// Show or hide the document list beside the document.
    fn toggle_list(&mut self, cx: &mut Context<Self>) {
        self.list_shown = !self.list_shown;
        cx.notify();
    }

    /// Fold or unfold a directory in the document list.
    fn toggle_dir(&mut self, dir: &Path, cx: &mut Context<Self>) {
        if let Some(root) = self.root.clone()
            && let Some(docs) = self.docs.get_mut(&root)
        {
            docs.toggle(dir);
            cx.notify();
        }
    }

    /// Read a document and put it on screen.
    ///
    /// Through core's editor read, so this obeys the same size bound the quick
    /// editor does and comes back with the same mtime — which is what the live
    /// reload then compares against.
    ///
    /// An open that fails is said once, as a toast, when the read comes back:
    /// a press that failed is news, unlike a document going stale.
    fn open_doc(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let label = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();

        // `spawn_in`, so a read that fails can be said in the window it was
        // asked from, whatever the Workbench is showing by then.
        cx.spawn_in(window, async move |view, cx| {
            let read = cx
                .background_executor()
                .spawn({
                    let path = path.clone();
                    async move { onehand_core::editor::read_blocking(&path) }
                })
                .await;

            let _ = view.update_in(cx, |view: &mut Self, window, cx| {
                // The root can have left the workspace while the read was in
                // flight, and putting the entry back would leave a parsed
                // document alive under a project nothing can reach.
                if !view.docs.contains_key(&root) {
                    return;
                }
                match read {
                    Ok((text, mtime)) => {
                        // A read that worked answers whatever the last failure
                        // said, the same way opening a file in the editor does.
                        view.status = None;
                        if let Some(docs) = view.docs.get_mut(&root) {
                            docs.show(path, label, &text, mtime, cx);
                        }
                        view.watch_doc(cx);
                    }
                    Err(e) => {
                        use onehand_ui::kit::WindowExt as _;
                        // Again in the project it failed in: in another by
                        // then, the document would land among its documents.
                        let (this, path) = (cx.entity().downgrade(), path.clone());
                        let root = root.clone();
                        let again = move |window: &mut Window, cx: &mut App| {
                            let path = path.clone();
                            let _ = this.update(cx, |view, cx| {
                                if view.root.as_ref() == Some(&root) {
                                    view.open_doc(path, window, cx)
                                }
                            });
                        };
                        let what = format!("Opening {label}");
                        let note = onehand_ui::toast::failed_then(&what, e, "Try again", again);
                        window.push_notification(note, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Keep one poll running for as long as a document is open, and no longer.
    ///
    /// Dropping the task is what stops it, so this is called from both ends —
    /// after a document opens, and after the active root changes to one that
    /// may have none.
    fn watch_doc(&mut self, cx: &mut Context<Self>) {
        let open = self
            .root
            .as_ref()
            .and_then(|root| self.docs.get(root))
            .is_some_and(|docs| docs.open.is_some());
        if !open {
            self.watch = None;
            return;
        }
        if self.watch.is_some() {
            return;
        }

        self.watch = Some(cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(DOC_POLL).await;
                // The view is asked afresh every tick rather than closing over
                // a path: the reader can have moved to another document, or to
                // another project, since the last one.
                let Ok(open) = view.update(cx, |view: &mut Self, _| {
                    view.root
                        .as_ref()
                        .and_then(|root| view.docs.get(root))
                        .and_then(|docs| docs.open.as_ref())
                        .map(|doc| (doc.path.clone(), doc.mtime))
                }) else {
                    // The view is gone, and with it the window.
                    return;
                };
                let Some((path, seen)) = open else {
                    continue;
                };

                let fresh = cx
                    .background_executor()
                    .spawn({
                        let path = path.clone();
                        async move {
                            std::fs::metadata(&path)
                                .ok()
                                .and_then(|meta| meta.modified().ok())
                        }
                    })
                    .await;
                if fresh == seen {
                    continue;
                }

                let read = cx
                    .background_executor()
                    .spawn({
                        let path = path.clone();
                        async move { onehand_core::editor::read_blocking(&path) }
                    })
                    .await;

                let updated = view.update(cx, |view: &mut Self, cx| {
                    let Some(root) = view.root.clone() else {
                        return;
                    };
                    let Some(docs) = view.docs.get_mut(&root) else {
                        return;
                    };
                    let failed = match read {
                        Ok((text, mtime)) => {
                            docs.refresh(&path, &text, mtime, cx);
                            None
                        }
                        // A file that grew past the size bound, or that was
                        // deleted out from under the reader. The new stamp is
                        // recorded anyway, or this same failure would be
                        // reported again on every tick from here on — and it is
                        // said only while the stamp landed, since a failure
                        // about a document the reader has already moved off is a
                        // standing warning naming a file that is not on screen.
                        Err(e) => docs
                            .stamp(&path, fresh)
                            .then(|| format!("{}: {e}", path.display())),
                    };
                    if let Some(message) = failed {
                        view.status = Some(message);
                    }
                    cx.notify();
                });
                if updated.is_err() {
                    return;
                }
            }
        }));
    }
}

impl Render for MarkdownView {
    /// The document list beside the document, which is the whole mode, or one
    /// of the two at a time where there is no room for both.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Being drawn is what says the walk is worth its cost, so it is started
        // here rather than at the moment the index went stale.
        if self.stale {
            self.stale = false;
            self.index(cx);
        }

        let body = self.body(window, cx);
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .relative()
            .child(measure_width(self.width.clone(), cx.entity().downgrade()))
            .child(body)
            .children(
                self.status
                    .clone()
                    .map(|status| status_line(status, status_ink(cx).warning)),
            )
    }
}

impl MarkdownView {
    fn body(&mut self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(root) = self.root.clone() else {
            return hint("No project selected", cx);
        };
        // The walk was asked for and has not landed; the list says so for
        // itself once there is one.
        let key = gpui::SharedString::from(format!(
            "{}-documents-walk-{}",
            cx.entity_id(),
            root.display()
        ));
        if let Some(line) = onehand_ui::wait::hold(key, !self.docs.contains_key(&root), cx, || {
            hint("Looking for documents…", cx)
        }) {
            return line;
        }
        let Some(docs) = self.docs.get(&root) else {
            return hint("Looking for documents…", cx);
        };

        let rem = window.rem_size();
        let layout = list_detail(self.split.read(cx), &DOC_LIST, self.width.get(), rem);
        let alone = !layout.side_by_side;

        // The reader's header: the way back to the list at its start while the
        // two are one at a time, else the toggle hiding the list at its end.
        // The toggle's icon says which way the press goes rather than which
        // state is in force: a panel drawn open beside a list that is open is
        // a control that looks like a reading.
        let lead = match alone {
            true => (
                Some(
                    back_link("markdown-back", "Documents", cx)
                        .on_click(cx.listener(|view: &mut Self, _, _, cx| {
                            view.detail = false;
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
                None,
            ),
            false => (
                None,
                Some(
                    onehand_ui::strip_control(
                        "markdown-toggle-list",
                        match self.list_shown {
                            true => Icon::PanelRightClose,
                            false => Icon::PanelRightOpen,
                        },
                        false,
                        cx,
                    )
                    .named(match self.list_shown {
                        true => "Hide the document list",
                        false => "Show the document list",
                    })
                    .on_click(cx.listener(|view: &mut Self, _, _, cx| view.toggle_list(cx)))
                    .into_any_element(),
                ),
            ),
        };
        let reader = {
            let path = docs.open.as_ref().map(|doc| doc.path.clone());
            let ask = self.ask.clone();
            reader(
                docs.open.as_ref(),
                lead,
                // The rem base in force, which is the panel's zoom: this body
                // is drawn inside the override, so the window is already
                // answering with the zoomed value. The renderer sizes its
                // headings from an absolute pixel value, which is the one thing
                // that override cannot reach by itself.
                rem,
                (
                    self.reader_width.get(),
                    measure_width(self.reader_width.clone(), cx.entity().downgrade())
                        .into_any_element(),
                ),
                move |_, window, cx: &mut App| {
                    // Handing it to the editor switches the mode, which is the
                    // honest answer: this one does not edit.
                    if let Some(path) = path.clone() {
                        ask(&Ask::OpenFile(&path), window, cx);
                    }
                },
                cx,
            )
        };
        // A row, but deliberately not the shared `h_flex`: that one centres
        // its children, which leaves each column as tall as its own content
        // instead of as tall as the panel. The document's body is sized by what
        // is left over, so centred it is given nothing and the header floats in
        // the middle of an empty panel.
        let alone_with = |half: gpui::AnyElement| {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_row()
                .child(half)
                .into_any_element()
        };

        if alone && !(self.detail && docs.open.is_some()) {
            return alone_with(self.list(&root, cx));
        }
        // No list, so no split: a group holding one panel draws a handle
        // against the panel's own edge that resizes nothing. The same reason
        // the window's rail split is skipped while the rail is hidden.
        if alone || !self.list_shown {
            return alone_with(reader);
        }

        let list = div()
            .size_full()
            // A line down the tree's side facing the document; no fill.
            .border_l_1()
            .border_color(cx.palette().border)
            .child(self.list(&root, cx));
        div()
            .flex_1()
            .min_h_0()
            .child(
                h_resizable("markdown-split")
                    .with_state(&self.split)
                    .child(
                        resizable_panel()
                            .size_range(layout.detail.clone())
                            .child(reader),
                    )
                    .child(
                        // `flex_none`, as the rail's own panel is: the group
                        // sets `flex_grow: 1` on a panel, and a list that grows
                        // takes whatever the document is not using — which is
                        // most of the panel. The width here is only the one it
                        // starts at; once dragged, the split's own state is
                        // what answers.
                        resizable_panel()
                            .size(layout.start)
                            .size_range(layout.range)
                            .flex_none()
                            .child(list),
                    ),
            )
            .into_any_element()
    }

    /// The document list, a click on a document opening it in front.
    fn list(&self, root: &std::path::Path, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(docs) = self.docs.get(root) else {
            return hint("Looking for documents…", cx);
        };
        list(
            root,
            docs,
            cx.listener(|view: &mut Self, dir: &PathBuf, _, cx| view.toggle_dir(dir, cx)),
            cx.listener(|view: &mut Self, path: &PathBuf, window, cx| {
                view.detail = true;
                view.open_doc(path.clone(), window, cx)
            }),
            cx,
        )
    }
}
