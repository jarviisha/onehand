/// No dialog here names itself through a title slot.
///
/// gpui-component 0.8.0 rebuilt a dialog opened from a trigger when that
/// trigger was pressed, out of its content builder, its style and its props.
/// Its title, header and footer were elements, which cannot be cloned into a
/// builder that runs again on every open, so they did not survive the trip --
/// and every dialog the rail opened lost its name and its buttons that way,
/// in silence, while otherwise working.
///
/// The name goes in the content instead, and on every dialog rather than
/// only the triggered ones: one shape is what stops the next dialog picking
/// the wrong one. This is here because nothing else said no -- the slot
/// existed, compiled, and did nothing.
#[test]
fn no_dialog_names_itself_through_a_title_slot() {
    // Assembled at run time so this test is not a match for itself.
    let slot = format!(".{}(", "title");
    for (file, text) in [("dialogs.rs", include_str!("../dialogs.rs"))] {
        for (n, line) in text.lines().enumerate() {
            assert!(
                !line.contains(&slot),
                "{file}:{}: names the dialog through a title slot. Put the \
                 name in the content instead.\n    {}",
                n + 1,
                line.trim()
            );
        }
    }
}

/// Enter in a dialog's field does what its primary button does: a dialog's
/// own confirm closes it, and closing it throws away what was typed.
#[gpui::test]
fn enter_in_a_dialogs_field_presses_its_primary(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, shell};
    use crate::state::Shared;
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId, Projects, ProjectsDrive};
    let dir = folder("dialog-enter");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let project = Project::new(ProjectId::mint(80), None, root.clone());
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            shared.projects =
                ProjectsDrive::new(Projects::from_iter([project.clone()]), dir.join("projects"));
        })
    });
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_build_host_form(root.clone(), None, window, cx);
            let host = shell.build_host_draft().expect("the form").host.clone();
            host.set_value("win", window, cx);
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let builds = cx.update(|_, cx| {
        Shared::global(cx).projects.get(&project.id).map(|p| {
            p.builds
                .iter()
                .map(|b| b.host.to_string())
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(
        builds,
        Some(vec!["win".to_string()]),
        "Enter added the host typed"
    );
    assert!(
        cx.update(|_, cx| shell.read(cx).build_host_draft().is_none()),
        "and the form closed as Add closes it"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A count the host builds form cannot take is said in the form, which
/// stays, and nothing is written.
#[gpui::test]
fn the_host_builds_form_says_what_it_refuses(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, shell};
    use crate::state::Shared;
    use gpui::BorrowAppContext as _;
    use onehand_core::config::drive::SettingsDrive;
    use onehand_core::config::{Appearance, HostOs, HostSpec};
    use onehand_core::workspace::HostName;
    let dir = folder("host-builds-refuses");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let local = HostSpec {
        os: HostOs::Linux,
        arch: "x86_64".into(),
        // Never reached: a test must not set this machine's count.
        ..HostSpec::undeclared(HostName("onehand-test.invalid".into()))
    };
    let hosts = vec![local.clone()];
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            shared.settings = SettingsDrive::new(Vec::new(), Appearance::System, hosts);
        })
    });
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_host_builds(local.name.clone(), window, cx)
        })
    });
    // The count is read from the host first.
    cx.run_until_parked();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            let max = shell.host_builds_draft().expect("the form").max.clone();
            max.set_value("0", window, cx);
            shell.save_host_builds(window, cx);
        })
    });
    let error = cx.update(|_, cx| {
        shell
            .read(cx)
            .host_builds_draft()
            .and_then(|draft| draft.error.clone())
    });
    assert_eq!(
        error.as_deref(),
        Some("Builds at once is a whole number from 1 to 64")
    );
    let held = cx.update(|_, cx| Shared::global(cx).settings.hosts.clone());
    assert_eq!(held, vec![local]);
    let _ = std::fs::remove_dir_all(dir);
}

