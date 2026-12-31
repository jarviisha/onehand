//! The rail's pages, Tasks through Schedules, under *New session*: rows
//! that each open a page, filled while it shows. Settings is the title bar's.

use crate::shell::Shell;
use gpui::{ClickEvent, Context, FocusHandle, IntoElement, ParentElement, Styled, Window, div};
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::{RowKeys, nav_row};

/// How many page rows the rail draws, each with a focus of its own.
pub(super) const PAGES: usize = 4;

/// Tasks with how many need a person and how many wait for a review, Issues, Workflows and
/// Schedules, in the order of `focus`.
pub(super) fn pages(
    shell: &Shell,
    focus: &[FocusHandle; PAGES],
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let [tasks_focus, issues, workflows, schedules] = focus;
    let (attention, to_review) = crate::task::needing(&shell.page_roots(), cx);
    // Two counts, never in one ink: what is wrong, then what is ready.
    let tasks = (attention_pill(attention).map(|n| (n, true)).into_iter())
        .chain((to_review > 0).then(|| (format!("{to_review} to review"), false)))
        .collect();
    div()
        .v_flex()
        .flex_none()
        .px_1p5()
        .pb_3()
        .gap_0p5()
        .child(page_row(
            (tasks_focus, "rail-tasks", "Tasks"),
            onehand_ui::glyph(Icon::Inbox),
            shell.tasks_shown(cx),
            tasks,
            (
                "Every task, and what each needs",
                Some(&crate::shell::ShowTasks),
            ),
            cx,
            |shell, window, cx| shell.show_tasks(None, window, cx),
        ))
        .child(page_row(
            (issues, "rail-issues", "Issues"),
            onehand_ui::glyph(onehand_ui::Icon::CircleDot),
            shell.issues_shown(cx),
            Vec::new(),
            (
                "Every issue of every project, and where its work stands",
                None,
            ),
            cx,
            |shell, window, cx| shell.show_issues(window, cx),
        ))
        .child(page_row(
            (workflows, "rail-workflows", "Workflows"),
            onehand_ui::glyph(Icon::Play),
            shell.workflows_shown(cx),
            Vec::new(),
            ("Every workflow, to run one or write one", None),
            cx,
            |shell, window, cx| shell.show_workflows(window, cx),
        ))
        .child(page_row(
            (schedules, "rail-schedules", "Schedules"),
            onehand_ui::glyph(Icon::Calendar),
            shell.schedules_shown(cx),
            Vec::new(),
            (
                "Every schedule, and when each runs next",
                Some(&crate::shell::ShowSchedules),
            ),
            cx,
            |shell, window, cx| shell.show_schedules(None, window, cx),
        ))
}

/// A page's row, chosen while its page shows, with what is counted there.
fn page_row<F: Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static>(
    (focus, id, label): (&FocusHandle, &'static str, &'static str),
    icon: onehand_ui::Glyph,
    on: bool,
    counts: Vec<(String, bool)>,
    (tip, key): (&'static str, Option<&'static dyn gpui::Action>),
    cx: &mut Context<Shell>,
    go: F,
) -> impl IntoElement + use<F> {
    let row = nav_row(id, icon, label, RowKeys::Own(focus))
        .chosen(on)
        .on_window()
        .tooltip(onehand_ui::tip(move |window, cx| {
            let tip = onehand_ui::Tip::new(tip);
            match key {
                Some(key) => tip.action(key, None),
                None => tip,
            }
            .build(window, cx)
        }))
        .on_click(
            cx.listener(move |shell: &mut Shell, _: &ClickEvent, window, cx| go(shell, window, cx)),
        );
    (counts.into_iter()).fold(row, |row, (said, needed)| row.count(said, needed))
}

/// What the Tasks row's pill reads for `n` tasks needing a person: nothing
/// at zero, so a pill is always news.
pub(super) fn attention_pill(n: usize) -> Option<String> {
    (n > 0).then(|| n.to_string())
}
