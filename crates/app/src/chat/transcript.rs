//! The transcript: one element per [`ChatItem`].
//!
//! Follows the design language's **structure** — the block types, the user's
//! right-hand bubble against the agent's full-width lane —
//! while every colour, radius and size comes from
//! `cx.palette()`. That split is deliberate: the palette is this app's look,
//! so no token table is carried anywhere and nothing here can drift away from
//! the rest of the window.
//!
//! Rendering stays **bounded**. Diffs and command output
//! draw one element per line, so an unbounded result would freeze the frame.
//! The caps below are correctness, not tuning.

use super::session::ChatSession;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{App, Entity, IntoElement, ParentElement, Styled, Window, div};
use onehand_core::chat::{ChatItem, NoticeLevel, TranscriptItemId};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;

mod ask;
mod code_view;
mod image_view;
mod metrics;
mod parts;
mod permission;
mod plan;
mod prose;
mod strip;
mod subagent;
pub(in crate::chat) use subagent::{facts as subagent_facts, standing_ink};
mod table_view;
mod tool;
mod user;
pub(in crate::chat) use ask::{advance_pinned, ask, pick_pinned, skip_pinned};
pub(in crate::chat) use permission::answer_pinned;

// The blocking cards' keys, which the keymap binds in the cards' own contexts:
// a question's choices walked, taken, numbered or skipped, and a permission
// allowed or denied.
gpui::actions!(
    question_card,
    [QuestionUp, QuestionDown, QuestionTake, QuestionSkip]
);
gpui::actions!(permission_card, [PermissionAllow, PermissionDeny]);
// The pinned card's answers with a modifier, which the keymap binds over the
// whole conversation so they reach the card from the composer: a permission
// allowed once or always or denied, a question moved on or skipped.
gpui::actions!(
    pinned_card,
    [
        PinnedAllow,
        PinnedAlways,
        PinnedDeny,
        PinnedNext,
        PinnedSkip
    ]
);

/// The one card pinned over the composer: the oldest of the parked
/// permissions and questions, whichever kind it is, by its live index.
pub(in crate::chat) enum Pinned {
    Permission(usize),
    Question(usize),
}

pub(in crate::chat) fn pinned(chat: &onehand_core::chat::Chat) -> Option<Pinned> {
    let perm = chat.pending_permissions().first().map(|(idx, _)| *idx);
    let ask = chat.pending_asks().first().map(|(idx, _)| *idx);
    match (perm, ask) {
        (Some(perm), Some(ask)) if ask < perm => Some(Pinned::Question(ask)),
        (Some(perm), _) => Some(Pinned::Permission(perm)),
        (None, ask) => ask.map(Pinned::Question),
    }
}

/// The key bound to `action` as it stands, overrides included: the binding
/// added last, which is the one that wins. Where a command has a bare key on
/// its card and an Alt one anywhere, the Alt one is registered after it.
fn bound_key(action: &dyn gpui::Action, cx: &App) -> Option<gpui::Keystroke> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let binding = keymap.bindings_for_action(action).last()?;
    let stroke = binding.keystrokes().first()?;
    Some(gpui::AsKeystroke::as_keystroke(stroke).clone())
}

/// The key bound to `action` as it stands, overrides included, drawn as plain
/// words in the ink of the control it sits in: on a button, beside its label,
/// so the key is in sight without hovering for it.
fn key_label(action: &dyn gpui::Action, cx: &App) -> Option<gpui::AnyElement> {
    let stroke = bound_key(action, cx)?;
    Some(
        div()
            .flex_none()
            .child(onehand_ui::key_cap(stroke).bare())
            .into_any_element(),
    )
}

/// Take the question card's row numbered `index + 1`, the free-text box
/// included; a number nobody offered does nothing.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = question_card, no_json)]
pub struct QuestionPick {
    pub index: usize,
}
/// Scroll what holds the keyboard in the conversation: an opened cluster's
/// box or a subagent's float, and past its end the conversation.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = transcript, no_json)]
pub struct Scroll {
    pub to: onehand_ui::Travel,
}

gpui::actions!(transcript, [ToComposer]);

