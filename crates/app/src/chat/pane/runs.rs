use super::{BLOCK_GAP, COMPACT_GAP, ChatPane, SIDE_MARGIN, SIDE_MARGIN_NARROW};
use crate::chat::session::ChatSession;
use crate::chat::transcript;
use crate::chat::viewport::{self, RunKind};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, InteractiveElement as _, IntoElement, ListState, ParentElement, Rems,
    Styled, Window, div, relative, rems,
};
use onehand_core::chat::{ChatItem, Link, TranscriptItemId, TurnActivity};
use onehand_ui::Layout;

impl ChatPane {
    /// How long the turn `chat` runs has taken, for the session on screen.
    fn turn_secs(&self, chat: &onehand_core::chat::Chat) -> Option<u64> {
        (self.active == Some(chat.uid) && chat.busy)
            .then(|| self.turn_began.map_or(0, |began| began.elapsed().as_secs()))
    }

    /// The line under a live turn: its clock, how many steps run, and what
    /// the agent says it is doing where it says so.
    ///
    /// **No mark, and no step named.** What runs is told by its own row a few
    /// lines up, shimmering; said again here it was the same command twice
    /// under two turning marks. In the ink of the fold lines above it, which
    /// is enough for a clock.
    fn working_strip(&self, session: &Entity<ChatSession>, cx: &App) -> gpui::AnyElement {
        use onehand_ui::Paint as _;
        let chat = &session.read(cx).chat();
        let running = chat
            .items
            .iter()
            .filter(|item| matches!(item, ChatItem::Tool(tool) if tool.call.status.is_running()))
            .count();
        let activity = chat.turn_activity();
        let status = activity.and_then(|activity| activity.words(&chat.agent));
        let waiting = activity.is_some_and(TurnActivity::waits_on_person);
        // The clock is kept for the session on screen; a worker's turn shows
        // its words without one.
        let elapsed = self.turn_secs(chat);

        // **Only what is actually there.** A separator standing between a thing
        // and nothing is punctuation for a clause that was never written.
        let mut parts: Vec<gpui::AnyElement> = Vec::new();
        if let Some(elapsed) = elapsed {
            parts.push(
                // In the machine face, so its digits keep their width as it
                // counts and nothing after it moves.
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .font_family(cx.palette().mono_font_family.clone())
                    .child(onehand_core::duration(elapsed))
                    .into_any_element(),
            );
        }
        if running > 0 {
            parts.push(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(format!("{running} running"))
                    .into_any_element(),
            );
        }
        if let Some(status) = status {
            // The one part that gives way. Alive while the agent works;
            // waiting on the person, said in the ink that asks for them and
            // still, since nothing moves until they answer.
            parts.push(match waiting {
                true => div()
                    .min_w_0()
                    .truncate()
                    .text_color(crate::theme::status_ink(cx).warning)
                    .child(status)
                    .into_any_element(),
                false => transcript::working_text(
                    ("turn-status", chat.uid),
                    transcript::WorkingLine::words(status),
                    cx,
                ),
            });
        }

        // A turn of a session that is not the one on screen has no clock, and
        // while it thinks nothing else to say: a word, so the line is never
        // an empty one.
        if parts.is_empty() {
            parts.push(transcript::working_text(
                ("turn-working", chat.uid),
                transcript::WorkingLine::words("Working…"),
                cx,
            ));
        }

        let mut row = div()
            .h_flex()
            .items_center()
            .gap_2()
            .text_size(transcript::TEXT_SM)
            .text_color(cx.palette().muted_foreground)
            // In the slot a row's arrow stands in, so the clock begins on the
            // axis the rows above it read on: a mark for what the turn is
            // doing, which never turns.
            .child(
                div()
                    .w_3()
                    .flex_none()
                    .children(activity.map(|activity| activity_mark(activity, cx))),
            );
        for (n, part) in parts.into_iter().enumerate() {
            if n > 0 {
                row = row.child(div().flex_none().child("·"));
            }
            row = row.child(part);
        }
        row.into_any_element()
    }

