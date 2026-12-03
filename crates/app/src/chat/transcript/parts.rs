use super::fold_key;
use super::metrics::{CARD_PAD, DETAIL_OPEN_H, FOLD_INDENT, TEXT_SM, TIGHT_GAP, TUCK};
use crate::chat::session::{ChatEvent, ChatSession};
use crate::controls::Named as _;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::tokens::LEADING;
use crate::tokens::SCROLLBAR_W;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Axis, ClickEvent, Entity, InteractiveElement, IntoElement, Length, ParentElement, Rems,
    RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div,
    relative, rems,
};
use onehand_core::acp::{ToolKind, ToolStatus};
use onehand_core::chat::TranscriptItemId;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::ShortIcon as _;
use onehand_ui::kit::Sizable as _;
use onehand_ui::kit::button::Button;
use onehand_ui::kit::scroll::{ScrollableMask, ScrollbarMode};
use onehand_ui::kit::tag::Tag;

/// Height the body of a blocking card may occupy before it scrolls inside
/// itself.
///
/// Set a step under the transcript's other bounded card because what it holds
/// back is different: that one is a detail somebody chose to unfold, this one is
/// standing between the conversation and everything after it. The number is what
/// leaves the card's header, its body and the buttons that answer it on one
/// screen together at the sizes around them — which is the whole point of
/// bounding it, and is why it is a height rather than a count of lines or rows.
const MAX_BLOCKING_BODY_H: Rems = rems(16.);

/// The body of a blocking card, bounded and scrolling inside itself.
///
/// **The controls have to outlive the content.** A permission names a command
/// the agent wrote and a question offers choices the agent worded, so both
/// bodies are exactly as long as the agent made them — sixty lines of shell, a
/// dozen options each running to a paragraph — and both cards end in the buttons
/// that are the only way past them. Left to grow, the card is taller than the
/// pane and Allow, Deny and Send sit below the bottom edge of a transcript
/// that has already scrolled itself as far as it goes: the one block nothing
/// proceeds without becomes the one block that cannot be answered.
///
/// **Scrolled rather than cut**, which is the opposite of what every other well
/// in this file does. A tool's output drops its head and reports how many lines
/// went, because nobody is required to read it. This is the text a grant is
/// given on the strength of and the wording a choice is made from, and a
/// permission whose command is hidden in the middle is a permission answered
/// blind.
///
/// **The thumb runs down the card's own edge**, in the card's right padding,
/// rather than over the rows' borders: a choice's border running under the
/// thumb reads as a row drawn wrong rather than as one that scrolls. So the
/// frame reaches back through `inset` -- which must be the card's own right
/// padding -- and the rows are held off by the same amount, which leaves them
/// ending where the free-text box under the list does.
/// How far the cut end of a pinned card's scrolling body fades out.
const BODY_FADE: Rems = rems(2.);

#[derive(IntoElement)]
pub(super) struct BlockingBody {
    pub(super) target: TranscriptItemId,
    pub(super) children: Vec<gpui::AnyElement>,
    pub(super) inset: Rems,
}

