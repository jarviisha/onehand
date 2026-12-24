use super::fold_key;
use super::metrics::{
    CLUSTER_INSET, CLUSTER_INSET_END, CLUSTER_INSET_END_NARROW, CLUSTER_INSET_NARROW, COUNTS_W,
    FOLD_INDENT, TEXT_SM, TIGHT_GAP,
};
use super::parts::{
    ActivityRow, DetailBox, Object, RowMark, WorkingLine, activity_row, chevron, detail_box,
    detail_well, fold_box, fold_line, show_more, working_text,
};
use super::tool::rows_text;
use crate::chat::session::ChatSession;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Entity, InteractiveElement, IntoElement, ParentElement, Rems, SharedString,
    StatefulInteractiveElement, Styled, StyledText, Window, div, rems,
};
use onehand_core::chat::ChatItem;
use onehand_core::chat::activity;
use onehand_core::diff::Row as DiffRow;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;

// ── activity strip ──────────────────────────────────────────────────────────

/// The kind a stretch of one cluster's members shares, for the rows drawn
/// inside the opened frame.
///
/// The cluster's own line no longer needs this — it names kinds of work in its
/// sentence and carries the *status* in its mark — but the frame under it is
/// still a list grouped by what the work was.
/// The kind a run of adjacent members shares, for the rows the frame lists —
/// and `None` for a step that stands on its own whatever is beside it.
///
/// **Only reads merge.** Three files looked at in a row are one thing the agent
/// did, and `Read 3 files` opening into the three paths is what a reader wants
/// of them. Two edits are not: each carries its own diff, which is the thing
/// somebody opened the block to see, and folding them behind one row puts the
/// diff two clicks away to save a line. The same goes for two commands, whose
/// output is the point of each.
pub fn section_group(item: &ChatItem) -> Option<activity::ActivityGroup> {
    match item {
        ChatItem::Tool(tool)
            if activity::presentation(tool).kind == activity::ActivityKind::Inspect =>
        {
            activity::group(item)
        }
        _ => None,
    }
}

/// A cluster of activity, drawn as one line that opens into a row per step.
///
/// **The line is the whole of what the transcript shows by default** while
/// the work is done: everything the agent did between two of its own
/// paragraphs is one thing it did, and a reader skimming wants one answer
/// about it — what sort of work, and did anything break. While any of it
/// runs the cluster starts open, so the work in flight is in sight.
///
/// Opened, the rows sit on the reading surface inset under the line's words,
/// with no frame around them: the inset already says whose rows they are. In
/// the conversation they are `held` to a ceiling and scroll under it; in a
/// subagent's float, which scrolls itself, they are rows of the float.
pub fn cluster(
    plan: &crate::chat::viewport::ActivityPlan,
    open: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    id: gpui::ElementId,
    focus: &gpui::FocusHandle,
    held: Option<Held>,
    cx: &App,
) -> gpui::AnyElement {
    let body = held.map(|held| held.under(&id).debug_selector(|| "cluster-box".into()));
    fold_box()
        .child(cluster_line(plan, open, on_click, id, focus, cx))
        .children(body)
        .into_any_element()
}

/// A cycle's whole work: one line saying `words`, which opens into its rows,
/// `held` to a ceiling as a cluster's are. Its words are said whole on a
/// hover where they `can_be_cut`.
#[allow(clippy::too_many_arguments)]
pub fn block(
    words: String,
    open: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    can_be_cut: bool,
    id: gpui::ElementId,
    focus: &gpui::FocusHandle,
    held: Option<Held>,
    cx: &App,
) -> gpui::AnyElement {
    let body = held.map(|held| held.under(&id).debug_selector(|| "block-box".into()));
    let name = gpui::ElementId::NamedChild(std::sync::Arc::new(id.clone()), "words".into());
    let words = match can_be_cut {
        true => onehand_ui::cut_name(name, words).into_any_element(),
        false => div().min_w_0().truncate().child(words).into_any_element(),
    };
    let line = pressed_by_key(fold_line(id, open, cx), focus, cx)
        .debug_selector(|| "block-line".into())
        .on_click(on_click)
        .child(words);
    fold_box().child(line).children(body).into_any_element()
}

