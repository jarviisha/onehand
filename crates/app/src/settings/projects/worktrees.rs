//! The *Worktrees* group of the Projects page: those the project records, on
//! disk or missing, and the checkouts git lists that no project records.
//!
//! **Which worktrees exist is git's.** The window reads git's list as the page
//! shows the project, whenever the project's record changes and whenever git is
//! read again (`shell/worktrees.rs`); while that read runs, or when it fails,
//! the recorded worktrees are drawn as they are recorded, with a line saying
//! so, never an empty group.

use super::form_box;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::projects::{WORKTREES_SHOWN, worktrees_cut};
use crate::settings::{list_row, list_rows};
use crate::shell::{Shell, WorktreeAct};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, ClickEvent, Entity, IntoElement, ParentElement, Styled, Window, div};
use onehand_core::project::Project;
use onehand_core::project::worktrees::WorktreeRow;
use onehand_core::workspace::ProjectRoot;
use onehand_ui::Layout;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// What git's read of the project's worktrees came to: its rows, or why
/// there are none.
pub(crate) type Read = Result<Vec<WorktreeRow>, String>;

/// One line of the group.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    branch: String,
    folder: PathBuf,
    kind: Kind,
    /// The checkout as git lists it, for an offered line: what *Add to this
    /// project* takes in.
    listed: Option<onehand_core::git::worktree::Listed>,
}

/// What a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Recorded and on disk, with how many sessions run in it here.
    Recorded { sessions: usize },
    /// Recorded, and git lists it no more.
    Missing,
    /// Listed by git, recorded by no project.
    Offered,
}

/// The group's lines for `project` as git's list `read` has them (`None`
/// while it is read), `sessions` counting what runs in each folder, and the
/// note said over them: the read under way, or why it failed.
fn lines(
    project: &Project,
    read: Option<&Read>,
    sessions: &HashMap<PathBuf, usize>,
) -> (Vec<Line>, Option<String>) {
    // With git unread, or failing, the recorded worktrees as recorded.
    let (rows, note) = match read {
        Some(Ok(rows)) => (Some(std::borrow::Cow::Borrowed(rows.as_slice())), None),
        Some(Err(why)) => (
            None,
            Some(format!("git's worktrees could not be read: {why}")),
        ),
        None => (None, Some("Reading git's worktrees…".to_string())),
    };
    let rows = rows.unwrap_or_else(|| {
        std::borrow::Cow::Owned(onehand_core::project::worktrees::rows(
            project,
            None,
            &Default::default(),
            |_| true,
        ))
    });
    let lines = rows
        .iter()
        .filter_map(|row| match row {
            // One the record no longer holds, git read before it changed,
            // is not drawn.
            WorktreeRow::Recorded { path, on_disk } => {
                let worktree = project.worktrees.iter().find(|w| w.path == *path)?;
                let kind = match on_disk {
                    true => Kind::Recorded {
                        sessions: sessions.get(&worktree.path).copied().unwrap_or(0),
                    },
                    false => Kind::Missing,
                };
                Some(Line {
                    branch: worktree.branch.clone(),
                    folder: worktree.path.clone(),
                    kind,
                    listed: None,
                })
            }
            WorktreeRow::Offered(listed) => Some(Line {
                branch: listed.branch_or_head(),
                folder: listed.path.clone(),
                kind: Kind::Offered,
                listed: Some(listed.clone()),
            }),
        })
        .collect();
    (lines, note)
}

/// Whether the page draws the group: not for a folder outside git that
/// records no worktree, which has nothing to say but git's refusal.
fn shows_group(project: &Project, read: Option<&Read>) -> bool {
    !matches!(read, Some(Err(_))) || !project.worktrees.is_empty()
}

/// What a line says under its branch: its folder, then what runs in it, that
/// it is being removed, or that it is missing.
fn about(line: &Line, removing: bool) -> String {
    let folder = super::short_path(&line.folder);
    if removing {
        return format!("{folder} · Removing…");
    }
    match line.kind {
        Kind::Recorded { sessions: 0 } => folder,
        Kind::Offered => format!("{folder} · Not in this project"),
        Kind::Recorded { sessions: 1 } => format!("{folder} · 1 session"),
        Kind::Recorded { sessions } => format!("{folder} · {sessions} sessions"),
        Kind::Missing => format!("{folder} · Missing"),
    }
}