impl RenderOnce for BlockingBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = fold_key(self.target);
        let scroll = window
            .use_keyed_state(("blocking-body-scroll-state", key), cx, |_, _| {
                ScrollHandle::default()
            })
            .read(cx)
            .clone();
        // **What is cut off below fades out**, so a list that goes on past the
        // frame says so where it is cut rather than only in the thumb at its
        // edge. Last frame's measurement, as the composer's tray reads its own;
        // the canvas asks for one more frame only when a scroll changed it.
        let below =
            |scroll: &ScrollHandle| scroll.max_offset().y + scroll.offset().y > gpui::px(0.);
        let more = below(&scroll);
        let remeasure = {
            let scroll = scroll.clone();
            gpui::canvas(
                move |_, window, cx| {
                    if below(&scroll) != more {
                        // After this frame: a refresh asked for mid-draw is
                        // dropped.
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        };
        let surface = crate::theme::raised(cx);

        div()
            .id(("blocking-body-frame", key))
            .relative()
            .mr(rems(-self.inset.0))
            .max_h(MAX_BLOCKING_BODY_H)
            .child(
                div()
                    .id(("blocking-body-scroll", key))
                    .w_full()
                    .max_h(MAX_BLOCKING_BODY_H)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .pr(self.inset)
                    // The air the list keeps under the hairline over it, kept
                    // over the hairline under it too, and inside the scroll:
                    // cut, the list still runs to that line; scrolled to its
                    // end, the last row stands clear of it rather than on it.
                    .pb_2()
                    .child(
                        div()
                            .v_flex()
                            // Enough to read the rows as separate things. These
                            // are filled boxes, not lines of text, and a
                            // quarter-rem between two fills reads as one block
                            // with a seam.
                            .gap_2()
                            .children(self.children),
                    ),
            )
            // The mask takes vertical wheel input in the capture phase. A bubble
            // listener runs too late inside `gpui::list`: the transcript has
            // already spent the same delta scrolling itself by then.
            .child(remeasure)
            .when(more, |frame| {
                frame.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        // Short of the thumb, which runs in the inset.
                        .right(self.inset)
                        .h(BODY_FADE)
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(surface.alpha(0.), 0.),
                            gpui::linear_color_stop(surface, 1.),
                        )),
                )
            })
            .child(ScrollableMask::new(Axis::Vertical, &scroll).id(("blocking-body-mask", key)))
            .child(onehand_ui::scrollbar(&scroll).mode(ScrollbarMode::Always))
    }
}

/// Copy to the clipboard: the one copy control the transcript draws, on a
/// fenced block, a tool's well, a permission's command and the turn's footer.
/// A quiet icon at an icon button's size, named by `tip`, at rest in the muted ink.
fn copy_control(id: impl Into<gpui::ElementId>, tip: &'static str, cx: &App) -> Button {
    crate::controls::action(id)
        .quiet_icon(false, cx)
        .short_icon()
        .flex_none()
        .icon(Icon::Copy)
        .named(tip)
}

/// Fork the conversation from the prompt at `target`: the copy control's peer
/// under the bubble, drawn the same way. A press asks; the pane and the shell
/// make the session.
pub(super) fn fork_button(
    id: impl Into<gpui::ElementId>,
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    cx: &App,
) -> Button {
    let session = session.clone();
    crate::controls::action(id)
        .quiet_icon(false, cx)
        .short_icon()
        .flex_none()
        .icon(onehand_ui::glyph(onehand_ui::Icon::GitFork))
        .named(
            "Fork from here: a new session from just before this prompt, with it in the \
             composer. Files stay as they are",
        )
        .refuses(session.read(cx).on_host.then_some("Not on a host yet"))
        .on_click(move |_, _, cx: &mut App| {
            session.update(cx, |_, cx| cx.emit(ChatEvent::Fork(target)));
        })
}

/// Copy `text`, which is already at hand.
pub(super) fn copy_button(
    id: impl Into<gpui::ElementId>,
    text: impl Into<SharedString>,
    tip: &'static str,
    cx: &App,
) -> Button {
    let text = text.into();
    copy_control(id, tip, cx).on_click(move |_, _, cx: &mut App| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_string()));
    })
}

/// Copy the paragraph `target`'s turn closes on, gathered **when the button is
/// clicked**: finding it walks the whole answer, and a redraw is not a reason
/// to do that.
pub(super) fn copy_turn_button(
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    cx: &App,
) -> Button {
    let session = session.clone();
    copy_control("copy-answer", "Copy the closing paragraph", cx).on_click(
        move |_, _, cx: &mut App| {
            let closing = session.read(cx).chat().turn_closing(target);
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(closing));
        },
    )
}