/// What Enter could not take stays in the form, said, as *Add* leaves it.
#[gpui::test]
fn enter_on_a_refused_entry_keeps_the_form_and_what_was_typed(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, shell};
    use crate::state::Shared;
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId, Projects, ProjectsDrive};
    let dir = folder("enter-refused");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let root = std::fs::canonicalize(root).unwrap();
    let project = Project::new(ProjectId::mint(81), None, root.clone());
    cx.update(|_, cx| {
        cx.update_global::<Shared, _>(|shared, _| {
            shared.projects =
                ProjectsDrive::new(Projects::from_iter([project.clone()]), dir.join("projects"));
        })
    });
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_build_host_form(root.clone(), None, window, cx);
            let draft = shell.build_host_draft().expect("the form");
            let into = draft.into.clone();
            // A host left blank, and a folder that names nothing inside the
            // project.
            into.set_value("../out", window, cx);
            draft.host.clone().focus_handle(cx).focus(window, cx);
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let (kept, said, typed) = cx.update(|_, cx| {
        let shell = shell.read(cx);
        let draft = shell.build_host_draft();
        (
            draft.is_some(),
            draft.and_then(|draft| draft.error.clone()),
            draft.map(|draft| draft.into.value(cx).to_string()),
        )
    });
    assert!(kept, "the form stays");
    assert!(said.is_some(), "and says why");
    assert_eq!(
        typed.as_deref(),
        Some("../out"),
        "with what was typed in it"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A form taller than the window scrolls to its last field, its frame inside
/// the dialog and the dialog inside the window, its footer still there: in
/// the smallest window, the agent form for another agent ran past the
/// window's foot and the wheel moved nothing.
#[gpui::test]
fn a_form_taller_than_the_window_scrolls_to_its_end(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::strain::{NARROWEST, SHORT_WINDOW_H, SLACK, assert_inside, bounds};
    use crate::shell::rig::{folder, shell};
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, TouchPhase, point, px, size};
    let dir = folder("dialog-form-scrolls");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    cx.simulate_resize(size(NARROWEST, SHORT_WINDOW_H));
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_agent_form(None, window, cx);
            shell.set_agent_kind(None, window, cx);
        })
    });
    cx.run_until_parked();
    #[expect(
        clippy::disallowed_methods,
        reason = "the test measures the dialog against the window"
    )]
    let window =
        cx.update(|window, _| gpui::Bounds::new(point(px(0.), px(0.)), window.viewport_size()));
    let dialog = bounds(cx, "dialog-0");
    let (frame, column) = (bounds(cx, "agent-form-frame"), bounds(cx, "agent-form"));
    assert_inside(dialog, window, "the dialog");
    assert_inside(frame, dialog, "the form's frame");
    assert!(
        frame.size.height > px(0.),
        "the frame holds its room: {frame:?}"
    );
    assert!(
        column.size.height > frame.size.height + SLACK,
        "the form is taller than its room here, or this test holds nothing: \
         {column:?} in {frame:?}"
    );
    cx.simulate_event(ScrollWheelEvent {
        position: frame.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-100_000.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    let column = bounds(cx, "agent-form");
    assert!(
        (column.bottom() - frame.bottom()).abs() <= SLACK,
        "scrolled to its end, the form's last field stands in its frame: \
         {column:?} in {frame:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Every dialog here builds its content through `form`, so its body scrolls
/// in a short window. One built on a bare `content` is a column
/// that never shrinks, and is cut off at the window's foot.
#[test]
fn every_dialog_builds_its_content_through_form() {
    // Assembled at run time so this test is not a match for itself.
    let (built, call) = (format!(".{}(", "content"), format!("{}(", "form"));
    let calls = |text: &str| {
        text.match_indices(&call)
            .filter(|(at, _)| {
                let before = text[..*at].chars().next_back();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && !text[..*at].ends_with("fn ")
            })
            .count()
    };
    for (file, text) in [
        ("dialogs.rs", include_str!("../dialogs.rs")),
        ("dialogs/agent.rs", include_str!("agent.rs")),
        ("dialogs/branch.rs", include_str!("branch.rs")),
        ("dialogs/build_host.rs", include_str!("build_host.rs")),
        ("dialogs/host_builds.rs", include_str!("host_builds.rs")),
        ("dialogs/column.rs", include_str!("column.rs")),
        ("dialogs/host_project.rs", include_str!("host_project.rs")),
        ("dialogs/link_pull.rs", include_str!("link_pull.rs")),
        ("dialogs/merge.rs", include_str!("merge.rs")),
        ("dialogs/offload.rs", include_str!("offload.rs")),
        ("dialogs/push.rs", include_str!("push.rs")),
        ("dialogs/route.rs", include_str!("route.rs")),
        ("dialogs/start_task.rs", include_str!("start_task.rs")),
        ("task/approval.rs", include_str!("../task/approval.rs")),
        (
            "workflows_page/prompt_dialog.rs",
            include_str!("../workflows_page/prompt_dialog.rs"),
        ),
    ] {
        let (dialogs, forms) = (text.matches(&built).count(), calls(text));
        assert_eq!(
            dialogs, forms,
            "{file}: {dialogs} dialogs built, {forms} through `form`; give each \
             content builder `content.form(..)`, or its body runs past a short window"
        );
    }
}

/// A workflow of one agent step, the one that commits, on a worktree of its
/// own: one a task on an issue is offered.
pub(crate) fn on_a_worktree() -> onehand_core::workflow::Template {
    let mut template = onehand_core::workflow::builtin::all()
        .into_iter()
        .find(|t| t.id == "builtin:branch")
        .unwrap();
    template.steps.retain(|step| step.id == "implement");
    if let onehand_core::workflow::StepKind::Agent { prompt, .. } = &mut template.steps[0].kind {
        *prompt = "Do it".into();
    }
    template
}

/// A git repository at `root`, one commit on `main`, to cut a worktree of:
/// `main` is its project's base branch, since it has no remote to follow.
pub(crate) fn committed(root: &std::path::Path, cx: &mut gpui::VisualTestContext) {
    use crate::shell::rig::git;
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["config", "user.email", "t@example.com"]);
    git(root, &["config", "user.name", "T"]);
    std::fs::write(root.join("a.txt"), "x").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "one"]);
    let base = onehand_core::base::Base {
        remote: None,
        branch: "main".into(),
    };
    cx.update(|_, cx| crate::projects::set_base(root, Some(base), cx));
}

