use super::Room;
use super::fold_key;
use super::metrics::{
    BUBBLE_MAX, BUBBLE_TAIL_GAP, HAIR_GAP, PROMPT_FADE, PROMPT_H, STACK_GAP, THUMB_H, THUMB_W,
    TIGHT_GAP, USER_BUBBLE_MAX, USER_BUBBLE_MAX_NARROW,
};
use super::parts::{copy_button, fork_button, show_all, show_more};
use crate::chat::session::ChatSession;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, StyledImage as _, Window, div, relative,
};
use onehand_core::chat::{TranscriptItemId, UserMsg};
use onehand_ui::Layout;
use onehand_ui::Paint;

/// Attachment rows drawn under a prompt before the rest are counted.
const MAX_ATTACHMENT_ROWS: usize = 8;

// ── user prompt — filled, shrink-to-fit, against the right edge ─────────────

// A prompt is drawn as typed, not through the Markdown renderer that makes an
// answer selectable: rendering it would turn `**/*.rs` into bold, misquoting
// the person. So it cannot be drag-selected and carries a Copy instead. Two
// ways out were weighed and declined for now: a read-only editor per prompt
// (an entity cached per prompt, a click taking focus off the composer,
// selection still stopping at the block's edge), or plain text taking part in
// the window-wide selection as Markdown's runs do, which a diff's columns
// would also need.

/// What the user asked, on its own side of the column.
///
/// **The side is the label.** Every other block in the transcript is the
/// agent's, so the one thing a reader scanning back through a long
/// conversation is looking for — where they last asked something — is also the
/// only thing that has to be findable without reading. A fill alone said that
/// when the transcript was two blocks long; twenty blocks down it is one more
/// box among boxes, while an edge is still an edge.
///
/// **What was handed over is not what was typed, so it sits outside the
/// bubble.** A picture inside the fill reads as part of the sentence and is
/// bounded by the sentence's box; a prompt that was nothing but a screenshot
/// drew an empty filled card above it, which says the user sent a blank
/// message. Both keep the right edge, because the edge is what says whose they
/// are, and the files come first — they were handed over before the question
/// was asked about them.
///
/// Over it all, when it was sent, where that is known.
/// `fork` says whether the prompt can be forked from.
pub(super) fn user(
    u: &UserMsg,
    session: &Entity<ChatSession>,
    target: TranscriptItemId,
    room: Room,
    fork: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let uid = fold_key(target);
    let over = u.attachments.len().saturating_sub(MAX_ATTACHMENT_ROWS);
    let share = match room.narrow {
        true => USER_BUBBLE_MAX_NARROW,
        false => USER_BUBBLE_MAX,
    };

    div()
        .v_flex()
        .items_end()
        // Tighter than the gap between blocks, because these are the parts of
        // one thing said: what was handed over, the sentence asking about it,
        // and whatever is offered underneath.
        .gap(STACK_GAP)
        .w_full()
        .children(
            u.sent_said(onehand_core::Now::read().secs, &chrono::Local)
                .map(|said| sent(said, cx)),
        )
        .children((!u.attachments.is_empty()).then(|| {
            div()
                // **A strip, not a column.** Handed over together, they were
                // handed over at once, and stacked they pushed the question
                // itself further off the screen with every file added.
                .h_flex()
                .flex_wrap()
                .justify_end()
                .items_end()
                .gap(STACK_GAP)
                .max_w(relative(share))
                .children(
                    u.attachments
                        .iter()
                        .take(MAX_ATTACHMENT_ROWS)
                        .enumerate()
                        .map(|(i, a)| {
                            let id = gpui::ElementId::NamedInteger(
                                format!("plate-{uid}").into(),
                                i as u64,
                            );
                            attachment(a, id, cx)
                        }),
                )
                .when(over > 0, |list| {
                    list.child(
                        div()
                            .h(THUMB_H)
                            .h_flex()
                            .items_center()
                            .text_xs()
                            .text_color(cx.palette().muted_foreground)
                            .children(
                                onehand_ui::Cut::more(over)
                                    .of(onehand_ui::Noun::new("attachment", "attachments"))
                                    .words(),
                            ),
                    )
                })
        }))
        .children((!u.text.trim().is_empty()).then(|| Prompt {
            key: uid,
            text: u.text.clone().into(),
            share,
            session: session.clone(),
            target,
            fork,
        }))
}

