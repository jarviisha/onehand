//! A row naming one thing a page lists (a task, a schedule, a board's issue
//! or task): its title over its lines, opened from its words, its acts behind
//! a `⋯` and a right-click, and the control or the answers it keeps drawn.
//!
//! What every such row repeats is decided here, once: the row's surface and
//! its focus ring, the keyboard reaching what the pointer does, the title cut
//! on one line and said whole in its tooltip, the lines at the meta size, and
//! the trailing slot holding its width so nothing moves when it shows. The
//! caller says what the row holds; it never lays the row out.

use crate::{
    Press, Quiet as _, Refuses as _, RowAct, Short as _, hover_slot, row, row_menu_items, row_more,
    tokens,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, Render, RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use gpui::{Rems, rems};
use gpui_component::menu::ContextMenuExt as _;
use gpui_component::{ActiveTheme as _, StyledExt as _};
use std::rc::Rc;

/// The hover group of the row [`named_row`] draws keyed `name`, for what
/// else keys on it (a drop line under a drag).
pub fn named_row_group(name: &str) -> SharedString {
    format!("{name}-row").into()
}

/// The ink a line under a row's title takes, by what the line says.
#[derive(Clone, Copy)]
pub enum LineInk {
    /// Its facts: the muted ink.
    Facts,
    /// A detail read before its facts (an issue's number): the middle ink.
    Detail,
    /// What needs the person, or what went wrong: the warning ink.
    Warning,
}

/// The least the title keeps before the answers beside it give way: about
/// ten characters, enough of its start to tell it from its neighbours, and
/// little enough that a board's narrow column keeps its one answer beside a
/// long title.
const TITLE_BESIDE_ANSWERS: Rems = rems(5.);

/// How much faster than the title the answers beside it shrink. Flex shares
/// a shortfall by each part's shrink factor times its width, so a factor this
/// large makes them give way all but whole before the title starts to.
const GIVES_FIRST: f32 = 1e3;

/// What the row does under a drag, or with what is dropped on it.
type Drag = Box<dyn FnOnce(Stateful<gpui::Div>) -> Stateful<gpui::Div>>;

/// A row naming one thing, keyed `name`, a tab stop on `focus`, its title
/// `title`. Its parts mark themselves for a test as `name` (the row),
/// `{name}-title`, `{name}-answer-{i}` (its answers) and `{name}-slot` (the
/// trailing slot), and its hover keys on [`named_row_group`].
pub fn named_row(
    name: impl Into<SharedString>,
    focus: &FocusHandle,
    title: impl Into<SharedString>,
) -> NamedRow {
    NamedRow {
        name: name.into(),
        focus: focus.clone(),
        title: title.into(),
        lines: Vec::new(),
        opens: None,
        acts: None,
        control: None,
        drag: None,
        lands: Vec::new(),
    }
}

/// What [`named_row`] draws.
#[derive(IntoElement)]
pub struct NamedRow {
    name: SharedString,
    focus: FocusHandle,
    title: SharedString,
    lines: Vec<(SharedString, LineInk)>,
    opens: Option<Press>,
    acts: Option<(&'static str, Rc<[RowAct]>)>,
    control: Option<AnyElement>,
    drag: Option<Drag>,
    lands: Vec<Drag>,
}

impl NamedRow {
    /// A line of facts under the title, in the muted ink.
    pub fn line(mut self, words: impl Into<SharedString>) -> Self {
        self.lines.push((words.into(), LineInk::Facts));
        self
    }

    /// A line under the title in the ink its words' role takes.
    pub fn line_in(mut self, words: impl Into<SharedString>, ink: LineInk) -> Self {
        self.lines.push((words.into(), ink));
        self
    }

    /// What opening the thing runs: a press on its words, or Enter or Space
    /// while the keyboard holds the row. A press elsewhere on the row (its
    /// slot, its control) stays that part's own.
    pub fn opens(mut self, press: Press) -> Self {
        self.opens = Some(press);
        self
    }

    /// Its acts: behind a `⋯` named `what` shown while the row is in hand,
    /// and on a right-click, one list for both. Those marked
    /// [`RowAct::answer`] are drawn as buttons beside the `⋯` too, made from
    /// the same act, and keep the `⋯` shown at rest; the first stays drawn
    /// whatever the room, and where the row is too narrow for the title's
    /// least and the rest, the last give way first, each left out whole. None,
    /// no `⋯` and no menu.
    pub fn acts(mut self, what: &'static str, acts: Rc<[RowAct]>) -> Self {
        if !acts.is_empty() {
            self.acts = Some((what, acts));
        }
        self
    }

    /// A control standing for the thing's state at the row's end (a switch),
    /// drawn always, at its own width, with the pointer.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// Dragged, the row carries `value`, `ghost` drawing it under the
    /// pointer. A row carries one thing: a second call replaces the first.
    pub fn drags<T: 'static, W: Render>(
        mut self,
        value: T,
        ghost: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W> + 'static,
    ) -> Self {
        self.drag = Some(Box::new(move |row| row.on_drag(value, ghost)));
        self
    }

    /// A `T` dropped on the row runs `drop`; `mark`, laid over the row, says
    /// where it would land while one is dragged over it.
    pub fn lands<T: 'static>(
        mut self,
        mark: impl IntoElement,
        drop: impl Fn(&T, &mut Window, &mut App) + 'static,
    ) -> Self {
        // Laid over the row whole, out of its flow, so a mark of any shape
        // moves none of the row's parts.
        let mark = div().absolute().inset_0().child(mark);
        self.lands.push(Box::new(move |row| {
            row.relative().child(mark).on_drop(drop)
        }));
        self
    }
}