pub(in crate::chat) use image_view::open as show_image;
use metrics::LINE_H;
pub(in crate::chat) use metrics::{
    BLOCK_GAP, CONTENT_COLUMN, FOLD_INDENT, PART_GAP, TEXT, TEXT_SM, TIGHT_GAP, TUCK, TURN_GAP,
};
pub(in crate::chat) use parts::{WorkingLine, working_text};
pub(in crate::chat) use permission::permission;
use plan::plan;
use prose::{agent, thought};
pub(in crate::chat) use strip::turn_summary;
pub use strip::{Held, activity_group, block, cluster, section_group};
use tool::tool;
use user::user;

/// Render one transcript item.
///
/// `target` addresses fold toggles back into the model, and carries whether the
/// item came from the read-only resumed history or the live tail: history and
/// live items are two collections, so a fold addressed by render position lands
/// in the wrong one.
/// How much room the block is being drawn in, and whether it is one of a
/// group's own rows.
///
/// One value rather than three arguments threaded through a dozen signatures,
/// and the two facts travel together because they are read off the same frame:
/// a caller that passed a fresh width beside a stale panel height would be
/// sizing one half of a block against a layout the other half never saw.
#[derive(Clone)]
pub struct Room {
    /// The panel's own height, for the blocks that bound themselves against the
    /// room they have rather than against the window.
    pub well: Option<gpui::Pixels>,
    /// A column too short to hold a block off its edges and still leave a line
    /// worth reading.
    pub narrow: bool,
    /// What scrolls round it.
    pub within: Within,
    /// Whether the line of the block over it already says how long the work
    /// took.
    pub timed: bool,
}

/// What a block is scrolled by, which decides whether it may scroll inside
/// itself: a wheel over the conversation passes two boxes at most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Within {
    /// The conversation alone: a cluster is held to a ceiling, and a step's
    /// box scrolls.
    Pane,
    /// A block's or a cluster's own box in it: a step's box shows a few lines and does not
    /// scroll down.
    Cluster,
    /// A subagent's float, a scrolling box over the pane: a cluster stands at
    /// its full height, and a step's box scrolls.
    Float,
}

impl Room {
    pub fn new(well: Option<gpui::Pixels>, narrow: bool) -> Self {
        Self {
            well,
            narrow,
            within: Within::Pane,
            timed: false,
        }
    }

    pub fn within(self, within: Within) -> Self {
        Self { within, ..self }
    }

    /// How tall a cluster's box may stand: half the panel at most, so what it
    /// belongs to stays in sight.
    pub fn ceiling(&self, rem: gpui::Pixels) -> gpui::Pixels {
        let most = metrics::CLUSTER_MAX_H.to_pixels(rem);
        self.well.map_or(most, |well| most.min(well / 2.))
    }
}

