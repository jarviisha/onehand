//! A row in a box that opens what is under it (a run, a visit, a changed
//! file): a chevron in its own column, a name, a detail that gives way first,
//! and a time kept in a column of its own.
//!
//! What every such row repeats is decided here: the surface and its ring,
//! the keyboard toggling what the pointer does, the chevron's column kept on
//! a row with nothing to open so every name starts on one edge, and the
//! column what it opens onto is indented to.

use crate::Layout as _;
use crate::Paint as _;
use crate::{Press, RowFrame, RowKeys, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Rems,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, rems,
};

/// The chevron's column: one meta-sized glyph wide.
const CHEVRON_W: Rems = rems(0.75);

/// The column a fold row's time stands in, wide enough for the longest age
/// the clock writes, so times down a list share their right edge.
const TIME_W: Rems = rems(7.);

/// Where what a fold row opens onto starts: past the row's inset, its
/// chevron's column and the gap after it, on the name's axis.
pub const FOLD_ROW_INDENT: Rems = rems(0.5 + 0.75 + 0.5);

/// A row that opens what is under it, keyed `name`, a tab stop on `focus`
/// while it has something to open, its name `title`. Its parts mark themselves for a test as `name` (the
/// row), `{name}-title` and `{name}-time`.
pub fn fold_row(
    name: impl Into<SharedString>,
    focus: &FocusHandle,
    title: impl Into<SharedString>,
) -> FoldRow {
    FoldRow {
        name: name.into(),
        focus: focus.clone(),
        title: title.into(),
        code: false,
        detail: None,
        facts: None,
        time: None,
        toggles: None,
        tip: Vec::new(),
        timeline: false,
    }
}

/// What [`fold_row`] draws.
#[derive(IntoElement)]
pub struct FoldRow {
    name: SharedString,
    focus: FocusHandle,
    title: SharedString,
    code: bool,
    detail: Option<SharedString>,
    facts: Option<AnyElement>,
    time: Option<SharedString>,
    toggles: Option<(bool, Press)>,
    tip: Vec<SharedString>,
    timeline: bool,
}

impl FoldRow {
    /// Its name is a path, set in the code face.
    pub fn code_title(mut self) -> Self {
        self.code = true;
        self
    }

    /// Why or how it ended, beside its name in the meta size; it gives way
    /// before the name does.
    pub fn detail(mut self, words: impl Into<SharedString>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// What to know about it at its end (a file's line counts), kept whole.
    pub fn facts(mut self, facts: impl IntoElement) -> Self {
        self.facts = Some(facts.into_any_element());
        self
    }

    /// When it happened, in a column of its own at its end.
    pub fn time(mut self, words: impl Into<SharedString>) -> Self {
        self.time = Some(words.into());
        self
    }

    /// It opens what is under it: its chevron drawn `open` or shut, and a
    /// press, Enter or Space running `press`. Without this the row has
    /// nothing to open: its chevron's column stays, empty, and it takes no
    /// press.
    pub fn toggles(mut self, open: bool, press: Press) -> Self {
        self.toggles = Some((open, press));
        self
    }

    /// What a hover over it says, a line each: its name whole, then what it
    /// cuts beside it.
    pub fn tip(mut self, lines: Vec<SharedString>) -> Self {
        self.tip = lines;
        self
    }

    /// It is a step of a timeline, at a step's pitch.
    pub fn in_timeline(mut self) -> Self {
        self.timeline = true;
        self
    }
}

impl RenderOnce for FoldRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let at_step = self.timeline;
        let FoldRow {
            name,
            focus,
            title,
            code,
            detail,
            facts,
            time,
            toggles,
            tip,
            timeline: _,
        } = self;
        let muted = cx.palette().muted_foreground;
        let mono = cx.palette().mono_font_family.clone();
        let marked = |part: &'static str| {
            let name = name.clone();
            move || format!("{name}-{part}")
        };
        let chevron = div()
            .flex_none()
            .w(CHEVRON_W)
            .children(toggles.as_ref().map(|(open, _)| {
                crate::glyph(match open {
                    true => crate::Icon::ChevronDown,
                    false => crate::Icon::ChevronRight,
                })
                .beside_meta()
                .text_color(muted)
            }));
        let said = title.clone();
        let title = div()
            .debug_selector(marked("title"))
            .min_w_0()
            .truncate()
            .when(code, |title| {
                title.font_family(mono).text_size(tokens::CODE_TEXT)
            })
            .child(title);
        let detail = detail.map(|words| {
            div()
                .debug_selector(marked("detail"))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(muted)
                .child(words)
        });
        let time = time.map(|words| {
            div()
                .debug_selector(marked("time"))
                .flex_none()
                .w(TIME_W)
                .h_flex()
                .justify_end()
                .text_xs()
                .text_color(muted)
                .child(words)
        });
        let opens = toggles.is_some();
        // A tab stop only while it has something to open: one with nothing
        // would hold the keyboard and do nothing with it.
        let keys = match opens {
            true => RowKeys::Own(&focus),
            false => RowKeys::Still,
        };
        crate::row::named_frame(&name, keys)
            .named(said)
            .when(at_step, RowFrame::folds_in_timeline)
            .child(chevron)
            .child(title)
            // The detail takes the room the name and the time leave; without
            // one, a spacer holds the time at the end.
            .map(|row| match detail {
                Some(detail) => row.child(detail),
                None => row.child(div().flex_1()),
            })
            .children(facts.map(|facts| {
                div()
                    .debug_selector(marked("facts"))
                    .flex_none()
                    .text_xs()
                    .child(facts)
            }))
            .children(time)
            .when(!tip.is_empty(), |row| row.tooltip(crate::lines_tip(tip)))
            .when_some(toggles, |row, (open, press)| {
                row.opens(press).shaped(|row| row.aria_expanded(open))
            })
    }
}

#[cfg(test)]
mod tests;
