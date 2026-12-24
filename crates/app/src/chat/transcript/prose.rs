use super::fold_key;
use super::metrics::{
    CODE_BLOCK_PAD, FOLD_INDENT, MAX_CODE_BLOCK_H, PARAGRAPH_GAP, TEXT_SM, TIGHT_GAP,
};
use super::parts::{
    WorkingLine, copy_button, copy_turn_button, fold_box, fold_line, show_more, working_text,
};
use crate::chat::session::ChatSession;
use crate::tokens::LEADING;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, relative,
};
use onehand_core::chat::{Md, Reply, Thought, TranscriptItemId, TurnAnswer, TurnEnding};
use onehand_ui::Layout;
use onehand_ui::MarkdownStyle;
use onehand_ui::Paint;

// ── agent answer ────────────────────────────────────────────────────────────

/// One block of the agent's answer, and the footer closing its turn.
///
/// **A turn is one thing said by one speaker, and it is what the footer marks
/// — not this block.** An answer interrupted by three tool calls arrives as
/// four `Agent` items, so the model says which block closes a turn
/// (`Chat::turn_answer`) and only that one carries the footer.
pub(super) fn agent(
    session: &Entity<ChatSession>,
    md: &Md,
    target: TranscriptItemId,
    turn: Option<TurnAnswer>,
    // The line over the turn's work says how long it took.
    timed: bool,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    // Not while the turn is still arriving: a Copy offered mid-stream copies
    // whatever had landed by the click, silently.
    let footer = turn
        .as_ref()
        .filter(|t| t.is_last && !t.is_active)
        .map(|t| {
            let said = timed && t.ending == TurnEnding::Finished && t.reply != Reply::None;
            (t.reply, t.closing_line().filter(|_| !said))
        })
        .filter(|(reply, closing)| *reply != Reply::None || closing.is_some());
    let ink = words_ink(target, turn.as_ref().is_some_and(|t| t.progress), cx);

    div()
        .debug_selector(|| "agent-words".into())
        .v_flex()
        .gap_2()
        .w_full()
        .child(md_view(session, md, ink, window, cx))
        // **Always drawn, not waiting for the pointer**: a control that
        // appears under it is one nobody finds who was not already reaching
        // for it, and a footer that appears pushes the conversation down by
        // its own height as the reader crosses the answer.
        .children(footer.map(|(reply, closing)| {
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(cx.palette().muted_foreground)
                .children(copy_turn_button(session, target, reply, cx))
                .children(closing)
        }))
}

/// The ink of the agent's words: its answer and its latest stand out, and what
/// it said on the way steps back in place once work follows. A subagent's float
/// holds one errand's record, and reads evenly.
pub(super) fn words_ink(target: TranscriptItemId, progress: bool, cx: &App) -> Hsla {
    let palette = cx.palette();
    match (target, progress) {
        (TranscriptItemId::InCard { .. }, _) => palette.foreground,
        (_, true) => palette.muted_foreground,
        (_, false) => palette.said,
    }
}

/// The parsed markdown for `md`, its words in `ink`; code and tables keep the
/// content's.
///
/// Falls back to the raw source rather than rendering nothing: a block the
/// cache has not seen is a bug, but a *silent* one would be a transcript with
/// a hole in it.
pub(super) fn md_view(
    session: &Entity<ChatSession>,
    md: &Md,
    ink: Hsla,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    match session.read(cx).md_view(md) {
        Some(state) => onehand_ui::markdown_view(state)
            .selectable(true)
            // On the view itself, which sets an ink of its own over one it
            // would inherit.
            .text_color(ink)
            .style(prose_style(window, cx))
            // **The language, beside the copy**, in the one corner the
            // renderer opens on a block.
            .code_block_actions(|block, _, cx| {
                let code = block.code.clone();
                div()
                    .h_flex()
                    .items_center()
                    .gap(TIGHT_GAP)
                    .children(
                        block
                            .lang
                            .clone()
                            .filter(|l| !l.trim().is_empty())
                            .map(|lang| {
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .font_family(cx.palette().font_family.clone())
                                    .text_color(cx.palette().muted_foreground)
                                    .child(lang)
                            }),
                    )
                    .child(copy_button("copy-code", code.clone(), "Copy the code", cx))
                    // What the cap holds back, said and opened whole.
                    .children(super::code_view::held_back(&code).map(|lines| {
                        let lang = block.lang.clone();
                        show_more("code-all", format!("All {lines} lines"), cx)
                            .tooltip("Open the whole block")
                            .on_click(move |_, window, cx| {
                                super::code_view::open(code.clone(), lang.clone(), window, cx)
                            })
                    }))
            })
            // **Copy and Open under every table**: the track scrolls a few
            // columns past the edge, the dialog shows a wide one at once.
            .table_actions(|table, _, cx| {
                let open = table.clone();
                div()
                    .h_flex()
                    .justify_end()
                    .gap(TIGHT_GAP)
                    .child(copy_button(
                        "copy-table",
                        table.markdown.clone(),
                        "Copy the table",
                        cx,
                    ))
                    .child(
                        show_more("table-all", "Open", cx)
                            .tooltip("Open the whole table")
                            .on_click(move |_, window, cx| {
                                super::table_view::open(&open, window, cx)
                            }),
                    )
            })
            .into_any_element(),
        None => div()
            .text_color(ink)
            .child(md.source.clone())
            .into_any_element(),
    }
}

