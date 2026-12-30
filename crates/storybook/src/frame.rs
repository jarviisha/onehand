//! The storybook's one entity: which view is shown, which part the strain
//! matrix draws and what it narrows to, and which palette is in force. It
//! holds nothing else.

use crate::controls::Fields;
use crate::launch::{self, Place};
use crate::layouts::Layouts;
use crate::matrix::{Focus, ZOOMS};
use crate::sample::VIEWS_W;
use crate::scenes::Scenes;
use crate::splits::Splits;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use onehand_ui::tokens::SCROLLBAR_W;
use onehand_ui::{
    ControlSize, Layout as _, Mode, Paint as _, meta_line, pick_row, scrollbar, switch, zoom::Zoom,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What the window shows beside its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Rows,
    Roles,
    Strips,
    Controls,
    Containers,
    Layers,
    Marks,
    Prose,
    Splits,
    Layouts,
    Matrix,
}

impl View {
    pub(crate) const ALL: [View; 11] = [
        View::Rows,
        View::Roles,
        View::Strips,
        View::Controls,
        View::Containers,
        View::Layers,
        View::Marks,
        View::Prose,
        View::Splits,
        View::Layouts,
        View::Matrix,
    ];

    fn label(self) -> &'static str {
        match self {
            View::Rows => "Rows",
            View::Roles => "Roles and states",
            View::Strips => "Heads and strips",
            View::Controls => "Controls",
            View::Containers => "Boxes and surfaces",
            View::Layers => "Dialogs, toasts and tips",
            View::Marks => "Lines and marks",
            View::Prose => "Markdown",
            View::Splits => "Splits",
            View::Layouts => "Layouts",
            View::Matrix => "Strain matrix",
        }
    }

    /// The view's name in the place a run writes down and `VIEW=` takes.
    pub(crate) fn slug(self) -> String {
        match self {
            View::Rows => "rows",
            View::Roles => "roles",
            View::Strips => "strips",
            View::Controls => "controls",
            View::Containers => "boxes",
            View::Layers => "layers",
            View::Marks => "marks",
            View::Prose => "markdown",
            View::Splits => "splits",
            View::Layouts => "layouts",
            View::Matrix => "matrix",
        }
        .into()
    }
}

/// The parts the strain matrix offers, named as their builders are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    NamedRow,
    LeadRow,
    FoldRow,
    PickRow,
    TreeRow,
    NavRow,
    ReadingLine,
    PageHead,
    TabChip,
}

impl Part {
    pub(crate) const ALL: [Part; 9] = [
        Part::NamedRow,
        Part::LeadRow,
        Part::FoldRow,
        Part::PickRow,
        Part::TreeRow,
        Part::NavRow,
        Part::ReadingLine,
        Part::PageHead,
        Part::TabChip,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Part::NamedRow => "named_row",
            Part::LeadRow => "lead_row",
            Part::FoldRow => "fold_row",
            Part::PickRow => "pick_row",
            Part::TreeRow => "tree_row",
            Part::NavRow => "nav_row",
            Part::ReadingLine => "reading_line",
            Part::PageHead => "page_head",
            Part::TabChip => "tab_chip",
        }
    }
}

impl Part {
    /// What the part is for, in the words its builder's own comment uses.
    pub(crate) fn role(self) -> &'static str {
        match self {
            Part::NamedRow => {
                "A row naming one thing a page lists: its title over its lines, its acts behind a ⋯ or drawn as buttons"
            }
            Part::LeadRow => "A row pressed whole, led by a mark or words",
            Part::FoldRow => "A row that opens what is under it",
            Part::PickRow => "A row a list's keys pick, beside the list's detail",
            Part::TreeRow => "A tree's row, as Files and Markdown draw theirs",
            Part::NavRow => "A row that goes to a page or starts something",
            Part::ReadingLine => {
                "A line in reading content that opens something, answering by its ink"
            }
            Part::PageHead => {
                "A page's head: its name, a line on what it is for, its actions, a hairline under all"
            }
            Part::TabChip => {
                "One tab of an issue's row of tabs: the chosen one on the selected fill, the rest muted"
            }
        }
    }
}

pub(crate) struct Storybook {
    view: View,
    part: Part,
    /// The widths, zooms and cases the strain matrix shows, kept as the
    /// part changes, so one case can be read across the parts.
    focus: Focus,
    mode: Mode,
    handles: Handles,
    /// Where the strain matrix is scrolled to, which its scrollbar reads.
    scroll: ScrollHandle,
    /// Where the list of views is scrolled to, in a window too low for it.
    list_scroll: ScrollHandle,
    /// Where the page shown is scrolled to, both ways; a page of its own
    /// starts at its top.
    page_scroll: ScrollHandle,
    /// The fields' boxes, made at the first frame, where the window is.
    fields: Option<Fields>,
    /// Where each split's dividers stand.
    splits: Option<Splits>,
    /// What the layouts keep: their splits and their boxes.
    layouts: Option<Layouts>,
    /// The row builders' scenes as their presses left them.
    scenes: Scenes,
    /// Whether every box on the page is outlined.
    outlines: bool,
    /// The place last written to [`launch::file`], in a window that writes
    /// it down; a test's window writes nothing.
    remembered: Option<String>,
}

