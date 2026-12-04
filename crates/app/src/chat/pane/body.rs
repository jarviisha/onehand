use super::{
    BLOCK_GAP, COMPOSER_COLUMN, COMPOSER_MIN_H, COMPOSER_REST, ChatPane, LIST_HEAD, NARROW_PANEL,
    OverlayRoom, SMOKE, waits_alone,
};
use crate::chat::composer::Composer;
use crate::chat::session::ChatSession;
use crate::chat::transcript::{self};
use crate::chat::viewport::{self};
use crate::controls::Named as _;
use crate::controls::Quiet as _;
use crate::controls::Short as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, IntoElement, ListState, ParentElement, SharedString, Styled, Window, div,
    list, px,
};
use onehand_core::chat::{Link, TranscriptItemId};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::ShortIcon as _;

impl ChatPane {
    /// The blocking cards the agent is parked on, drawn just above the composer.
    ///
    /// Pinned rather than left in the transcript because the transcript scrolls
    /// and this does not: a permission that arrived four screens ago is still
    /// the only reason nothing is happening, and hunting for it is not a thing
    /// to ask of someone who is waiting. Once answered the card leaves here and
    /// takes its place in the transcript, where it reads as a record of what
    /// was decided rather than as a control.
    ///
    /// The transcript is what leaves it out — see the projection — so the card
    /// is never drawn twice.
    pub(super) fn pinned(
        &self,
        session: &Entity<ChatSession>,
        // A pinned card rests on the composer rather than inside the list, but
        // what it must not outgrow is the same panel.
        well: Option<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Pinned {
        let composer_idle = composer_idle(&self.composer, window, cx);
        let cards = Self::cards(session, well, composer_idle, window, cx);
        // Over the blocking cards, or directly over the composer when none
        // waits: a card rests on the composer with its foot tucked under it,
        // so nothing can stand between the two.
        let mut lines: Vec<gpui::AnyElement> = Vec::new();
        lines.extend(self.connecting_strip(cx).map(IntoElement::into_any_element));
        lines.extend(self.queued_strip(cx).map(IntoElement::into_any_element));
        // Last, nearest the composer it belongs to: what is staged waits
        // outside the composer rather than inside it, where every file added
        // or taken off moved the field being typed in.
        lines.extend(self.composer.update(cx, |composer, cx| composer.tray(cx)));
        // **One surface for all of it, on the card's own fill and lift.** Bare,
        // these lines floated over the transcript, and a conversation scrolled
        // behind them ran its words straight through theirs.
        let mut pinned: Vec<gpui::AnyElement> = Vec::new();
        pinned.extend((!lines.is_empty()).then(|| {
            div()
                .v_flex()
                .gap_2()
                .w_full()
                // The card's inset, so the words here start on the edge the
                // field's do.
                .p_1p5()
                .bg(crate::theme::raised(cx))
                .border_1()
                .border_color(cx.palette().input)
                .shadow(crate::theme::composer_lift(cx))
                .rounded(cx.palette().radius_lg)
                .children(lines)
                .into_any_element()
        }));
        let tucked = cards.is_some();
        pinned.extend(cards);
        Pinned {
            stack: pinned,
            tucked,
        }
    }

    /// The oldest permission or question session `session` waits on, under
    /// the slivers of those waiting behind it. `composer_idle` is whether the
    /// composer under them is focused and empty, so Enter may answer the card.
    pub(super) fn cards(
        session: &Entity<ChatSession>,
        well: Option<gpui::Pixels>,
        composer_idle: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<gpui::AnyElement> {
        // A question's free-text box needs a window to be built and the session
        // never has one, so the card's own way to the screen is where it is
        // made. Before the cards are read, since the box is one of them.
        session.update(cx, |s, cx| {
            s.sync_ask_inputs(window, cx);
            s.sync_perm_focus(composer_idle, window, cx);
        });
        let chat = &session.read(cx).chat();
        let permissions = chat.pending_permissions();
        let asks = chat.pending_asks();
        // Two lists merged back into transcript order: the agent can park on a
        // permission and a question at once, and the order they were asked in
        // is the only order that makes sense of them.
        let waiting = (permissions.len() + asks.len()).saturating_sub(1);
        // **One card at a time, the oldest.** Each one stacked over the last
        // took the conversation's whole height by the third, and every one
        // offered Enter while only the focused one would take it. The next
        // takes the same place once this one is answered; the ones behind it
        // peek over its top edge, and its head says how many.
        let ask = |(idx, a): (usize, _)| {
            transcript::ask(session, a, TranscriptItemId::Live(idx), waiting, cx).into_any_element()
        };
        let card = match (permissions.first(), asks.first()) {
            (Some(&(p, _)), Some(&first)) if first.0 < p => ask(first),
            (Some(&(idx, p)), _) => {
                transcript::permission(session, p, TranscriptItemId::Live(idx), well, waiting, cx)
                    .into_any_element()
            }
            (None, Some(&first)) => ask(first),
            (None, None) => return None,
        };
        // One column with no gap of its own, so the slivers sit on the card
        // they stand behind rather than floating apart in whatever gap the
        // caller keeps between its rows.
        Some(
            div()
                .v_flex()
                .w_full()
                .children((0..peeks(waiting)).rev().map(|depth| peek(depth + 1, cx)))
                .child(card)
                .into_any_element(),
        )
    }

    /// Shown while the adapter is still coming up.
    ///
    /// **A resumed conversation is on screen before it is live.** The archive
    /// is adopted the moment one is picked, deliberately -- blanking the pane
    /// for the seconds an adapter takes to spawn would be worse. But that
    /// leaves a transcript, a header and a composer that all look ready while
    /// nothing can be sent yet, and the only thing that said so was a Send
    /// button that refused once pressed.
    ///
    /// Over the composer rather than in the transcript, because it is a fact
    /// about the *session* and not a thing the conversation said -- and because
    /// this is the corner the user is looking at when they go to type.
    ///
    /// Only a **re**connect ever sees this. A conversation coming up for the
    /// first time draws nothing but the wait, so there is no composer for a
    /// strip to sit over; what is left here is the case where the transcript
    /// stays -- a restart, or an adapter respawned after it died.
    fn connecting_strip(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let chat = self.active_chat(cx)?;
        if chat.link != Link::Connecting {
            return None;
        }
        let status = SharedString::from(chat.activity_status()?);
        // A line and not a card: no edge and no fill of its own, on the
        // surface the queue and the staged files share.
        Some(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .text_size(crate::tokens::CHROME_TEXT)
                .text_color(cx.palette().muted_foreground)
                .child(onehand_ui::spinner().beside_chrome())
                .child(div().flex_1().min_w_0().truncate().child(status))
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(cx.palette().muted_foreground)
                        .child("Send waits until it is up"),
                ),
        )
    }

    /// What is waiting for this turn to end, and the ways to take it back.
    ///
    /// A prompt that left the composer and is not in the transcript is a prompt
    /// nothing on screen accounts for -- which is indistinguishable from one
    /// the app dropped. *Edit* puts it back in the field, in front of whatever
    /// is being written now; the cross takes it off the queue.
    fn queued_strip(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let queued = self.active_chat(cx)?.queued.as_ref()?;
        let line = SharedString::from(onehand_core::chat::first_line_trunc(&queued.text, 80));
        let count = queued.attachments.len();
        let muted = cx.palette().muted_foreground;
        Some(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .text_size(crate::tokens::CHROME_TEXT)
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child("Queued"),
                )
                .child(div().flex_1().min_w_0().truncate().child(line))
                .children((count > 0).then(|| {
                    div()
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(match count {
                            1 => "1 attachment".to_string(),
                            n => format!("{n} attachments"),
                        })
                }))
                .child(
                    crate::controls::action("edit-queued")
                        .quiet(cx)
                        .short()
                        .label("Edit")
                        .tooltip("Put it back in the composer")
                        .on_click(cx.listener(|pane: &mut Self, _, window, cx| {
                            pane.unqueue(window, cx);
                        })),
                )
                .child(
                    crate::controls::action("drop-queued")
                        .quiet_icon(false, cx)
                        .short_icon()
                        .icon(onehand_ui::glyph(Icon::Close))
                        .named("Remove from the queue")
                        .on_click(cx.listener(|pane: &mut Self, _, _, cx| {
                            if let Some(session) = pane.session() {
                                session.update(cx, |session, cx| {
                                    session.drive(cx, |chat, _| (chat.unqueue(), Vec::new()))
                                });
                            }
                        })),
                ),
        )
    }
}