    /// Notice a turn starting and ending, and keep its clock true.
    ///
    /// **Stamped here because the model does not carry it.** A turn's start is
    /// `pub(crate)` in core, and the status line is not a good enough reason to
    /// widen it -- so the pane notices `busy` going up and reads its own clock.
    /// What that costs is an approximation: a session switched away from and
    /// back, or an app restarted mid-turn, starts counting again from zero.
    pub(super) fn track_turn(&mut self, window: &Window, cx: &mut Context<Self>) {
        let live = self
            .active_chat(cx)
            .is_some_and(|chat| chat.busy && chat.link != Link::Connecting);
        if !live {
            // The clock is the turn's, so it goes with it.
            self.turn_began = None;
            self.ticker = None;
            return;
        }
        self.turn_began.get_or_insert_with(std::time::Instant::now);
        self.start_ticker(window, cx);
    }

    /// Wake once a second while a turn is live, and not otherwise.
    ///
    /// **Not a frame timer**, which is what a clock drawn from the render pass
    /// would become: this asks for a redraw at the rate the thing it draws
    /// actually changes. It stands down while the window is not the one in
    /// front of the user -- the seconds keep passing either way, and the count
    /// is read off a start instant rather than accumulated, so coming back to
    /// the window shows the right number rather than the number of ticks that
    /// were drawn.
    fn start_ticker(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.ticker.is_some() || !window.is_window_active() {
            return;
        }
        self.ticker = Some(cx.spawn(async move |pane, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let live = pane.update(cx, |pane: &mut Self, cx| {
                    let live = pane.turn_began.is_some();
                    if live {
                        cx.notify();
                    }
                    live
                });
                if !matches!(live, Ok(true)) {
                    break;
                }
            }
        }));
    }

    pub(super) fn busy(&self, cx: &App) -> bool {
        self.active_chat(cx).is_some_and(|chat| chat.busy)
    }

    /// Rebuild the active session's run layout, and hand back the list state
    /// that draws it.
    ///
    /// One call, because the two have to agree: the list's item count is the
    /// plan's length, and a list told about a different number of runs than the
    /// plan holds draws blanks or drops the tail.
    ///
    /// `gap` is what stands between a block's line and its box, at the zoom the
    /// list draws them with.
    pub(super) fn reproject(
        &mut self,
        room: viewport::TopRoom,
        gap: gpui::Pixels,
        cx: &App,
    ) -> Option<ListState> {
        self.reproject_for(self.active?, room, gap, cx)
    }

    /// [`Self::reproject`] for session `uid`, on screen or not.
    pub(super) fn reproject_for(
        &mut self,
        uid: u64,
        room: viewport::TopRoom,
        gap: gpui::Pixels,
        cx: &App,
    ) -> Option<ListState> {
        let session = self.conversations.get(&uid)?.session()?.clone();
        let session = session.read(cx);
        let handle = self.handle.clone();
        let conv = self.conversations.get_mut(&uid)?;
        let view = crate::state::Shared::global(cx).settings.transcript;
        conv.viewport
            .replan(session.chat(), view, session.folds(), session);
        // Its box was last laid out open, which is the height it loses.
        if let Some((anchor, first)) = conv.viewport.take_folded() {
            let lost = session.block_scroll(anchor, false).height() + gap;
            conv.viewport.closed_by_itself(first, lost);
        }
        let state = conv.viewport.list_state(session.chat().busy, room);
        // Asked for once the state exists, and only then: the list is what
        // knows it has been scrolled, and the pane is what draws the control
        // that depends on it. Without this the pill waited for whatever
        // happened to redraw the pane next, which on a finished conversation
        // is nothing at all.
        conv.viewport.hook_scroll(move |_, _, cx| {
            let _ = handle.update(cx, |_: &mut Self, cx| cx.notify());
        });
        Some(state)
    }

    /// Take the reader back to where the latest activity is arriving.
    ///
    /// Through the viewport rather than straight at the list, because the list
    /// cannot answer where that is: while a question is held at the top, the
    /// activity is arriving in the room under it and the place to return to is
    /// the question, which only the layout knows the row of.
    pub(in crate::chat) fn jump_to_latest(&mut self, cx: &mut Context<Self>) {
        if let Some(conv) = self.active_conversation_mut() {
            conv.viewport.jump_to_latest();
        }
        cx.notify();
    }

    /// A key has scrolled the `float`, or the conversation or a box in it.
    pub(super) fn note_travel(&mut self, float: bool) {
        self.travelled = Some(super::Travelled {
            float,
            drawn: false,
        });
    }

    /// Scroll the conversation where a key says; whether one is on screen.
    pub(super) fn travel(&mut self, to: onehand_ui::Travel, line: gpui::Pixels) -> bool {
        if !self.composer_drawn {
            return false;
        }
        self.note_travel(false);
        self.active_conversation_mut()
            .map(|conv| conv.viewport.travel(to, line))
            .is_some()
    }

    #[cfg(test)]
    pub(in crate::chat) fn travel_for_test(&mut self, to: onehand_ui::Travel) {
        self.travel(to, gpui::px(20.));
    }

    /// Draw run `ix`. Called by the list, after `render` has returned.
    /// `window` is here for one thing the renderer cannot get any other way:
    /// the rem size in force for this subtree, which is what per-panel zoom
    /// overrides. The markdown renderer scales its headings off a base given in
    /// pixels, so without the live rem size an answer's headings are the one
    /// part of it that stays put while everything around them grows.
    pub(super) fn run_element(
        &self,
        ix: usize,
        session: &Entity<ChatSession>,
        // What a block bounds itself against, measured on the panel rather than
        // the window: with a dock open, half the window is taller than the whole
        // conversation.
        //
        // **Handed in, never read here.** The list holds its own state mutably
        // for as long as it is calling this, so asking it how tall its viewport
        // is from inside is a second borrow and a panic -- which is a crash on
        // the first frame of any conversation carrying a permission, not a rare
        // race. The caller reads it before the list starts, which is the last
        // moment it can be asked.
        room: transcript::Room,
        window: &Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let chat = &session.read(cx).chat();
        let conv = self.conversations.get(&chat.uid);
        let Some(plan) = conv.and_then(|conv| conv.viewport.run(ix)) else {
            return div().into_any_element();
        };
        let body =
            |targets: &[TranscriptItemId], room: &transcript::Room| -> Vec<gpui::AnyElement> {
                targets
                    .iter()
                    .filter_map(|&target| {
                        viewport::item(chat, target).map(|item| {
                            transcript::item(session, item, target, room.clone(), window, cx)
                                .into_any_element()
                        })
                    })
                    .collect()
            };

        // The run layout already classified every run's cadence, so the space
        // above this one is decided by the pair it forms with the run before it
        // rather than by this run's opinion of itself.
        let lead = match (ix, conv) {
            (0, Some(conv)) => rems(conv.viewport.lift() / window.rem_size()),
            _ => lead_gap(
                conv.and_then(|conv| conv.viewport.kind_before(ix)),
                plan.head_kind(),
            ),
        };
        let margin = match room.narrow {
            true => SIDE_MARGIN_NARROW,
            false => SIDE_MARGIN,
        };

        if let Some(block) = &plan.block {
            let block = self.block_element(plan, block, session, &room, window, cx);
            return column(lead, margin, vec![block]).into_any_element();
        }
        let room = transcript::Room {
            timed: plan.under_block,
            ..room
        };
        let Some(strip) = plan.strip.clone() else {
            // The run the layout appends while a turn is live carries no
            // transcript item, because what it reports is the turn rather than
            // anything in it.
            //
            // **It takes the widest boundary in the conversation**, the one a
            // prompt gets, and ignores the cadence the run above it asked for.
            // Every other gap here is between two things the agent said; this
            // one is between what it said and the app talking about it, and set
            // at a block's distance the line read as one more entry in the
            // turn -- worst directly under a cluster, where the two closed
            // ranks and the status line looked like another folded step.
            if plan.members.is_empty() {
                // The other memberless row: what a finished turn wrote. It
                // takes the same wide boundary, and for the same reason -- it
                // is the app talking about the turn rather than part of it.
                let body = match &plan.changes {
                    Some(plan_changes) => {
                        let anchor = plan_changes.anchor;
                        let this = self.handle.clone();
                        let folded = session.clone();
                        let default = plan_changes.opens_itself;
                        transcript::turn_summary(
                            session,
                            plan_changes,
                            plan.open,
                            move |_, _, cx: &mut App| {
                                folded.update(cx, |session, cx| {
                                    session.toggle_turn(anchor, default);
                                    cx.notify();
                                });
                                let _ = this.update(cx, |_: &mut Self, cx| cx.notify());
                            },
                            cx,
                        )
                    }
                    None => match plan.earlier {
                        Some(earlier) => {
                            let row = super::earlier::row(session, earlier, cx);
                            return column(lead, margin, vec![row]).into_any_element();
                        }
                        None => self.working_strip(session, cx),
                    },
                };
                return column(rems(BLOCK_GAP.0 * 2.), margin, vec![body]).into_any_element();
            }
            // Answered permissions and questions in a row are one box of
            // records. A list row is a layout root of its own, so each row
            // draws its segment of the box: the edge and corners at the ends,
            // and the gap between records inside the fill.
            if viewport::is_record(chat, plan) {
                let viewport = conv.map(|conv| &conv.viewport);
                let record_at = |ix: Option<usize>| {
                    ix.and_then(|ix| viewport?.run(ix))
                        .is_some_and(|run| viewport::is_record(chat, run))
                };
                let first = !record_at(ix.checked_sub(1));
                let last = !record_at(Some(ix + 1));
                let segment = record_segment(first, last, body(&plan.members, &room), cx);
                let lead = if first { lead } else { rems(0.) };
                return column(lead, margin, vec![segment]).into_any_element();
            }
            return column(lead, margin, body(&plan.members, &room)).into_any_element();
        };

        column(
            lead,
            margin,
            vec![self.cluster_element(plan, &strip, session, &room, window, cx)],
        )
        .into_any_element()
    }

    /// A cluster's line, and in the conversation its sections in a box under
    /// it while it is open. In a subagent's float they are the float's own
    /// rows, so the line stands alone.
    pub(super) fn cluster_element(
        &self,
        run: &viewport::RunPlan,
        strip: &viewport::ActivityPlan,
        session: &Entity<ChatSession>,
        room: &transcript::Room,
        window: &Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let open = run.open;
        let anchor = run.members[0];
        let this = self.handle.clone();
        let folded = session.clone();
        let focus = session.read(cx).cluster_focus(anchor, cx);

        // **Nothing under the line is built while it is closed.** A cluster is
        // every step between two paragraphs, which in a long turn is dozens —
        // and a collapsed line that built them all to draw none of them is that
        // cost paid per frame for something nobody asked to see.
        let held = (open && room.within == transcript::Within::Pane).then(|| {
            let read = session.read(cx);
            // It scrolls inside itself, so what a step in it opens into does
            // not.
            let inner = room.clone().within(transcript::Within::Cluster);
            let steps =
                viewport::StepRows::of_cluster(strip, |anchor| read.section_is_open(anchor));
            let scroll = read.cluster_scroll(anchor, strip.going);
            let held = transcript::Held {
                rows: scroll.show_at(&steps.places, steps.end, |ix| {
                    let (_, part) = steps.rows[ix];
                    self.step_element(strip, part, session, &inner, window, cx)
                }),
                ceiling: room.ceiling(window.rem_size()),
                narrow: room.narrow,
            };
            (held, scroll)
        });
        let (held, scroll) = held.unzip();

        let cluster = transcript::cluster(
            strip,
            open,
            move |_, _, cx: &mut App| {
                folded.update(cx, |session, cx| {
                    session.set_activity_open(anchor, !open);
                    cx.notify();
                });
                // The pane owns the run layout the list reads back, so it
                // is the half that has to be told to draw again -- the
                // session's own notify redraws the session, not the plan.
                let _ = this.update(cx, |_: &mut Self, cx| cx.notify());
            },
            ("activity", transcript::fold_key(anchor)).into(),
            &focus,
            held,
            cx,
        );
        self.scrolled_by_key(cluster, scroll, window)
    }

    /// `body` with the keys scrolling the box in it, if it is open; at its end
    /// a key goes on to the conversation.
    fn scrolled_by_key(
        &self,
        body: gpui::AnyElement,
        scroll: Option<onehand_ui::RowScroll>,
        window: &Window,
    ) -> gpui::AnyElement {
        let Some(scroll) = scroll else {
            return body;
        };
        let (pane, line_h) = (self.handle.clone(), key_line(window));
        div()
            .on_action(move |key: &transcript::Scroll, window, cx| {
                match scroll.travel(key.to, line_h, window) {
                    true => {
                        let _ = pane.update(cx, |pane: &mut Self, _| pane.note_travel(false));
                    }
                    false => cx.propagate(),
                }
            })
            .child(body)
            .into_any_element()
    }

    /// A cycle's work: its line, and while it is open every row of it in one
    /// box. A cluster in it is a line whose steps are the box's own rows, as
    /// in a subagent's float: a wheel passes one box on its way to the
    /// conversation, never two.
    fn block_element(
        &self,
        run: &viewport::RunPlan,
        block: &viewport::BlockPlan,
        session: &Entity<ChatSession>,
        room: &transcript::Room,
        window: &Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let (open, anchor) = (run.open, block.anchor);
        let read = session.read(cx);
        let held = open.then(|| {
            let inner = transcript::Room {
                timed: true,
                ..room.clone().within(transcript::Within::Cluster)
            };
            let steps = viewport::StepRows::of_block(block, &run.members, |anchor| {
                read.section_is_open(anchor)
            });
            let scroll = read.block_scroll(anchor, block.going);
            let held = transcript::Held {
                rows: scroll.show_at(&steps.places, steps.end, |ix| {
                    self.row_element(&steps, &block.runs, ix, session, &inner, window, cx)
                }),
                ceiling: room.ceiling(window.rem_size()),
                narrow: room.narrow,
            };
            (held, scroll)
        });
        let (held, scroll) = held.unzip();
        let words = match block.going {
            true => match self.turn_secs(read.chat()) {
                Some(secs) => format!("Working for {}", onehand_core::duration(secs)),
                None => "Working".to_string(),
            },
            false => block.summary.line(),
        };
        let (this, folded) = (self.handle.clone(), session.clone());
        let body = transcript::block(
            words,
            open,
            move |_, _, cx: &mut App| {
                folded.update(cx, |session, cx| {
                    session.set_block_open(anchor, !open);
                    cx.notify();
                });
                let _ = this.update(cx, |_: &mut Self, cx| cx.notify());
            },
            // It says it whole at work, and changes every second.
            !block.going,
            ("block", transcript::fold_key(anchor)).into(),
            &read.block_focus(anchor, cx),
            held,
            cx,
        );
        self.scrolled_by_key(body, scroll, window)
    }

    /// Row `ix` of a box that holds whole `runs`: a cluster's line, a step
    /// under it, or an item by itself.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn row_element(
        &self,
        steps: &viewport::StepRows,
        runs: &[viewport::RunPlan],
        ix: usize,
        session: &Entity<ChatSession>,
        room: &transcript::Room,
        window: &Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let (run, part) = steps.rows[ix];
        let run = &runs[run];
        match (&run.strip, part) {
            (Some(strip), viewport::RowPart::Run) => {
                self.cluster_element(run, strip, session, room, window, cx)
            }
            (Some(strip), part) => div()
                .w_full()
                .min_w_0()
                .pl(transcript::FOLD_INDENT)
                .child(self.step_element(strip, part, session, room, window, cx))
                .into_any_element(),
            (None, _) => div()
                .v_flex()
                .gap_1()
                .w_full()
                .min_w_0()
                .children(
                    run.members
                        .iter()
                        .map(|at| item_element(*at, session, room, window, cx)),
                )
                .into_any_element(),
        }
    }

    /// One row under an opened cluster's line, where its cluster is `strip`:
    /// anything but the line itself.
    ///
    /// **A section of one is that step's own row, and so is a section of
    /// several — the merge is in the row's own words.** A row standing for one
    /// step would be the same row twice, one inside the other; and a row
    /// standing for three reads says `Read 3 files` and opens into the three
    /// paths, set in under it, which is one level rather than two.
    pub(super) fn step_element(
        &self,
        strip: &viewport::ActivityPlan,
        part: viewport::RowPart,
        session: &Entity<ChatSession>,
        room: &transcript::Room,
        window: &Window,
        cx: &App,
    ) -> gpui::AnyElement {
        let section = match part {
            viewport::RowPart::Run => return gpui::Empty.into_any_element(),
            viewport::RowPart::Section(ix) => &strip.sections[ix],
            viewport::RowPart::Step(ix, step) => {
                let at = strip.sections[ix].members[step];
                return div()
                    .w_full()
                    .min_w_0()
                    .pl(transcript::FOLD_INDENT)
                    .child(item_element(at, session, room, window, cx))
                    .into_any_element();
            }
        };
        let anchor = section.members[0];
        if section.members.len() < 2 {
            return item_element(anchor, session, room, window, cx);
        }
        let this = self.handle.clone();
        let folded = session.clone();
        transcript::activity_group(
            section,
            session.read(cx).section_is_open(anchor),
            move |_, _, cx: &mut App| {
                folded.update(cx, |session, cx| {
                    session.toggle_section(anchor);
                    cx.notify();
                });
                let _ = this.update(cx, |_: &mut Self, cx| cx.notify());
            },
            ("section", transcript::fold_key(anchor)).into(),
            cx,
        )
    }
}