/// The one control that shows what a block holds back and takes it away
/// again: a quiet worded button at a control's size, whose words say how much.
/// Its words are a person's, so it sets the default family itself rather than
/// inheriting the mono one of the output well it often sits in.
pub(super) fn show_more(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    cx: &App,
) -> Button {
    crate::controls::action(id)
        .quiet(cx)
        .short()
        .flex_none()
        .font_family(cx.palette().font_family.clone())
        .label(label.into())
}

/// What opens a block cut at its bound (a permission's command, a prompt):
/// how many lines it has, when it has more than one; one long line wrapped is
/// only *Show all*.
pub(super) fn show_all(lines: usize) -> String {
    match lines {
        0 | 1 => "Show all".to_string(),
        n => format!("Show all {n} lines"),
    }
}

/// Where whatever a row opens into is set in to: under the row's glyph, past
/// the chevron's column.
pub(super) fn detail_well(body: impl IntoElement) -> gpui::Div {
    div().w_full().min_w_0().pl(FOLD_INDENT).pt_1().child(body)
}

/// The ink of what runs, and of a way into more: the library's blue (`info`),
/// the one the rail marks a running session with. Not `link`, which the
/// library draws in the prose ink.
pub(in crate::chat) fn accent(cx: &App) -> gpui::Hsla {
    cx.palette().info
}

/// A disclosure's arrow: one shape that turns as its block opens, so opening
/// moves nothing beside it.
pub(super) fn chevron(open: bool) -> onehand_ui::Glyph {
    onehand_ui::glyph(Icon::ChevronRight)
        .beside_meta()
        .turned(gpui::radians(match open {
            true => std::f32::consts::FRAC_PI_2,
            false => 0.,
        }))
}

/// The arrow's column, kept whether or not a row has anything to open, so a
/// list of rows keeps one left edge for its glyphs.
pub(super) fn chevron_slot(fold: Option<bool>) -> gpui::Div {
    div().w_3().flex_none().children(fold.map(chevron))
}

/// The line every folding block opens from: its arrow first, then what the
/// block says about itself, in the quiet ink and lit to full ink under the
/// pointer. The caller adds the words and what a press does.
///
/// The arrow stands in its column whatever the block is doing, so the words
/// neither sit further out than a settled line's nor move when the work
/// settles; what runs is told by the words themselves.
/// What a block that folds is drawn in: its fold line first and what it holds
/// under it, with no edge, no fill and no rule beside it. Every block that
/// opens (a cluster, a thought, a plan, a subagent, a turn's changes) takes
/// it. Boxed, a long turn stacked a frame per block and the column read as a
/// pile of panels; bare, the fold line's arrow and quiet ink are what tell the
/// work apart from the prose around it.
pub(super) fn fold_box() -> gpui::Div {
    div().v_flex().gap_1().w_full().min_w_0()
}

#[expect(
    clippy::disallowed_methods,
    reason = "a fold line made by hand, which no shared builder draws"
)]
pub(super) fn fold_line(
    id: impl Into<gpui::ElementId>,
    open: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let lit = cx.palette().foreground;
    div()
        .id(id)
        .h_flex()
        .items_center()
        .gap_2()
        .min_w_0()
        .cursor_pointer()
        .text_size(TEXT_SM)
        .text_color(cx.palette().muted_foreground)
        .hover(move |line| line.text_color(lit))
        // The arrow whatever the block is doing: what runs is told by its
        // words, so nothing in this slot changes as it settles.
        .child(div().w_3().flex_none().child(chevron(open)))
}

/// A detail that has outgrown its box, scrolling inside it and nowhere else.
///
/// **The wheel has to be taken in the capture phase.** The transcript is a
/// `gpui::list`, which registers its own wheel listener before its children
/// have any say — so a box that merely sets `overflow_y_scroll` is a box the
/// wheel slides the *conversation* behind, and the reader finds themselves
/// somewhere else in the turn while trying to read one command's output.
/// [`ScrollableMask`] sits as a sibling of the scrolled box, consumes the
/// vertical delta before the list sees it, and hands it back at the edges so a
/// detail scrolled to its end lets the transcript carry on — which is what
/// every platform scroller does and what a reader expects without knowing it.
///
/// An element of its own because the handle has to outlive the frame: it is
/// keyed state, and keyed state needs the window.
#[derive(IntoElement)]
struct ScrollBody {
    key: usize,
    max_h: Rems,
    /// Opened at the end of what it holds rather than its start.
    from_end: bool,
    children: Vec<gpui::AnyElement>,
}

