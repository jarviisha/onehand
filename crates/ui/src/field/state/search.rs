//! Find and replace in a field of code: a band above the code holding what
//! to find and what to put in its place, every match in view marked and the
//! current one marked more.
//!
//! A match is the words as typed, letters of either case unless the case
//! toggle is on (ASCII letters only, as gpui-component 0.8.0 matched them). Moving
//! between matches scrolls to them and leaves the caret where it was; an
//! edit finds them again and starts from the first.

use super::keys::{Enter, Escape, ShiftTab, Tab};
use super::{FieldState, Mode};
use crate::field::history::Intent;
use crate::field::{TextBox, search_input, text_input};
use crate::{
    Glyph, Icon, Layout as _, Named as _, Paint as _, Refuses as _, Short as _, ShortIcon as _,
    action,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement as _, Pixels, Styled as _, Subscription, Window, canvas, div, px,
};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

gpui::actions!(
    field,
    [
        /// Find in a field of code.
        Search,
        /// Find and replace in a field of code.
        Replace,
    ]
);

/// The keys that open the band, in a field.
pub(super) fn bind_keys(at: Option<&str>, cx: &mut App) {
    cx.bind_keys([KeyBinding::new("secondary-f", Search, at)]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([KeyBinding::new("ctrl-h", Replace, at)]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([KeyBinding::new("cmd-shift-f", Replace, at)]);
}

/// The words, and how far apart the band's controls stand: the gap between
/// its rows and between the controls of one.
const LABEL_W: gpui::Rems = gpui::rems(4.);
const BEFORE_CLOSE: gpui::Rems = gpui::rems(1.75);

/// What a field of code keeps for find and replace, open or not.
pub(crate) struct Find {
    query: Entity<FieldState>,
    with: Entity<FieldState>,
    pub(crate) open: bool,
    replacing: bool,
    /// Matched as typed, case and all.
    case: bool,
    pub(crate) matches: Vec<Range<usize>>,
    pub(crate) current: usize,
    /// The text, words and case the matches were found for.
    found: Option<(u64, String, bool)>,
    /// How wide the box of words to find was drawn, for the box under it.
    width: Rc<Cell<Pixels>>,
    _watch: [Subscription; 2],
}

/// Every place `query` stands in `text`, none overlapping; letters of
/// either case unless `case`.
pub(crate) fn find(text: &str, query: &str, case: bool) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let at = |text: &str| -> Vec<Range<usize>> {
        text.match_indices(query)
            .map(|(at, _)| at..at + query.len())
            .collect()
    };
    match case {
        true => at(text),
        // Lowering ASCII letters keeps every byte where it was.
        false => {
            let query = query.to_ascii_lowercase();
            text.to_ascii_lowercase()
                .match_indices(&query)
                .map(|(at, _)| at..at + query.len())
                .collect()
        }
    }
}

/// The matches in `text` after one edit, from `before`, those it had:
/// those ending before the edit kept, then found again from there until one
/// found past the edit stands where one the edit moved does, the rest
/// moved. The same as [`find`] over the whole, at the cost of what the
/// edit touched.
pub(crate) fn refind(
    before: &[Range<usize>],
    edit: &crate::field::text::Edit,
    text: &crate::field::text::Text,
    query: &str,
    case: bool,
) -> Vec<Range<usize>> {
    if query.is_empty() {
        return Vec::new();
    }
    let shift = |at: usize| at - edit.range.end + edit.range.start + edit.len;
    let split = before.partition_point(|found| found.end <= edit.range.start);
    let moved: Vec<Range<usize>> = before[split..]
        .iter()
        .filter(|found| found.start >= edit.range.end)
        .map(|found| shift(found.start)..shift(found.end))
        .collect();
    let mut matches = before[..split].to_vec();
    let from = matches.last().map_or(0, |found| found.end);
    let edited = edit.range.start + edit.len;
    let mut reach = 4096;
    loop {
        let end = text.clip(edited + query.len() + reach);
        let fresh = find(&text.slice(from..end), query, case);
        let fresh = fresh
            .into_iter()
            .map(|found| found.start + from..found.end + from);
        for found in fresh {
            // Every match moved stands past the edit.
            if let Ok(at) = moved.binary_search_by_key(&found.start, |moved| moved.start) {
                matches.extend_from_slice(&moved[at..]);
                return matches;
            }
            matches.push(found);
        }
        if end == text.len() {
            return matches;
        }
        matches.truncate(split);
        reach *= 2;
    }
}

impl FieldState {
    /// Open the band, with the box of what to put in place too if
    /// `replace` and the code is not read only: its words the selection's,
    /// if any, and the keyboard in it.
    pub(super) fn open_search(
        &mut self,
        replace: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.mode != Mode::Code {
            cx.propagate();
            return;
        }
        // Again from inside the band, its words are kept and selected.
        let seed = self.copyable().filter(|_| self.focus.is_focused(window));
        let search = match &mut self.search {
            Some(search) => search,
            None => {
                let query = cx.new(|cx| FieldState::new(Mode::Line, window, cx));
                let with = cx.new(|cx| FieldState::new(Mode::Line, window, cx));
                let watch = [
                    cx.observe(&query, |_, _, cx| cx.notify()),
                    cx.observe(&with, |_, _, cx| cx.notify()),
                ];
                self.search.insert(Find {
                    query,
                    with,
                    open: false,
                    replacing: false,
                    case: false,
                    matches: Vec::new(),
                    current: 0,
                    found: None,
                    width: Rc::default(),
                    _watch: watch,
                })
            }
        };
        if let Some(seed) = seed {
            search
                .query
                .update(cx, |query, cx| query.set_value(&seed, cx));
        }
        search.open = true;
        if replace {
            search.replacing = !self.read_only;
        }
        let query = search.query.clone();
        query.update(cx, |query, cx| {
            let len = query.text.len();
            query.select(0..len, cx);
            window.focus(&query.focus, cx);
        });
        self.find_again(false, cx);
        self.reveal_match(cx);
    }

    /// Close the band and give the code back the keyboard.
    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = &mut self.search {
            search.open = false;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Find the matches again if the text, the words or the case changed
    /// since: from the first match in view for new words, else from the
    /// first, or from the same place in the list where `keep`.
    pub(super) fn find_again(&mut self, keep: bool, cx: &App) {
        let top = self.top_in_view();
        let Some(search) = self.search.as_mut().filter(|search| search.open) else {
            return;
        };
        let words = search.query.read(cx).value().to_string();
        let key = (self.text.stamp(), words.clone(), search.case);
        if search.found.as_ref() == Some(&key) {
            return;
        }
        let new_words = search
            .found
            .as_ref()
            .is_none_or(|(_, kept, case)| *kept != words || *case != search.case);
        // One edit since the last look: found again round it alone.
        let edit = self
            .text
            .edit()
            .filter(|edit| !new_words && search.found.as_ref().is_some_and(|f| f.0 == edit.from));
        search.matches = match edit {
            Some(edit) => refind(&search.matches, edit, &self.text, &words, search.case),
            None => find(&self.text.to_string(), &words, search.case),
        };
        search.current = match (new_words, keep) {
            (true, _) => search
                .matches
                .iter()
                .position(|found| found.start >= top)
                .unwrap_or(0),
            // Past the last, round to the first.
            (false, true) if search.current < search.matches.len() => search.current,
            (false, _) => 0,
        }
        .min(search.matches.len().saturating_sub(1));
        search.found = Some(key);
    }

    /// The first byte of the top row in view.
    fn top_in_view(&self) -> usize {
        match &self.laid {
            Some(_) => self.offset_at(self.scroll.bounds().origin),
            None => 0,
        }
    }

    /// Scroll the current match into view, the caret left where it is.
    fn reveal_match(&mut self, cx: &mut Context<Self>) {
        let at = self
            .search
            .as_ref()
            .and_then(|search| search.matches.get(search.current).map(|found| found.start));
        if let Some(at) = at {
            self.reveal_at = Some(at);
            self.reveal = true;
        }
        cx.notify();
    }

    /// The next match (the previous where `back`), round from the last to
    /// the first.
    fn step_match(&mut self, back: bool, cx: &mut Context<Self>) {
        self.find_again(false, cx);
        let Some(search) = &mut self.search else {
            return;
        };
        let count = search.matches.len();
        if count == 0 {
            return;
        }
        search.current = match back {
            true => (search.current + count - 1) % count,
            false => (search.current + 1) % count,
        };
        self.reveal_match(cx);
    }

    /// Put the replacement in place of the current match, the next one
    /// then current.
    fn replace_match(&mut self, cx: &mut Context<Self>) {
        self.find_again(false, cx);
        let Some(search) = &self.search else {
            return;
        };
        let Some(found) = search.matches.get(search.current).cloned() else {
            return;
        };
        let with = search.with.read(cx).value();
        self.edit(found, &with, Intent::Alone, cx);
        self.find_again(true, cx);
        self.reveal_match(cx);
    }

    /// Put the replacement in place of every match, as one step, and go
    /// back to the top.
    fn replace_all(&mut self, cx: &mut Context<Self>) {
        self.find_again(false, cx);
        let Some(search) = &self.search else {
            return;
        };
        let (Some(first), Some(last)) = (search.matches.first(), search.matches.last()) else {
            return;
        };
        let span = first.start..last.end;
        let with = search.with.read(cx).value();
        let mut words = String::new();
        let mut at = span.start;
        for found in &search.matches {
            words.push_str(&self.text.slice(at..found.start));
            words.push_str(&with);
            at = found.end;
        }
        self.edit(span, &words, Intent::Alone, cx);
        self.find_again(false, cx);
        self.reveal_at = Some(0);
        self.reveal = true;
        cx.notify();
    }

    /// Switch the box of what to put in place on or off, and the keyboard
    /// to the box now in use.
    fn toggle_replacing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let Some(search) = &mut self.search else {
            return;
        };
        search.replacing = !search.replacing;
        let to = match search.replacing {
            true => &search.with,
            false => &search.query,
        };
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Tab between the two boxes, while both show.
    fn switch_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = self.search.as_ref().filter(|search| search.replacing) else {
            return;
        };
        let to = match search.query.read(cx).focus.is_focused(window) {
            true => &search.with,
            false => &search.query,
        };
        let focus = to.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    /// The band, while it is open.
    pub(super) fn search_band(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let search = self.search.as_ref().filter(|search| search.open)?;
        let p = cx.palette();
        let count = search.matches.len();
        let none = (count == 0).then_some("No matches");
        let replacing = search.replacing && !self.read_only;
        let label = match count {
            0 => "0/0".to_string(),
            _ => format!("{}/{count}", search.current + 1),
        };
        let case = action("case")
            .icon(Glyph::from(Icon::CaseSensitive))
            .short_icon()
            .selected(search.case)
            .named("Match case")
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(search) = &mut this.search {
                    search.case = !search.case;
                }
                this.find_again(false, cx);
                this.reveal_match(cx);
            }));
        let width = search.width.clone();
        let query = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .relative()
            .child(
                search_input(&TextBox(search.query.clone()), cx)
                    .small()
                    .end(case)
                    .w_full(),
            )
            .child(
                canvas(
                    // The box under it draws at this width from the next
                    // frame, which a change asks for.
                    move |bounds, window, _| {
                        if width.replace(bounds.size.width) != bounds.size.width {
                            window.refresh();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        let icon = |id: &'static str, icon: Icon, name: &'static str| {
            action(id)
                .icon(Glyph::from(icon))
                .short_icon()
                .tooltip(name)
        };
        let first = div()
            .h_flex()
            .w_full()
            .gap_2()
            .child(query)
            .when(!self.read_only, |row| {
                row.child(
                    icon("replace-mode", Icon::Replace, "Replace")
                        .selected(replacing)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.toggle_replacing(window, cx)),
                        ),
                )
            })
            .child(
                icon("prev", Icon::ChevronLeft, "Previous match")
                    .refuses(none)
                    .on_click(cx.listener(|this, _, _, cx| this.step_match(true, cx))),
            )
            .child(
                icon("next", Icon::ChevronRight, "Next match")
                    .refuses(none)
                    .on_click(cx.listener(|this, _, _, cx| this.step_match(false, cx))),
            )
            .child(
                div()
                    .min_w(LABEL_W)
                    .when(count == 0, |label| label.text_color(p.muted_foreground))
                    .child(label),
            )
            .child(div().w(BEFORE_CLOSE))
            .child(
                icon("close", Icon::Close, "Close")
                    .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx))),
            );
        let second = replacing.then(|| {
            div()
                .h_flex()
                .w_full()
                .gap_2()
                .child(
                    text_input(&TextBox(search.with.clone()), cx)
                        .small()
                        .w(search.width.get().max(px(0.))),
                )
                .child(
                    action("replace-one")
                        .short()
                        .label("Replace")
                        .refuses(none)
                        .on_click(cx.listener(|this, _, _, cx| this.replace_match(cx))),
                )
                .child(
                    action("replace-all")
                        .short()
                        .label("Replace all")
                        .refuses(none)
                        .on_click(cx.listener(|this, _, _, cx| this.replace_all(cx))),
                )
        });
        let band = div()
            .id("search")
            .v_flex()
            .w_full()
            .overflow_hidden()
            .gap_1()
            .py_2()
            .px_3()
            .bg(p.popover)
            .border_b_1()
            .border_color(p.border)
            .rounded(p.radius / 2.)
            .font_family(p.font_family.clone())
            .on_action(cx.listener(|this, enter: &Enter, _, cx| this.step_match(enter.shift, cx)))
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_search(window, cx)))
            .on_action(cx.listener(|this, _: &Tab, window, cx| this.switch_box(window, cx)))
            .on_action(cx.listener(|this, _: &ShiftTab, window, cx| this.switch_box(window, cx)))
            .on_action(
                cx.listener(|this, _: &Replace, window, cx| this.toggle_replacing(window, cx)),
            )
            .child(first)
            .children(second);
        Some(band.into_any_element())
    }
}

#[cfg(test)]
mod tests;