/// What `pinned` stacks over the composer, and whether a waiting card is
/// among it, its foot to run under the composer.
pub(super) struct Pinned {
    pub(super) stack: Vec<gpui::AnyElement>,
    pub(super) tucked: bool,
}

/// How far in from the card each sliver behind it stands, as a share of the
/// stack's gutter per place.
const PEEK_INSET: f32 = 0.75;

/// The sliver of a card waiting `depth` places behind the one shown: its top
/// edge only, on the cards' own fill and inset a share of the gutter per
/// place, so the stack reads as cards behind cards.
fn peek(depth: usize, cx: &App) -> gpui::AnyElement {
    let theme = cx.palette();
    div()
        .h(PEEK_H)
        .mx(gpui::rems(STACK_GUTTER.0 * PEEK_INSET * depth as f32))
        .bg(crate::theme::raised(cx))
        .border_1()
        .border_b_0()
        .border_color(theme.border)
        .rounded_t(theme.radius_lg)
        .into_any_element()
}

/// How tall the sliver of a waiting card behind the shown one stands.
pub(super) const PEEK_H: gpui::Rems = gpui::rems(0.5);

/// How many cards peek behind the one shown when `waiting` more wait: one
/// sliver each, never more than two, so the stack says "more" without growing.
pub(super) fn peeks(waiting: usize) -> usize {
    waiting.min(2)
}

