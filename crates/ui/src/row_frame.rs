//! The surface every row stands on, and every state a row can be in: chosen,
//! under the pointer, holding the keyboard, refusing.
//!
//! What a row holds differs from place to place; how it answers does not. So
//! the fill, the corner, the inset, the pointer and the ring are drawn here,
//! and a caller gives content, a press and where the keys reach it. A row one
//! of the builders fits takes that builder, which stands on this too.

use crate::{Layout as _, Paint as _, Press, Refuses, chosen_fill, chosen_ink, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, Div, ElementId, FocusHandle, Hsla, InteractiveElement, Interactivity,
    IntoElement, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement,
    Styled as _, Window, div,
};

/// Where the keyboard reaches a row, said by every row there is: one that can
/// be pressed and is out of the keys' reach has to be written as such.
#[derive(Clone, Copy)]
pub enum RowKeys<'a> {
    /// The row is a tab stop on this handle, ringed while the keys hold it;
    /// Enter and Space press it.
    Own(&'a FocusHandle),
    /// Its list holds the keys and walks its rows, `here` being the row they
    /// are on, which is ringed.
    List { here: bool },
    /// Its list's keys move the choice itself, so the chosen fill marks them
    /// and no ring is drawn.
    Marked,
    /// Nothing in it answers a press.
    Still,
}

/// How a row lays its content out, and how tall it stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Line,
    Lines,
    Close,
    Table,
    Step,
    FoldStep,
    Tree { depth: usize },
}

type Tooltip = Box<dyn Fn(&mut Window, &mut App) -> AnyView>;

/// What [`row_frame`] makes.
///
/// **States.** Chosen, hovered, focused and refused are told apart: a chosen
/// row keeps its fill under the pointer; the ring is laid over any fill, and
/// over whatever the row holds, taking no room; a row that refuses has the
/// muted ink, no pointer and its reason on a hover, chosen or not. A row with
/// no press has neither pointer nor hover.
#[derive(IntoElement)]
pub struct RowFrame {
    base: Stateful<Div>,
    focus: Option<FocusHandle>,
    here: bool,
    reached: bool,
    chosen: Option<bool>,
    /// It leads somewhere, with no list round it to be an option of.
    pub(crate) place: bool,
    on_window: bool,
    shape: Shape,
    press: Option<Press>,
    /// Pressed by the keys alone: the pointer's press is a part's own.
    keys_only: bool,
    refused: Option<SharedString>,
    name: Option<SharedString>,
    tooltip: Option<Tooltip>,
    children: Vec<AnyElement>,
}

/// A row's surface keyed `id`, reached by the keyboard as `keys` says: one
/// line until another shape is asked for.
pub fn row_frame(id: impl Into<ElementId>, keys: RowKeys<'_>) -> RowFrame {
    let (focus, here) = match keys {
        RowKeys::Own(focus) => (Some(focus.clone()), false),
        RowKeys::List { here } => (None, here),
        RowKeys::Marked | RowKeys::Still => (None, false),
    };
    RowFrame {
        base: div().id(id),
        focus,
        here,
        reached: !matches!(keys, RowKeys::Still),
        chosen: None,
        place: false,
        on_window: false,
        shape: Shape::Line,
        press: None,
        keys_only: false,
        refused: None,
        name: None,
        tooltip: None,
        children: Vec::new(),
    }
}

/// The two opaque fills a row can be showing: at rest and under the pointer.
/// A chosen row's does not move, so its pair is one colour twice. For what a
/// row lays over its own end, a fade or its actions, which has to cover what
/// is under it in the row's own fill.
pub fn row_fills(chosen: bool, on_window: bool, cx: &App) -> (Hsla, Hsla) {
    let p = cx.palette();
    match (chosen, on_window) {
        (true, _) => (chosen_fill(cx), chosen_fill(cx)),
        (false, true) => (p.window, p.window_hover),
        (false, false) => (p.background, p.list_hover),
    }
}

