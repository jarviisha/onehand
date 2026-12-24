//! The worktree split and the branch rename: the two dialogs a branch chip
//! and a project's menu open.

use super::{BaseField, field, way_on};
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::controls::text_input;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    Styled, div,
};
use onehand_core::base::Choices;
use onehand_core::project::split::WayOn;
use onehand_ui::Dialog;
use onehand_ui::Layout;
use onehand_ui::Locked as _;
use onehand_ui::Paint;

// Why a dialog's buttons refuse while its work runs.
const MAKING_WORKTREE: &str = "The worktree is being made";
const MAKING_BRANCH: &str = "The new branch is being checked out";
const FETCHING_BASE: &str = "The branch it starts from is being fetched";
const RENAMING_BRANCH: &str = "The branch is being renamed";

/// Split a project onto a branch of its own, as a git worktree; or, for a
/// form about a worktree at hand, check the new branch out there.
///
/// The folder is **shown, not typed**. It is derived from the branch name, so a
/// second field holding it would be a copy of a reading -- one that either
/// fights every keystroke in the field above it or silently stops following it.
/// What is left for the user to decide is the part the derivation cannot know:
/// which folder to put it under, and that is a picker rather than a path to
/// spell out. In a worktree at hand the folder is known, so its line says the
/// branch that stays there and what is open.
///
/// *From* is the branch the new one starts from, on the project's own until
/// another is picked.
pub fn new_worktree(shell: &Shell, cx: &mut Context<Shell>) -> Dialog {
    let input = shell.worktree_branch().clone();
    let Some(draft) = shell.split_form() else {
        return Dialog::new(cx);
    };
    let (label, error, busy) = (
        draft.label.clone(),
        draft.error.clone(),
        draft.press.under_way(),
    );
    let fetching = draft.press.settling();
    let rule = crate::projects::start_from(&draft.root, cx);
    let from = draft.start_from(rule.clone());
    let way = draft.way.as_ref().map(WayOn::label);
    let choices = draft.bases.clone().unwrap_or_else(Choices::unread);
    // What is here already is not fetched, though it can be called off too.
    let waits = fetching && choices.fetched(&from).is_some();
    // What the form is, under its field's label what it makes, and why its
    // buttons refuse while git works.
    let (title, about, act, making) = match &draft.here {
        None => (
            "New worktree",
            format!("A second checkout of {label}, on its own branch"),
            "Create worktree",
            MAKING_WORKTREE,
        ),
        Some((folder, _)) => (
            "New branch here",
            format!(
                "Checked out in {}, the same folder",
                onehand_core::workspace::label_for(folder)
            ),
            "Create branch",
            MAKING_BRANCH,
        ),
    };
    // What there stays, and what is open there that does not refuse it.
    let stays = draft.here.as_ref().map(|(folder, was)| {
        let open = shell.open_here(folder, cx);
        let said = |n: usize, one: &str| match n {
            0 => String::new(),
            1 => format!(" · 1 {one} open"),
            n => format!(" · {n} {one}s open"),
        };
        SharedString::from(format!(
            "{was} stays as it is{}{}",
            said(open.sessions, "session"),
            said(open.terminals, "terminal")
        ))
    });
    let split = stays.is_none();
    let working = busy.then_some(match waits {
        true => FETCHING_BASE,
        false => making,
    });
    let base = BaseField {
        id: "worktree-base",
        size: onehand_ui::ControlSize::Short,
        choices,
        rule,
        from,
        fetching,
        refused: working,
    };
    let handle = cx.entity();
    let target = shell
        .worktree_target(cx)
        .map(|dir| SharedString::from(dir.display().to_string()));
    let named = target.is_some();
    let muted = cx.palette().muted_foreground;

    Dialog::new(cx)
        .close_button(false)
        .on_ok(super::enter_presses(
            cx.entity().downgrade(),
            !busy && named,
            vec![input.focus_handle(cx)],
            |shell, window, cx| shell.commit_worktree(window, cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let body = div()
                .v_flex()
                .gap_4()
                .w_full()
                .child(
                    div()
                        .v_flex()
                        .gap_2()
                        .w_full()
                        .child(field(
                            "Branch",
                            Some(about.clone().into_any_element()),
                            text_input(&input, cx).short().locked(busy),
                            cx,
                        ))
                        // Where it lands, in full, in the face a path is set in. A
                        // worktree is a folder that appears on disk without anyone
                        // browsing to it, so the one thing this form owes the reader
                        // is the path it is about to create -- before it exists, not
                        // in a toast afterwards.
                        .child(match stays.clone().or_else(|| target.clone()) {
                            Some(stays) if !split => div()
                                .debug_selector(|| "branch-stays".into())
                                .child(onehand_ui::meta_line(stays, cx)),
                            Some(path) => div()
                                .text_xs()
                                .text_color(muted)
                                .font_family(cx.palette().mono_font_family.clone())
                                .child(path),
                            None => div()
                                .text_xs()
                                .text_color(muted)
                                .child("Name the branch to see where its folder goes"),
                        }),
                )
                .child(base.field(&handle, cx, |shell, from, cx| {
                    shell.pick_worktree_base(from, cx)
                }))
                .when_some(error.clone(), |col, why| {
                    col.child(
                        div()
                            .v_flex()
                            .gap_2()
                            .w_full()
                            .child(onehand_ui::problem_line(why, cx))
                            .children(way.clone().map(|label| {
                                way_on(label, &handle, |shell, window, cx| {
                                    shell.take_worktree_way(window, cx)
                                })
                            })),
                    )
                });
            content.form("new-worktree-form", title, body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                // Calls a fetch off, the form staying as it was written.
                // Spent while the worktree is made: that cannot be called
                // back, so a Cancel that still offered itself would be
                // promising to undo something already happening on disk.
                crate::controls::action("cancel-worktree")
                    .short()
                    .quiet(cx)
                    .label("Cancel")
                    .refuses((busy && !fetching).then_some(making))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_worktree(cx);
                    })),
            )
            .primary({
                // Spent while git is working and while there is no name to
                // work from: cloning a working tree takes long enough that
                // a button still offering itself invites the second press
                // that would ask for the same folder twice.
                let create = crate::controls::action("create-worktree")
                    .short()
                    .primary()
                    .label(act)
                    .loading(busy);
                let why = working.or((!named).then_some("Name the branch first"));
                match why {
                    Some(why) => create.refuses(Some(why)),
                    None => create.on_click(cx.listener(
                        |shell: &mut Shell, _: &ClickEvent, window, cx| {
                            shell.commit_worktree(window, cx);
                        },
                    )),
                }
            })
            // A third action, at the footer's start, apart from the two
            // that close it.
            .when(split, |actions| {
                actions.third(
                    crate::controls::action("worktree-parent")
                        .short()
                        .secondary()
                        .label("Put it somewhere else…")
                        .refuses(working)
                        .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                            shell.pick_worktree_parent(cx);
                        })),
                )
            }),
        )
        // Esc and the close button have to clear what is putting this on screen,
        // or the dialog dismisses itself and the next frame renders it back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_worktree(cx);
        }))
}

