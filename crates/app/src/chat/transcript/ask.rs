use super::metrics::{ASK_TAB_W, CARD_PAD, PART_GAP, TEXT_SM};
use super::parts::{
    ActivityRow, BlockingBody, Object, RowMark, activity_row, card_body, card_foot, card_head,
    detail_well, grows, pill, pinned_card,
};
use super::{fold_key, live_index};
use crate::chat::session::ChatSession;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::controls::text_area;
use crate::tokens::{CONTROL_H, LEADING_TIGHT};
use gpui::Focusable as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, relative,
};
use onehand_core::acp::ElicitKind;
use onehand_core::chat::{AskItem, AskPlace, TranscriptItemId};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::kit::Selectable as _;
use onehand_ui::kit::button::ButtonVariants as _;
use onehand_ui::kit::kbd::Kbd;

mod keys;
mod record;
use keys::*;
pub(super) use record::user_icon;
use record::*;

// ── the agent asking a question (`AskUserQuestion` / an MCP form) ───────────

pub(in crate::chat) fn ask(
    session: &Entity<ChatSession>,
    a: &AskItem,
    target: TranscriptItemId,
    waiting: usize,
    cx: &App,
) -> impl IntoElement + use<> {
    if let Some(answer) = a.resolved.as_deref() {
        return ask_record(session, a, answer, target, cx);
    }
    let idx = live_index(target);
    let live = idx.is_some();
    let place = idx
        .map(|idx| session.read(cx).ask_place(idx))
        .unwrap_or_default();
    let counter = (live && a.req.fields.len() > 1).then(|| {
        format!(
            "Question {} of {}",
            place.active_field(a) + 1,
            a.req.fields.len()
        )
    });

    // Where the reader is in the form, in words, because the tab strip says
    // which question is open but not how many are left. No mark: the
    // permission card keeps the one mark a pinned card carries.
    pinned_card(live, cx)
        .child(card_head(
            None,
            match &a.asker {
                Some(asker) => format!("{asker} asks: {}", a.req.message),
                None => a.req.message.clone(),
            },
            None,
            super::parts::queue_aside(waiting, counter.map(Into::into)),
            cx,
        ))
        // A question replayed from the archive carries an rpc id no running
        // adapter issued: showing controls would invite an answer nobody is
        // waiting for. An answered one never reaches here -- it is a row.
        .map(|card| match idx {
            None => card.into_any_element(),
            Some(idx) => ask_form(card, session, a, target, idx, cx),
        })
}

/// The highest row a single digit reaches, and so the last one that is offered
/// a key at all.
///
/// **The handler reads one keystroke, not a typed number.** There is nowhere to
/// hold a half-entered figure and nothing that could say when one had ended, so
/// a row past the ninth has no key and must not be drawn carrying one. Printed
/// anyway, `10` was a hint for a press that cannot be made — and worse than
/// inert on the card that answers as soon as a row is taken, where reaching for
/// it lands on `1` and commits the first choice instead.
const ASK_KEY_ROWS: usize = 9;

/// The key at the right-hand end of a row, and the number that reaches it.
///
/// **A row a keyboard can reach says so on the row**: this is the jump, and a
/// jump has to be to something the user can already see a name for. `None`
/// past the ninth row, which is a row with no key rather than a row with an
/// unusable one.
///
/// **Bare, as a menu row's key**: a plate on every row stood a column of
/// chips down the list, louder than the words they answer.
///
/// **The number with Alt, always**, since that is the key that works wherever
/// the caret is, the card itself included; the bare number is the card's own
/// shortcut on top of it. One label that never changes with the focus, rather
/// than one that swapped under the reader as the caret moved; read off the
/// keymap, so a rebound key is the one named.
fn ask_key_hint(n: usize, cx: &App) -> Option<Kbd> {
    if n > ASK_KEY_ROWS {
        return None;
    }
    super::bound_key(&super::QuestionPick { index: n - 1 }, cx)
        .map(|key| onehand_ui::key_hint(Kbd::new(key)))
}