/// Its *Start* starts a task naming the issue, with no origin since a
/// person started it, which holds the issue; *Cancel* refuses while it
/// starts, and the dialog goes once it is kept.
#[gpui::test]
fn start_task_starts_a_task_naming_the_issue_with_no_origin(cx: &mut gpui::TestAppContext) {
    use crate::holds::tests::{holder, project, until};
    use crate::shell::rig::{folder, shell};
    let dir = folder("start-task-dialog");
    let agent = onehand_core::config::AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    };
    let (window, shell, cx) = shell(cx, dir.join("tasks"), vec![agent]);
    let (id, root, file) = project(72, &dir, None, window, &shell, cx);
    committed(&root, cx);
    let offered = on_a_worktree();
    cx.update(|window, cx| {
        crate::workflow::offer(vec![offered], cx);
        shell.update(cx, |shell, cx| {
            shell.open_start_task(root.clone(), 4, "Ship it".into(), false, window, cx);
            shell.commit_start_task(window, cx);
            // On its way, the dialog cannot be put away.
            shell.cancel_start_task(cx);
            assert!(shell.start_task_draft().is_some_and(|d| d.starting));
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| {
            let draft = shell.read(cx).start_task_draft();
            draft.is_none()
        })
    });
    let task = cx
        .update(|_, cx| crate::task::each(cx, |task, _| Some(task.clone())))
        .pop()
        .expect("a task kept");
    assert_eq!(task.origin(), None);
    assert!(!task.finishes(), "left unticked");
    assert_eq!(
        task.issue(),
        Some(onehand_core::task::IssueRef {
            project: id,
            number: 4
        })
    );
    until(cx, |_| {
        holder(&file)
            == Some(onehand_core::issues::Holder::Task {
                task: task.id().to_string(),
                run: task.id().to_string(),
            })
    });
    let _ = std::fs::remove_dir_all(dir);
}

