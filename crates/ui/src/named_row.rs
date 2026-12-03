//! A row naming one thing a page lists (a task, a schedule, a board's issue
//! or task): its title over its lines, opened from its words, its acts behind
//! a `⋯` and a right-click, and the control or the answers it keeps drawn.
//!
//! What every such row repeats is decided here, once: the row's surface and
//! its focus ring, the keyboard reaching what the pointer does, the title cut
//! on one line and said whole in its tooltip, the lines at the meta size, and
//! the trailing slot holding its width so nothing moves when it shows. The
//! caller says what the row holds; it never lays the row out.

use crate::{Press, RowAct, hover_slot, row, row_menu_items, row_more, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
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

/// What the row does under a drag.
type Drags = Box<dyn FnOnce(Stateful<gpui::Div>) -> Stateful<gpui::Div>>;

/// A row naming one thing, keyed `name`, a tab stop on `focus`, its title
/// `title`. Its parts mark themselves for a test as `name` (the row),
/// `{name}-title` and `{name}-slot` (the trailing slot), and its hover keys
/// on the group `{name}-row`.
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
        answers: Vec::new(),
        control: None,
        drags: None,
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
    answers: Vec<AnyElement>,
    control: Option<AnyElement>,
    drags: Option<Drags>,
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

    /// Its acts, behind a `⋯` named `what` shown while the row is in hand,
    /// and on a right-click; one list for both. None, no `⋯` and no menu.
    pub fn acts(mut self, what: &'static str, acts: Rc<[RowAct]>) -> Self {
        if !acts.is_empty() {
            self.acts = Some((what, acts));
        }
        self
    }

    /// The answers a row waiting on the person keeps drawn beside its `⋯`,
    /// quiet buttons at a row control's size, the first the most wanted.
    /// Given any, the `⋯` stays shown at rest. The first stays drawn
    /// whatever the room; where the row is too narrow for the title's least
    /// and the rest, the last give way first, each left out whole: give them
    /// only with `acts` that offer them too.
    pub fn answers(mut self, answers: impl IntoIterator<Item = AnyElement>) -> Self {
        self.answers.extend(answers);
        self
    }

    /// A control standing for the thing's state at the row's end (a switch),
    /// drawn always, at its own width, with the pointer.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// What the row does under a drag, where its list lets rows be moved.
    pub fn drags(
        mut self,
        drags: impl FnOnce(Stateful<gpui::Div>) -> Stateful<gpui::Div> + 'static,
    ) -> Self {
        self.drags = Some(Box::new(drags));
        self
    }
}

impl RenderOnce for NamedRow {
    #[expect(
        clippy::disallowed_methods,
        reason = "the row's words and its control are presses no button draws; this builder gives them the pointer"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let NamedRow {
            name,
            focus,
            title,
            lines,
            opens,
            acts,
            answers,
            control,
            drags,
        } = self;
        let theme = cx.theme();
        let ring = theme.ring;
        let ink = |ink: LineInk| match ink {
            LineInk::Facts => theme.muted_foreground,
            LineInk::Detail => crate::meta_ink(cx),
            LineInk::Warning => crate::status_ink(cx).warning,
        };
        let group = named_row_group(&name);
        let title = crate::cut_name("title", title).debug_selector({
            let name = name.clone();
            move || format!("{name}-title")
        });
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
        let held = !answers.is_empty();
        // The first answer, the one the row is waiting on, drawn whatever the
        // room, as the title gives way beside it. The rest on one line after
        // it: where the title would go under its least they give way before
        // it does, and one that no longer fits whole wraps to a line out of
        // sight and is left out, the `⋯` beside them still offering it.
        let mut answers = answers.into_iter();
        let first = answers.next().map(|answer| div().flex_none().child(answer));
        let rest: Vec<AnyElement> = answers.collect();
        let rest = (!rest.is_empty()).then(|| {
            let name = name.clone();
            let strip = whole::StripBounds::default();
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
                .child(whole::strip_bounds(strip.clone()))
                .children(rest.into_iter().map(move |answer| {
                    whole::whole(strip.clone(), div().flex_none().child(answer))
                }))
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
        let surface = match drags {
            Some(drags) => drags(surface),
            None => surface,
        };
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