pub fn item(
    session: &Entity<ChatSession>,
    it: &ChatItem,
    target: TranscriptItemId,
    room: Room,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let chat = &session.read(cx).chat();
    // Only an answer has a footer, and only its turn's last one draws it.
    let turn = matches!(it, ChatItem::Agent(_))
        .then(|| chat.turn_answer(target))
        .flatten();
    let body = match it {
        // onehand's own note to the agent (a worker's news to its lead) is a
        // remark, not the person's words: no prompt's controls, no fork. Its
        // first line is the remark; what it quotes is folded under it, as a
        // failure's attached text is.
        ChatItem::User(u) if u.note => {
            let (head, quoted) = u.text.split_once('\n').unwrap_or((&u.text, ""));
            let detail = (!quoted.is_empty()).then(|| notice_detail(session, target, quoted, cx));
            notice_divider(head, None, detail, cx)
        }
        ChatItem::User(u) => {
            let fork = chat.fork_point(target).is_some();
            user(u, session, target, room, fork, cx).into_any_element()
        }
        ChatItem::Agent(md) => {
            agent(session, md, target, turn, room.timed, window, cx).into_any_element()
        }
        ChatItem::Thought(th) => thought(session, th, target, window, cx).into_any_element(),
        ChatItem::Tool(t) => tool(session, t, target, room.within, cx).into_any_element(),
        ChatItem::Plan(p) => plan(session, p, target, cx).into_any_element(),
        ChatItem::Permission(p) => {
            permission(session, p, target, room.well, 0, cx).into_any_element()
        }
        ChatItem::Ask(a) => ask(session, a, target, 0, cx).into_any_element(),
        ChatItem::Subagent(card) => subagent::subagent(session, card, cx),
        // Planned into no row, so never asked for.
        ChatItem::Woke(_) => div().into_any_element(),
        ChatItem::Switched(note) => {
            let text = note.said();
            notice(&text, NoticeLevel::Info, false, None, None, None, cx).into_any_element()
        }
        ChatItem::Notice {
            text,
            level,
            detail,
        } => {
            // The adapter is gone and this is what said so: the way back is
            // named by the key the keymap binds now.
            let lost = chat.link == onehand_core::chat::Link::Lost
                && matches!(target, TranscriptItemId::Live(i) if i + 1 == chat.items.len());
            let restart = lost
                .then(|| {
                    onehand_ui::key_cap_for(&crate::shell::RestartSession, Some("Shell"), window)
                })
                .flatten();
            // Live by the rule the rail reads: a failed turn until a prompt
            // follows it, a lost agent while it is lost. Any other failure (an
            // error answering a Stop, a resume that fell back) is past at once.
            let past = match level {
                NoticeLevel::Failed | NoticeLevel::CutShort(_) => prompted_after(chat, target),
                NoticeLevel::Error => !lost,
                NoticeLevel::Info | NoticeLevel::Stopped => false,
            };
            // The way to carry on a turn stopped at a limit, while it is the
            // ending standing.
            let carry_on =
                (matches!(level, NoticeLevel::CutShort(_)) && !past && chat.stopped_at_limit())
                    .then_some(session);
            let detail = detail.as_deref().map(|detail| (session, target, detail));
            // A session kept waiting by its host's busy sessions offers to
            // restart that host's service now, in place of the key that
            // would only find it waiting again.
            match lost
                .then(|| session.read(cx).chat().host_waiting().cloned())
                .flatten()
            {
                Some(host) => host_waiting(text, session, host, cx),
                None => {
                    notice(text, *level, past, restart, detail, carry_on, cx).into_any_element()
                }
            }
        }
    };

    // Width is owned by the pane's run so an activity summary drawn by the
    // pane and the steps rendered here always share the same two edges.
    div().w_full().min_w_0().child(body)
}

// ── notice ──────────────────────────────────────────────────────────────────