/// The live form.
///
/// **One question at a time.** A multi-question form renders as a numbered tab
/// strip with only the active field's choices below it: stacking every question
/// made the card taller than the pane and the overflow was lost off the top. A
/// single single-select form is the *quick* shape — clicking a choice answers
/// on the spot, with no Send to hunt for.
///
/// **The forward button is what moves the form on**, not the pick. A
/// single-select press used to walk itself to the next open question, on the
/// reasoning that answering one question is asking for the next; what that cost
/// once the card grew a footer is the button in it — a form that has already
/// moved on leaves *Next* pointing at a question the user is now looking at, so
/// the one control the footer exists to offer is the one control there is never
/// a moment to press. The tab strip is still how an answer is gone back to.
///
/// **The keys belong to the card and only to the card.** Numbers, the arrows,
/// Enter and Esc are every one of them a key somebody is as likely to be typing
/// into the composer an inch below, so they are taken on the card's own focus
/// handle rather than bound as app actions — a binding would reach over the
/// composer exactly the way the panel shortcuts are meant to, which is the
/// opposite of what a form wants.
/// The four parts of a question card are drawn against the same five facts:
/// which session it belongs to, the item, where it is in the transcript, which
/// question of the form is open, and whether the card is the quick kind that
/// commits on the click itself.
///
/// Held together rather than threaded through four signatures, which is what
/// they were when this was one function: the same five arguments in the same
/// order at every call, and a fifth part added later would have taken them
/// again. Everything else each part needs is derived from these inside it.
struct AskForm<'a> {
    session: &'a Entity<ChatSession>,
    a: &'a AskItem,
    idx: usize,
    /// Where the reader is on the card: the question showing and the
    /// keyboard's row.
    place: AskPlace,
    /// The question the strip has open, and the one every row below it answers.
    active: usize,
    /// A one-question single-select: it answers on the click, so its footer
    /// carries Skip alone until an answer is typed.
    quick: bool,
}