/// Whether `composer` is focused with nothing being put together in it: no
/// words and no staged files, since a prompt of a pasted screenshot alone is
/// one whose Enter must still send it rather than answer a card.
pub(super) fn composer_idle(composer: &Entity<Composer>, window: &Window, cx: &App) -> bool {
    let composer = composer.read(cx);
    composer.state.focus_handle(cx).is_focused(window)
        && composer.text(cx).is_empty()
        && composer.attachments.is_empty()
}

impl ChatPane {
    pub(super) fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        // Cleared here and set only on the one path that mounts a composer, so
        // every early return below leaves it false without having to say so.
        self.composer_drawn = false;
        // Opening and the connect after it are one wait in one place, so the
        // line never shows for a wait that ends at once and never blinks out
        // between the two. Asked on every path the pane is drawn by, so a
        // wait that showed is known to have ended when the pane shows
        // something else.
        let wait_key = SharedString::from(format!("{}-pane-wait", cx.entity_id()));
        let not_waiting = |cx: &App| {
            onehand_ui::wait::said(wait_key.clone(), None, cx);
        };
        if let Some(page) = &self.page {
            not_waiting(cx);
            return self.view_page(page.view.clone(), cx);
        }
        // A session choosing which conversation to resume has no transcript and
        // no composer yet: nothing is connected until the choice is made.
        if let Some(uid) = self.active.filter(|uid| self.is_choosing(*uid)) {
            not_waiting(cx);
            return self.resume_picker(uid, cx).into_any_element();
        }
        // Opening is a wait, not an absence: the scan for past conversations is
        // running, or a restart has just dropped one adapter and is a line away
        // from spawning the next. The hint for "no session here" told the user
        // to start one they had already started.
        if self.active.is_some_and(|uid| self.is_opening(uid)) {
            let said = onehand_ui::wait::said(wait_key, Some("Opening the session…".into()), cx);
            return waiting_hint(said, cx).into_any_element();
        }
        let Some(session) = self.session() else {
            not_waiting(cx);
            return self.project_home(window, cx);
        };
        // Copied out rather than borrowed, so recording the connect and drawing
        // the header below are not held up by a borrow of the conversation.
        let Some((link, status)) = self
            .active_chat(cx)
            .map(|chat| (chat.link, chat.activity_status()))
        else {
            not_waiting(cx);
            return self.project_home(window, cx);
        };
        // Set the first time an adapter is actually up and never unset: it is
        // what tells a first connect from a reconnect.
        let parked_on_pane = self.focus_handle.is_focused(window);
        if link == Link::Connected
            && let Some(conv) = self.active_conversation_mut()
        {
            if super::caret_to_composer(link, conv.was_live, parked_on_pane) {
                cx.defer_in(window, |pane, window, cx| pane.focus_composer(window, cx));
            }
            conv.was_live = true;
        }
        // A first connect draws nothing but the wait.
        //
        // A resumed conversation is adopted from its archive the moment it is
        // picked, so otherwise the whole of it is on screen -- transcript,
        // header, composer -- seconds before a word can be sent to it, with
        // nothing but a refused Send to say so. A *re*connect is the opposite
        // case, which is what the flag is for: on a restart the conversation is
        // already being read, and taking it away for the seconds a spawn costs
        // reads as data loss.
        //
        // The header stays. It names the conversation being opened, and a pane
        // that drops its own chrome while it waits reads as one that lost it.
        if waits_alone(
            link,
            self.active_conversation().is_some_and(|conv| conv.was_live),
        ) {
            let words = status.unwrap_or_else(|| "Connecting…".to_string());
            let said = onehand_ui::wait::said(wait_key, Some(words.into()), cx);
            return div()
                .size_full()
                .v_flex()
                .child(self.header(cx))
                .child(waiting_hint(said, cx))
                .into_any_element();
        }
        // The wait is over, but a line that showed stands its least time
        // before the conversation takes its place.
        let said = onehand_ui::wait::said(wait_key, None, cx);
        if said != onehand_ui::wait::Said::Done {
            return div()
                .size_full()
                .v_flex()
                .child(self.header(cx))
                .child(waiting_hint(said, cx))
                .into_any_element();
        }
        let Some(chat) = self.active_chat(cx) else {
            return self.project_home(window, cx);
        };