/// *Close issue when finished* opens off; ticked, the task it starts
/// finishes its issue.
#[gpui::test]
fn start_task_ticked_starts_a_task_that_finishes_its_issue(cx: &mut gpui::TestAppContext) {
    use crate::holds::tests::{project, until};
    use crate::shell::rig::{folder, shell};
    let dir = folder("start-task-ticked");
    let agent = onehand_core::config::AgentSpec {
        name: "a".into(),
        command: "true".into(),
        ..Default::default()
    };
    let (window, shell, cx) = shell(cx, dir.join("tasks"), vec![agent]);
    let (_, root, _) = project(76, &dir, None, window, &shell, cx);
    committed(&root, cx);
    cx.update(|window, cx| {
        crate::workflow::offer(vec![on_a_worktree()], cx);
        shell.update(cx, |shell, cx| {
            shell.open_start_task(root.clone(), 4, "Ship it".into(), false, window, cx);
            assert!(shell.start_task_draft().is_some_and(|d| !d.finishes), "off");
            shell.tick_start_finishes(true, cx);
            shell.commit_start_task(window, cx);
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| shell.read(cx).start_task_draft().is_none())
    });
    let task = cx
        .update(|_, cx| crate::task::each(cx, |task, _| Some(task.clone())))
        .pop()
        .expect("a task kept");
    assert!(task.finishes());
    let _ = std::fs::remove_dir_all(dir);
}

/// A workflow no longer on offer, or never offered (one on the checkout),
/// is refused at *Start*, and nothing starts.
#[gpui::test]
fn start_task_refuses_a_workflow_not_on_offer(cx: &mut gpui::TestAppContext) {
    use crate::holds::tests::{holder, project};
    use crate::shell::rig::{folder, shell};
    let dir = folder("start-task-not-offered");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, file) = project(75, &dir, None, window, &shell, cx);
    cx.update(|window, cx| {
        crate::workflow::offer(onehand_core::workflow::builtin::all(), cx);
        shell.update(cx, |shell, cx| {
            shell.open_start_task(root.clone(), 4, "Ship it".into(), false, window, cx);
            shell.pick_start_workflow("builtin:checkout".into(), cx);
            shell.commit_start_task(window, cx);
        })
    });
    cx.run_until_parked();
    let draft = cx.update(|_, cx| {
        let draft = shell.read(cx).start_task_draft().unwrap();
        (draft.starting, draft.error.clone())
    });
    assert_eq!(draft, (false, Some("Pick a workflow".to_string())));
    assert_eq!(holder(&file), None, "nothing taken");
    let _ = std::fs::remove_dir_all(dir);
}

/// A start the issue's hold refuses is said on the dialog, which stays.
#[gpui::test]
fn start_task_on_a_held_issue_says_why_on_the_dialog(cx: &mut gpui::TestAppContext) {
    use crate::holds::tests::{other, project, until};
    use crate::shell::rig::{folder, shell};
    let dir = folder("start-task-held");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, _) = project(73, &dir, Some(other()), window, &shell, cx);
    cx.update(|window, cx| {
        crate::workflow::offer(onehand_core::workflow::builtin::all(), cx);
        shell.update(cx, |shell, cx| {
            shell.open_start_task(root.clone(), 4, "Ship it".into(), false, window, cx);
            shell.commit_start_task(window, cx);
        })
    });
    until(cx, |cx| {
        cx.update(|_, cx| {
            shell
                .read(cx)
                .start_task_draft()
                .is_some_and(|d| d.error.is_some())
        })
    });
    let said = cx.update(|_, cx| shell.read(cx).start_task_draft().unwrap().error.clone());
    assert_eq!(said.as_deref(), Some("#4 is being worked by another task"));
    let _ = std::fs::remove_dir_all(dir);
}

