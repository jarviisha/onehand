//! A row that goes somewhere or starts something: a page of the rail, a page
//! of Settings, *New session*, *Add project…*. An icon in the marks' column
//! and its words, at the medium weight a place takes whether it shows or not,
//! so choosing one never shifts a word; what is counted there, the key that
//! reaches it, and what else it offers stand at its end.

use crate::row_actions::hover_slot;
use crate::{
    Glyph, Layout as _, Paint as _, Press, Refuses, RowFrame, RowKeys, count_badge, mark_slot,
    row_frame,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, ClickEvent, FocusHandle, FontWeight, InteractiveElement,
    Interactivity, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled as _,
    Window, div,
};
use std::rc::Rc;

/// How a place stands among its peers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rank {
    Place,
    Leads,
    Quiet,
}

/// What [`nav_row`] makes.
#[derive(IntoElement)]
pub struct NavRow {
    frame: RowFrame,
    key: SharedString,
    focus: Option<FocusHandle>,
    icon: Glyph,
    words: SharedString,
    rank: Rank,
    counts: Vec<(SharedString, bool)>,
    shortcut: Option<AnyElement>,
    more: Option<AnyElement>,
    over: Vec<AnyElement>,
}

/// A row leading to `words`, keyed `key`, its icon in the marks' column. Its
/// parts mark themselves for a test as `key`, `{key}-label` and
/// `{key}-count-{i}`.
pub fn nav_row(
    key: impl Into<SharedString>,
    icon: impl Into<Glyph>,
    words: impl Into<SharedString>,
    keys: RowKeys<'_>,
) -> NavRow {
    let (key, words) = (key.into(), words.into());
    let marked = key.clone();
    NavRow {
        frame: row_frame(key.clone(), keys)
            .named(words.clone())
            .place()
            .debug_selector(move || marked.to_string()),
        focus: match keys {
            RowKeys::Own(focus) => Some(focus.clone()),
            RowKeys::List { .. } | RowKeys::Marked | RowKeys::Still => None,
        },
        key,
        icon: icon.into(),
        words,
        rank: Rank::Place,
        counts: Vec::new(),
        shortcut: None,
        more: None,
        over: Vec::new(),
    }
}

impl NavRow {
    /// Whether what it leads to is what shows.
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.frame = self.frame.chosen(chosen);
        self
    }

    /// It stands on the window's own fill, as the rail's rows do.
    pub fn on_window(mut self) -> Self {
        self.frame = self.frame.on_window();
        self
    }

    /// The first thing to do in its column, over the places under it.
    pub fn leads(mut self) -> Self {
        self.rank = Rank::Leads;
        self
    }

    /// The way to add to the list it ends, quieter than what the list holds.
    pub fn quiet(mut self) -> Self {
        self.rank = Rank::Quiet;
        self
    }

    /// A count at its end, `needed` while it waits on the person.
    pub fn count(mut self, words: impl Into<SharedString>, needed: bool) -> Self {
        self.counts.push((words.into(), needed));
        self
    }

    /// The key that does the same from anywhere.
    pub fn shortcut(mut self, key: Option<impl IntoElement>) -> Self {
        self.shortcut = key.map(IntoElement::into_any_element);
        self
    }

    /// A control of its own at its end, shown while the row is in hand; a
    /// press on it stays its own.
    pub fn more(mut self, control: impl IntoElement) -> Self {
        self.more = Some(control.into_any_element());
        self
    }

    /// What a hover over it says.
    pub fn tooltip(mut self, tooltip: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        self.frame = self.frame.tooltip(tooltip);
        self
    }

    /// Where a press, or Enter or Space on it, goes.
    pub fn on_click(self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.opens(Rc::new(press))
    }

    fn opens(mut self, press: Press) -> Self {
        self.frame = self.frame.opens(press);
        self
    }
}

impl Refuses for NavRow {
    fn refuses(mut self, why: Option<impl Into<SharedString>>) -> Self {
        self.frame = self.frame.refuses(why);
        self
    }
}

impl ParentElement for NavRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.over.extend(elements)
    }
}

impl InteractiveElement for NavRow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.frame.interactivity()
    }
}

impl RenderOnce for NavRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let rank = self.rank;
        let NavRow {
            frame,
            key,
            focus,
            icon,
            words,
            rank: _,
            counts,
            shortcut,
            more,
            over,
        } = self;
        let muted = cx.palette().muted_foreground;
        let group = SharedString::from(format!("{key}-row"));
        let marked = key.clone();
        let label = div()
            .debug_selector(move || format!("{marked}-label"))
            // Its words are the app's own and short: they are never cut.
            .flex_1()
            .whitespace_nowrap()
            .child(words);
        let counts = (!counts.is_empty()).then(|| {
            div()
                .h_flex()
                .flex_none()
                .gap_1()
                .children(counts.into_iter().enumerate().map(|(i, (words, needed))| {
                    let marked = key.clone();
                    div()
                        .debug_selector(move || format!("{marked}-count-{i}"))
                        .child(count_badge(words, needed))
                }))
        });
        frame
            .group(group.clone())
            .shaped(|row| match rank {
                Rank::Place => row.font_weight(FontWeight::MEDIUM),
                Rank::Leads => row.font_weight(FontWeight::SEMIBOLD),
                Rank::Quiet => row.text_color(muted),
            })
            .child(mark_slot(icon.beside_chrome()))
            .child(label)
            .children(counts)
            .children(shortcut.map(|key| {
                div()
                    .flex_none()
                    .font_weight(FontWeight::NORMAL)
                    .text_xs()
                    .text_color(muted)
                    .child(key)
            }))
            .children(more.map(|more| {
                // Stopped on the way up, or the row would take the same press.
                let held = div()
                    .flex_none()
                    .on_mouse_up(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(more);
                hover_slot(group, false, held).when_some(focus, |slot, focus| slot.focus(&focus))
            }))
            .children(over)
    }
}

#[cfg(test)]
mod tests;