        // Asked of the conversation, on the composer's current contents, so
        // Send can refuse out loud instead of swallowing the press. Computed
        // here because this is the last point both are borrowed at once.
        let items = chat.history.len() + chat.items.len();
        let blocked = {
            let composer = self.composer.read(cx);
            // An offloaded project's prompt waits on its code going up.
            crate::offload::sending(cx, &chat.root)
                .map(onehand_core::chat::SubmitBlock::Waiting)
                .or_else(|| chat.submit_blocker(&composer.text(cx), &composer.attachments))
        };
        // Measured last frame. Read once, and turned into one number, because
        // it is the line three separate things rest on -- the last row of the
        // transcript, the jump-to-the-latest pill, and the point a question
        // held at the top of the panel stops being held -- and two of them read
        // a frame apart is the pill floating off the conversation's floor.
        let measure = self.composer_h.clone();
        let measured = self.composer_h.get();
        let minimum = COMPOSER_MIN_H.to_pixels(window.rem_size());
        let overlay_h = if measured > minimum {
            measured
        } else {
            minimum
        };
        let floor = overlay_h + COMPOSER_REST.to_pixels(window.rem_size());
        // The two edges a newly asked question is held between: the list's own
        // top padding below, which is where it comes to rest, and the composer
        // above whatever is left of the panel.
        let room = viewport::TopRoom {
            head: LIST_HEAD.to_pixels(window.rem_size()),
            floor,
        };

