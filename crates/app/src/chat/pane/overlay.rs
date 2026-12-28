//! The composer's overlay: the card that floats over the transcript, with
//! whatever is pinned above it and the popups that open from it.

use super::{COMPOSER_COLUMN, ChatPane, OverlayRoom};
use crate::chat::session::ChatSession;
use crate::chat::transcript::{self};
use gpui::prelude::FluentBuilder as _;
use gpui::{Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled, Window, div};
use onehand_ui::Layout;
use onehand_ui::Paint as _;

/// The gap between the overlay's slots: the cards and the composer.
pub(super) const COLUMN_GAP: gpui::Rems = gpui::rems(0.5);

impl ChatPane {
    /// The composer and everything stacked on it, floating over the transcript.
    ///
    /// **A real overlay.** It takes no height out of the conversation, so the
    /// transcript never jumps when the field grows. Only the interactive cards
    /// are opaque; the full-width wrapper stays transparent around the shared
    /// reading column. The measured list padding still lets the final row rest
    /// above the card instead of becoming unreachable behind it.
    ///
    /// The popups belong here for the same reason, but *outside* the box that
    /// is measured: they are transient chrome that may cover the conversation
    /// and must not move it.
    pub(super) fn overlay(
        &mut self,
        session: &Entity<ChatSession>,
        measure: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
        room: OverlayRoom,
        blocked: Option<onehand_core::chat::SubmitBlock>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let super::body::Pinned {
            stack: pinned,
            tucked,
        } = self.pinned(session, room.well, window, cx);
        // A lead's workers and the turn's subagents are a chip each in the
        // composer's row, side by side, since a lead's own turn can hand work
        // to both.
        let helpers: Vec<gpui::AnyElement> = self
            .lead_chip(cx)
            .into_iter()
            .chain(self.subagent_chip(session, cx))
            .collect();
        // **A waiting card's foot runs under the composer**, which is drawn
        // after it and opaque, so the composer reads as laid over the card.
        // The column's gap goes too, or the two would stand apart.
        // Everything that can stand over the composer is known here: the
        // pinned stack holds the reconnect line, the queue, staged files and
        // the cards.
        let greeting = super::greeting::greets(room.connected, room.items, !pinned.is_empty());
        let tuck = tucked.then(|| -gpui::rems(COLUMN_GAP.0 + transcript::TUCK.0));
        let git = self.git.clone();
        let pane = cx.entity();

        div()
            .absolute()
            .bottom(if greeting {
                room.greet_offset
            } else {
                gpui::px(0.)
            })
            .left_0()
            .right_0()
            .v_flex()
            // Greeting, the composer rests at the well's middle, anchored from
            // the foot so a popup grows upward over the heading.
            // A step over the gap the cards keep between themselves: a pinned
            // card and the composer are two objects and the cards in a stack
            // are one, so the seam that has to read as a seam is this one.
            .gap(COLUMN_GAP)
            .w_full()
            .when(greeting, |overlay| {
                overlay.child(
                    div()
                        .w_full()
                        .text_center()
                        .text_xl()
                        .font_weight(crate::tokens::TITLE_WEIGHT)
                        .text_color(cx.palette().foreground)
                        .child(super::greeting::GREETING),
                )
            })
            // Reading the conversation is a way of saying the popup is done
            // with. It hangs off this whole block rather than off the list, so
            // a click on a chip, a row or the field -- every one of which is a
            // click *outside* the list -- still reaches the control it was
            // aimed at.
            .on_mouse_down_out(cx.listener(
                |pane: &mut Self, event: &gpui::MouseDownEvent, _, cx| {
                    // A menu floats on its control, outside this block, so a press
                    // on one of its rows is "outside" too and must not close it.
                    let composer = pane.composer.read(cx);
                    let on_menu = composer
                        .menu_bounds
                        .get()
                        .is_some_and(|bounds| bounds.contains(&event.position));
                    if composer.overlay_open() && !on_menu {
                        pane.composer
                            .update(cx, |composer, cx| composer.close_overlay(cx));
                    }
                },
            ))
            // The popup sits *above* the input, so a long candidate list grows
            // away from the text being typed rather than over it -- and it sits
            // outside the measured box below, which is the whole point.
            //
            // Measured, the transcript's bottom padding would grow by the
            // popup's height the moment one opened and shrink again when it
            // closed, so every `@` typed shoved the conversation up and every
            // completion dropped it back. The popup is transient chrome; it may
            // cover the transcript, but it must not move it.
            // **The popup and the pinned cards share one slot, and the popup
            // is drawn over them.** Stacked in the column instead, the two were
            // additive: a list at its full height plus a permission card
            // carrying a long command plus the composer could outgrow the
            // panel, and since the column is anchored at the bottom and grows
            // up, what ran off the top was the popup — header, first rows and
            // all, unreachable because the list scrolls inside itself. Sharing
            // a slot makes the cost `max` rather than `sum`, so the list keeps
            // its full height and nothing is pushed anywhere.
            //
            // The cards are what is in flow, so the slot is as tall as they
            // are and the transcript's clearance is unchanged. The popup is
            // absolute and anchored to the slot's bottom edge: with no card it
            // sits exactly where it always did, directly above the composer,
            // and with one it covers it and carries on upward.
            //
            // **The popup is the later child on purpose.** Paint order is what
            // puts it over the card rather than under, and it is also what
            // gives it the click: a list of choices opened over a card is the
            // thing being aimed at.
            //
            // What this costs is that a card already on screen is hidden while
            // a popup is open over it. That is the user's own doing — they
            // opened the picker and can see they did. A card that *arrives*
            // while one is open is the case that would be silent, and that is
            // answered at the event instead: parking an ask closes the popup.
            .children(self.composer.update(cx, |composer, cx| {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "a popup floats over the window and fits the room the window leaves it"
                )]
                let window_w = window.viewport_size().width;
                // Less the frame's own room at both sides, which the menu is kept clear of.
                let room_w = window_w - window.client_inset().unwrap_or_default() * 2.;
                composer.anchored_menu(
                    &crate::chat::composer::Lists::Session(session.clone()),
                    room.popup,
                    room_w,
                    window.rem_size(),
                    cx,
                )
            }))
            .children({
                let popup = self
                    .composer
                    .update(cx, |composer, cx| {
                        composer.detached_popup(
                            &crate::chat::composer::Lists::Session(session.clone()),
                            room.popup,
                            window.rem_size(),
                            cx,
                        )
                    })
                    // **What spans the stack**: a completion, the attachments,
                    // and a menu whose control is not on screen. A menu opened
                    // from a control is drawn on that control instead, above.
                    .map(|popup| {
                        div()
                            .w_full()
                            .px(super::body::STACK_GUTTER)
                            // **Lifted off whatever is under it, and only when
                            // something is.** Flush, the popup and a parked
                            // card have the same width, nearly the same
                            // surface and a shared edge, so the two read as one
                            // tall panel. The usual cue for "this is above
                            // that" is a drop shadow, and it is not available
                            // here: over the dark palette's near-black it is
                            // invisible, which is why that palette needs a real
                            // step for a floating control in the first place.
                            // The gap leaves the card's bottom edge and border
                            // showing, and two horizontal edges a few pixels
                            // apart is a stack where one is a panel.
                            //
                            // Left as a rem. Resolved against
                            // `window.rem_size()` it would be the one length in
                            // this stack measured from the *window's* base — and
                            // a panel's zoom overrides the rem base for its own
                            // subtree, so the peek would be the only part of it
                            // that did not grow with the text beside it.
                            .when(!pinned.is_empty(), |popup| {
                                popup.mb(crate::chat::composer::POPUP_STACK_PEEK)
                            })
                            .child(div().w_full().max_w(COMPOSER_COLUMN).mx_auto().child(popup))
                    });
                // **Outside the composer's measured box, and measured on its
                // own.** The transcript's end is given room past the cards as
                // well as past the composer, so the rows they stand over can
                // be scrolled clear of them: without it the last of the
                // conversation sat behind a card with nowhere to scroll it to.
                // A reader at the end sees those rows rise over the card; one
                // scrolled back keeps the place they were reading.
                let cards_h = self.cards_h.clone();
                if pinned.is_empty() && cards_h.replace(gpui::px(0.)) != gpui::px(0.) {
                    let pane = pane.clone();
                    cx.defer(move |cx| pane.update(cx, |_: &mut Self, cx| cx.notify()));
                }
                let cards = (!pinned.is_empty()).then(|| {
                    div()
                        .relative()
                        .child({
                            let pane = pane.clone();
                            gpui::canvas(
                                move |bounds, _, cx| {
                                    let height = bounds.size.height;
                                    if cards_h.replace(height) != height {
                                        // Measured in prepaint: told on the
                                        // next turn, never from inside it.
                                        cx.defer(move |cx| {
                                            pane.update(cx, |_: &mut Self, cx| cx.notify())
                                        });
                                    }
                                },
                                |_, _: (), _, _| {},
                            )
                            .absolute()
                            .size_full()
                        })
                        .w_full()
                        .px(super::body::STACK_GUTTER)
                        // **A card covering the conversation must not move it.**
                        // The same leak the popup above has: gpui's handler for
                        // a scrolling box adjusts its own offset and never
                        // claims the event, so a wheel over a parked card went
                        // on to the transcript underneath and scrolled the very
                        // rows the card is sitting on top of. Claimed on the
                        // wrapper, so the card's own wells still take what they
                        // can use first — bubble order runs the deeper listener
                        // before this one.
                        //
                        // The composer is deliberately not given this. It is
                        // the one surface down here the transcript *clears*
                        // rather than hides behind, so there is nothing under
                        // it being moved out of sight.
                        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .v_flex()
                                // The same gap the composer keeps from the cards,
                                // so the whole stack reads as one rhythm.
                                .gap_2()
                                .w_full()
                                .max_w(COMPOSER_COLUMN)
                                .mx_auto()
                                // The composer's column, because while a card is
                                // pinned it is part of that stack: these boxes sit
                                // directly on the card, share its surface and its
                                // radius, and are read as one object with it. A card
                                // an inch wider than the box it rests on reads as
                                // two panels that failed to line up.
                                //
                                // **Width follows where a card is, not what it is.**
                                // Answered, it is drawn in the transcript and takes
                                // the transcript's column like every block around
                                // it. That was already half true -- a transcript row
                                // is inset inside the reading column while a pinned
                                // card was not -- so the rule that said the two must
                                // match was describing something the layout had
                                // never quite done.
                                //
                                // The text size is still the transcript's, which is
                                // the part that does have to hold: a question
                                // re-read in the history has to be the same words at
                                // the same weight as the question that stopped
                                // everything.
                                .text_size(transcript::TEXT)
                                .children(pinned),
                        )
                });
                // Nothing at all rather than an empty box, so the column's own
                // gap is not spent on a slot with no height and the composer
                // does not drift down whenever neither is showing.
                // **The popup is the one in flow and the card is the one taken
                // out of it**, which is the opposite of the obvious way round
                // and the only way round that works.
                //
                // Absolute, the popup contributed no height, so this block's
                // own bounds ended below it — and the handler that closes a
                // popup when the mouse goes down *outside* this block compares
                // against exactly those bounds, in the capture phase. Every
                // click on a row was therefore a click outside, and the list
                // closed before the press could reach it: the keyboard picked
                // rows and the mouse could not.
                //
                // In flow the popup sets the height and the card hangs off the
                // bottom of it, behind it, which is where it was drawn anyway.
                // The card is the later thing to lose its height, and it can
                // afford to: nothing measures a parked card by design.
                // The tuck moves the cards alone: an open popup keeps its gap
                // and its peek over them, clear of the composer.
                match (popup, cards) {
                    (Some(popup), Some(cards)) => Some(
                        div()
                            .relative()
                            .w_full()
                            .child(
                                div()
                                    .absolute()
                                    .map(|cards| match tuck {
                                        Some(tuck) => cards.bottom(tuck),
                                        None => cards.bottom_0(),
                                    })
                                    .left_0()
                                    .right_0()
                                    .child(cards),
                            )
                            .child(popup),
                    ),
                    (Some(popup), None) => Some(div().w_full().child(popup)),
                    (None, Some(cards)) => Some(
                        div()
                            .w_full()
                            .when_some(tuck, |slot, tuck| slot.mb(tuck))
                            .child(cards),
                    ),
                    (None, None) => None,
                }
            })
            .child(
                // What the transcript has to clear: the pinned cards and the
                // composer, and the transparent space under them.
                div()
                    .relative()
                    .w_full()
                    // Measures this whole box, padding included, which is why
                    // the padding sits on the child rather than here: an
                    // absolutely positioned `size_full` resolves against the
                    // padding box, so a padded parent would report itself short
                    // by exactly the margin the transcript most needs to clear.
                    .debug_selector(|| "composer".into())
                    .child(
                        gpui::canvas(
                            move |bounds, _, cx| {
                                let height = bounds.size.height;
                                if measure.replace(height) != height {
                                    // Prepaint has finished rendering the
                                    // entity, so defer the notification instead
                                    // of updating it re-entrantly from its own
                                    // element tree.
                                    cx.defer(move |cx| {
                                        pane.update(cx, |_: &mut Self, cx| cx.notify());
                                    });
                                }
                            },
                            |_, _: (), _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .v_flex()
                            .w_full()
                            .px(super::body::STACK_GUTTER)
                            // Transparent spacing around the cards is what makes
                            // this read as an overlay rather than a footer. The
                            // transcript keeps painting through it; only the
                            // surfaces below cover what sits directly behind
                            // them.
                            .pb_3()
                            .child(
                                div()
                                    .v_flex()
                                    .w_full()
                                    .max_w(COMPOSER_COLUMN)
                                    .mx_auto()
                                    .child({
                                        // A run waiting at an approval holds the
                                        // view's one primary, so Send steps down.
                                        let waits = self
                                            .active
                                            .and_then(|uid| crate::task::shown(uid, cx))
                                            .is_some_and(|shown| shown.review.is_some());
                                        self.composer.update(cx, |composer, cx| {
                                            composer.card(session, blocked, waits, helpers, cx)
                                        })
                                    })
                                    // Under the card and inside the measured
                                    // box, so the transcript ends above the
                                    // strip rather than behind it: the height
                                    // the conversation clears is whatever this
                                    // whole overlay comes to, and the strip
                                    // appears and disappears with the project.
                                    .children(self.composer.update(cx, |composer, cx| {
                                        composer.status_row(session, git, room.narrow_strip, cx)
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