impl AskForm<'_> {
    /// The strip of questions across the top, on a form that has more than one.
    ///
    /// **The number is the point, until the question has an answer.** A strip
    /// of numbered titles says these are things in an order, which is the only
    /// question a reader has about a form partway through. Once answered, a
    /// check takes the number's place, so what is left to do reads as the tabs
    /// still carrying digits. The open tab is the selected one, on the
    /// selected step, every tab at one weight.
    fn tabs(&self, cx: &App) -> gpui::Stateful<gpui::Div> {
        let (session, a, idx, active) = (self.session, self.a, self.idx, self.active);
        div()
            .id(("ask-tabs", idx))
            .h_flex()
            .gap_1()
            .w_full()
            .overflow_x_scroll()
            .children(a.req.fields.iter().enumerate().map(|(f, field)| {
                let session = session.clone();
                let (open, answered) = (f == active, a.field_answered(f));
                let label = field
                    .title
                    .clone()
                    .or_else(|| field.description.clone())
                    .unwrap_or_else(|| format!("Question {}", f + 1));
                crate::controls::action(("ask-tab", f))
                    .quiet(cx)
                    .short()
                    .selected(open)
                    .flex_none()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1p5()
                            .map(|tab| match answered {
                                true => tab.child(onehand_ui::glyph(Icon::Check).beside_meta()),
                                false => tab.child(format!("{}", f + 1)),
                            })
                            // Only a *tab* label is cut short; a choice never
                            // is, and one held to a line keeps the strip one
                            // row tall.
                            .child(
                                div()
                                    .max_w(ASK_TAB_W)
                                    .whitespace_nowrap()
                                    .truncate()
                                    .child(label),
                            ),
                    )
                    // Jumping back restores what that question already holds:
                    // every answer is kept per field, so the tab only moves
                    // the view.
                    .on_click(move |_, _, cx: &mut App| {
                        session.update(cx, |s, cx| {
                            let mut place = s.ask_place(idx);
                            place.go_to(f);
                            s.set_ask_place(idx, place);
                            cx.notify();
                        });
                    })
            }))
    }

    /// The open question's choices, one row each.
    fn choice_rows(&self, cx: &App) -> Vec<gpui::AnyElement> {
        let (session, a, idx, active) = (self.session, self.a, self.idx, self.active);
        let field = a.req.fields.get(active);
        let single = matches!(field.map(|f| &f.kind), Some(ElicitKind::Select(_)));
        let choices = field
            .map(|field| match &field.kind {
                ElicitKind::Select(c) | ElicitKind::MultiSelect(c) => c.clone(),
                ElicitKind::Text => Vec::new(),
            })
            .unwrap_or_default();
        let picked = a.picked.get(active).cloned().unwrap_or_default();
        let cursor = self.place.cursor_row(a, active);

        choices
            .into_iter()
            .enumerate()
            .map(|(o, choice)| {
                let session = session.clone();
                let on = picked.contains(&o);
                // The one thing on this card that has to be *read* before anything
                // can happen, so it is set at the size everything else meant to be
                // read is, with its description tight underneath rather than a line
                // away: the two are one answer, and spaced apart the description
                // reads as belonging to whichever row it is nearer.
                let destructive = choice.is_destructive();
                // At the leading of a sentence read once, so a choice of one
                // line sits inside the field's height below it.
                // Wrapping: the button holds its content on one line, and a
                // long description ran on under the key and off the row.
                let mut words = div()
                    .v_flex()
                    .gap_0p5()
                    .flex_1()
                    .min_w_0()
                    .whitespace_normal()
                    .line_height(relative(LEADING_TIGHT))
                    .child(
                        div()
                            .w_full()
                            .when(destructive, |label| {
                                label.text_color(crate::theme::status_ink(cx).danger)
                            })
                            .child(choice.label.clone()),
                    );
                if let Some(description) = choice.description.clone() {
                    words = words.child(
                        div()
                            .w_full()
                            .text_xs()
                            .text_color(crate::theme::meta_ink(cx))
                            .child(description),
                    );
                }
                grows(crate::controls::action(("ask-choice", o)))
                    .quiet(cx)
                    // **The taken choice is the selected step**, as every
                    // pick-one row's is, and a destructive one is named by its
                    // danger word rather than by an edge.
                    .selected(on)
                    // **Bare at rest**, a row of the card as a list's rows are:
                    // a well under each choice stacked a layer per row on a
                    // card that is itself a layer.
                    // **A form's field height as the floor.** A longer label
                    // or a description grows the row past it, to about the
                    // two lines the typed answer under the list stands at.
                    .px_3()
                    .py_1()
                    .w_full()
                    .min_h(CONTROL_H)
                    // The keyboard's own position, which has to show without
                    // being an answer: an arrow press moves it and settles
                    // nothing, so it is the hover step, a step short of the
                    // taken row's, and no frame.
                    .when(
                        !on && cursor == Some(onehand_core::chat::AskRow::Choice(o)),
                        |row| row.bg(cx.palette().list_hover),
                    )
                    // **One child, holding the row's own layout.** A `Button`
                    // wraps what it is given in a content box of its own, so a
                    // flex written on the button decides nothing. The mark and
                    // the key sit on the row's middle, so the column of marks
                    // stays straight whatever the agent wrote.
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .w_full()
                            .child(onehand_ui::choice_mark(on, single, cx))
                            .child(words)
                            .children(ask_key_hint(o + 1, cx)),
                    )
                    .on_click(move |_, window: &mut Window, cx: &mut App| {
                        ask_take(
                            &session,
                            idx,
                            active,
                            onehand_core::chat::AskRow::Choice(o),
                            window,
                            cx,
                        );
                    })
                    .into_any_element()
            })
            .collect::<Vec<_>>()
    }

    /// The question itself, above the choices that answer it.
    ///
    /// On a multi-question form the tab carries the field's heading and nothing
    /// else said what was actually being asked -- a strip reading "Migration",
    /// "Also generate", "Anything else" over three unexplained options is a
    /// form answered by guessing. The description is the question and the title
    /// is the tab's word for it, so the description leads and the title stands
    /// in where the agent sent only one of the two.
    ///
    /// A single-question form is the exception and prints nothing here: its
    /// question *is* the card's heading, so a second copy under it asks twice.
    fn question(&self) -> Option<String> {
        let field = self.a.req.fields.get(self.active)?;
        (self.a.req.fields.len() > 1)
            .then(|| field.description.clone().or_else(|| field.title.clone()))
            .flatten()
    }

    /// The free-text box, where the question offers one.
    ///
    /// The choices above it are what the agent thought of; this is the answer
    /// it did not, and a form that shows only the first is a question the user
    /// cannot actually answer.
    fn custom_row(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let state = self
            .a
            .has_custom(self.active)
            .then(|| {
                self.session
                    .read(cx)
                    .ask_input(self.idx, self.active)
                    .cloned()
            })
            .flatten()?;
        let key = ask_key_hint(self.a.row_count(self.active), cx);
        // The keyboard's position on the list, marked with the edge a focused
        // field draws: the arrows reach this row without handing it the
        // caret, and a row they reach shows it as the choices above do.
        let cursor =
            self.place.cursor_row(self.a, self.active) == Some(onehand_core::chat::AskRow::Custom);
        Some(
            // **The list's last row, written in rather than picked**: a field
            // edged on the card's own fill, at the choices' inset and their
            // words' size, with its key on the right. Sunk to the page's fill
            // it stood as a dark hole in the card.
            // Its own height is the textarea's, two lines at rest and growing
            // as it is written.
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .pr_3()
                .rounded(cx.palette().radius)
                .border_1()
                .border_color(match cursor {
                    true => cx.palette().ring,
                    false => cx.palette().input,
                })
                .child(
                    div().flex_1().min_w_0().child(
                        // On the well's own fill: the well is the field.
                        text_area(&state, cx)
                            .bg(cx.palette().transparent)
                            .border_0(),
                    ),
                )
                .children(key),
        )
    }

    /// Whether the open question's typed answer holds any words.
    fn typed(&self) -> bool {
        self.a
            .custom
            .get(self.active)
            .is_some_and(|c| !c.trim().is_empty())
    }

    /// What closes the card: Skip, then the forward button. Each label carries
    /// the pinned key that works from anywhere, Skip's tooltip the card's own
    /// key; the numbers are on the rows.
    ///
    /// **Skip is on every card, the quick one too.** Without it a question the
    /// person would rather not answer left Stop, which ends the whole turn, as
    /// the only way out. The quick card's forward button waits for typed words,
    /// as a click on a choice already answers it.
    fn footer(&self, cx: &App) -> gpui::Div {
        let (session, idx, active) = (self.session, self.idx, self.active);
        let forward = !self.quick || self.typed();
        // The forward button is about *this* question: a form is walked through
        // one at a time, so arming Send off an answer three tabs back would
        // offer to send while the question on screen is blank.
        let can_advance = self.a.may_advance(active);
        let last = self.a.is_last(active);

        card_foot()
            .debug_selector(|| "ask-foot".into())
            .child(
                crate::controls::action(("ask-skip", idx))
                    .debug_selector(|| "ask-answer-0".into())
                    .quiet(cx)
                    .short()
                    .accessibility_label("Skip")
                    .child(labelled("Skip", &super::PinnedSkip, cx))
                    .tooltip_with_action(
                        "Skip this question",
                        &super::QuestionSkip,
                        Some("QuestionCard"),
                    )
                    .on_click({
                        let session = session.clone();
                        move |_, window: &mut Window, cx: &mut App| {
                            ask_skip(&session, idx, active, window, cx);
                        }
                    }),
            )
            .when(forward, |foot| {
                foot.child(
                    crate::controls::action(("ask-submit", idx))
                        .debug_selector(|| "ask-answer-1".into())
                        .primary()
                        .short()
                        // Nothing is picked yet: refusing, and the pointer would
                        // promise otherwise.
                        .refuses((!can_advance).then_some("Pick or type an answer first"))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_1()
                                .child(match last {
                                    true => "Send",
                                    false => "Next",
                                })
                                .when(!last, |label| {
                                    label.child(onehand_ui::glyph(Icon::ArrowRight).beside_meta())
                                })
                                .children(
                                    super::key_label(&super::PinnedNext, cx)
                                        .map(|key| div().pl_1().child(key)),
                                ),
                        )
                        .on_click({
                            let session = session.clone();
                            move |_, _, cx: &mut App| {
                                ask_advance(&session, idx, active, cx);
                            }
                        }),
                )
            })
    }

    /// The card's own key handling, hung on the focus handle it was built with.
    ///
    /// Separate from the boxes above because it answers a different question:
    /// those say what the form looks like, this says what a keystroke landing
    /// anywhere on it means.
    fn keys(&self, body: gpui::Div, focus: gpui::FocusHandle) -> gpui::Stateful<gpui::Div> {
        let (idx, active) = (self.idx, self.active);
        let session = self.session.clone();
        let card = focus.clone();
        body.id(("ask-card", idx))
            .key_context("QuestionCard")
            .track_focus(&focus)
            // **The free-text box takes every key while it has the caret**:
            // every one of these is bound outside a field, so a "1" typed into
            // the box is a "1" rather than a jump to the first choice.
            .on_action({
                let (session, card) = (session.clone(), card.clone());
                move |_: &super::QuestionUp, window, cx| {
                    walk(&session, idx, active, -1, &card, window, cx)
                }
            })
            .on_action({
                let (session, card) = (session.clone(), card.clone());
                move |_: &super::QuestionDown, window, cx| {
                    walk(&session, idx, active, 1, &card, window, cx)
                }
            })
            // **Only where the card itself holds the caret.** A choice row is a
            // library `Button`, and a focused one already turns Enter into its
            // own click -- so answering here as well is two answers, which on a
            // multi-select is the choice toggled on and straight back off. The
            // row that has the caret settles itself; this is the walk's Enter,
            // for the cursor the arrows moved.
            .on_action({
                let (session, card) = (session.clone(), card.clone());
                move |_: &super::QuestionTake, window, cx| {
                    if !card.is_focused(window) {
                        return;
                    }
                    let session_ = session.read(cx);
                    let place = session_.ask_place(idx);
                    let row = session_
                        .chat()
                        .ask_at(idx)
                        .and_then(|item| place.cursor_row(item, active));
                    if let Some(row) = row {
                        ask_take(&session, idx, active, row, window, cx);
                    }
                }
            })
            // **Esc in the typed answer hands the keys back to the card**, its
            // cursor still on that row: the box keeps every other key, so
            // without this the arrows and the numbers could not be reached
            // again once the caret was in it. What the box has no use for an
            // escape for travels out to here; an escape it uses, it keeps.
            .on_action({
                let card = card.clone();
                move |_: &onehand_ui::kit::input::Escape, window, cx| window.focus(&card, cx)
            })
            // Esc passes on this question rather than refusing the whole form:
            // the card is walked one question at a time, and the key that means
            // "not this one" has to mean it at the same scale the Skip button
            // beside it does.
            .on_action({
                let session = session.clone();
                move |_: &super::QuestionSkip, window, cx| {
                    ask_skip(&session, idx, active, window, cx);
                }
            })
            // A number jumps to the row carrying it, the typed answer's box
            // included -- and a number nobody offered does nothing at all, which
            // is `row` refusing rather than rounding to the nearest.
            .on_action(move |pick: &super::QuestionPick, window, cx| {
                let row = session
                    .read(cx)
                    .chat()
                    .ask_at(idx)
                    .and_then(|item| item.row(active, pick.index));
                if let Some(row) = row {
                    ask_take(&session, idx, active, row, window, cx);
                }
            })
    }
}