/// When a prompt was sent, on one line whatever the room.
pub(super) fn sent(said: String, cx: &App) -> gpui::Div {
    div()
        .flex_none()
        .whitespace_nowrap()
        .text_xs()
        .text_color(cx.palette().muted_foreground)
        .debug_selector(|| "prompt-sent".into())
        .child(said)
}

/// The bubble and the controls under it, copy and, where the prompt can be
/// forked from, fork: shown while the message is pointed at and while either
/// holds the keyboard's focus.
///
/// **An element of its own, because it has to remember what the frame does
/// not**: whether the message is pointed at, which is keyed state, and keyed
/// state needs the window.
///
/// **The hover belongs to the whole message, not to the control it reveals**,
/// so the region that answers is the thing somebody is pointing at. Hidden, the
/// control keeps its place, so the message does not move as it appears.
#[derive(IntoElement)]
struct Prompt {
    key: usize,
    text: SharedString,
    share: f32,
    session: Entity<ChatSession>,
    target: TranscriptItemId,
    fork: bool,
}

impl RenderOnce for Prompt {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = self.key;
        let hovered = window.use_keyed_state(("prompt-hovered", key), cx, |_, _| false);
        // The button's own focus handle, which the button keys by its id
        // under the element that holds it: a control reached by the keyboard
        // shows without the pointer.
        let copy_id = ("prompt-copy", key);
        let fork_id = ("prompt-fork", key);
        let [focus, fork_focus] = [copy_id, fork_id].map(|id| {
            window.with_id(("prompt", key), |window| {
                window
                    .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            })
        });
        let shown = *hovered.read(cx) || focus.is_focused(window) || fork_focus.is_focused(window);
        // **Cut at a height, the rest behind *Show all***: a long prompt
        // pasted in pushed everything the agent did with it off the screen.
        // Whether it runs past the cut is last frame's measurement of the
        // whole text, as the pinned cards read their own; the canvas asks
        // for one more frame only when it changed.
        let open = self.session.read(cx).prompt_is_open(self.target);
        let tall = window.use_keyed_state(("prompt-height", key), cx, |_, _| gpui::px(0.));
        let cut = PROMPT_H.to_pixels(window.rem_size());
        let overflows = *tall.read(cx) > cut;
        let measure = gpui::canvas(
            move |bounds, window, cx| {
                if *tall.read(cx) != bounds.size.height {
                    tall.update(cx, |h, _| *h = bounds.size.height);
                    // After this frame: a refresh asked for mid-draw is
                    // dropped.
                    window.defer(cx, |window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        // The bubble's own surface, which the fade ends on.
        let surface = cx.palette().bubble_fill;
        let toggle = (overflows || open).then(|| {
            let session = self.session.clone();
            let target = self.target;
            show_more(
                ("prompt-more", key),
                match open {
                    true => "Show less".to_string(),
                    false => show_all(self.text.lines().count()),
                },
                cx,
            )
            .on_click(move |_, _, cx: &mut App| {
                session.update(cx, |session, cx| {
                    session.toggle_prompt(target);
                    cx.notify();
                });
            })
        });

        div()
            .id(("prompt", key))
            .debug_selector(|| "prompt".into())
            .v_flex()
            .items_end()
            // The control belongs to the bubble rather than following it.
            .gap(BUBBLE_TAIL_GAP)
            // A set width, not a cap: shrunk to the bubble, this box left the
            // bubble's own share of it unresolved while the row was measured,
            // so the text was measured on one width and drawn wrapped on
            // another, and spilled over the blocks under it.
            .w(relative(self.share))
            .on_hover(move |on, _, cx| {
                hovered.update(cx, |hovered, cx| {
                    *hovered = *on;
                    cx.notify();
                });
            })
            // The prompt's bubble: a grey surface, so the reader's
            // own words stand out of a column that is otherwise the agent's
            // without taking the primary's blue, which is for the one thing to
            // press.
            .child(
                // The size on the surface itself, the prose's, so the
                // bubble's words read at the transcript's size.
                onehand_ui::prompt_bubble(BUBBLE_MAX, super::metrics::TEXT)
                    // A bubble caps itself at four fifths of its parent;
                    // the share above and the content's own cap already bound
                    // the width.
                    .max_w_full()
                    .child(
                        div()
                            .relative()
                            .when(!open, |clip| clip.max_h(PROMPT_H).overflow_hidden())
                            .child(
                                div()
                                    .relative()
                                    .child(prompt_text(&self.text, cx))
                                    .child(measure),
                            )
                            .when(overflows && !open, |clip| {
                                clip.child(
                                    div()
                                        .absolute()
                                        .bottom_0()
                                        .left_0()
                                        .right_0()
                                        .h(PROMPT_FADE)
                                        .bg(gpui::linear_gradient(
                                            180.,
                                            gpui::linear_color_stop(surface.alpha(0.), 0.),
                                            gpui::linear_color_stop(surface, 1.),
                                        )),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    // Always shown, and first, unlike the controls beside it:
                    // it is what says the prompt goes on past the cut.
                    .children(toggle)
                    .child(
                        // Clear rather than hidden: a hidden control takes no
                        // focus, and Tab is how the keyboard shows these.
                        div()
                            .h_flex()
                            .when(!shown, |acts| acts.opacity(0.))
                            .child(copy_button(
                                copy_id,
                                self.text.clone(),
                                "Copy the prompt",
                                cx,
                            ))
                            .children(
                                self.fork
                                    .then(|| fork_button(fork_id, &self.session, self.target, cx)),
                            ),
                    ),
            )
    }
}

/// How much of the prompt's ink a code span's chip takes on its bubble:
/// enough to set the span off the grey, not so much it reads as a button.
const CODE_CHIP_ALPHA: f32 = 0.12;

/// What the user typed, with the spans they fenced in backticks set apart.
///
/// **Drawn as typed, and this is the one exception.** A prompt run through the
/// markdown renderer would turn `**/*.rs` into bold and `# 1` into a heading —
/// the transcript misquoting the person who wrote it — so the text is drawn
/// verbatim. A backtick pair is the one mark a reader means as markup even here,
/// because it is how they say "this is a name, not a word", and losing it makes
/// a path in the middle of a sentence unfindable.
///
/// Only *matched* pairs count. A lone backtick is a backtick, which is what
/// somebody typing about shell quoting meant by it.
fn prompt_text(text: &str, cx: &App) -> gpui::AnyElement {
    let spans = code_spans(text);
    if spans.is_empty() {
        // Nothing to set apart, so nothing pays for the run machinery.
        return div().child(text.to_string()).into_any_element();
    }
    let chip = gpui::HighlightStyle {
        // **A fill, and no corner.** A highlight run paints a rectangle behind
        // its glyphs and there is no radius on it — the rounded chip this wants
        // would need the text laid out by hand. The fill and the face together
        // are still enough to read as one.
        // The bubble's own ink, thinned, so the chip shows on its grey in
        // either theme.
        background_color: Some(cx.palette().said.opacity(CODE_CHIP_ALPHA)),
        color: Some(cx.palette().said),
        ..Default::default()
    };
    let mono = cx.palette().mono_font_family.clone();
    gpui::StyledText::new(text.to_string())
        .with_highlights(spans.iter().map(|range| (range.clone(), chip)))
        .with_font_family_overrides(spans.into_iter().map(|range| (range, mono.clone())))
        .into_any_element()
}

/// The byte ranges of every matched backtick pair, contents only, in order.
///
/// Returned sorted and non-overlapping because both run APIs require it, and a
/// scan that pairs each opening tick with the next closing one is sorted by
/// construction.
fn code_spans(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    for (at, c) in text.char_indices() {
        if c != '`' {
            continue;
        }
        match open.take() {
            // An empty pair marks nothing, and a zero-width run is a run the
            // layout has to carry for no glyph.
            Some(from) if at > from => out.push(from..at),
            Some(_) => {}
            None => open = Some(at + 1),
        }
    }
    out
}

/// One attached file: what it is, and — for a picture — what it looks like.
///
/// **The prompt is what the user wrote plus what they handed over, and "3
/// attachment(s)" is neither.** A count cannot be checked against what was
/// meant to be sent, so the mistake it hides — the wrong screenshot — reads as
/// correct right up until the answer is about the wrong picture. The name can
/// be wrong *visibly*; the thumbnail can be wrong at a glance.
///
/// The image is addressed **by path**, which is what makes it affordable here:
/// gpui loads and caches a path-sourced image off the UI thread, so a row
/// redrawn on every streamed chunk costs a cache lookup rather than a decode.
/// The archive keeps paths and not bytes, so this is also the only form the
/// picture still exists in once the conversation is reopened — and a file that
/// has since moved simply leaves the row as its name.
fn attachment(
    a: &onehand_core::attachment::AttachmentSnapshot,
    id: gpui::ElementId,
    cx: &App,
) -> impl IntoElement {
    use onehand_core::attachment::{AttachmentDelivery, AttachmentKind};
    let unavailable = a.delivery == AttachmentDelivery::Unavailable;
    // Nothing to show for a file that was never sent: the thumbnail would say
    // the agent saw this picture.
    let thumbnail = (a.kind == AttachmentKind::Image && !unavailable).then(|| a.path.clone());
    let name = SharedString::from(a.name.clone());
    // An attachment the agent never received is the one thing about this plate
    // that changes the answer, so it is spelled out.
    let shown = plate(
        id,
        thumbnail.clone(),
        name.clone(),
        unavailable.then_some("not sent"),
        cx,
    );
    match thumbnail {
        Some(path) => opens(shown, "Show this image".into(), cx, move |window, cx| {
            super::image_view::open(path.clone(), name.clone(), window, cx);
        }),
        None => shown,
    }
}

/// One attached file as a plate, in the transcript and in the tray of staged
/// files alike, so a picture reads the same before it is sent as after.
///
/// **One plate whatever is on it.** A picture fills it and a file leaves it
/// bare, so a prompt that handed over both is a strip of one kind of thing
/// rather than a picture beside a chip of some other height. The name sits at
/// the foot of the plate: a preview is read as the thing itself, and the name
/// is its caption rather than its label. `note` is a word in the danger ink
/// after the name, where the file did not or cannot go, and the plate's edge
/// takes the same ink.
pub(in crate::chat) fn plate(
    id: impl Into<gpui::ElementId>,
    picture: Option<std::path::PathBuf>,
    name: SharedString,
    note: Option<&'static str>,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let danger = crate::theme::status_ink(cx).danger;
    div()
        .id(id)
        .relative()
        .flex_none()
        .w(THUMB_W)
        .h(THUMB_H)
        .overflow_hidden()
        .rounded(cx.palette().radius)
        .border_1()
        .border_color(match note {
            Some(_) => danger,
            None => cx.palette().border,
        })
        // A fill of its own, so a bare plate reads as a thing and not a hole
        // in whatever surface it rests on.
        .bg(cx.palette().secondary)
        .child(match picture {
            // Cropped to fill the plate rather than fitted inside it: fitted,
            // a wide screenshot was a sliver in a box of mostly nothing.
            Some(path) => gpui::img(path)
                .size_full()
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element(),
            // A file other than a picture takes the file mark over its name,
            // so the plate is not read as a preview still loading.
            None => div()
                .size_full()
                .h_flex()
                .items_center()
                .justify_center()
                .child(
                    onehand_ui::glyph(onehand_ui::Icon::File)
                        .text_color(cx.palette().muted_foreground),
                )
                .into_any_element(),
        })
        .child(
            div()
                // Over the foot of the plate rather than under it: the plate is
                // a fixed size, and a caption taking a row of its own would
                // make every attachment two different heights again depending
                // on whether its name wrapped.
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h_flex()
                .items_center()
                .gap(TIGHT_GAP)
                .px(TIGHT_GAP)
                // The page's own fill under the name, so it reads over a
                // picture of any colour, and the name in full ink.
                .py(HAIR_GAP)
                .bg(cx.palette().background)
                // Scaled to the plate, not to the chrome around it.
                .text_size(crate::tokens::MICRO_TEXT)
                .text_color(cx.palette().foreground)
                .child(div().min_w_0().truncate().child(name))
                .children(note.map(|note| div().flex_none().text_color(danger).child(note))),
        )
}

/// A plate that does something when pressed: the pointer, an edge that steps
/// up under it, since a fill would be lost behind a picture, and `tip`.
#[expect(
    clippy::disallowed_methods,
    reason = "a prompt that opens, made by hand, which no shared builder draws"
)]
pub(in crate::chat) fn opens(
    plate: gpui::Stateful<gpui::Div>,
    tip: SharedString,
    cx: &App,
    on_press: impl Fn(&mut Window, &mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    let edge = cx.palette().muted_foreground;
    plate
        .cursor_pointer()
        .hover(move |plate| plate.border_color(edge))
        .tooltip(onehand_ui::tip(move |window, cx| {
            onehand_ui::Tip::new(tip.clone()).build(window, cx)
        }))
        .on_click(move |_, window, cx| on_press(window, cx))
}