/// How far a line's key scrolls: a row, at the rem size `window` has now.
pub(super) fn key_line(window: &Window) -> gpui::Pixels {
    crate::tokens::ROW_H.to_pixels(window.rem_size())
}

/// The transcript's item at `at`, as its row in a box of steps.
pub(super) fn item_element(
    at: TranscriptItemId,
    session: &Entity<ChatSession>,
    room: &transcript::Room,
    window: &Window,
    cx: &App,
) -> gpui::AnyElement {
    match viewport::item(session.read(cx).chat(), at) {
        Some(item) => {
            transcript::item(session, item, at, room.clone(), window, cx).into_any_element()
        }
        None => gpui::Empty.into_any_element(),
    }
}

/// The mark at the head of the running line, by what the turn is doing: the
/// pulse while the agent works, a bell in the ink that asks for the person
/// while it waits on them, a pen while it writes, the network while it
/// connects.
fn activity_mark(activity: TurnActivity, cx: &App) -> gpui::AnyElement {
    use onehand_ui::Icon;
    use onehand_ui::Paint as _;
    let muted = cx.palette().muted_foreground;
    let (icon, ink) = match activity {
        TurnActivity::Connecting => (onehand_ui::glyph(Icon::Network), muted),
        TurnActivity::Approval | TurnActivity::Answer => (
            onehand_ui::glyph(Icon::Bell),
            crate::theme::status_ink(cx).warning,
        ),
        TurnActivity::Responding => (onehand_ui::glyph(onehand_ui::Icon::PenLine), muted),
        TurnActivity::InStep | TurnActivity::Working => {
            (onehand_ui::glyph(onehand_ui::Icon::Activity), muted)
        }
    };
    icon.beside_meta().text_color(ink).into_any_element()
}