/// `line`, taking Tab as `focus`; Enter and Space press it, as they press any
/// control.
fn pressed_by_key(
    line: gpui::Stateful<gpui::Div>,
    focus: &gpui::FocusHandle,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let ring = cx.palette().ring;
    line.track_focus(focus)
        // The ring stands clear of the words, which stay where they are.
        .mx(rems(-TIGHT_GAP.0))
        .px(TIGHT_GAP)
        .rounded(cx.palette().radius)
        .focus_visible(move |line| {
            line.shadow(vec![
                gpui::BoxShadow::new(gpui::px(0.), gpui::px(0.), ring)
                    .spread_radius(crate::tokens::BARE_RING_W)
                    .inset(),
            ])
        })
}

/// An opened cluster's rows, and how they are held in the conversation.
pub struct Held {
    pub rows: onehand_ui::Rows,
    pub ceiling: gpui::Pixels,
    /// In a panel too narrow to spend much on the inset.
    pub narrow: bool,
}

impl Held {
    /// The rows in their box, set in under the line `id`.
    fn under(self, id: &gpui::ElementId) -> gpui::Div {
        let (start, end) = match self.narrow {
            true => (CLUSTER_INSET_NARROW, CLUSTER_INSET_END_NARROW),
            false => (CLUSTER_INSET, CLUSTER_INSET_END),
        };
        let key = gpui::ElementId::NamedChild(std::sync::Arc::new(id.clone()), "held".into());
        div()
            .w_full()
            .min_w_0()
            .pl(start)
            .pr(end)
            .child(onehand_ui::capped(key, self.rows, self.ceiling))
    }
}

/// The collapsed line, which is also the control that opens the rows: the
/// arrow, the sentence, what failed in the
/// danger ink, the lines changed and the time taken.
fn cluster_line(
    plan: &crate::chat::viewport::ActivityPlan,
    open: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    id: gpui::ElementId,
    focus: &gpui::FocusHandle,
    cx: &App,
) -> gpui::AnyElement {
    let summary = &plan.summary;
    let running = summary.running.is_some();
    let words = summary.line(open);
    let in_hand = gpui::ElementId::NamedChild(std::sync::Arc::new(id.clone()), "in-hand".into());
    // Beside the step in hand, what settled keeps its place and the running
    // words give way.
    let beside = words.in_hand.is_some() && !words.settled.is_empty();
    pressed_by_key(fold_line(id, open, cx), focus, cx)
        .debug_selector(|| "cluster-line".into())
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .children(
            words.in_hand.map(|step| {
                working_text(in_hand, WorkingLine::words(step.verb).mono(step.rest), cx)
            }),
        )
        .when(beside, |line| line.child(div().flex_none().child("·")))
        .when(!words.settled.is_empty(), |line| {
            line.child(match beside {
                true => div().flex_none().whitespace_nowrap().child(words.settled),
                false => div().min_w_0().truncate().child(words.settled),
            })
        })
        // In the danger ink while the cluster runs; once it has settled the
        // count is the record, in the line's own ink.
        .when(summary.errors > 0, |line| {
            line.child(div().flex_none().child("·")).child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .when(running, |n| {
                        n.text_color(crate::theme::status_ink(cx).danger)
                    })
                    .child(format!("{} failed", summary.errors)),
            )
        })
        // Stopped by somebody: said, in the line's own ink.
        .when(summary.stopped > 0, |line| {
            line.child(div().flex_none().child("·")).child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(format!("{} stopped", summary.stopped)),
            )
        })
        .children(onehand_ui::line_counts(summary.added, summary.removed, cx))
        // **Only once the cluster has stopped.** While a step is still going
        // the number is the total of what has already settled, which is not
        // the elapsed time of anything a reader can see.
        .children((!running && summary.seconds > 0).then(|| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .child(onehand_core::duration(summary.seconds))
        }))
        .into_any_element()
}