/// The rename-this-branch form.
///
/// One field and a sentence, where the worktree form beside it has a field, a
/// derived folder and a picker — because this makes nothing and lands nowhere.
/// The field opens on the name as it stands, so the part being kept does not
/// have to be retyped to change the part that is not.
pub fn rename_branch(shell: &Shell, cx: &mut Context<Shell>) -> Dialog {
    let input = shell.branch_input().clone();
    let Some(draft) = shell.branch_draft() else {
        return Dialog::new(cx);
    };
    let (from, error, busy) = (draft.from.clone(), draft.error.clone(), draft.busy);

    Dialog::new(cx)
        .close_button(false)
        .on_ok(super::enter_presses(
            cx.entity().downgrade(),
            !busy,
            vec![input.focus_handle(cx)],
            |shell, _, cx| shell.commit_branch_rename(cx),
        ))
        .content(move |content, window, cx: &mut App| {
            let body = div()
                .v_flex()
                .gap_2()
                .w_full()
                .child(field(
                    "New name",
                    Some(format!("The branch checked out here is {from}").into_any_element()),
                    text_input(&input, cx).short(),
                    cx,
                ))
                // git's own words where git refused, and the name rule's
                // where it never got that far. Shown against the name that
                // caused it, which is why the form is still up.
                .children(error.clone().map(|why| onehand_ui::problem_line(why, cx)));
            content.form("rename-branch-form", "Rename branch", body, window, cx)
        })
        .actions(
            onehand_ui::dialog_actions(
                crate::controls::action("cancel-branch-rename")
                    .short()
                    .quiet(cx)
                    .label("Cancel")
                    .refuses(busy.then_some(RENAMING_BRANCH))
                    .on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                        shell.cancel_branch_rename(cx);
                    })),
            )
            .primary({
                let rename = crate::controls::action("commit-branch-rename")
                    .short()
                    .primary()
                    .label("Rename")
                    .loading(busy);
                match busy {
                    true => rename.refuses(Some(RENAMING_BRANCH)),
                    false => {
                        rename.on_click(cx.listener(|shell: &mut Shell, _: &ClickEvent, _, cx| {
                            shell.commit_branch_rename(cx);
                        }))
                    }
                }
            }),
        )
        // Esc and the close button have to clear what is putting this on screen,
        // or the dialog dismisses itself and the next frame renders it back.
        .on_close(cx.listener(|shell: &mut Shell, _, _, cx| {
            shell.cancel_branch_rename(cx);
        }))
}