        // History and live items are two collections, and a fold or a
        // permission answer has to reach the right one -- hence the typed id
        // rather than a render position.
        let Some(list_state) = self.reproject(room, cx) else {
            return self.project_home(window, cx);
        };
        // Asked after the layout, because holding a question at the top is what
        // decides both: the room under the last run, and whether being parked
        // above the tail is news worth a control to undo. It is not -- the
        // reader did not scroll anywhere, the transcript came to them, and the
        // answer they are waiting for is arriving in the space below.
        let holding = self
            .active_conversation()
            .is_some_and(|conv| conv.viewport.holding());
        // **Where the transcript stops being drawn: the composer's own middle.**
        // The overlay is transparent around its surfaces, so a row scrolling
        // under it stayed visible in the strip above the card, at both sides of
        // it and under it -- a line of the conversation cut in two by a box
        // resting on top of it, which reads as the card having been dropped on
        // the text rather than as the text ending. Clipped here it ends behind
        // the card's opaque top half, so nothing is ever seen sliced: the cut
        // itself is under a surface. Half the overlay rather than half the card
        // measured separately, which lands inside that half for every composer
        // taller than its own status row plus its inset -- and the resting
        // composer is four times that.
        let cut = overlay_h / 2.;
        let tail_room = self
            .active_conversation()
            .map_or((floor - cut).max(px(0.)), |conv| {
                conv.viewport.tail_room(floor, cut)
            });
        let this = cx.entity();
        let for_render = session.clone();
        let scrolled_up = away_from_tail(&list_state) && !holding;
        // The clip is already taken off inside `tail_room`, which is the only
        // place that knows whether the number it returned was measured from the
        // clipped viewport or is a constant that never heard of it.
        // And past the cards pinned over the composer, while any show, so
        // the rows under them can be scrolled clear.
        let tail_pad = viewport::paintable_pad(
            tail_room + self.cards_h.get(),
            list_state.viewport_bounds().size.height,
            LIST_HEAD.to_pixels(window.rem_size()),
        );
        // How much room a composer popup has to open into: the well, less what
        // the composer and its rest already stand in.
        //
        // **The list's own viewport is the measurement**, because the list is
        // inside that well -- so the number is there for the asking and a second
        // canvas measuring the same box would be a second answer to keep in
        // step. It is last frame's, which is the frame the popup was opened
        // from. The clip is added back because the popup opens into the *well*
        // and the well is what the list stops short of.
        let popup_room = crate::chat::composer::popup_room(
            list_state.viewport_bounds().size.height + cut,
            floor,
            window.rem_size(),
        );
        // What a block inside the conversation bounds itself against, read here
        // and handed down rather than asked for where it is used.
        //
        // **This is the last moment it can be asked.** The list borrows its own
        // state mutably for as long as it is building rows, so a row reaching
        // back to ask how tall the viewport is panics -- and it is the rows of
        // *this* list that want the answer. Read before the list starts, one
        // value serves every row and the pinned cards above them alike.
        let well = (list_state.viewport_bounds().size.height > px(0.))
            .then(|| list_state.viewport_bounds().size.height);
        // Read off the same frame and for the same reason: how wide the panel
        // is decides what a block may spend on margins and on columns that are
        // not the one thing it has to say. A width of zero is the frame before
        // the list has measured itself, which is not a narrow panel.
        let list_w = list_state.viewport_bounds().size.width;
        let narrow = list_w > px(0.) && list_w < NARROW_PANEL.to_pixels(window.rem_size());
        let room = transcript::Room::new(well, narrow);
        // The stack's own width, the panel less the overlay's gutters and
        // capped at its column, is what the strip under the card splits by.
        let rem = window.rem_size();
        let stack_w =
            (list_w - STACK_GUTTER.to_pixels(rem) * 2.).min(COMPOSER_COLUMN.to_pixels(rem));
        let narrow_strip =
            list_w > px(0.) && stack_w < crate::chat::composer::COMPOSER_SPLIT.to_pixels(rem);
        self.composer_drawn = true;
        let overlay = self.overlay(
            &session,
            measure,
            OverlayRoom {
                popup: popup_room,
                well,
                narrow_strip,
                connected: link == Link::Connected,
                greet_offset: super::greeting::offset(
                    list_state.viewport_bounds().size.height + cut,
                    overlay_h,
                ),
                items,
            },
            blocked,
            window,
            cx,
        );

        // After the overlay is built, which borrows the pane, and drawn under
        // it, so a popup from the composer is never covered.
        let float = self.subagent_float(&session, list_w, room.clone(), window, cx);

