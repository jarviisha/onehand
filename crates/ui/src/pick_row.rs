//! A row a list's keys move the pick through (an issue in the dock's list):
//! its title over a meta line of parts, the picked one on the chosen fill.
//!
//! What every such row repeats is decided here: no tab stop of its own, since
//! the list holds the keyboard and its keys move the pick; the title cut at
//! two lines; the meta line's parts parted by ` · `, only a thing's own
//! words giving way where it runs short; and every quieter ink
//! taken once under the chosen fill, so it stays a step quieter there.

use crate::{Press, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::{ActiveTheme as _, StyledExt as _};

/// The ink a part of a picked row's meta line takes, by what it says.
#[derive(Clone, Copy, Debug)]
pub enum PartInk {
    /// Its facts: the muted ink.
    Facts,
    /// What needs the person: the warning ink, kept under the pick.
    Warning,
    /// A thing's own colour (a label's tint), quietened under the pick.
    Own(Hsla),
}

/// The muted ink as it stands on a list row: under the chosen fill's ink on
/// the picked one, so it stays a step quieter there rather than sinking into
/// the fill.
pub fn row_muted(picked: bool, cx: &App) -> Hsla {
    match picked {
        true => crate::middle_ink(crate::chosen_ink(cx), cx.theme().muted_foreground),
        false => cx.theme().muted_foreground,
    }
}

fn ink_of(part: PartInk, picked: bool, cx: &App) -> Hsla {
    match (part, picked) {
        (PartInk::Warning, _) => crate::status_ink(cx).warning,
        (PartInk::Own(ink), false) => ink,
        (PartInk::Facts, _) | (PartInk::Own(_), true) => row_muted(picked, cx),
    }
}

/// `parts` with one middle dot between each two, the line's gap standing
/// either side of it.
fn separated<T: Clone + Into<SharedString>>(parts: &[T]) -> Vec<SharedString> {
    let mut out = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.push("·".into());
        }
        out.push(part.clone().into());
    }
    out
}

/// A row a list's keys pick, keyed `name`, `picked` or not, its title
/// `title`. Its parts mark themselves for a test as `name`, `{name}-title`
/// and `{name}-meta`.
pub fn pick_row(
    name: impl Into<SharedString>,
    picked: bool,
    title: impl Into<SharedString>,
) -> PickRow {
    PickRow {
        name: name.into(),
        picked,
        title: title.into(),
        done: false,
        parts: Vec::new(),
        mark: None,
        picks: None,
    }
}

/// What [`pick_row`] draws.
#[derive(IntoElement)]
pub struct PickRow {
    name: SharedString,
    picked: bool,
    title: SharedString,
    done: bool,
    parts: Vec<(SharedString, PartInk)>,
    mark: Option<AnyElement>,
    picks: Option<Press>,
}

impl PickRow {
    /// The thing is finished (an issue closed): its title quiet and struck.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    /// A part of its meta line, in the ink its role takes.
    pub fn part(mut self, words: impl Into<SharedString>, ink: PartInk) -> Self {
        self.parts.push((words.into(), ink));
        self
    }

    /// A mark at its meta line's end (what works on it).
    pub fn mark(mut self, mark: impl IntoElement) -> Self {
        self.mark = Some(mark.into_any_element());
        self
    }

    /// What a press on it runs: picking it.
    pub fn picks(mut self, press: Press) -> Self {
        self.picks = Some(press);
        self
    }
}

impl RenderOnce for PickRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let PickRow {
            name,
            picked,
            title,
            done,
            parts,
            mark,
            picks,
        } = self;
        let muted = row_muted(picked, cx);
        let marked = |part: &'static str| {
            let name = name.clone();
            move || format!("{name}-{part}")
        };
        let words: Vec<SharedString> = parts.iter().map(|(words, _)| words.clone()).collect();
        let inks: Vec<Hsla> = parts
            .iter()
            .map(|(_, ink)| ink_of(*ink, picked, cx))
            .collect();
        // A thing's own words (a label) give way where the line runs short;
        // its facts, the dots and what needs the person stay whole.
        let gives: Vec<bool> = parts
            .iter()
            .map(|(_, ink)| matches!(ink, PartInk::Own(_)))
            .collect();
        let meta = div()
            .debug_selector(marked("meta"))
            .h_flex()
            .items_center()
            .gap_1()
            .min_w_0()
            .text_xs()
            .text_color(muted)
            .children(separated(&words).into_iter().enumerate().map(|(i, said)| {
                // Even places are parts, odd ones the dots between them.
                let ink = match i % 2 {
                    0 => inks[i / 2],
                    _ => muted,
                };
                let name = name.clone();
                let part = i % 2 == 0;
                div()
                    .when(part, |part| {
                        part.debug_selector(move || format!("{name}-part-{}", i / 2))
                    })
                    .map(|said| match part && gives[i / 2] {
                        true => said.min_w_0().truncate(),
                        false => said.flex_none(),
                    })
                    .text_color(ink)
                    .child(said)
            }))
            .children(mark.map(|mark| {
                div()
                    .flex_none()
                    .h_flex()
                    .gap_1()
                    .when(!parts.is_empty(), |slot| slot.child("·"))
                    .child(mark)
            }));
        let id = name.clone();
        crate::row(picked, cx)
            .id(id)
            .debug_selector({
                let name = name.clone();
                move || name.to_string()
            })
            .v_flex()
            .gap_0p5()
            .w_full()
            .py_1p5()
            .child(
                div()
                    .debug_selector(marked("title"))
                    .text_size(tokens::CHROME_TEXT)
                    .line_clamp(2)
                    .text_ellipsis()
                    .when(done, |title| title.text_color(muted).line_through())
                    .child(title),
            )
            .child(meta)
            .when_some(picks, |row, press| {
                row.on_click(move |event, window, cx| press(event, window, cx))
            })
    }
}

#[cfg(test)]
mod tests;