/// Prose styling for a transcript answer.
///
/// The height cap on code blocks is the bounded-rendering concern arriving by
/// a different route: `MarkdownStyle::code_block` is one style for every block,
/// so per-block fold state has nowhere to live. Capping the height keeps the
/// answer readable; the corner's show-more opens a capped block whole, since it
/// cannot scroll inside the list.
///
/// **The rest is the renderer's defaults being wrong for a chat.** Its headings
/// are scaled off a base of its own choosing, and its code blocks are set from
/// an absolute pixel size that per-panel zoom cannot reach. The heading base is
/// taken from the *current* rem size, which is the zoomed one inside a zoomed
/// panel, and the code block's size is written in rems.
pub(super) fn prose_style(window: &Window, cx: &App) -> MarkdownStyle {
    // An answer's headings step as a document's do: a heading at the prose's
    // own size reads as a line of bold words, not as the mark of a section.
    MarkdownStyle::document(window.rem_size())
        .paragraph_gap(PARAGRAPH_GAP)
        // Keep inline code distinct without putting a full-line-height square
        // behind it. `Some(transparent)` is intentional: `None` makes the view
        // restore its filled fallback. Colour alone marks it, because the
        // highlight carries no font family and weight already means bold.
        .inline_code(HighlightStyle {
            color: Some(crate::theme::hue_ink(cx.palette().blue, cx)),
            background_color: Some(cx.palette().transparent),
            ..HighlightStyle::default()
        })
        // A fenced block sits in the same well as a tool's output: the sunk
        // fill, no edge, the code size.
        .code_block(
            StyleRefinement::default()
                .max_h(MAX_CODE_BLOCK_H)
                .overflow_hidden()
                .p(CODE_BLOCK_PAD)
                .rounded(cx.palette().radius_lg)
                .bg(cx.palette().muted)
                .text_color(cx.palette().foreground)
                .border_0()
                .text_size(crate::tokens::CODE_TEXT)
                .line_height(relative(LEADING)),
        )
        // A cell's sides are the renderer's own `px_3`, but written here: left
        // unset, it measures each column with that padding in fixed pixels
        // while drawing it in rems, so in a zoomed pane the cell is a few
        // pixels short and its widest text breaks ("8 / nhân"). Set, it is
        // measured at the rem size it is drawn at.
        .table_cell(StyleRefinement::default().py_1p5().px_3())
        .table_ink(cx.palette().foreground)
}

// ── thought — the agent's reasoning, a block of its own ─────────────────────

/// *Thought for Ns* once done, *Thinking…* shimmering while it runs;
/// opened, the reasoning in the quiet ink.
pub(super) fn thought(
    session: &Entity<ChatSession>,
    th: &Thought,
    target: TranscriptItemId,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    // Open while it is written, closed once done, unless the reader said.
    let running = th.is_running();
    let open = session.read(cx).item_is_open(target, running);
    let toggle = {
        let session = session.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            session.update(cx, |s, cx| {
                s.toggle_item(target, running);
                cx.notify();
            });
        }
    };
    let line = fold_line(("thought", fold_key(target)), open, cx).on_click(toggle);
    let line = match running {
        true => line.child(working_text(
            ("thinking", fold_key(target)),
            WorkingLine::words(th.label()),
            cx,
        )),
        false => line.child(th.label()),
    };

    fold_box().child(line).when(open, |block| {
        block.child(
            div()
                .w_full()
                .min_w_0()
                .pl(FOLD_INDENT)
                .text_size(TEXT_SM)
                // What the agent did, a step under what it said: the
                // middle ink, readable at length.
                .child(md_view(
                    session,
                    &th.md,
                    crate::theme::meta_ink(cx),
                    window,
                    cx,
                )),
        )
    })
}