/// How many file rows a turn's summary lists before the rest fold into one.
///
/// **Eight, ordered by how much of each file the turn touched.** A turn that
/// rewrites a package writes fifty files, and a block listing all of them is
/// the thing it was meant to replace: something to scroll rather than read.
/// The eight that matter are the eight it changed most, and the rest are a
/// count -- which is the honest shape, since somebody asking "what happened to
/// the other forty" wants the list and not the table.
const SUMMARY_ROWS: usize = 8;

/// How many diff lines one opened file row draws before it stops.
const SUMMARY_DIFF: usize = 400;

/// The height of the bar that says how much of a file the turn touched.
const RATIO_H: Rems = rems(0.25);
const RATIO_W: Rems = rems(3.);

/// What a finished turn did to the working tree.
///
/// **A result, not a record.** The clusters above it say what the agent did in
/// the order it did it, which is the question "how did it get here"; this says
/// what is different now, which is the question somebody actually has to act
/// on. A file written three times is three entries up there and one row here,
/// deliberately: the two are not the same list drawn twice.
///
/// How long the turn took is not said here: the line over its work, or the
/// footer under its answer, already says it.
pub(in crate::chat) fn turn_summary(
    session: &Entity<ChatSession>,
    plan: &crate::chat::viewport::ChangePlan,
    open: bool,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::AnyElement {
    let changes = &plan.changes;
    let anchor = plan.anchor;
    // **One file is one line**: what happened to it, where, how much. A head
    // saying *1 file changed* over a row saying the same file was the block
    // saying everything twice.
    if let [file] = changes.files.as_slice() {
        return fold_box()
            .child(file_row(session, plan, file, true, cx))
            .into_any_element();
    }
    // **`fold_key`, never the bare index.** History and Live indices overlap,
    // so a resumed conversation can hand two different rows one id -- which is
    // how two elements come to share one piece of retained state.
    let key = fold_key(anchor);

    let head = fold_line(("turn-summary", key), open, cx)
        .on_click(move |event, window, cx| on_toggle(event, window, cx))
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .child(format!("{} files changed", changes.files.len())),
        )
        .children(onehand_ui::line_counts(changes.added, changes.removed, cx));

    let block = fold_box().child(head);
    if !open {
        return block.into_any_element();
    }

    // Most-changed first, and only where there are more than fit: under the
    // cap the order the turn touched them in is the order the reader watched
    // it happen, which is worth more than a ranking.
    //
    // **The rest are behind a control, not cut off.** Whether they are showing
    // is kept in the section fold set keyed by the turn's prompt -- a prompt is
    // a run of its own and never a section's anchor, so that set has room for
    // this the same way the activity set has room for the block itself.
    let mut listed: Vec<&onehand_core::chat::FileChange> = changes.files.iter().collect();
    let over = listed.len().saturating_sub(SUMMARY_ROWS);
    let rest_open = session.read(cx).section_is_open(anchor);
    if over > 0 {
        listed.sort_by_key(|b| std::cmp::Reverse(b.touched()));
        if !rest_open {
            listed.truncate(SUMMARY_ROWS);
        }
    }

    // Every diff opens on its own row: opening them all at once poured the
    // whole turn into the conversation.
    block
        .child(
            div()
                .v_flex()
                .w_full()
                .min_w_0()
                .pl(FOLD_INDENT)
                .gap_1()
                .text_size(TEXT_SM)
                .children(
                    listed
                        .into_iter()
                        .map(|file| file_row(session, plan, file, false, cx)),
                )
                // **What was left out says so, says how many, and opens.**
                .children((over > 0).then(|| {
                    div().h_flex().child(
                        show_more(
                            ("turn-rest", key),
                            match rest_open {
                                true => "Show the most changed only".to_string(),
                                false => format!("Show {over} more, least changed"),
                            },
                            cx,
                        )
                        .on_click({
                            let session = session.clone();
                            move |_, _, cx: &mut App| {
                                session.update(cx, |session, cx| {
                                    session.toggle_section(anchor);
                                    cx.notify();
                                });
                            }
                        }),
                    )
                })),
        )
        .into_any_element()
}