impl RowFrame {
    /// Whether it is the item in force among its list's.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = Some(chosen);
        self
    }

    /// It is a place to go rather than an option of a list, heard as a button
    /// held down while it is where the window is.
    pub(crate) fn place(mut self) -> Self {
        self.place = true;
        self
    }

    /// It stands on the window's own fill, as the rail's rows do, and hovers
    /// in the grey that surface takes.
    pub fn on_window(mut self) -> Self {
        self.on_window = true;
        self
    }

    /// Lines one under another, inset from the row's top and foot.
    pub fn lines(mut self) -> Self {
        self.shape = Shape::Lines;
        self
    }

    /// Lines one under another at the rail's pitch, a step closer.
    pub fn close_lines(mut self) -> Self {
        self.shape = Shape::Close;
        self
    }

    /// A table's row, whose cells set its height.
    pub fn table_line(mut self) -> Self {
        self.shape = Shape::Table;
        self
    }

    /// A step of a timeline, at a step's pitch.
    pub fn in_timeline(mut self) -> Self {
        self.shape = Shape::Step;
        self
    }

    /// A step of a timeline that folds, whose gap is the one what it opens onto
    /// is indented by.
    pub(crate) fn folds_in_timeline(mut self) -> Self {
        self.shape = Shape::FoldStep;
        self
    }

    /// A tree's row, `depth` levels in.
    pub(crate) fn tree(mut self, depth: usize) -> Self {
        self.shape = Shape::Tree { depth };
        self
    }

    /// A tab stop on `focus`, for a row whose builder leaves the keys to its
    /// list unless told.
    pub fn holds(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone());
        self
    }

    /// What a press anywhere on it runs, or Enter or Space while the keyboard
    /// holds it.
    pub fn opens(mut self, press: Press) -> Self {
        self.press = Some(press);
        self
    }

    /// [`opens`](Self::opens), from a closure.
    pub fn on_click(
        self,
        press: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.opens(std::rc::Rc::new(press))
    }

    /// `press` for the keys alone, a part of the row taking the pointer's.
    pub(crate) fn opens_by_key(mut self, press: Press) -> Self {
        self.keys_only = true;
        self.opens(press)
    }

    /// What it is called, for a screen reader.
    pub fn named(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// What a hover over it says; while it refuses, its reason stands instead.
    pub fn tooltip(mut self, tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.tooltip = Some(Box::new(tooltip));
        self
    }

    /// Dragged, it carries `value`, `ghost` drawing it under the pointer.
    pub fn drags<T: 'static, W: gpui::Render>(
        mut self,
        value: T,
        ghost: impl Fn(&T, gpui::Point<gpui::Pixels>, &mut Window, &mut App) -> gpui::Entity<W>
        + 'static,
    ) -> Self {
        self.base = self.base.on_drag(value, ghost);
        self
    }

    /// A `T` it `takes`, let go over it, runs `drop`; it is filled as under
    /// the pointer while one is held there.
    pub fn takes<T: 'static>(
        mut self,
        takes: impl Fn(&T) -> bool + Clone + 'static,
        drop: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        let on_window = self.on_window;
        let marks = takes.clone();
        self.base = self
            .base
            .drag_over::<T>(move |style, held, _, cx| match marks(held) {
                true => style.bg(row_fills(false, on_window, cx).1),
                false => style,
            })
            .on_drop(move |held: &T, window, cx| {
                if takes(held) {
                    drop(held, window, cx)
                }
            });
        self
    }

    /// `with` laid on the row's own box, for a builder of this crate.
    pub(crate) fn shaped(mut self, with: impl FnOnce(Stateful<Div>) -> Stateful<Div>) -> Self {
        self.base = with(self.base);
        self
    }
}

impl Refuses for RowFrame {
    fn refuses(mut self, why: Option<impl Into<SharedString>>) -> Self {
        self.refused = why.map(Into::into);
        self
    }
}