/// The button act `act` is drawn as, keyed `key`: a quiet one at a row
/// control's size, saying what it does on a hover,
/// refusing with its reason, its running work said on it.
fn answer_button(key: &str, act: &RowAct, cx: &App) -> AnyElement {
    let press = act.press.clone();
    // Keyed by what it does, not where it stands: the keyboard on one stays
    // on that act, never on another that came to stand where it was.
    let button = crate::action(SharedString::from(key.to_string()))
        .short()
        .quiet(cx)
        .label(act.label.clone())
        .loading(act.loading);
    let button = match &act.tip {
        Some(tip) => button.tooltip(tip.clone()),
        None => button,
    };
    button
        .refuses(act.refused.clone())
        .on_click(move |event, window, cx| press(event, window, cx))
        .into_any_element()
}

impl RenderOnce for NamedRow {
    #[expect(
        clippy::disallowed_methods,
        reason = "the row's words and its control are presses no button draws; this builder gives them the pointer"
    )]
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let drag = self.drag.take();
        let NamedRow {
            name,
            focus,
            title,
            lines,
            opens,
            acts,
            control,
            drag: _,
            lands,
        } = self;
        let theme = cx.theme();
        let ring = theme.ring;
        let ink = |ink: LineInk| match ink {
            LineInk::Facts => theme.muted_foreground,
            LineInk::Detail => crate::meta_ink(cx),
            LineInk::Warning => crate::status_ink(cx).warning,
        };
        let group = named_row_group(&name);
        // Said whole on a hover, the name first, then each line, which the
        // row cuts where it is narrow as it cuts the name.
        let said: Vec<SharedString> = std::iter::once(title.clone())
            .chain(lines.iter().map(|(words, _)| words.clone()))
            .collect();
        let title = div()
            .id("title")
            .debug_selector({
                let name = name.clone();
                move || format!("{name}-title")
            })
            .min_w_0()
            .truncate()
            .child(title)
            .tooltip(crate::lines_tip(said));
        let words = div()
            .id("words")
            .v_flex()
            .gap_0p5()
            // Its least before the answers beside it give way, then all the
            // room they leave.
            .flex_basis(TITLE_BESIDE_ANSWERS)
            .flex_grow(1.)
            .min_w_0()
            .child(title)
            .children(lines.into_iter().map(|(words, line_ink)| {
                div()
                    .text_xs()
                    .text_color(ink(line_ink))
                    .truncate()
                    .child(words)
            }))
            .when_some(opens.clone(), |words, open| {
                words
                    .cursor_pointer()
                    .on_click(move |event, window, cx| open(event, window, cx))
            });
        // Each answer keyed by its words, and by how many before it said the
        // same, so two worded alike never share a focus.
        let mut said_before = std::collections::HashMap::<SharedString, usize>::new();
        let answered: Vec<(String, AnyElement)> = acts
            .iter()
            .flat_map(|(_, acts)| acts.iter())
            .filter(|act| act.answer && !act.danger)
            .enumerate()
            .map(|(i, act)| {
                let before = said_before.entry(act.label.clone()).or_default();
                let key = format!("{name}-answer-{}-{before}", act.label);
                *before += 1;
                let selector = format!("{name}-answer-{i}");
                let drawn = div()
                    .flex_none()
                    .debug_selector(move || selector.clone())
                    .child(answer_button(&key, act, cx))
                    .into_any_element();
                (key, drawn)
            })
            .collect();
        let held = !answered.is_empty();
        // The first answer, the one the row is waiting on, drawn whatever the
        // room, as the title gives way beside it. The rest on one line after
        // it: where the title would go under its least they give way before
        // it does, and one that no longer fits whole wraps to a line out of
        // sight and is left out, the `⋯` beside them still offering it; the
        // keyboard on one left out goes back to the row.
        let mut answered = answered.into_iter();
        let first = answered.next().map(|(_, drawn)| drawn);
        let rest: Vec<(String, AnyElement)> = answered.collect();
        let rest = (!rest.is_empty()).then(|| {
            let strip = whole::StripBounds::default();
            let parts: Vec<_> = rest
                .into_iter()
                .map(|(key, answer)| {
                    let holder = window
                        .use_keyed_state(
                            SharedString::from(format!("{key}-holder")),
                            cx,
                            |_, cx| cx.focus_handle(),
                        )
                        .read(cx)
                        .clone();
                    whole::whole(strip.clone(), holder, focus.clone(), answer)
                })
                .collect();
            let name = name.clone();
            div()
                .debug_selector(move || format!("{name}-answers"))
                .relative()
                .h(tokens::CONTROL_H)
                .overflow_hidden()
                .flex_shrink(GIVES_FIRST)
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .child(whole::strip_bounds(strip))
                .children(parts)
        });
        let menu = acts.as_ref().map(|(_, acts)| acts.clone());
        let more = acts.map(|(what, acts)| row_more(format!("{name}-more"), what, acts, cx));
        let slot = more.map(|more| {
            let name = name.clone();
            div()
                .flex_none()
                .debug_selector(move || format!("{name}-slot"))
                .child(hover_slot(group.clone(), held, more).focus(&focus))
        });
        let surface = row(false, cx)
            .id(name.clone())
            .debug_selector({
                let name = name.clone();
                move || name.to_string()
            })
            .group(group)
            .track_focus(&focus)
            .rounded_none()
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |row| row.border_color(ring))
            // The words open it on a click; this is the keys' way, the row
            // being what holds them.
            .when_some(opens, |row, open| {
                row.on_click(move |event, window, cx| {
                    if event.is_keyboard() {
                        open(event, window, cx);
                    }
                })
            })
            .h_flex()
            .items_center()
            .gap_2()
            .py_1p5()
            .child(words)
            .children(first)
            .children(rest)
            .children(slot)
            .children(control.map(|control| div().flex_none().cursor_pointer().child(control)));
        let surface = (lands.into_iter().chain(drag)).fold(surface, |row, drag| drag(row));
        // The library opens no menu for an empty list, but a row with no
        // acts takes none at all.
        match menu {
            Some(acts) => surface
                .context_menu(move |menu, _, cx| row_menu_items(menu, &acts, cx))
                .into_any_element(),
            None => surface.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests;
mod whole;