/// The space between the run above and the run below it.
///
/// **One number per boundary, and it hangs off the lower run.** Owned by the
/// upper run instead -- which is where it used to live -- a block could only say
/// how much room it wanted *after* itself, so what it got above depended on
/// whatever happened to precede it. Two consequences, both visible: a prompt sat
/// 2.25rem below prose and 1.75rem below a folded strip while always giving
/// 1.5rem to the answer under it, so the two sides of one space differed by a
/// step and the turn read as sitting slightly low; and a folded strip pulled the
/// answer *after* it up to 0.25rem, gluing prose to an index row it has nothing
/// to do with.
pub(super) fn lead_gap(previous: Option<RunKind>, this: RunKind) -> Rems {
    // The first run rests on the list's own top padding.
    let Some(previous) = previous else {
        return rems(0.);
    };
    match (previous, this) {
        // **A turn opens above the prompt and not below it.** The space over a
        // question is what a reader scrolling back finds the last one by, so it
        // is the widest boundary inside the conversation -- twice what two
        // blocks of one answer take. Under it the answer is the *reply*, and a
        // gap as wide as the one above would cut the question off from the
        // thing answering it. They were symmetrical, which said the prompt
        // belonged to neither side.
        (_, RunKind::Prompt) => rems(BLOCK_GAP.0 * 2.),
        (RunKind::Prompt, _) => BLOCK_GAP,
        // Index entries close ranks with each other and with nothing else.
        (RunKind::Compact, RunKind::Compact) => COMPACT_GAP,
        _ => BLOCK_GAP,
    }
}