/// One file of a turn's summary, and its diff when it is open.
///
/// `alone` is the turn's only file: the line then says what happened to it,
/// as no head over it does, and its counts follow its path. Among several, it
/// says *new* or *deleted* where that is so and keeps its counts in the
/// column at the right edge.
fn file_row(
    session: &Entity<ChatSession>,
    plan: &crate::chat::viewport::ChangePlan,
    file: &onehand_core::chat::FileChange,
    alone: bool,
    cx: &App,
) -> gpui::AnyElement {
    use onehand_core::chat::FileVerdict;

    let anchor = plan.anchor;
    let open = session.read(cx).file_is_open(anchor, &file.path);
    let gone = file.verdict == FileVerdict::Deleted;
    let root = session.read(cx).chat().root.clone();
    let shown = onehand_core::chat::activity::display_path(&root, &file.path);
    // The folder is context for the name, so it is a step quieter than it.
    let folder = shown.rfind('/').map_or(0, |at| at + 1);
    let lit = cx.palette().foreground;
    let name_ink = match gone {
        true => cx.palette().muted_foreground,
        false => cx.palette().foreground,
    };
    let ink = |color| gpui::HighlightStyle {
        color: Some(color),
        ..Default::default()
    };
    let path = StyledText::new(shown.clone()).with_highlights([
        (0..folder, ink(crate::theme::meta_ink(cx))),
        (folder..shown.len(), ink(name_ink)),
    ]);
    let row_key = turn_file_key(anchor, &file.path);

    #[expect(
        clippy::disallowed_methods,
        reason = "a file row that opens the file, made by hand, which no shared builder draws"
    )]
    let row = div()
        .id(gpui::ElementId::NamedInteger(
            SharedString::from(format!("turn-file-{}", file.path)),
            fold_key(anchor) as u64,
        ))
        .h_flex()
        .items_center()
        .gap_2()
        .w_full()
        .min_w_0()
        .cursor_pointer()
        .text_size(TEXT_SM)
        .text_color(cx.palette().muted_foreground)
        // **Ink, not a plate**, as every other row in the transcript answers.
        .hover(move |row| row.text_color(lit))
        .on_click({
            let session = session.clone();
            let path = file.path.clone();
            let body = plan.body.clone();
            move |_, _, cx: &mut App| {
                session.update(cx, |session, cx| {
                    session.toggle_file(anchor, &path, &body);
                    cx.notify();
                });
            }
        })
        .child(chevron(open))
        .when(alone, |row| {
            row.child(div().flex_none().child(file.verdict.verb()))
        })
        // **Giving way at its start**, so a deep path keeps the name it ends
        // on: the folder is what is the same from file to file.
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_start()
                .font_family(cx.palette().mono_font_family.clone())
                .when(gone, |path| path.line_through())
                .child(path),
        )
        .when(!alone, |row| {
            row.children(
                file.verdict
                    .note()
                    .map(|note| div().flex_none().child(note)),
            )
            .child(div().flex_1())
            // Only a changed file has a share worth a bar: a new file is
            // all new and a deleted one all gone.
            .when(file.verdict == FileVerdict::Modified, |row| {
                row.child(ratio_bar(file, cx))
            })
            .child(
                div()
                    .flex_none()
                    .w(COUNTS_W)
                    .h_flex()
                    .justify_end()
                    .children(onehand_ui::line_counts(file.added, file.removed, cx)),
            )
        })
        .when(alone, |row| {
            row.children(onehand_ui::line_counts(file.added, file.removed, cx))
        });

    if !open {
        return row.into_any_element();
    }

    // Taken when the row was opened, not now: this runs on every frame the row
    // is on screen, and the diff behind it is an LCS over two whole files.
    let hunks: Vec<DiffRow> = session
        .read(cx)
        .file_diff(anchor, &file.path)
        .unwrap_or_default()
        .to_vec();
    let fresh = file.verdict == FileVerdict::Added;
    let text = rows_text(&hunks, fresh);
    let mut budget = SUMMARY_DIFF;
    let lines = onehand_ui::diff_rows(&hunks, &mut budget, fresh, cx);
    let whole = (!text.is_empty()).then(|| text.join("\n"));
    div()
        .v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .child(row)
        .child(detail_well(detail_box(
            DetailBox {
                key: row_key,
                head: None,
                total: text.len(),
                drawn: SUMMARY_DIFF - budget,
                lines,
                from_end: false,
                short: false,
                files_left: 0,
                copy: whole.clone(),
                whole: whole.map(|text| (text.into(), (!fresh).then(|| "diff".into()))),
            },
            cx,
        )))
        .into_any_element()
}