        div()
            .size_full()
            .v_flex()
            .child(self.header(cx))
            .children(self.workflow_strip(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        // The list runs to the well's top edge, so it clips
                        // exactly at the header's rule rather than at an inset
                        // below it -- a band of blank surface above a line of
                        // text sliced in half reads as a rendering fault, not
                        // as a margin. At the bottom it stops at the cut, and
                        // that edge is under the composer where no slice shows.
                        // Its breathing room is *inside* the scroll: padding on
                        // the list is part of what scrolls, which is how the
                        // transcript comes to rest above the composer rather
                        // than merely disappearing behind it.
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom(cut)
                            .overflow_hidden()
                            .child(
                                list(
                                    list_state.clone(),
                                    move |ix, window: &mut Window, cx: &mut App| {
                                        this.read(cx).run_element(
                                            ix,
                                            &for_render,
                                            room.clone(),
                                            window,
                                            cx,
                                        )
                                    },
                                )
                                .size_full()
                                .pt(LIST_HEAD)
                                .pb(tail_pad),
                            )
                            // On the panel's edge, over the clipped list, so
                            // it ends where the conversation does and never
                            // runs down behind the composer.
                            .child(onehand_ui::scrollbar(&list_state)),
                    )
                    // The transcript dissolving into the surface it is drawn
                    // on, right down to the clip. Between the list and every
                    // control, so what fades is the conversation alone: the
                    // jump pill, the pinned cards and the composer are all
                    // drawn after this and each carries its own opaque
                    // surface. It ends *at the clip* rather than at the top of
                    // the composer, because the composer's card is narrower
                    // than the panel -- a fade stopping at the card's own edge
                    // would leave the strips either side of it showing full
                    // strength text for the height of the card.
                    .child(div().absolute().bottom(cut).left_0().right_0().h(SMOKE).bg(
                        gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(cx.palette().background.alpha(0.), 0.),
                            // Solid a little before the end, so the last of
                            // the text is gone by the time the clip takes
                            // it rather than exactly as it does.
                            gpui::linear_color_stop(cx.palette().background, 0.9),
                        ),
                    ))
                    // Over the transcript rather than in a row of its own: a
                    // control that appears and disappears cannot own layout, or
                    // the whole conversation shifts by its height every time the
                    // reader scrolls up and back down.
                    .when(scrolled_up, |well| {
                        well.child(
                            div()
                                .absolute()
                                // **Measured from the composer's own top edge,
                                // not from where the transcript comes to rest.**
                                // It was placed against that resting line, which
                                // is deliberately the widest space in the
                                // conversation -- so the control floated most of
                                // an inch clear of the thing it belongs beside.
                                // Held off by a block's gap and no more: two
                                // floating surfaces touching read as one surface
                                // with a notch taken out of it.
                                .bottom(overlay_h + BLOCK_GAP.to_pixels(window.rem_size()))
                                .left_0()
                                .right_0()
                                .h_flex()
                                .justify_center()
                                .child(
                                    // The floating control's lift, on an opaque
                                    // raised surface, so transcript text
                                    // scrolling beneath cannot show through
                                    // its corners.
                                    div()
                                        .rounded(cx.palette().radius)
                                        .bg(cx.palette().popover.alpha(1.))
                                        .shadow(crate::tokens::lift(cx))
                                        .child(
                                            // **The arrow alone**, a quiet
                                            // control at a strip's size: the
                                            // surface under it is what floats,
                                            // and what it means is in the
                                            // tooltip.
                                            crate::controls::action("to-bottom")
                                                .quiet_icon(false, cx)
                                                .short_icon()
                                                .rounded(cx.palette().radius)
                                                .icon(onehand_ui::glyph(Icon::ChevronDown))
                                                .named("Jump to the latest activity")
                                                .on_click(cx.listener(
                                                    |pane: &mut Self, _, _, cx| {
                                                        pane.jump_to_latest(cx);
                                                    },
                                                )),
                                        ),
                                ),
                        )
                    })
                    .children(float)
                    .child(overlay),
            )
            .into_any_element()
    }
}

/// The inset the overlay holds the composer stack off each side of the panel
/// by, read by the strip's split as well.
pub(super) const STACK_GUTTER: gpui::Rems = gpui::rems(1.);

/// Shown while no session is on screen.
///
/// Named by the project it would start in. "Pick a session in the rail" was a
/// wrong instruction in the state it appeared in most: a project with no
/// sessions has none to pick, which is what every freshly added project looks
/// like, so the window's centre was telling the user to do something the rail
/// gave them no way to do.
///
/// Held unseen in its place while its wait has not run long enough to say
/// so.
fn waiting_hint(said: onehand_ui::wait::Said, cx: &App) -> impl IntoElement + use<> {
    let (what, shows) = match said {
        onehand_ui::wait::Said::Shows(what) => (what, true),
        _ => (SharedString::default(), false),
    };
    div()
        .size_full()
        .flex_1()
        .min_h_0()
        .h_flex()
        .justify_center()
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .text_size(crate::tokens::CHROME_TEXT)
                .text_color(crate::theme::meta_ink(cx))
                .when(!shows, |line| line.invisible())
                .child(onehand_ui::spinner().beside_meta())
                .child(what),
        )
}

/// Whether the reader is parked above the conversation's tail.
///
/// **Not `is_scrolled_to_end`**, which is the obvious answer and the wrong one:
/// it needs the height of every run, and a list that measures rows lazily has
/// no reason to know most of them. On any transcript long enough for the
/// question to matter it returned "don't know", which read as "not scrolled
/// away" — so the way back to the latest appeared on short conversations and
/// went missing on exactly the long ones it exists for.
///
/// Follow-tail state answers it without measuring anything: the list stops
/// following the moment the reader scrolls up and starts again when they come
/// back down. The second half of the test is for the transcript that fits on
/// screen — a wheel event there stops following without moving anything, and a
/// conversation with no bottom to be away from must not offer a way back to it.
pub(super) fn away_from_tail(list: &ListState) -> bool {
    !list.is_following_tail() && list.logical_scroll_top().item_ix < list.item_count()
}