/// A line the session says about itself.
///
/// A remark is a divider across the column (see [`notice_shape`]). An error
/// is not a remark: it may run to a whole stack, and between two rules it read
/// as one more caption. So an error and the failure a turn ended on are the
/// waiting cards' neutral shell, flat as history is, the alert mark in the
/// danger ink, the words in the body ink beside it, and the key that brings a
/// lost agent back. The failure a turn ended on says so in a title.
///
/// **Only while nothing has been asked since.** A failure a later prompt has
/// moved past no longer needs the person: it keeps its mark and its words, in
/// the muted ink, as the record of what happened, so a conversation scrolled
/// back through is not a column of alarms already answered.
fn notice(
    text: &str,
    level: NoticeLevel,
    past: bool,
    restart: Option<onehand_ui::KeyCap>,
    detail: Option<(&Entity<ChatSession>, TranscriptItemId, &str)>,
    carry_on: Option<&Entity<ChatSession>>,
    cx: &App,
) -> impl IntoElement + use<> {
    // What the agent attached, folded.
    let detail = detail.map(|(session, target, detail)| notice_detail(session, target, detail, cx));
    let (failed, past) = match notice_shape(level, past) {
        NoticeShape::Divider => return notice_divider(text, restart, detail, cx),
        NoticeShape::Card { failed, past } => (failed, past),
        NoticeShape::CutShort { cut, past } => {
            return cut_short(cut, text, past, carry_on, cx);
        }
    };
    let (tone, words) = match past {
        true => (cx.palette().muted_foreground, cx.palette().muted_foreground),
        false => (crate::theme::status_ink(cx).danger, cx.palette().foreground),
    };
    onehand_ui::record_box(cx)
        .child(
            div()
                .h_flex()
                .items_start()
                .gap_2()
                .px_3()
                .py_2()
                .text_size(TEXT_SM)
                .child(
                    // Held to the first line's height, so words that wrap keep the
                    // mark beside their start.
                    div()
                        .h(metrics::LINE_SM)
                        .flex_none()
                        .h_flex()
                        .items_center()
                        .text_color(tone)
                        .child(onehand_ui::glyph(Icon::TriangleAlert).beside_meta()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .v_flex()
                        .gap_1()
                        .when(failed, |column| {
                            column
                                .child(div().text_color(tone).font_semibold().child("Turn failed"))
                        })
                        // In a box that may shrink: bare text in a flex row measures
                        // its whole line as its least width, so an adapter's long
                        // error ran out past the column.
                        .child(div().min_w_0().text_color(words).child(text.to_string()))
                        .children(restart.map(|key| restart_line(key).text_color(words)))
                        .children(detail),
                ),
        )
        .into_any_element()
}

/// A turn the agent cut short: the neutral card, flat, with no alarm in it,
/// since nothing broke. What stopped it heads it and what that means follows,
/// in core's words, and after a limit the way to carry on.
fn cut_short(
    cut: onehand_core::chat::CutShort,
    text: &str,
    past: bool,
    carry_on: Option<&Entity<ChatSession>>,
    cx: &App,
) -> gpui::AnyElement {
    let (head, words) = match past {
        true => (cx.palette().muted_foreground, cx.palette().muted_foreground),
        false => (cx.palette().foreground, cx.palette().foreground),
    };
    let button = carry_on.map(|session| {
        // Still while the agent is owed the conversation: it would go
        // without it.
        let waits = session.read(cx).chat().carrying_on_waits();
        let why = waits.map(|why| why.hint());
        let session = session.clone();
        crate::controls::action("continue-after-limit")
            .secondary()
            .short()
            .label("Continue")
            .refuses(why)
            .on_click(move |_, _, cx: &mut App| {
                session.update(cx, |session, cx| session.continue_after_limit(cx));
            })
    });
    onehand_ui::record_box(cx)
        .child(
            div()
                .h_flex()
                .items_start()
                .gap_2()
                .px_3()
                .py_2()
                .text_size(TEXT_SM)
                .child(
                    div()
                        .h(metrics::LINE_SM)
                        .flex_none()
                        .h_flex()
                        .items_center()
                        .text_color(cx.palette().muted_foreground)
                        .child(onehand_ui::glyph(Icon::Info).beside_meta()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .v_flex()
                        .gap_1()
                        .child(div().text_color(head).font_semibold().child(cut.title()))
                        .child(div().min_w_0().text_color(words).child(text.to_string()))
                        .children(button.map(|button| div().h_flex().pt_1().child(button))),
                ),
        )
        .into_any_element()
}

/// How a notice draws.
#[derive(Debug, PartialEq)]
enum NoticeShape {
    /// Words between two rules across the column.
    Divider,
    /// The neutral card: `failed` for the failure a turn ended on, which
    /// takes a title; `past` once a prompt followed.
    Card { failed: bool, past: bool },
    /// The same card for a turn the agent cut short, with no alarm in it.
    CutShort {
        cut: onehand_core::chat::CutShort,
        past: bool,
    },
}

/// A remark is the session speaking about itself in passing, a line across
/// the column. An error and the failure a turn ended on are cards: an error
/// can run long, and between two rules it read as a caption.
fn notice_shape(level: NoticeLevel, past: bool) -> NoticeShape {
    match level {
        NoticeLevel::Info | NoticeLevel::Stopped => NoticeShape::Divider,
        NoticeLevel::CutShort(cut) => NoticeShape::CutShort { cut, past },
        NoticeLevel::Error => NoticeShape::Card {
            failed: false,
            past,
        },
        NoticeLevel::Failed => NoticeShape::Card { failed: true, past },
    }
}

/// A notice as a line across the column: its words centred between two
/// hairlines, the key that brings a lost agent back after them, and what the
/// agent attached folded underneath.
fn notice_divider(
    text: &str,
    restart: Option<onehand_ui::KeyCap>,
    detail: Option<gpui::AnyElement>,
    cx: &App,
) -> gpui::AnyElement {
    let (ink, rule) = (cx.palette().muted_foreground, cx.palette().border);
    let line = || div().flex_1().min_w(RULE_MIN_W).h_px().bg(rule);
    div()
        .v_flex()
        .items_center()
        .gap_1()
        .w_full()
        .min_w_0()
        .text_xs()
        .text_color(ink)
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .min_h(LINE_H)
                .child(line())
                .child(div().min_w_0().flex_shrink(1.).child(text.to_string()))
                .child(line()),
        )
        // On a line of its own, as the details are: beside the words it took
        // their width, and in a narrow dock a lost agent's error wrapped word
        // by word.
        .children(restart.map(restart_line))
        .children(detail)
        .into_any_element()
}

/// The line saying the session waits on `host`'s busy sessions, with
/// *Restart now* under it: the shell asks before the service is restarted.
fn host_waiting(
    text: &str,
    session: &Entity<ChatSession>,
    host: onehand_core::workspace::HostName,
    cx: &App,
) -> gpui::AnyElement {
    let session = session.clone();
    let restart = crate::controls::action("host-restart-now")
        .secondary()
        .short()
        .label("Restart now")
        .on_click(move |_, _, cx| {
            let host = host.clone();
            session.update(cx, |_, cx| {
                cx.emit(super::session::ChatEvent::RestartHost(host))
            });
        });
    div()
        .v_flex()
        .items_center()
        .gap_1()
        .w_full()
        .child(notice_divider(text, None, None, cx))
        .child(restart)
        .into_any_element()
}

/// The way back to a lost agent: the key the keymap binds now, named.
fn restart_line(key: onehand_ui::KeyCap) -> gpui::Div {
    div()
        .h_flex()
        .items_center()
        .gap_1()
        .child("Restart the agent with")
        .child(key)
}

/// The least a divider's rule shrinks to beside long words, so the line
/// still reads as one.
const RULE_MIN_W: gpui::Rems = gpui::rems(1.);

/// What the agent attached to a failure beside its message: machine text,
/// folded under the words a person reads first, and opened on request.
fn notice_detail(
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    detail: &str,
    cx: &App,
) -> gpui::AnyElement {
    let open = session.read(cx).section_is_open(target);
    let session = session.clone();
    let toggle = parts::show_more(
        ("notice-detail", fold_key(target)),
        if open { "Hide details" } else { "Show details" },
        cx,
    )
    .on_click(move |_, _, cx: &mut App| {
        session.update(cx, |session, cx| {
            session.toggle_section(target);
            cx.notify();
        });
    });
    div()
        .v_flex()
        .items_start()
        .gap_1()
        .child(toggle)
        .when(open, |column| {
            column.child(
                div()
                    .w_full()
                    .min_w_0()
                    .font_family(cx.palette().mono_font_family.clone())
                    .text_size(crate::tokens::CODE_TEXT)
                    .child(detail.to_string()),
            )
        })
        .into_any_element()
}

/// Whether a prompt was sent after `target`, which moves a failure there into
/// the record.
fn prompted_after(chat: &onehand_core::chat::Chat, target: TranscriptItemId) -> bool {
    // A card holds no prompts, and none of its items is found here.
    chat.addressed()
        .skip_while(|(at, _)| *at != target)
        .skip(1)
        .any(|(_, item)| matches!(item, ChatItem::User(_)))
}

/// A stable element id per item. History and live indices overlap, so the
/// source has to be part of the key or two items share one id.
pub(super) fn fold_key(target: TranscriptItemId) -> usize {
    match target {
        TranscriptItemId::History(i) => i * 2,
        TranscriptItemId::Live(i) => i * 2 + 1,
        // Hashed with its card, the top bit set so no conversation index
        // could reach it.
        TranscriptItemId::InCard { card, index } => {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (card, index).hash(&mut hasher);
            hasher.finish() as usize | (1 << (usize::BITS - 1))
        }
    }
}

/// The live-items index, or `None` for a history item.
///
/// Only live items are answerable: a permission replayed from the archive
/// carries an rpc id that no running adapter ever issued.
fn live_index(target: TranscriptItemId) -> Option<usize> {
    match target {
        TranscriptItemId::Live(i) => Some(i),
        TranscriptItemId::History(_) | TranscriptItemId::InCard { .. } => None,
    }
}

#[cfg(test)]
mod block_tests;
#[cfg(test)]
mod closing_tests;
#[cfg(test)]
mod key_tests;
#[cfg(test)]
mod mark_tests;
#[cfg(test)]
mod strain_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod timing;