impl RenderOnce for ScrollBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.key;
        let from_end = self.from_end;
        // Made once, when the box first opens: where it opens is decided then,
        // and the reader's own scrolling is kept after.
        let scroll = window
            .use_keyed_state(("detail-scroll-state", key), cx, move |_, _| {
                let scroll = ScrollHandle::default();
                if from_end {
                    scroll.scroll_to_bottom();
                }
                scroll
            })
            .read(cx)
            .clone();
        // Last frame's measure: the first frame of an opened detail draws
        // without the gutter and the second has it, a frame nobody sees.
        let overflows = scroll.max_offset().y > gpui::px(0.);
        let overflows_x = scroll.max_offset().x > gpui::px(0.);

        div()
            .id(("detail-frame", key))
            .relative()
            .w_full()
            .min_w_0()
            .max_h(self.max_h)
            .child(
                div()
                    .id(("detail-scroll", key))
                    .v_flex()
                    .w_full()
                    .min_w_0()
                    .max_h(self.max_h)
                    // The scrollbar's gutter while there is one, held inside
                    // the scrolled box so the bar stays on the frame's edge
                    // and the text stops short of its thumb.
                    .when(overflows, |area| area.pr(SCROLLBAR_W))
                    .when(overflows_x, |area| area.pb(SCROLLBAR_W))
                    // **Both axes in one container**, so the vertical bar,
                    // a sibling of it in the frame, stays on the frame's
                    // right edge however far the lines are pushed sideways.
                    .overflow_scroll()
                    // Not stretched to the box: a stretched column is exactly
                    // the box's width, so a long line had nowhere to scroll to.
                    .items_start()
                    .track_scroll(&scroll)
                    .children(self.children),
            )
            .child(contain_wheel(scroll.clone()))
            .child(
                onehand_ui::scrollbar(&scroll)
                    .axis(onehand_ui::kit::scroll::ScrollbarAxis::Both)
                    .mode(ScrollbarMode::Always),
            )
    }
}

