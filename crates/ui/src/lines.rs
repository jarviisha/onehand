//! A line of meta text standing where content would: what a list or a box
//! holds when it holds nothing, content on its way, and what blocks a form.
//!
//! Each is drawn here, once, so the size and the ink of a line that says
//! "nothing here" are the same on every page. A line takes no inset of its
//! own: the container that holds it sets it on its neighbours' text axis.

use gpui::{AnyElement, App, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::ActiveTheme as _;

/// What a line says, which decides its ink.
#[derive(Clone, Copy, Debug)]
enum Line {
    /// Facts, or that there is nothing to show.
    Meta,
    /// Content on its way.
    Waiting,
    /// What stands in a form's way.
    Problem,
}

fn drawn(line: Line, words: impl Into<SharedString>, cx: &App) -> Div {
    let ink = match line {
        Line::Meta | Line::Waiting => cx.theme().muted_foreground,
        Line::Problem => crate::status_ink(cx).danger,
    };
    div().text_xs().text_color(ink).child(words.into())
}

/// One line of facts, or of a list's or a box's nothing to show
/// (*No schedules yet*), at its place, in the meta size and the muted ink.
pub fn meta_line(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    drawn(Line::Meta, words, cx).into_any_element()
}

/// One line saying what is being read before its content can show
/// (*Reading the workflows…*), where the content will stand.
pub fn waiting_line(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    drawn(Line::Waiting, words, cx).into_any_element()
}

/// One sentence saying what stops a form being sent, in the danger ink.
pub fn problem_line(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    drawn(Line::Problem, words, cx).into_any_element()
}

/// What a list's cap left out (*3 more steps not shown*), or nothing when
/// it left nothing out. The caller sets it above its rows when the cut
/// [`stands_above`](crate::Cut::stands_above) them, under them otherwise.
pub fn cut_line(cut: &crate::Cut, cx: &App) -> Option<AnyElement> {
    cut.words().map(|words| meta_line(words, cx))
}

#[cfg(test)]
mod tests;