/// One record's share of the edge a stretch of records is drawn in, split
/// across rows: a hairline and no fill, so an answered card reads as a compact
/// line of history rather than as one more panel. `first` and `last` draw the
/// edge's ends; a record after another sits a tight step under it.
fn record_segment(
    first: bool,
    last: bool,
    content: Vec<gpui::AnyElement>,
    cx: &App,
) -> gpui::AnyElement {
    use onehand_ui::Paint as _;
    let radius = cx.palette().radius_lg;
    div()
        .w_full()
        .min_w_0()
        .px_3()
        .border_color(cx.palette().border)
        .border_x_1()
        .map(|box_| match first {
            true => box_.border_t_1().rounded_t(radius).pt_2(),
            false => box_.pt(transcript::TIGHT_GAP),
        })
        .when(last, |box_| box_.border_b_1().rounded_b(radius).pb_2())
        .children(content)
        .into_any_element()
}

/// The frame one run of the transcript is drawn in: a centred reading column,
/// its inset inside its cap, that shrinks with its panel. Width lives here
/// rather than around each item because a run is what the virtual list draws;
/// a cluster's line drawn by the pane and its steps must share the same edges.
fn column(lead: Rems, margin: Rems, content: Vec<gpui::AnyElement>) -> gpui::Div {
    div()
        .h_flex()
        // Centred by the row rather than by an auto margin, which a list row
        // ignores: each row is a layout root of its own.
        .justify_center()
        .w_full()
        // The reading size and its leading are set here, on the frame every
        // run is drawn in, so one place decides them for prose, rows and
        // wells alike; the leading as a ratio, so a well a step smaller keeps
        // the same rhythm.
        .text_size(transcript::TEXT)
        .line_height(relative(crate::tokens::LEADING))
        .pt(lead)
        .child(
            div()
                .w_full()
                .min_w_0()
                .max_w(transcript::CONTENT_COLUMN)
                .px(margin)
                .children(content),
        )
}
