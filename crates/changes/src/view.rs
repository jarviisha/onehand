//! The Changes mode's view, and the carrier of its drive: which checkout is
//! looked at, when it is read and what was found are
//! `onehand_core::changes::drive::ChangesDrive`'s; what lives here is carrying
//! its reads and its clock off the UI loop, which files are open, the place
//! being read, and the drawing.

use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ListAlignment, ListOffset, ListState, ParentElement as _,
    Pixels, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use onehand_core::base::StartFrom;
use onehand_core::changes::drive::{ChangesDrive, Effect, Input};
use onehand_core::changes::{Comparison, File, Version, files_said, read_blocking};
use onehand_ui::{
    ControlSize, Icon, Layout as _, Named as _, Paint as _, Quiet as _, Refuses as _, Short as _,
    hint, line_counts, menu_below, menu_entry, mode_strip, picker, status_ink, status_line,
    strip_control, tokens,
};
use onehand_workbench::Asker;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod items;
mod plan;
use plan::{Body, Lines, Plan, Section};

/// How far past the panel's edges its items are laid out, so a scroll finds
/// them measured.
const OVERDRAW: Pixels = px(512.);

/// A place in a file no longer listed, and where the list stood after.
struct Left {
    path: PathBuf,
    place: usize,
    offset: Pixels,
    since: ListOffset,
}

pub(crate) struct ChangesView {
    drive: ChangesDrive,
    /// The files opened, by path from the checkout's top, one that has left
    /// the list for now (stashed, say) among them.
    opened: HashSet<PathBuf>,
    /// How each file opened before stood when its lines were last on screen.
    seen: HashMap<PathBuf, Version>,
    /// The open files whose lines are on screen, as the last frame drew them.
    on_screen: HashSet<PathBuf>,
    /// The open files whose wait has run long enough to be said.
    late: HashSet<PathBuf>,
    /// What the list draws, the lines it draws them from, and whether either
    /// is behind the drive.
    plan: Plan,
    lines: HashMap<PathBuf, Lines>,
    behind: bool,
    list: ListState,
    /// The size its items were measured at.
    rem: Pixels,
    /// One focus handle a file, so a row keeps its focus across a read.
    rows: HashMap<PathBuf, FocusHandle>,
    /// The header standing over the list.
    head: FocusHandle,
    /// Where the focus goes when the row holding it leaves with its file.
    own: FocusHandle,
    /// The place that was being read in a file that left the list, till it
    /// comes back or somebody moves the list.
    left: Option<Left>,
    ask: Asker,
    base_of: crate::BaseOf,
    session_of: crate::SessionOf,
}

