//! A row pressed whole: a name, what to know about it on its own line's end,
//! and its acts behind a `⋯` and a right-click (a host's session, a folder in
//! a host's browser).
//!
//! Where [`crate::named_row`] opens from its words and keeps its answers
//! drawn, this row is one press: anywhere on it, or Enter while the keyboard
//! holds it, opens the thing, the `⋯` keeping its own press. What every such
//! row repeats is decided here: the surface and its ring, the keys, the name
//! cut before its facts, which keep their whole width, and the slot holding
//! its width so nothing moves when it shows.

use crate::{OnDialogConfirm as _, Press, RowAct, hover_slot, row, row_menu_items, row_more};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::{ActiveTheme as _, StyledExt as _};
use std::rc::Rc;

/// The least the name keeps before the badges beside it give way: enough of
/// its start to tell it from its neighbours.
const TITLE_LEAST: gpui::Rems = gpui::rems(5.);

/// How much faster than one another the badges and the facts shrink. The
/// name stands on a basis of none, growing into the room, so it gives up its
/// room first, down to its least; past that, flex shares the shortfall by
/// each part's factor times its width, so the badges give way all but whole
/// before the facts do.
const GIVES_FIRST: f32 = 1e3;

/// What a hover over the row says: the caller's words, or the name whole,
/// since the row cuts its name where its room ends.
fn hover_words(tip: Option<SharedString>, title: &SharedString) -> SharedString {
    tip.unwrap_or_else(|| title.clone())
}

/// A row pressed whole, keyed `name`, a tab stop on `focus`, its name
/// `title`. Its parts mark themselves for a test as `name` (the row),
/// `{name}-title`, `{name}-facts` and `{name}-slot`.
pub fn lead_row(
    name: impl Into<SharedString>,
    focus: &FocusHandle,
    title: impl Into<SharedString>,
) -> LeadRow {
    LeadRow {
        name: name.into(),
        focus: focus.clone(),
        title: title.into(),
        lead: None,
        lead_words: None,
        badges: Vec::new(),
        facts: None,
        tip: None,
        opens: None,
        acts: None,
    }
}

/// What [`lead_row`] draws.
#[derive(IntoElement)]
pub struct LeadRow {
    name: SharedString,
    focus: FocusHandle,
    title: SharedString,
    lead: Option<AnyElement>,
    lead_words: Option<SharedString>,
    badges: Vec<crate::Badge>,
    facts: Option<AnyElement>,
    tip: Option<SharedString>,
    opens: Option<Press>,
    acts: Option<(&'static str, Rc<[RowAct]>)>,
}

impl LeadRow {
    /// A mark before its name, in a column of its own.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// A short word leading it (how long ago, *2m*; its number, *#12*), in a
    /// column of its own, so the names down a list start on one edge.
    pub fn lead_words(mut self, words: impl Into<SharedString>) -> Self {
        self.lead_words = Some(words.into());
        self
    }

    /// Its badges (its labels), between its name and its facts. Where the
    /// row is too narrow for them and the name's least, the last give way
    /// first, each left out whole.
    pub fn badges(mut self, badges: impl IntoIterator<Item = crate::Badge>) -> Self {
        self.badges.extend(badges);
        self
    }

    /// What to know about it, at its line's end in the meta size, kept whole.
    pub fn facts(mut self, facts: impl IntoElement) -> Self {
        self.facts = Some(facts.into_any_element());
        self
    }

    /// What a hover over it says, in place of its name whole.
    pub fn tip(mut self, words: impl Into<SharedString>) -> Self {
        self.tip = Some(words.into());
        self
    }

    /// What a press on it runs, or Enter while the keyboard holds it, a
    /// dialog's own Enter included.
    pub fn opens(mut self, press: Press) -> Self {
        self.opens = Some(press);
        self
    }

    /// Its acts: behind a `⋯` named `what` shown while the row is in hand,
    /// and on a right-click, one list for both. None, no `⋯` and no menu.
    pub fn acts(mut self, what: &'static str, acts: Rc<[RowAct]>) -> Self {
        if !acts.is_empty() {
            self.acts = Some((what, acts));
        }
        self
    }
}

impl RenderOnce for LeadRow {
    #[expect(
        clippy::disallowed_methods,
        reason = "the whole row is the press, which no button draws; this builder gives it the pointer"
    )]
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let LeadRow {
            name,
            focus,
            title,
            lead,
            lead_words,
            badges,
            facts,
            tip,
            opens,
            acts,
        } = self;
        let ring = cx.theme().ring;
        let group: SharedString = format!("{name}-row").into();
        let marked = |part: &'static str| {
            let name = name.clone();
            move || format!("{name}-{part}")
        };
        let lead = lead.or_else(|| {
            lead_words.map(|words| {
                div()
                    .w(crate::tokens::ROW_LEAD_W)
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(crate::meta_ink(cx))
                    .child(words)
                    .into_any_element()
            })
        });
        let title_words = title.clone();
        let title = div()
            .debug_selector(marked("title"))
            .flex_1()
            .min_w(TITLE_LEAST)
            .truncate()
            .child(title);
        // Once the name is down to its least, the badges give way: they
        // shrink all but whole before the facts do, and each one the strip
        // cannot hold whole is left out of the frame.
        let badges = (!badges.is_empty()).then(|| {
            let strip = crate::whole::StripBounds::default();
            div()
                .debug_selector(marked("badges"))
                .relative()
                .flex_shrink(GIVES_FIRST * GIVES_FIRST)
                .min_w_0()
                .overflow_hidden()
                .h_flex()
                .gap_1()
                .child(crate::whole::strip_bounds(strip.clone()))
                .children(
                    badges
                        .into_iter()
                        .map(|badge| crate::whole::whole_still(strip.clone(), badge)),
                )
        });
        // The facts keep their whole width or go whole: they give way after
        // the badges, the name keeping its least.
        let facts = facts.map(|facts| {
            let strip = crate::whole::StripBounds::default();
            div()
                .relative()
                .flex_shrink(GIVES_FIRST)
                .min_w_0()
                .overflow_hidden()
                .h_flex()
                .child(crate::whole::strip_bounds(strip.clone()))
                .child(crate::whole::whole_still(
                    strip,
                    div()
                        .debug_selector(marked("facts"))
                        .h_flex()
                        .gap_1()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(facts),
                ))
        });
        let menu = acts.as_ref().map(|(_, acts)| acts.clone());
        let slot = acts.map(|(what, acts)| {
            // The press on ⋯ stays its own, or it also opens the row.
            div()
                .debug_selector(marked("slot"))
                .flex_none()
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    hover_slot(
                        group.clone(),
                        false,
                        row_more(format!("{name}-more"), what, acts, cx),
                    )
                    .focus(&focus),
                )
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
            .h_flex()
            .items_center()
            .gap_2()
            .w_full()
            .children(lead.map(|lead| div().flex_none().child(lead)))
            .child(title)
            .children(badges)
            .children(facts)
            .children(slot)
            .tooltip(crate::wrapping_tip(hover_words(tip, &title_words)))
            .when_some(opens, |row, open| {
                let on_enter = open.clone();
                row.cursor_pointer()
                    .on_click(move |event, window, cx| open(event, window, cx))
                    .on_dialog_confirm(move |window, cx| {
                        on_enter(&gpui::ClickEvent::default(), window, cx)
                    })
            });
        match menu {
            Some(acts) => crate::ContextMenu::context_menu(surface, move |menu, _, _| {
                row_menu_items(menu, &acts)
            }),
            None => surface.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests;