/// The group, for the project of the row `root`, a folder on this machine
/// (offloaded or not); none for a folder outside git with nothing recorded.
pub(super) fn worktrees_section(
    handle: &Entity<Shell>,
    root: &ProjectRoot,
    cx: &App,
) -> Option<AnyElement> {
    let shell = handle.read(cx);
    let project = crate::projects::of(&root.path, cx)?;
    let read = shell.worktrees_read(&root.path);
    if !shows_group(&project, read) {
        return None;
    }
    let mut sessions = HashMap::<PathBuf, usize>::new();
    for session in &root.sessions {
        *sessions.entry(session.folder.clone()).or_default() += 1;
    }
    let (lines, note) = lines(&project, read, &sessions);
    // The read is said once it has run a moment; a quick one says nothing.
    let key = gpui::SharedString::from(format!(
        "{}-worktrees-reading-{}",
        handle.entity_id(),
        root.path.display()
    ));
    let says = onehand_ui::wait::waiting(key, read.is_none(), cx);
    let note = note.filter(|_| says || read.is_some());
    let more = worktrees_cut(lines.len());
    let none = lines.is_empty() && matches!(read, Some(Ok(_)));
    let rows: Vec<AnyElement> = lines
        .iter()
        .take(WORKTREES_SHOWN)
        .enumerate()
        .map(|(idx, line)| row(handle, &project, idx, line, cx))
        .collect();
    let is_repo = root.runs_here() && shell.workspace_window().git_of(root).is_some();
    let (split, at) = (handle.clone(), root.path.clone());
    Some(
        form_box(Some("Worktrees"), None, cx)
            .children(note.map(|note| onehand_ui::meta_line(note, cx)))
            .children((!rows.is_empty()).then(|| list_rows(rows, cx)))
            .children(onehand_ui::cut_line(&more, cx))
            .children(none.then(|| onehand_ui::meta_line("No worktrees", cx)))
            .child(
                div().h_flex().child(
                    crate::controls::action("worktree-new")
                        .short()
                        .secondary()
                        .label("New worktree…")
                        .refuses((!is_repo).then_some(
                            "Only a git repository whose sessions run here takes a new worktree",
                        ))
                        .on_click(move |_, window, cx| {
                            split.update(cx, |shell, cx| {
                                shell.begin_worktree_of(&at, window, cx);
                            });
                        }),
                ),
            )
            .into_any_element(),
    )
}

/// One worktree's row, at `idx`, with what can be done to it.
fn row(handle: &Entity<Shell>, project: &Project, idx: usize, line: &Line, cx: &App) -> AnyElement {
    let folder = line.folder.clone();
    let removing = crate::state::Shared::global(cx).projects.removing(&folder);
    let ask = |act: WorktreeAct| {
        let (handle, root) = (handle.clone(), project.path.clone());
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            handle.update(cx, |shell, cx| {
                shell.worktree_act(&root, act.clone(), window, cx);
            });
        }
    };
    let control = match line.kind {
        // *New branch here…* where it takes one and *Remove worktree…*
        // behind the row's ⋯, as a past conversation's *Delete…* is.
        Kind::Recorded { .. } => {
            let act = |label: &'static str, act| {
                let press = Rc::new(ask(act)) as Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
                onehand_ui::RowAct::new(label, press)
            };
            let acts: Rc<[onehand_ui::RowAct]> = (project.takes_new_branch(&folder))
                .map(|_| act("New branch here…", WorktreeAct::NewBranch(folder.clone())))
                .into_iter()
                .chain([act("Remove worktree…", WorktreeAct::Remove(folder.clone())).danger()])
                .collect();
            // A folder going is pinned no more.
            let pin = (!removing)
                .then(|| crate::chat::pane::pin_picker(project, &folder, idx, cx))
                .flatten();
            // On more lines rather than past the box where the pin is long.
            div()
                .h_flex()
                .flex_wrap()
                .justify_end()
                .min_w_0()
                .items_center()
                .gap_2()
                .children(pin)
                .child(
                    crate::controls::action(("worktree-session", idx))
                        .short()
                        .secondary()
                        .label("New session")
                        .on_click(ask(WorktreeAct::NewSession(folder))),
                )
                .when(!removing, |row| {
                    row.child(onehand_ui::row_more(
                        format!("worktree-more-{idx}"),
                        "Worktree actions",
                        acts,
                        cx,
                    ))
                })
        }
        Kind::Missing => div().child(
            crate::controls::action(("worktree-forget", idx))
                .short()
                .secondary()
                .label("Forget")
                .tooltip("Its folder is gone; forget it in this project")
                .on_click(ask(WorktreeAct::Forget(folder))),
        ),
        Kind::Offered => div().children(line.listed.clone().map(|listed| {
            crate::controls::action(("worktree-add", idx))
                .short()
                .secondary()
                .label("Add to this project")
                .on_click(ask(WorktreeAct::Add(listed)))
        })),
    };
    list_row(
        line.branch.clone(),
        Some(about(line, removing).into_any_element()),
        control,
        cx,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests;