impl ChangesView {
    pub(crate) fn new(
        ask: Asker,
        base_of: crate::BaseOf,
        session_of: crate::SessionOf,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| Self {
            drive: ChangesDrive::default(),
            opened: HashSet::new(),
            seen: HashMap::new(),
            on_screen: HashSet::new(),
            late: HashSet::new(),
            plan: Plan::default(),
            lines: HashMap::new(),
            behind: false,
            list: ListState::new(0, ListAlignment::Top, OVERDRAW),
            rem: px(0.),
            rows: HashMap::new(),
            head: cx.focus_handle().tab_stop(true),
            own: cx.focus_handle(),
            left: None,
            ask,
            base_of,
            session_of,
        })
    }

    pub(crate) fn set_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.drive.root() != Some(root) {
            self.forget_files();
        }
        self.drive.set_root(root);
        cx.notify();
    }

    pub(crate) fn forget_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.drive.root() == Some(root) {
            self.forget_files();
        }
        self.drive.forget_root(root);
        cx.notify();
    }

    pub(crate) fn look_again(&mut self, cx: &mut Context<Self>) {
        self.drive.look_again();
        cx.notify();
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.own.focus(window, cx);
    }

    /// What was opened and seen was in another folder.
    fn forget_files(&mut self) {
        self.left = None;
        self.opened.clear();
        self.seen.clear();
        self.on_screen.clear();
        // Emptied here, so no place in it is taken for one to come back to.
        self.plan = Plan::default();
        self.list.reset(0);
        self.behind = true;
    }

    fn compare(&mut self, comparison: Comparison, cx: &mut Context<Self>) {
        self.drive.compare(comparison);
        self.behind = true;
        cx.notify();
    }

    fn toggle(&mut self, path: &Path, cx: &mut Context<Self>) {
        if !self.opened.remove(path) {
            self.opened.insert(path.to_path_buf());
        }
        self.behind = true;
        cx.notify();
    }

    fn collapse_all(&mut self, cx: &mut Context<Self>) {
        self.opened.clear();
        self.behind = true;
        cx.notify();
    }

    /// Put the row of the file at `path` at the top, and the keys on it.
    fn go_to(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item_ix) = self.plan.row_of(path) else {
            return;
        };
        self.list.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(0.),
        });
        if let Some(row) = self.rows.get(path) {
            row.focus(window, cx);
        }
        cx.notify();
    }

    /// The file the keys act on: the one whose row holds them, else the one
    /// at the top of the list.
    fn current(&self, window: &Window) -> Option<usize> {
        let held = self.plan.sections.iter().position(|section| {
            let row = self.rows.get(&section.file.path);
            row.is_some_and(|row| row.is_focused(window))
        });
        let top = || self.plan.find(self.list.logical_scroll_top().item_ix);
        held.or_else(|| Some(top()?.0))
    }

    /// Move the keys to the next file's row, or the one before.
    fn step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.current(window) else {
            return;
        };
        let held = self.own.is_focused(window) || self.head.is_focused(window);
        let place = self.plan.find(self.list.logical_scroll_top().item_ix);
        let to = match (held, down) {
            // From nowhere, onto the row at the top, or back to the row of
            // the file whose lines are.
            (true, true) if place.is_some_and(|(_, place)| place == 0) => Some(at),
            (true, false) => Some(at),
            (_, true) => Some(at + 1).filter(|to| *to < self.plan.sections.len()),
            (_, false) => at.checked_sub(1),
        };
        let Some(section) = to.map(|to| &self.plan.sections[to]) else {
            return;
        };
        let path = section.file.path.clone();
        let row = self.plan.row_of(&path);
        let view = self.list.viewport_bounds();
        // Under the header standing over the list it would not be seen.
        let clear = view.top() + self.covered(window);
        let bounds = row.and_then(|row| self.list.bounds_for_item(row));
        let seen = bounds.is_some_and(|row| row.top() >= clear && row.bottom() <= view.bottom());
        match (seen, self.rows.get(&path)) {
            (true, Some(row)) => row.focus(window, cx),
            (true, None) => {}
            (false, _) => self.go_to(&path, window, cx),
        }
        cx.notify();
    }

    /// How much of the list the header over it covers.
    fn covered(&self, window: &Window) -> Pixels {
        match self.pinned_file() {
            Some(_) => tokens::ROW_H.to_pixels(window.rem_size()),
            None => px(0.),
        }
    }

    fn scroll(&mut self, to: onehand_ui::Travel, window: &Window, cx: &mut Context<Self>) {
        let row = tokens::ROW_H.to_pixels(window.rem_size());
        let page = self.list.viewport_bounds().size.height - self.covered(window);
        match (to.distance(page, row), to) {
            // Items further up may not be measured and would count for
            // nothing.
            (Some(by), _) => self.list.scroll_by(by.max(-OVERDRAW)),
            (None, onehand_ui::Travel::End) => self.list.scroll_to_end(),
            (None, _) => self.list.scroll_to(ListOffset::default()),
        }
        cx.notify();
    }

    /// Carry out the drive's effects, in order, each off the UI loop, with
    /// its answer reported back.
    fn perform(&mut self, effects: Vec<Effect>, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::Read { token, ask } => cx
                    .spawn(async move |view, cx| {
                        let (found, took) = cx
                            .background_executor()
                            .spawn(async move { read_blocking(&ask) })
                            .await;
                        let _ = view.update(cx, |view: &mut Self, cx| {
                            view.behind = true;
                            view.handle(Input::Read { token, found, took }, cx)
                        });
                    })
                    .detach(),
                Effect::Arm { token, after } => cx
                    .spawn(async move |view, cx| {
                        cx.background_executor().timer(after).await;
                        let _ = view.update(cx, |view: &mut Self, cx| {
                            view.handle(Input::Elapsed { token }, cx)
                        });
                    })
                    .detach(),
                Effect::Redraw => cx.notify(),
            }
        }
    }

    /// Report what the world said, and carry out what the drive answers.
    fn handle(&mut self, input: Input, cx: &mut Context<Self>) {
        let effects = self.drive.handle(input);
        self.perform(effects, cx);
    }

    /// The open files of the listing, those from the top of the list on
    /// before those scrolled past.
    fn open_files(&self) -> Vec<PathBuf> {
        let Some(listing) = self.drive.listing() else {
            return Vec::new();
        };
        let top = self.plan.find(self.list.logical_scroll_top().item_ix);
        let top = top.map(|(section, _)| &self.plan.sections[section].file.path);
        let (mut on, past): (Vec<&File>, Vec<&File>) = listing
            .files
            .iter()
            .filter(|file| self.opened.contains(&file.path) && file.opens())
            .partition(|file| top.is_none_or(|top| file.path >= *top));
        on.extend(past);
        on.into_iter().map(|file| file.path.clone()).collect()
    }

    /// Note which open files' lines the last frame left on screen, and, the
    /// window in front, that their state was seen.
    fn look(&mut self, front: bool) {
        self.on_screen.clear();
        let foot = self.list.viewport_bounds().bottom();
        let top = self.list.logical_scroll_top().item_ix;
        let Some((first, _)) = self.plan.find(top) else {
            return;
        };
        let shows = |item: usize| {
            let bounds = self.list.bounds_for_item(item);
            bounds.is_some_and(|bounds| bounds.top() < foot)
        };
        for (at, section) in self.plan.sections.iter().enumerate().skip(first) {
            let row = self.plan.start(at);
            if !shows(row.max(top)) {
                break;
            }
            let Body::Open(lines) = &section.body else {
                continue;
            };
            if shows((row + plan::HEAD_ITEMS).max(top)) {
                let path = &section.file.path;
                self.on_screen.insert(path.clone());
                if front {
                    self.seen.insert(path.clone(), lines.text.version.clone());
                }
            }
        }
    }

    /// Whether `file`, opened before, changed since its lines were on screen.
    fn updated(&self, file: &File) -> bool {
        let seen = self.seen.get(&file.path);
        seen.is_some_and(|seen| !seen.same_on_disk(&file.version))
            && !self.on_screen.contains(&file.path)
    }

    /// Which of `open` have waited long enough for it to be said.
    fn hold_waits(&mut self, open: &[PathBuf], cx: &mut Context<Self>) {
        let view = cx.entity_id();
        let late: HashSet<PathBuf> = open
            .iter()
            .filter(|path| {
                let key = format!("{view}-changes-lines-{}", path.display());
                let busy = self.drive.text(path).is_none();
                onehand_ui::wait::waiting(SharedString::from(key), busy, cx)
            })
            .cloned()
            .collect();
        if self.late != late {
            self.late = late;
            self.behind = true;
        }
    }

    /// Bring the list to what the drive holds, what is being read staying
    /// where it is.
    fn replan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let listing = self.drive.listing().cloned();
        let files = listing.as_ref().map_or(&[][..], |listing| &listing.files);
        let mut held = std::mem::take(&mut self.lines);
        let mut sections = Vec::with_capacity(files.len());
        for file in files {
            let body = match self.opened.contains(&file.path) && file.opens() {
                false => Body::Shut,
                true => match self.drive.text(&file.path) {
                    Some(text) if !self.late.contains(&file.path) => {
                        let lines = held
                            .remove(&file.path)
                            .filter(|lines| *lines.text == *text)
                            .unwrap_or_else(|| Lines::of(text));
                        self.lines.insert(file.path.clone(), lines.clone());
                        Body::Open(lines)
                    }
                    Some(_) | None => Body::Waiting,
                },
            };
            self.rows
                .entry(file.path.clone())
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
            sections.push(Section {
                file: file.clone(),
                body,
            });
        }
        self.show(Plan::new(sections), window, cx);
    }

    /// Put `next` in the plan's place.
    fn show(&mut self, next: Plan, window: &mut Window, cx: &mut Context<Self>) {
        let before = self.list.logical_scroll_top();
        let splices = self.plan.splices(&next);
        for (old, new) in &splices {
            let handles = new.clone().map(|at| {
                let file = next.file_at(at)?;
                self.rows.get(&file.path).cloned()
            });
            self.list.splice_focusable(old.clone(), handles);
        }
        if !splices.is_empty() {
            let place = self.carried(&next, &splices, before);
            self.list.scroll_to(place);
        }
        // A focus on a row no longer drawn would leave the keys nowhere.
        let own = self.own.clone();
        self.rows.retain(|path, row| {
            let stays = next.row_of(path).is_some();
            if !stays && row.is_focused(window) {
                own.focus(window, cx);
            }
            stays
        });
        self.plan = next;
    }

    /// Where the list stands once `next` is in the plan's place, `before`
    /// being where it stood.
    fn carried(&mut self, next: &Plan, splices: &[plan::Splice], before: ListOffset) -> ListOffset {
        let at = |item_ix, offset_in_item| ListOffset {
            item_ix,
            offset_in_item,
        };
        // Back where it was read, unless somebody moved the list since.
        let left = self.left.take().filter(|left| {
            left.since.item_ix == before.item_ix
                && left.since.offset_in_item == before.offset_in_item
        });
        let back = left.as_ref().and_then(|left| {
            let section = next.sections.iter().find(|s| s.file.path == left.path)?;
            match &section.body {
                Body::Open(_) => Some(at(next.line_of(&left.path, left.place)?, left.offset)),
                Body::Shut | Body::Waiting => None,
            }
        });
        if let Some(back) = back {
            return back;
        }
        // Nothing being read, a list at its start stays there, so what comes
        // in at its head is seen.
        let at_start = before.item_ix == 0 && before.offset_in_item <= px(0.);
        let reading = self.plan.sections.iter().any(Section::is_open);
        let place = match self.plan.carried(next, splices, before.item_ix) {
            _ if at_start && !reading => at(0, px(0.)),
            (item, true) => at(item, before.offset_in_item),
            (item, false) => at(item, px(0.)),
        };
        let gone = self.plan.find(before.item_ix).and_then(|(section, place)| {
            let section = &self.plan.sections[section];
            let gone = section.is_open() && next.row_of(&section.file.path).is_none();
            gone.then(|| (section.file.path.clone(), place, before.offset_in_item))
        });
        let kept = left.map(|left| (left.path, left.place, left.offset));
        self.left = kept.or(gone).map(|(path, line, offset)| Left {
            path,
            place: line,
            offset,
            since: place,
        });
        place
    }

    /// The file whose lines run past the top of the list.
    fn pinned_file(&self) -> Option<&Section> {
        let top = self.list.logical_scroll_top().item_ix;
        let (section, place) = self.plan.find(top)?;
        (place > 0).then(|| &self.plan.sections[section])
    }
}