/// Take row `index` of the question pinned over the composer, from wherever
/// the keyboard is in the conversation.
///
/// **The card need not hold the keys.** A card parks when the agent chooses,
/// usually while the caret is in the composer, and moving the caret out of a
/// half-written prompt to answer it is worse than a key that reaches the card
/// from where the caret already is. Only the pinned card answers, the oldest
/// of the parked permissions and questions, since it is the only one on
/// screen; a permission in front of it leaves the key doing nothing.
pub(in crate::chat) fn pick_pinned(
    session: &Entity<ChatSession>,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let Some((idx, item)) = pinned_question(session, cx) else {
        return;
    };
    let active = session.read(cx).ask_place(idx).active_field(item);
    let Some(row) = item.row(active, index) else {
        return;
    };
    ask_take(session, idx, active, row, window, cx);
}

/// The pinned card where it is a question: its live index and the question.
fn pinned_question<'a>(session: &Entity<ChatSession>, cx: &'a App) -> Option<(usize, &'a AskItem)> {
    let chat = &session.read(cx).chat();
    match super::pinned(chat)? {
        super::Pinned::Question(idx) => chat.ask_at(idx).map(|item| (idx, item)),
        super::Pinned::Permission(_) => None,
    }
}

/// The pinned question's forward button, from anywhere in the conversation:
/// refused, as the button is, while the question on screen has no answer.
pub(in crate::chat) fn advance_pinned(session: &Entity<ChatSession>, cx: &mut App) {
    let Some((idx, item)) = pinned_question(session, cx) else {
        return;
    };
    let active = session.read(cx).ask_place(idx).active_field(item);
    if item.may_advance(active) {
        ask_advance(session, idx, active, cx);
    }
}