/// A key for one file's box in one turn's summary, apart from every step's.
fn turn_file_key(anchor: onehand_core::chat::TranscriptItemId, path: &str) -> usize {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("turn-file", fold_key(anchor), path).hash(&mut hasher);
    hasher.finish() as usize
}

/// How much of a file the turn touched, as a bar.
///
/// **Of the file and not of the turn.** Twenty lines changed is most of a
/// short file and nothing at all in a long one, and the number beside it
/// cannot say which -- so the bar is the only thing here answering "was this
/// rewritten or nudged". The untouched remainder is what gives it that scale,
/// which is why it is drawn rather than left as empty space.
fn ratio_bar(file: &onehand_core::chat::FileChange, cx: &App) -> gpui::Div {
    let status = crate::theme::status_ink(cx);
    // Against the larger of the file and what was done to it: a file emptied
    // by the turn has no lines left to be a proportion of.
    let whole = file.total.max(file.touched()).max(1) as f32;
    let share = |n: usize| gpui::relative(n as f32 / whole);
    div()
        .flex_none()
        .h_flex()
        .items_center()
        .w(RATIO_W)
        .h(RATIO_H)
        .rounded(cx.palette().radius)
        .overflow_hidden()
        .bg(cx.palette().border)
        .children((file.added > 0).then(|| div().h_full().w(share(file.added)).bg(status.success)))
        .children(
            (file.removed > 0).then(|| div().h_full().w(share(file.removed)).bg(status.danger)),
        )
}

/// A stretch of one kind of work inside an opened cluster.
///
/// **A row that stands for a section and a row that is one step are the same
/// row.** The only difference is what each opens into: one unfolds a command
/// and its output, the other the steps it stands for, which are the rows
/// after it.
pub fn activity_group(
    section: &crate::chat::viewport::Section,
    open: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    id: gpui::ElementId,
    cx: &App,
) -> gpui::AnyElement {
    let (name, icon) = activity_identity(section.group);
    // The same rule as the cluster's own line: in the danger ink while the
    // work runs, and once it has settled the count is the record, in the
    // row's own muted words.
    let running = section.outcome.outcome == onehand_core::chat::Outcome::Running;

    activity_row(
        ActivityRow::new(id, RowMark::of_run(section.outcome), icon, name)
            .object(Some(Object::words(section.summary.clone())))
            .meta((section.outcome.errors > 0).then(|| {
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .when(running, |n| {
                        n.text_color(crate::theme::status_ink(cx).danger)
                    })
                    .child(match section.outcome.errors {
                        1 => "1 failed".to_string(),
                        n => format!("{n} failed"),
                    })
                    .into_any_element()
            }))
            .fold(Some(open)),
        on_click,
        cx,
    )
    .into_any_element()
}

/// Stable identity for a semantic activity section: its name, and the asset
/// path of its icon.
///
/// The summary changes with every member that joins a run; the name and icon
/// do not. Keeping both on the group lets a reader identify the kind of work
/// before reading its counts.
///
/// A path, which is what every icon resolves to.
pub(super) fn activity_identity(group: activity::ActivityGroup) -> (&'static str, SharedString) {
    match group {
        activity::ActivityGroup::Explored => ("Explored", Icon::Search.path()),
        // A pencil on a page. The old bundled set's nearest shape, `Replace`,
        // is a find-and-replace mark -- one box swapped for another, which is what
        // this group is *not*: it edited files in place.
        activity::ActivityGroup::Changed => ("Changed", onehand_ui::Icon::SquarePen.path()),
        activity::ActivityGroup::Ran => ("Ran", Icon::SquareTerminal.path()),
        activity::ActivityGroup::Verified => ("Verified", Icon::CircleCheck.path()),
        activity::ActivityGroup::Reasoned => ("Reasoned", Icon::Info.path()),
        activity::ActivityGroup::Other => ("Other", Icon::Settings2.path()),
    }
}