impl Render for ChangesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let front = window.is_window_active();
        let base = match self.drive.root() {
            Some(root) => (self.base_of)(root, cx),
            None => StartFrom::Default,
        };
        self.look(front);
        // Being drawn is what says somebody looks, so a read is made here.
        let open = self.open_files();
        let session = (self.session_of)(window, cx);
        let effects = self.drive.drawn(front, base, session, open.clone());
        self.perform(effects, cx);
        self.hold_waits(&open, cx);
        let dropped = self.drive.listing().is_none() && !self.plan.sections.is_empty();
        if std::mem::take(&mut self.behind) || dropped {
            self.replan(window, cx);
        }
        // The list moved under a header holding the keys: its file's row, or
        // the view, takes them.
        if self.head.is_focused(window) && self.pinned_file().is_none() {
            let row = self
                .current(window)
                .map(|at| &self.plan.sections[at].file.path);
            let row = row
                .and_then(|path| self.rows.get(path))
                .unwrap_or(&self.own);
            row.clone().focus(window, cx);
        }
        if self.rem != window.rem_size() {
            self.rem = window.rem_size();
            self.list.remeasure();
        }
        let failed = self.drive.failed().map(|why| {
            let words = format!("Reading the changes failed: {why}");
            status_line(words, status_ink(cx).warning)
        });
        div()
            .track_focus(&self.own)
            .key_context("Changes")
            .on_action(cx.listener(|view, _: &crate::FileUp, window, cx| {
                view.step(false, window, cx);
            }))
            .on_action(cx.listener(|view, _: &crate::FileDown, window, cx| {
                view.step(true, window, cx);
            }))
            .on_action(cx.listener(|view, go: &crate::Scroll, window, cx| {
                view.scroll(go.to, window, cx);
            }))
            .flex_1()
            .min_h_0()
            .v_flex()
            .children(self.drive.root().is_some().then(|| self.strip(cx)))
            .children(self.summary(cx))
            .children(failed)
            .child(self.body(cx))
    }
}