/// The pinned question's Skip, from anywhere in the conversation.
pub(in crate::chat) fn skip_pinned(
    session: &Entity<ChatSession>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some((idx, item)) = pinned_question(session, cx) else {
        return;
    };
    let active = session.read(cx).ask_place(idx).active_field(item);
    ask_skip(session, idx, active, window, cx);
}

/// The question card: the strip of questions, the open one's choices, the box
/// for an answer nobody offered, and what closes it.
///
/// Assembly only. Each part is built by [`AskForm`], because a card that draws
/// four separable regions in one function is one where a change to any of them
/// is read against the other three.
fn ask_form(
    card: gpui::Div,
    session: &Entity<ChatSession>,
    a: &AskItem,
    target: TranscriptItemId,
    idx: usize,
    cx: &App,
) -> gpui::AnyElement {
    let place = session.read(cx).ask_place(idx);
    let form = AskForm {
        session,
        a,
        idx,
        place,
        active: place.active_field(a),
        quick: a.is_quick(),
    };
    let multi_field = a.req.fields.len() > 1;
    let rows = form.choice_rows(cx);
    let custom = form.custom_row(cx);
    let has_custom = custom.is_some();
    let tabs = multi_field.then(|| form.tabs(cx));
    let question = form.question();
    // A single question is said whole by the head, with no tabs and no line
    // of its own: an empty body here stood as a blank band between the
    // head's hairline and the list's.
    let has_lead = tabs.is_some() || question.is_some();
    let lead = has_lead.then(|| {
        card_body()
            .gap_3()
            .children(tabs)
            .children(question.map(|line| {
                div()
                    .w_full()
                    .text_size(TEXT_SM)
                    .line_height(relative(LEADING_TIGHT))
                    .child(line)
            }))
    });
    let body = card
        .children(lead)
        // Only the choices scroll. The tab strip is how the *other* questions
        // are reached and the box below is where an answer nobody offered is
        // written, so both are controls and both stay on the card beside the
        // footer rather than inside the region that can be scrolled away from.
        // **Between two hairlines**, the one over it as the one under it: the
        // list is the part that moves, and the lines say where it starts and
        // where it is cut.
        .children((!rows.is_empty()).then(|| {
            // Without a body over it, the head's own hairline is the one
            // over the list: a second would double it.
            div()
                .w_full()
                .px(CARD_PAD)
                .pt_2()
                .when(has_lead, |list| {
                    list.border_t_1().border_color(cx.palette().border)
                })
                .child(BlockingBody {
                    target,
                    children: rows,
                    inset: CARD_PAD,
                })
        }))
        // **Under a hairline, apart from the list.** On the choices' well it
        // read as one more choice, and the row the scroll had cut in half just
        // above it read as part of it. Below the line it is with the answers
        // that close the card, which take no line of their own after it.
        .children(custom.map(|row| {
            div()
                .w_full()
                .px(CARD_PAD)
                .pt_3()
                .pb_2()
                .border_t_1()
                .border_color(cx.palette().border)
                .child(row)
        }))
        .child(form.footer(cx).when(has_custom, |foot| foot.border_t_0()));

    // No handle means no card on screen to hold the keys -- the boxes and the
    // handle are built in the same pass, so this is only ever the frame a
    // question first appears in.
    match session.read(cx).ask_focus(idx).cloned() {
        Some(focus) => form.keys(body, focus).into_any_element(),
        None => body.into_any_element(),
    }
}

/// A footer button's words with its key beside them, always in sight: the
/// key reaches the card from anywhere in the conversation, so it is worth
/// knowing before the pointer finds the button.
pub(super) fn labelled(words: &'static str, action: &dyn gpui::Action, cx: &App) -> gpui::Div {
    labelled_owned(words, Some(action), cx)
}

/// [`labelled`], for words the agent sent.
pub(super) fn labelled_owned(
    words: impl IntoElement,
    action: Option<&dyn gpui::Action>,
    cx: &App,
) -> gpui::Div {
    div()
        .h_flex()
        .items_center()
        .gap_2()
        .child(words)
        .children(action.and_then(|action| super::key_label(action, cx)))
}