impl ParentElement for RowFrame {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl InteractiveElement for RowFrame {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

/// Whether the keyboard, and not a press, holds `focus`.
pub(crate) fn keyed(focus: Option<&FocusHandle>, window: &Window) -> bool {
    focus.is_some_and(|f| f.is_focused(window) && window.last_input_was_keyboard())
}

/// The ring on the row the keyboard is on: laid over its edge, last, so it
/// takes no room and nothing the row holds covers it.
fn ring(corner: gpui::Pixels, cx: &App) -> Div {
    let p = cx.palette();
    div()
        .when(cfg!(any(test, feature = "test-support")), |ring| {
            ring.debug_selector(|| "row-ring".into())
        })
        .absolute()
        .inset_0()
        .rounded(corner)
        .border_1()
        .border_color(p.ring)
}

/// `row` as a screen reader hears it: an option of its list, or a button, one
/// held down where it is a `place` that shows.
fn heard<E: StatefulInteractiveElement>(
    row: E,
    name: Option<SharedString>,
    chosen: Option<bool>,
    place: bool,
    pressed: bool,
) -> E {
    let role = match (chosen, place, pressed) {
        (Some(_), false, _) => Some(gpui::Role::ListBoxOption),
        (Some(_), true, _) | (None, _, true) => Some(gpui::Role::Button),
        (None, _, false) => None,
    };
    let row = match (name, role) {
        (Some(name), Some(role)) => row.aria_label(name).role(role),
        (Some(name), None) => row.aria_label(name),
        (None, _) => row,
    };
    match (chosen, place) {
        (Some(true), true) => row.aria_toggled(gpui::accesskit::Toggled::True),
        (Some(false), true) => row.aria_toggled(gpui::accesskit::Toggled::False),
        (Some(chosen), false) => row.aria_selected(chosen),
        (None, _) => row,
    }
}

/// What a row's state gives it, over what it inherits.
#[derive(Debug, PartialEq)]
struct Look {
    fill: Option<Hsla>,
    hovered: Option<Hsla>,
    ink: Option<Hsla>,
}

/// The look of a row `chosen`, `live` where a press on it does something and
/// `refusing` where it says why not.
fn look(chosen: bool, live: bool, refusing: bool, on_window: bool, cx: &App) -> Look {
    Look {
        fill: chosen.then(|| chosen_fill(cx)),
        // A chosen row keeps its fill under the pointer.
        hovered: (live && !chosen).then(|| row_fills(false, on_window, cx).1),
        ink: match (refusing, chosen) {
            (true, _) => Some(crate::row_muted(chosen, cx)),
            (false, true) => Some(chosen_ink(cx)),
            (false, false) => None,
        },
    }
}

/// `base` with the edge of a card or a plate pressed whole, `rest` until the
/// keyboard is on it. A box's own edge is painted over what it holds, so a
/// [`ring`] laid there would be hidden by it: the edge is the ring instead.
pub(crate) fn edged(base: Stateful<Div>, ringed: bool, rest: Hsla, cx: &App) -> Stateful<Div> {
    base.border_1()
        .border_color(match ringed {
            true => cx.palette().ring,
            false => rest,
        })
        // What a test finds the ring by, since a colour is not read back.
        .when(
            ringed && cfg!(any(test, feature = "test-support")),
            |base| {
                base.child(
                    div()
                        .debug_selector(|| "edge-ring".into())
                        .absolute()
                        .inset_0(),
                )
            },
        )
}

impl RenderOnce for RowFrame {
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole row is the press, which no button draws; this builder gives it the pointer"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        debug_assert!(
            self.press.is_none() || self.reached,
            "a row that answers a press says how the keys reach it"
        );
        let chosen = self.chosen.unwrap_or(false);
        let live = self.press.is_some() && self.refused.is_none();
        let pressed = self.press.is_some();
        let look = look(chosen, live, self.refused.is_some(), self.on_window, cx);
        let ringed = self.here || keyed(self.focus.as_ref(), window);
        let keys_only = self.keys_only;
        let inset = |depth: usize| {
            gpui::rems(
                tokens::ROW_INSET.0 - tokens::ROW_GUTTER.0 + depth as f32 * tokens::TREE_INDENT.0,
            )
        };
        let base = self
            .base
            .relative()
            .min_h(tokens::ROW_H)
            .px_2()
            .rounded(cx.palette().radius)
            .text_size(tokens::CHROME_TEXT);
        let base = match self.shape {
            Shape::Line => base.w_full().h_flex().items_center().gap_2(),
            Shape::Step | Shape::FoldStep => base
                .w_full()
                .h_flex()
                .items_center()
                .map(|row| match self.shape {
                    Shape::FoldStep => row.gap_2(),
                    _ => row.gap_3(),
                })
                .min_h(crate::STEP_LINE_H),
            Shape::Lines => base.w_full().v_flex().gap_0p5().py_1p5(),
            Shape::Close => base.w_full().v_flex().py_1(),
            Shape::Table => base.w_full().v_flex(),
            // It stretches across the tree's column, less the gutter: a full
            // width and a margin would overrun it.
            Shape::Tree { depth } => base
                .h_flex()
                .items_center()
                .gap_2()
                .self_stretch()
                .mx(tokens::ROW_GUTTER)
                .mt(tokens::TREE_ROW_ABOVE)
                .mb(tokens::TREE_ROW_BELOW)
                .min_h(tokens::TREE_ROW_FILL)
                .h(tokens::TREE_ROW_FILL)
                .pl(inset(depth))
                .pr(inset(0)),
        };
        base.when_some(look.fill, |row, fill| row.bg(fill))
            .when_some(look.ink, |row, ink| row.text_color(ink))
            .when(live, |row| row.cursor_pointer())
            .when_some(look.hovered, |row, fill| row.hover(move |row| row.bg(fill)))
            .when_some(self.focus, |row, focus| row.track_focus(&focus))
            .map(|row| heard(row, self.name, self.chosen, self.place, pressed))
            .map(|row| match (self.refused, self.tooltip) {
                (Some(why), _) => row.tooltip(crate::wrapping_tip(why)),
                (None, Some(tip)) => row.tooltip(tip),
                (None, None) => row,
            })
            .when_some(self.press.filter(|_| live), |row, press| {
                row.on_click(move |event, window, cx| {
                    if event.is_keyboard() || !keys_only {
                        press(event, window, cx)
                    }
                })
            })
            .children(self.children)
            .children(ringed.then(|| ring(cx.palette().radius, cx)))
    }
}

#[cfg(test)]
mod tests;