impl Storybook {
    pub(crate) fn new(_: &mut Context<Self>) -> Self {
        Self {
            view: View::Rows,
            part: Part::NamedRow,
            focus: Focus::default(),
            mode: Mode::Light,
            handles: Handles::default(),
            scroll: ScrollHandle::new(),
            list_scroll: ScrollHandle::new(),
            page_scroll: ScrollHandle::new(),
            fields: None,
            splits: None,
            layouts: None,
            scenes: Scenes::default(),
            outlines: false,
            remembered: None,
        }
    }

    /// `self` opened at `place`, writing down each place it moves to after.
    pub(crate) fn remembering(mut self, place: Place) -> Self {
        self.view = place.view;
        self.part = place.part;
        self.focus = place.focus;
        self.mode = place.mode;
        self.outlines = place.outlines;
        self.remembered = Some(place.written());
        self
    }

    /// Only a debug build's switch calls this, as only it can outline.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    pub(crate) fn set_outlines(&mut self, on: bool, cx: &mut Context<Self>) {
        self.outlines = on;
        cx.notify();
    }

    fn place(&self) -> Place {
        Place {
            view: self.view,
            part: self.part,
            focus: self.focus,
            mode: self.mode,
            outlines: self.outlines,
        }
    }

    /// Write the place down when it moved since it last was, off the UI's
    /// thread.
    fn remember(&mut self, cx: &mut Context<Self>) {
        let now = self.place().written();
        let Some(last) = &mut self.remembered else {
            return;
        };
        if *last == now {
            return;
        }
        *last = now.clone();
        // A write that fails costs only where the next run opens.
        cx.background_executor()
            .spawn(async move { std::fs::write(launch::file(), now).ok() })
            .detach();
    }

    /// The zoom every page but the matrix draws at: the one the matrix is
    /// narrowed to, or 100% while it shows both.
    fn page_zoom(&self) -> u32 {
        self.focus.zoom.unwrap_or(ZOOMS[0])
    }

    pub(crate) fn scenes_mut(&mut self) -> &mut Scenes {
        &mut self.scenes
    }

    pub(crate) fn show(&mut self, view: View, part: Part, cx: &mut Context<Self>) {
        if view != self.view {
            self.page_scroll = ScrollHandle::new();
        }
        self.view = view;
        self.part = part;
        cx.notify();
    }

    pub(crate) fn focus(&self) -> Focus {
        self.focus
    }

    pub(crate) fn set_focus(&mut self, focus: Focus, cx: &mut Context<Self>) {
        self.focus = focus;
        cx.notify();
    }

    /// The pick row for one entry of the list, which shows `view` and `part`.
    fn entry(
        &self,
        name: SharedString,
        picked: bool,
        title: &'static str,
        (view, part): (View, Part),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let this = cx.entity().downgrade();
        let marked = name.clone();
        div()
            .debug_selector(move || marked.to_string())
            .child(
                pick_row(name, picked, title).picks(Rc::new(move |_, _, cx: &mut App| {
                    this.update(cx, |this, cx| this.show(view, part, cx)).ok();
                })),
            )
            .into_any_element()
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let modes: [SharedString; 2] = ["Light".into(), "Dark".into()];
        let mode = switch(
            "mode",
            &modes,
            usize::from(self.mode == Mode::Dark),
            ControlSize::Short,
            move |chosen, window, cx| {
                let mode = match chosen {
                    0 => Mode::Light,
                    _ => Mode::Dark,
                };
                onehand_ui::set_mode(mode, Some(window), cx);
                this.update(cx, |this, cx| {
                    this.mode = mode;
                    cx.notify();
                })
                .ok();
            },
            cx,
        );
        // The matrix's bar narrows its own zoom, so the switch stands only
        // beside the other pages.
        let zoom = (self.view != View::Matrix).then(|| {
            let this = cx.entity().downgrade();
            let zooms: Vec<SharedString> = ZOOMS.iter().map(|z| format!("{z}%").into()).collect();
            let chosen = ZOOMS.iter().position(|z| *z == self.page_zoom());
            switch(
                "zoom",
                &zooms,
                chosen.unwrap_or(0),
                ControlSize::Short,
                move |chosen, _, cx| {
                    this.update(cx, |this, cx| {
                        let mut focus = this.focus();
                        focus.zoom = Some(ZOOMS[*chosen]);
                        this.set_focus(focus, cx);
                    })
                    .ok();
                },
                cx,
            )
        });
        // gpui outlines boxes only in a debug build, so a release build
        // offers no switch that would do nothing.
        #[cfg(debug_assertions)]
        let outlines = {
            let this = cx.entity().downgrade();
            let labels: [SharedString; 2] = ["Plain".into(), "Outlines".into()];
            Some(switch(
                "outlines",
                &labels,
                usize::from(self.outlines),
                ControlSize::Short,
                move |chosen, _, cx| {
                    this.update(cx, |this, cx| this.set_outlines(*chosen == 1, cx))
                        .ok();
                },
                cx,
            ))
        };
        #[cfg(not(debug_assertions))]
        let outlines: Option<AnyElement> = None;
        let views: Vec<AnyElement> = View::ALL
            .iter()
            .map(|&view| {
                let name = SharedString::from(format!("view-{}", view.label()));
                self.entry(name, view == self.view, view.label(), (view, self.part), cx)
            })
            .collect();
        let parts: Vec<AnyElement> = match self.view {
            View::Matrix => Part::ALL
                .iter()
                .map(|&part| {
                    let name = SharedString::from(format!("part-{}", part.label()));
                    self.entry(
                        name,
                        part == self.part,
                        part.label(),
                        (View::Matrix, part),
                        cx,
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        // A plain box scrolls and the column stands inside it: a scrolling
        // flex column would squeeze its rows to fit a low window instead.
        // The bar stands over the list's end while it shows, so the rows
        // stop short of it and keep their whole width to press.
        let column = div()
            .v_flex()
            .gap_1()
            .p_2()
            .pr(SCROLLBAR_W)
            .child(mode)
            .children(zoom)
            .children(outlines)
            .children(views)
            .when(!parts.is_empty(), |list| {
                list.child(div().pt_2().child(meta_line("Parts", cx)))
                    .children(parts)
            });
        div()
            .relative()
            .flex_none()
            .w(VIEWS_W)
            .h_full()
            .bg(cx.palette().window)
            .border_r_1()
            .border_color(cx.palette().border)
            .child(
                div()
                    .id("views")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.list_scroll)
                    .child(column),
            )
            .child(scrollbar(&self.list_scroll))
            .into_any_element()
    }

    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.view {
            View::Rows => crate::rows::rows(&cx.entity(), &self.scenes, &self.handles, cx),
            View::Roles => crate::roles::roles(cx),
            View::Strips => crate::strips::strips(cx),
            View::Controls => {
                let fields = self.fields.get_or_insert_with(|| Fields::new(window, cx));
                crate::controls::controls(fields, cx)
            }
            View::Containers => crate::containers::containers(&self.handles, cx),
            View::Layers => crate::layers::layers(&cx.entity(), cx),
            View::Marks => crate::marks::marks(window, cx),
            View::Prose => {
                // The page is built outside the zoom that scales it.
                let rem = window.rem_size() * (self.page_zoom() as f32 / 100.);
                crate::prose::prose(rem, cx)
            }
            View::Splits => {
                let splits = self.splits.get_or_insert_with(|| Splits::new(cx));
                crate::splits::splits(splits, window, cx)
            }
            View::Layouts => {
                let layouts = self.layouts.get_or_insert_with(|| Layouts::new(window, cx));
                crate::layouts::layouts(layouts, &self.handles, window, cx)
            }
            View::Matrix => crate::matrix::matrix(
                self.part,
                self.focus,
                &cx.entity(),
                &self.handles,
                &self.scroll,
                cx,
            ),
        }
    }
}

impl Render for Storybook {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.remember(cx);
        let list = self.list(cx);
        let shown = self.shown(window, cx);
        // The matrix scrolls its own grid under a bar that stays; every
        // other page scrolls here, both ways, in a plain box, the page a row
        // in it so a page wider than the box has room to scroll to.
        let shown = match self.view {
            View::Matrix => shown,
            _ => div()
                .relative()
                .size_full()
                .child(
                    div()
                        .id("page")
                        .size_full()
                        .h_flex()
                        .items_start()
                        .overflow_scroll()
                        .track_scroll(&self.page_scroll)
                        .child(Zoom::at(self.page_zoom() as f32 / 100.).scale(shown)),
                )
                .child(scrollbar(&self.page_scroll).both_ways())
                .into_any_element(),
        };
        div()
            .h_flex()
            .items_start()
            .size_full()
            .bg(cx.palette().background)
            .text_color(cx.palette().foreground)
            .child(list)
            .child(outlined(
                div().flex_1().min_w_0().h_full().child(shown),
                self.outlines,
            ))
    }
}

/// `page` with every box under it outlined while `on`: gpui's own debug
/// outlines, which name a box on a hover and open its source on a
/// secondary-click of the name.
fn outlined(page: gpui::Div, on: bool) -> gpui::Div {
    #[cfg(debug_assertions)]
    if on {
        return page.debug_below();
    }
    let _ = on;
    page
}

/// A tab stop for each row, kept by the row's key so it lives from frame to
/// frame: one handle shared by every row would mark them all as focused at
/// once, which the app never shows.
pub(crate) struct Handles(
    RefCell<HashMap<SharedString, FocusHandle>>,
    /// The scroll of the one list shown scrolling in place.
    pub(crate) gpui::ScrollHandle,
    /// The scroll of the one box held to a ceiling.
    pub(crate) onehand_ui::RowScroll,
);

impl Default for Handles {
    fn default() -> Self {
        Self(
            Default::default(),
            Default::default(),
            onehand_ui::RowScroll::new(false),
        )
    }
}

impl Handles {
    pub(crate) fn of(&self, key: &str, cx: &App) -> FocusHandle {
        self.0
            .borrow_mut()
            .entry(SharedString::from(key.to_string()))
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }
}