impl ChangesView {
    /// What is compared, and what acts on the whole list.
    fn strip(&self, cx: &mut Context<Self>) -> AnyElement {
        let refreshing = onehand_ui::wait::waiting(
            SharedString::from(format!("{}-changes-refresh", cx.entity_id())),
            self.drive.refreshing(),
            cx,
        );
        let open = self.plan.sections.iter().any(Section::is_open);
        mode_strip(cx)
            .child(self.comparison(cx))
            .child(div().flex_1())
            .child(
                onehand_ui::action("changes-collapse")
                    .short()
                    .quiet(cx)
                    .flex_none()
                    .label("Collapse all")
                    .refuses((!open).then_some("No file is open"))
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.collapse_all(cx))),
            )
            .child(
                strip_control("changes-refresh", Icon::RefreshCw, false, cx)
                    .named("Read the changes again")
                    .loading(refreshing)
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                        view.drive.refresh();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// The picker of what the checkout is compared from.
    fn comparison(&self, cx: &mut Context<Self>) -> AnyElement {
        let current = self.drive.comparison();
        let base = self.drive.base();
        let name = current.name(base.as_deref());
        let trigger = picker(
            "changes-comparison-trigger",
            name.clone(),
            current != Comparison::default(),
            ControlSize::Short,
            cx,
        )
        .accessibility_label(format!("Changes shown: {name}"))
        // Cut on a narrow bar, it is said whole here.
        .tooltip(format!("Changes shown: {name}"))
        .flex_shrink(1.)
        .min_w_0()
        .debug_selector(|| "changes-comparison".into());
        let view = cx.entity();
        // The project's own, so a switch of project closes it.
        let root = self.drive.root().unwrap_or("".as_ref()).display();
        menu_below(
            SharedString::from(format!("changes-comparison-{root}")),
            trigger,
            move |menu, _, _| {
                Comparison::ALL.into_iter().fold(menu, |menu, comparison| {
                    let view = view.clone();
                    menu.item(
                        // A long branch name cut in the menu is said whole.
                        menu_entry(
                            format!("changes-{comparison:?}"),
                            comparison.name(base.as_deref()),
                        )
                        .acts()
                        .checked(comparison == current)
                        .on_click(move |_, _, cx: &mut App| {
                            view.update(cx, |view, cx| view.compare(comparison, cx))
                        }),
                    )
                })
            },
        )
        .trigger_style(
            gpui::StyleRefinement::default()
                .flex()
                .min_w_0()
                .flex_shrink(1.),
        )
        .into_any_element()
    }

    /// How much changed, and where it is looked for. Its lines keep their
    /// place while the first answer is on its way.
    fn summary(&self, cx: &App) -> Option<AnyElement> {
        self.drive
            .root()
            .filter(|_| self.drive.refused().is_none())?;
        let listing = self.drive.listing();
        let totals = listing.map(|listing| listing.totals).unwrap_or_default();
        let left_out = totals.left_out();
        let counts = line_counts(totals.added, totals.removed, cx).map(|counts| {
            let least = left_out
                .is_some()
                .then(|| div().flex_none().child("at least"));
            div()
                .h_flex()
                .gap_1()
                .child("·")
                .children(least)
                .child(counts)
        });
        let said = div()
            .id("changes-total")
            .debug_selector(|| "changes-total".into())
            .h_flex()
            .gap_1()
            .child(files_said(totals.files))
            .children(counts);
        let said = match left_out {
            Some(words) => said.tooltip(onehand_ui::wrapping_tip(format!("Not in these: {words}"))),
            None => said,
        };
        let scope = listing.map(|listing| listing.place.scope());
        let block = div()
            .v_flex()
            .flex_none()
            .gap_0p5()
            .px(tokens::ROW_INSET)
            .py_1p5()
            .text_xs()
            .text_color(cx.palette().muted_foreground)
            .child(said)
            .child(
                div()
                    .debug_selector(|| "changes-scope".into())
                    .child(scope.unwrap_or_else(|| " ".to_string())),
            )
            .children(self.drive.comparison().caveat().map(|caveat| {
                div()
                    .debug_selector(|| "changes-caveat".into())
                    .child(caveat)
            }));
        Some(match listing {
            Some(_) => block.into_any_element(),
            None => block.invisible().into_any_element(),
        })
    }

    /// The files, or the line standing in their place.
    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.drive.root().is_none() {
            return hint("No project selected", cx);
        }
        let key = SharedString::from(format!("{}-changes-reading", cx.entity_id()));
        let reading = || hint("Reading the changes…", cx);
        if let Some(line) = onehand_ui::wait::hold(key, self.drive.waiting(), cx, reading) {
            return line;
        }
        if let Some(why) = self.drive.refused() {
            return hint(why.to_string(), cx);
        }
        let Some(listing) = self.drive.listing() else {
            return hint("No changes could be read", cx);
        };
        if listing.files.is_empty() {
            let base = self.drive.base();
            return hint(self.drive.comparison().nothing(base.as_deref()), cx);
        }
        let more = listing.totals.files - listing.files.len();
        let cut = onehand_ui::Cut::more(more).of(onehand_ui::Noun::new("file", "files"));
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        gpui::list(
                            self.list.clone(),
                            cx.processor(|view: &mut Self, at: usize, _, cx| view.item(at, cx)),
                        )
                        .size_full()
                        .pb_4(),
                    )
                    .children(self.pinned(cx))
                    .child(onehand_ui::scrollbar(&self.list)),
            )
            .children(onehand_ui::cut_line(&cut, cx).map(|line| {
                div()
                    .debug_selector(|| "changes-cut".into())
                    .flex_none()
                    .px(tokens::ROW_INSET)
                    .py_1p5()
                    .child(line)
            }))
            .into_any_element()
    }

    /// The header of the file whose lines run past the top, standing over
    /// them so nothing moves as it comes and goes. Pressed, it goes back to
    /// the file's row.
    fn pinned(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let section = self.pinned_file()?;
        let path = section.file.path.clone();
        let press = Rc::new(
            cx.listener(move |view: &mut Self, _: &ClickEvent, window, cx| {
                view.go_to(&path, window, cx)
            }),
        );
        let row = self.file_row("changes-pinned".into(), &self.head, section, press, cx);
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .pl(tokens::ROW_GUTTER)
                .pr(tokens::SCROLLBAR_W)
                .bg(onehand_ui::dock_surface(cx))
                .occlude()
                .child(row)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests;