/// Take the wheel for a box that has somewhere to go, and never hand it back.
///
/// **Two conditions, and the first is the one a first attempt forgets.** A box
/// shorter than its own cap has nothing to scroll, so it takes nothing: consumed
/// there, an opened detail is a dead patch of the transcript, where hovering
/// stops the conversation moving for a box that was not going to move either.
///
/// **Then contained, not chained.** The component library's mask stops at the
/// edge and lets the delta bubble — which is what a browser does by default, and is
/// wrong here: these boxes are a few lines tall inside a transcript that is
/// hundreds, so a reader who reaches the end of one command's output has the
/// whole conversation take off under their finger. What they were doing was
/// reading *this*, and arriving at its last line is not a request to leave it.
///
/// Registered in the **capture** phase for the reason the library's is: the
/// transcript is a `gpui::list`, which registers its own wheel listener after
/// its children paint, so in the bubble phase it runs first and has already
/// spent the delta. `should_handle_scroll` rather than a bare bounds test, so
/// the box stays inert under a popup or a dialog.
///
/// A `canvas` rather than an element of its own: the whole of what this needs
/// is a hitbox and one listener, and both are reachable from the two callbacks
/// a canvas already hands out.
fn contain_wheel(scroll: ScrollHandle) -> impl IntoElement {
    gpui::canvas(
        move |bounds, window, _| window.insert_hitbox(bounds, gpui::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let view = window.current_view();
            let line_height = window.line_height();
            let id = hitbox.id;
            window.on_mouse_event(
                move |event: &gpui::ScrollWheelEvent, phase, window, cx: &mut App| {
                    if !(phase.capture() && id.should_handle_scroll(window)) {
                        return;
                    }
                    // **A box with nothing to scroll takes nothing.** This is
                    // the half the first version got wrong: it consumed the
                    // wheel wherever it was drawn, so an opened detail shorter
                    // than its own cap became a dead patch of the transcript --
                    // hover it and the conversation stopped moving, for a box
                    // that had nothing to move either.
                    //
                    // Last frame's measurement, like everything else measured
                    // here. The first frame after a detail opens has no travel
                    // recorded yet and lets one event past, which is a frame
                    // nobody can see.
                    let zero = gpui::px(0.);
                    let travel = scroll.max_offset();
                    let (down, across) = (travel.y.max(zero), travel.x.max(zero));
                    let delta = event.delta.pixel_delta(line_height);
                    // Sideways only where the box has somewhere to go sideways
                    // and the wheel went that way; a vertical wheel over a box
                    // that only scrolls sideways is the conversation's.
                    let sideways = across > zero && delta.x != zero;
                    if down <= zero && !sideways {
                        return;
                    }
                    // The current offset is clamped too: a bubbled event can
                    // push the shared offset past the edge unclamped, and that
                    // transient overscroll reads as room that is not there.
                    let mut offset = scroll.offset();
                    let was = offset;
                    if down > zero {
                        offset.y = (offset.y.clamp(-down, zero) + delta.y).clamp(-down, zero);
                    }
                    if sideways {
                        offset.x = (offset.x.clamp(-across, zero) + delta.x).clamp(-across, zero);
                    }
                    if offset != was {
                        scroll.set_offset(offset);
                        cx.notify(view);
                    }
                    // **And where there *is* travel, at the edge most of all.**
                    // Reaching the end of a box a few lines tall is not a
                    // request to leave it, and handing the delta on there is
                    // the whole of what this exists to stop. Taken here, the
                    // box's own listener never sees it, so both axes are
                    // moved above.
                    cx.stop_propagation();
                },
            );
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A well of machine text: the sunk fill, no edge, mono at the code size. What a tool read, printed or changed sits in one, and so does
/// an answer's fenced code, so the two read as the same kind of thing.
pub(super) fn plain_box(cx: &App) -> gpui::Div {
    onehand_ui::well(cx).line_height(relative(LEADING))
}

/// Let a control take the height its own text needs.
///
/// The component library sizes every button to **one fixed row** — 32px at the
/// default size — which is right for a control the app worded and wrong for
/// every control on the two blocking cards, where the wording is the agent's:
/// a permission's options, a question's choices and their explanations are
/// sentences, in whatever language the conversation is being held in. A
/// sentence that wraps to three lines inside a row that reserved one is laid
/// out at 32px and *painted* at ninety, so every line past the first is drawn
/// over whatever the card put below it and the card reads as a pile of
/// overlapping text rather than as a form. Auto height is what puts the space
/// reserved and the text drawn back in agreement.
///
/// **The floor and the padding come with it.** A button has no vertical
/// padding at all, because the fixed row plus centring already held the label
/// off both edges — so taking the row away and nothing else leaves every
/// control shrink-wrapped around its text, which is a different card to be
/// wrong about in the same place. A single line lands back on exactly the row
/// `.short()` draws: [`crate::tokens::CONTROL_H`] is that height, and the
/// padding is what a second line grows by rather than what a first line needs.
pub(super) fn grows(button: Button) -> Button {
    button
        .short()
        .h(Length::Auto)
        .min_h(crate::tokens::CONTROL_H)
        .py_1()
}

// ── permission — blocking; the agent parks until answered ───────────────────

/// The surface every card and strip that floats over the composer is built on.
///
/// **One function for both parked cards**, a permission and a question, so a
/// permission parked above a question reads as the same kind of interruption
/// twice. They rest on the composer, foot tucked under it, at the composer's
/// corner: one window drawing the two at two corners is a difference nobody
/// chose.
///
/// **Neutral, whatever it asks.** A hairline edge at the theme's corner, the
/// one its own lines are drawn in, and no wash: on the composer's fill the edge
/// is all that parts the card from the page, and the control grey a field takes
/// drew it heavier than the composer laid over it. A tinted card over a flat
/// transcript was the loudest box on screen even for a question nobody was in
/// a hurry about, so the tone lives in its mark and title (see [`card_head`])
/// and the surface stays one shape for every kind of waiting.
///
/// **The composer's own surface, and lifted only while it is pinned.** A card
/// waiting on an answer stands on [`crate::theme::raised`] with the composer's
/// own lift, as everything stacked on the composer does: the app's heavier
/// shadow under a card the composer is laid over read as the card standing
/// above it. One drawn back in the history is a block of the column like any
/// other, on the page's own fill.
pub(in crate::chat) fn floating_card(pinned: bool, cx: &App) -> gpui::Div {
    // Opaque, and not the reading surface: the transcript runs underneath
    // these and text showing through a box that is asking a question is the
    // one place in the app that cannot afford it.
    let fill = match pinned {
        true => crate::theme::raised(cx),
        false => cx.palette().background,
    };
    div()
        .w_full()
        .rounded(cx.palette().radius_lg)
        .border_1()
        .border_color(cx.palette().border)
        .bg(fill)
        .when(pinned, |card| card.shadow(crate::theme::composer_lift(cx)))
}

/// The shell both pinned cards share: the floating surface holding a head, a
/// body and a foot, each inset by [`CARD_PAD`], with no rule between them. A
/// pinned one keeps [`TUCK`] more at its foot, the part the composer covers.
pub(super) fn pinned_card(pinned: bool, cx: &App) -> gpui::Div {
    floating_card(pinned, cx)
        .v_flex()
        .overflow_hidden()
        .when(pinned, |card| card.pb(TUCK))
}

/// A pinned card's body, between its head and its foot. The caller sets the
/// gap between what it holds.
pub(super) fn card_body() -> gpui::Div {
    div().v_flex().w_full().px(CARD_PAD).py_3()
}

/// A pinned card's head: what it asks, in the weight that says nothing
/// proceeds until it is answered, after its mark if it has one, and at the end
/// what it is about, over a hairline that parts it from the body. `tone` inks
/// the title as the mark is inked: the one place a waiting card carries its
/// colour.
pub(super) fn card_head(
    mark: Option<onehand_ui::Glyph>,
    title: impl Into<SharedString>,
    tone: Option<gpui::Hsla>,
    aside: Option<SharedString>,
    cx: &App,
) -> gpui::Div {
    div()
        .h_flex()
        .items_center()
        .gap_2()
        .w_full()
        .px(CARD_PAD)
        .py_2p5()
        .border_b_1()
        .border_color(cx.palette().border)
        .children(mark.map(|mark| mark.beside_chrome().flex_none()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(TEXT_SM)
                .font_semibold()
                .when_some(tone, |title, tone| title.text_color(tone))
                .child(title.into()),
        )
        .children(aside.map(|word| {
            div()
                .flex_none()
                .text_xs()
                .text_color(crate::theme::meta_ink(cx))
                .child(word)
        }))
}

/// What a pinned card says at the end of its head: how many wait behind it,
/// when any do, before what the card is about.
pub(super) fn queue_aside(waiting: usize, aside: Option<SharedString>) -> Option<SharedString> {
    match (waiting, aside) {
        (0, aside) => aside,
        (n, None) => Some(format!("1 of {} waiting", n + 1).into()),
        (n, Some(aside)) => Some(format!("1 of {} waiting · {aside}", n + 1).into()),
    }
}

/// A pinned card's foot: its answers at the end, wrapping onto a second line
/// before a label is cut, since a cut grant is one nobody can read the reach
/// of.
pub(super) fn card_foot() -> gpui::Div {
    div()
        .h_flex()
        .items_center()
        .justify_end()
        .flex_wrap()
        .gap_2()
        .w_full()
        .px(CARD_PAD)
        .pt_1()
        .pb_3()
}

mod activity;
pub(super) use activity::{ActivityRow, Object, RowMark, activity_row};
mod detail_box;
pub(super) use detail_box::{BOX_MAX_LINES, DetailBox, command_cut, command_head, detail_box};
mod working;
pub(in crate::chat) use working::{WorkingLine, working_text};

/// The lines a change added and removed, mono and each side in the ink it
/// means.
///
/// **The one pair in the transcript a reader takes in without reading**, which
/// is why it is one function and not three: a row inside a cluster, the line
/// standing for the cluster and the block closing the turn all draw it, and
/// three copies of "mono, tight gap, success then danger" is three places for
/// one of them to drift.
///
/// `None` where nothing changed, and **`−0` is never drawn**, which colour is
/// what forces: a zero set in the ink that means "this went" is the colour of a
/// loss that did not happen. The text size is the caller's, since the three
/// rows it lands on are not all at one size.
pub(crate) fn line_counts(added: usize, removed: usize, cx: &App) -> Option<gpui::Div> {
    if added == 0 && removed == 0 {
        return None;
    }
    let status = crate::theme::status_ink(cx);
    Some(
        div()
            .h_flex()
            .items_center()
            .gap(TIGHT_GAP)
            .flex_none()
            .whitespace_nowrap()
            .font_family(cx.palette().mono_font_family.clone())
            .children(
                (added > 0).then(|| div().text_color(status.success).child(format!("+{added}"))),
            )
            .children(
                (removed > 0).then(|| div().text_color(status.danger).child(format!("−{removed}"))),
            ),
    )
}

/// A word at the end of a row, in the quiet ink or in one that means something.
pub(super) fn row_note(text: impl Into<SharedString>, ink: gpui::Hsla) -> gpui::AnyElement {
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_color(ink)
        .child(text.into())
        .into_any_element()
}

/// What sort of work a tool kind is, in a word.
///
/// **Only the blocking cards print this now.** A transcript row says what was
/// done with the verb core classified it as — "Inspected", "Ran tests",
/// "Built" — which is finer than a kind and is the thing a reader is scanning
/// for. These are what is left: the word a permission card uses to say what it
/// is being asked to allow, where there is no step yet to have a verb.
pub(super) fn tool_label(kind: ToolKind) -> &'static str {
    match kind {
        ToolKind::Execute => "Run",
        ToolKind::Edit => "Edit",
        ToolKind::Read => "Read",
        ToolKind::Search => "Search",
        ToolKind::Think => "Think",
        ToolKind::Fetch => "Fetch",
        ToolKind::Delete => "Delete",
        ToolKind::Move => "Move",
        ToolKind::Other => "Tool",
    }
}

/// What came of an exchange, in a small neutral badge: the secondary fill and
/// its own ink, as every badge takes, cut short rather than pushing the row.
/// **Neutral even for a refusal**: nothing failed, somebody decided, and the
/// struck words already say which way.
pub(super) fn pill(label: impl Into<SharedString>, cx: &App) -> Tag {
    let theme = cx.palette();
    let edge = onehand_ui::badge_edge(onehand_ui::Tint {
        fill: theme.secondary,
        ink: theme.secondary_foreground,
    });
    Tag::custom(theme.secondary, theme.secondary_foreground, edge)
        .small()
        // The shape and the edge `badge` gives every other one.
        .rounded_full()
        .py_1()
        // Shrinks with the row, never below nothing: a long answer (an
        // unattended session's whole sentence) is cut, not pushed out of the
        // box. Flex shares the cut by width, so a short badge keeps its words.
        .min_w_0()
        .whitespace_nowrap()
        .overflow_hidden()
        .child(div().min_w_0().truncate().child(label.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_all_says_how_many_lines() {
        assert_eq!(super::show_all(1), "Show all");
        assert_eq!(super::show_all(30), "Show all 30 lines");
    }
}