/// It opens with the keyboard on its first field, the workflow's picker,
/// not on its body; with nothing on offer the picker refuses, and the
/// keyboard stays on the body, the dialog's keys still its own.
#[gpui::test]
fn start_task_opens_on_its_picker(cx: &mut gpui::TestAppContext) {
    use crate::holds::tests::project;
    use crate::shell::rig::{folder, shell};
    let dir = folder("start-task-focus");
    let (window, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let (_, root, _) = project(74, &dir, None, window, &shell, cx);
    let open = |offered: Vec<_>, cx: &mut gpui::VisualTestContext| {
        cx.update(|window, cx| {
            crate::workflow::offer(offered, cx);
            shell.update(cx, |shell, cx| {
                shell.cancel_start_task(cx);
                shell.open_start_task(root.clone(), 4, "Ship it".into(), false, window, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let body = shell.read(cx).start_task_draft().unwrap().focus.clone();
            (body.contains_focused(window, cx), body.is_focused(window))
        })
    };
    assert_eq!(
        open(vec![on_a_worktree()], cx),
        (true, false),
        "on the picker"
    );
    // Enter on it presses nothing: the dialog stays, nothing starting.
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let draft = cx.update(|_, cx| shell.read(cx).start_task_draft().map(|d| d.starting));
    assert_eq!(draft, Some(false));
    assert_eq!(open(Vec::new(), cx), (true, true), "on the body");
    let _ = std::fs::remove_dir_all(dir);
}

/// What *Discard what you wrote?* stands between: with nothing written,
/// Escape puts the dialog away; with a text, it asks, and answered *Keep* the
/// dialog is still there.
#[gpui::test]
fn every_long_text_is_asked_about_before_it_goes(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::{folder, shell};
    use onehand_ui::Overlays as _;
    let dir = folder("long-texts");
    let (_, shell, cx) = shell(cx, dir.join("tasks"), Vec::new());
    let up = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.has_dialog(cx))
    };
    let escape = |cx: &mut gpui::VisualTestContext| {
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    };

    let page = cx.update(|_, cx| crate::workflows_page::WorkflowsPage::new(cx));
    let prompt = cx.update(|window, cx| {
        onehand_ui::TextArea::new(window, cx, |b| b.default_value("Fix it".to_string()))
    });
    for typed in [false, true] {
        for revise in [false, true] {
            cx.update(|window, cx| match revise {
                true => {
                    let approval = onehand_core::task::Approval {
                        task: "none".into(),
                        at: onehand_core::workflow::ApprovalAt {
                            run: "none".into(),
                            visit: 1,
                        },
                    };
                    crate::task::approval::open_revise(approval, window, cx)
                }
                false => crate::workflows_page::prompt_dialog::open(
                    page.clone(),
                    "Build".into(),
                    prompt.clone(),
                    false,
                    window,
                    cx,
                ),
            });
            assert!(up(cx));
            if typed {
                cx.simulate_input("more");
            }
            escape(cx);
            assert_eq!(up(cx), typed, "typed {typed}, revise {revise}");
            escape(cx);
            assert_eq!(up(cx), typed, "Escape on the question keeps the text");
            while up(cx) {
                cx.update(|window, cx| window.close_dialog(cx));
            }
        }
    }

    let root = dir.join("project");
    std::fs::create_dir_all(&root).unwrap();
    let at = root.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    cx.run_until_parked();
    let root = std::fs::canonicalize(root).unwrap();
    for typed in [false, true] {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.begin_workflow_on(&root, None, window, cx);
                let body = shell
                    .workflow_launcher()
                    .expect("the launcher")
                    .body
                    .clone();
                body.set_value(if typed { "more" } else { "" }, window, cx);
            })
        });
        cx.run_until_parked();
        escape(cx);
        let open = cx.update(|_, cx| shell.read(cx).workflow_launcher().is_some());
        assert_eq!((open, up(cx)), (typed, typed));
    }
    // *Discard* is the question's last word.
    cx.simulate_keystrokes("tab tab");
    let space = gpui::Keystroke::parse("space").unwrap();
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: space.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: space });
    assert!(!up(cx));
    assert!(cx.update(|_, cx| shell.read(cx).workflow_launcher().is_none()));
    let _ = std::fs::remove_dir_all(dir);
}
