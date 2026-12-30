use super::complete::TriggerSpot;
use super::complete::trigger_spot;
use super::{Draft, end_of, highlight};
use onehand_core::attachment::{AttachmentSource, StagedAttachment};
use std::path::PathBuf;

#[test]
fn the_command_trigger_goes_to_the_front_and_the_mention_stays_put() {
    assert_eq!(trigger_spot('/', "", 0), TriggerSpot::Insert(0));
    assert_eq!(
        trigger_spot('/', "review this for me", 18),
        TriggerSpot::Insert(0),
        "what was written becomes the command's argument"
    );
    assert_eq!(
        trigger_spot('/', "/compact", 8),
        TriggerSpot::Reuse(1),
        "one slash is enough"
    );
    assert_eq!(trigger_spot('@', "look at ", 8), TriggerSpot::Insert(8));
    assert_eq!(trigger_spot('@', "look at ", 99), TriggerSpot::Insert(8));
}

#[test]
fn a_selection_past_the_end_falls_back_to_the_last_row() {
    assert_eq!(highlight(0, 3), Some(0));
    assert_eq!(highlight(2, 3), Some(2));
    assert_eq!(highlight(7, 3), Some(2));
    assert_eq!(
        highlight(0, 0),
        None,
        "nothing to highlight, nothing to accept"
    );
}

#[test]
fn the_pinned_header_names_what_the_completion_is() {
    use super::popup::popup_title;
    use onehand_core::completion::TriggerKind;

    // The trigger is the only thing that knows what a completion is for,
    // and a lone `@` does not say it.
    assert_eq!(popup_title(Some(TriggerKind::File)), "Mention a file");
    assert_eq!(
        popup_title(Some(TriggerKind::Command)),
        "Run a slash command"
    );
}

#[test]
fn a_list_is_capped_by_the_panel_and_never_below_its_floor() {
    use super::popup::POPUP_MIN_H;
    use super::popup_room;
    use gpui::px;

    let rem = px(16.);
    let row = crate::tokens::ROW_H.to_pixels(rem);

    // **The whole-row bound is on the scrolling box, so it is exact
    // whatever the chrome comes to.** It used to be on the surface, with
    // one hand-measured constant subtracted first — and this test asserted
    // that arithmetic against the same constant, so it passed while the
    // fold landed mid-row for every popup whose chrome was not exactly
    // that number. Measured here against each shape the popup actually
    // takes.
    {
        let chrome = super::popup::popup_chrome();
        for panel in [800., 500., 300., 0.] {
            let room = popup_room(px(panel), px(120.), rem);
            let list = super::popup::popup_list_h(room, rem, chrome);
            assert_eq!(list % row, px(0.), "at {panel}: the fold cuts a row");
            assert!(
                list <= row * super::popup::POPUP_MAX_ROWS,
                "at {panel}: more rows than a list shows at once"
            );
            assert!(list >= row, "at {panel}: no room for a row");
        }
    }

    assert!(
        popup_room(px(800.), px(120.), rem) < px(800. - 120. - 16.),
        "the row cap has to be the binding one on a tall panel or it says nothing"
    );
    assert_eq!(
        popup_room(px(200.), px(180.), rem),
        POPUP_MIN_H.to_pixels(rem),
        "a squeezed panel bottoms out rather than collapsing to one row"
    );
}

#[test]
fn an_attachment_alone_is_not_an_empty_draft() {
    let draft = Draft {
        text: String::new(),
        attachments: vec![StagedAttachment::inspect(
            PathBuf::from("/tmp/notes.md"),
            AttachmentSource::Picker,
        )],
    };
    assert!(!draft.is_empty());
    assert!(Draft::default().is_empty());
}

#[test]
fn fork_draft_skips_missing_attachments() {
    let dir = crate::shell::rig::scratch("fork-draft");
    let kept = dir.join("notes.md");
    std::fs::write(&kept, "notes").unwrap();
    let snapshot = |path: PathBuf| onehand_core::attachment::AttachmentSnapshot {
        name: path.file_name().unwrap().to_string_lossy().into_owned(),
        path,
        bytes: None,
        kind: onehand_core::attachment::AttachmentKind::File,
        delivery: onehand_core::attachment::AttachmentDelivery::ResourceLink,
    };
    let draft = Draft::staged(
        "two".into(),
        &[snapshot(kept.clone()), snapshot(dir.join("gone.png"))],
    );
    assert_eq!(draft.text, "two");
    assert_eq!(draft.attachments.len(), 1);
    assert_eq!(draft.attachments[0].path, kept);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A draft put back leaves the caret after its last character, so typing
/// carries on from where it was written; columns count characters.
#[test]
fn a_restored_draft_ends_where_it_was_written() {
    let at = |line: u32, character: u32| (line, character);
    assert_eq!(end_of(""), at(0, 0));
    assert_eq!(end_of("second fast"), at(0, 11));
    assert_eq!(end_of("one\nhai đây"), at(1, 7));
    assert_eq!(end_of("trailing\n"), at(1, 0));
}

/// What the composer writes into its box itself is not typing: a picker it
/// opens beside the write (`/model` picked takes its words back out, then
/// opens the model's list) stays open.
#[gpui::test]
fn the_composers_own_write_leaves_the_picker_it_opens(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    cx.update(onehand_ui::init);
    let window = cx.add_empty_window();
    let composer = window.update(|window, cx| cx.new(|cx| super::Composer::new(window, cx)));
    let state = window.update(|_, cx| composer.read(cx).state.clone());
    window.update(|window, cx| state.type_text("/mo", window, cx));
    window.run_until_parked();
    window.update(|window, cx| {
        composer.update(cx, |composer, cx| {
            composer.clear(window, cx);
            composer.set_overlay(Some(super::Overlay::Permissions));
        })
    });
    window.run_until_parked();
    let overlay = window.update(|_, cx| composer.read(cx).overlay.clone());
    assert_eq!(overlay, Some(super::Overlay::Permissions));
}

/// A Claude Code session, not yet up: what its lists hold does not wait on
/// the agent.
fn claude_session(
    cx: &mut gpui::TestAppContext,
) -> gpui::Entity<crate::chat::session::ChatSession> {
    use onehand_core::config::Preset;
    cx.update(onehand_ui::init);
    let mut chat = onehand_core::chat::Chat::default();
    chat.set_native(Some(&Preset::ClaudeCode.info().native));
    let (session, tx, _seen) = crate::chat::session::tests::carrier::driven(cx, chat);
    std::mem::forget(tx);
    session
}

/// The session's list is onehand's four levels, the one in force checked;
/// the agent's own modes are not listed.
#[gpui::test]
fn the_permissions_list_holds_the_four_levels(cx: &mut gpui::TestAppContext) {
    let session = claude_session(cx);
    let rows = cx.update(|cx| {
        super::complete::picker_rows(&super::Overlay::Permissions, &session, cx).unwrap()
    });
    let labels: Vec<String> = rows.iter().map(|row| row.label.to_string()).collect();
    assert_eq!(labels, ["Manual", "Allow edits", "Auto", "Bypass"]);
    assert!(rows[0].checked && rows[1..].iter().all(|row| !row.checked));
    // Each says what it means on this agent.
    let native = &onehand_core::config::Preset::ClaudeCode.info().native;
    for (row, level) in rows.iter().zip(onehand_core::chat::Permissions::ALL) {
        assert_eq!(row.detail.as_deref(), Some(native.meaning(level)));
    }
}

/// A session in no worktree of a person's is offered no new branch there; one
/// in a worktree that takes it is, after the rename.
#[gpui::test]
fn the_branch_menu_offers_a_new_branch_where_the_folder_takes_one(cx: &mut gpui::TestAppContext) {
    use gpui::BorrowAppContext as _;
    use onehand_core::project::{Project, ProjectId, Projects, ProjectsDrive};
    cx.update(|cx| {
        onehand_ui::init(cx);
        cx.set_global(crate::state::Shared::for_test());
    });
    let labels = |root: &str, cx: &mut gpui::TestAppContext| -> Vec<String> {
        let mut chat = onehand_core::chat::Chat::default();
        chat.root = root.into();
        let (session, tx, _seen) = crate::chat::session::tests::carrier::driven(cx, chat);
        std::mem::forget(tx);
        cx.update(|cx| {
            let mut project = Project::new(ProjectId::mint(918_001), None, "/r".into());
            (project.worktrees).push(crate::shell::rig::split("/r-x".into(), "x"));
            (project.worktrees).push(onehand_core::project::Worktree {
                made_by: onehand_core::project::MadeBy::Run,
                ..crate::shell::rig::split("/r-run".into(), "run")
            });
            cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.projects = ProjectsDrive::new(Projects::from_iter([project]), "/d".into());
            });
            let rows = super::complete::picker_rows(&super::Overlay::Branch, &session, cx);
            (rows.unwrap().iter())
                .map(|row| row.label.to_string())
                .collect()
        })
    };
    let own = [
        "Rename branch…",
        "Push…",
        "Pull",
        "New worktree…",
        "Refresh Git status",
    ];
    assert_eq!(labels("/r", cx), own);
    let there = labels("/r-x", cx);
    assert_eq!(there[1], "New branch here…");
    assert_eq!(there.len(), own.len() + 1);
    // A task's branch is its own to name.
    assert_eq!(labels("/r-run", cx), own[1..]);
}

/// The agent's plan option is the *Plan* chip, not a row of the options list.
#[gpui::test]
fn the_options_list_leaves_out_the_plan_option(cx: &mut gpui::TestAppContext) {
    use onehand_core::acp::{ConfigChoice, ConfigOption};
    use onehand_core::config::Preset;
    cx.update(onehand_ui::init);
    let mut chat = onehand_core::chat::Chat::default();
    chat.set_native(Some(&Preset::Codex.info().native));
    chat.config_options = vec![ConfigOption {
        id: "collaboration_mode".into(),
        name: "Collaboration mode".into(),
        category: None,
        current: Some("default".into()),
        choices: ["default", "plan"]
            .map(|v| ConfigChoice {
                value: v.into(),
                name: v.into(),
                description: None,
            })
            .to_vec(),
    }];
    let (session, tx, _seen) = crate::chat::session::tests::carrier::driven(cx, chat);
    std::mem::forget(tx);
    let rows = cx.update(|cx| super::presentation::options_rows(&session, cx));
    assert!(
        rows.is_empty(),
        "{:?}",
        rows.iter().map(|r| r.label.clone()).collect::<Vec<_>>()
    );
}

/// `/permissions` and `/plan` are offered by name; `/mode` is gone.
#[gpui::test]
fn the_slash_list_offers_permissions_and_plan_not_mode(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| cx.set_global(crate::state::Shared::for_test()));
    let session = claude_session(cx);
    let rows = cx.update(|cx| super::complete::act_rows("", &session, cx));
    let names: Vec<String> = rows.iter().map(|row| row.label.to_string()).collect();
    assert!(
        names.iter().any(|n| n == "permissions") && names.iter().any(|n| n == "plan"),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n == "mode"), "{names:?}");
}

/// The levels' list stays inside the window at its narrowest, however far the
/// conversation is zoomed.
#[gpui::test]
fn the_permissions_list_stays_inside_the_window(cx: &mut gpui::TestAppContext) {
    use crate::shell::rig::strain::{NARROWEST, SLACK, TO_150, WIDE, bounds, width, zoom_steps};
    const TO_200: usize = zoom_steps(crate::zoom::MAX);
    let spec = onehand_core::config::AgentSpec {
        preset: Some(onehand_core::config::Preset::ClaudeCode.into()),
        ..crate::shell::rig::nowhere()
    };
    let dir = crate::shell::rig::folder("permissions-list");
    let (_, shell, cx) = crate::shell::rig::shell(cx, dir.join("tasks"), vec![spec.clone()]);
    let _up = crate::shell::rig::shown_session(&shell, dir.clone(), spec, cx);
    // The room the app's own frame keeps at each side, where it draws one.
    let frame = gpui::px(20.);
    cx.update(|window, _| window.set_client_inset(frame));
    // 100%, 150%, then the most a pane zooms to.
    for (zoom, steps) in [(100, 0), (150, TO_150), (200, TO_200 - TO_150)] {
        crate::shell::rig::zoom_pane(&shell, steps, cx);
        for room in [NARROWEST, WIDE] {
            width(cx, room);
            let chip = bounds(cx, "session-permissions");
            cx.simulate_click(chip.center(), gpui::Modifiers::default());
            cx.run_until_parked();
            let list = bounds(cx, "composer-menu");
            assert!(
                list.left() + SLACK >= frame && list.right() <= room - frame + SLACK,
                "{list:?} leaves a window {room:?} wide at {zoom}%"
            );
            cx.simulate_click(chip.center(), gpui::Modifiers::default());
            cx.run_until_parked();
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The tray alone, narrower than the files staged on it.
struct Tray(gpui::Entity<super::Composer>);

impl gpui::Render for Tray {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement as _, Styled as _};
        let (tray, field) = self.0.update(cx, |composer, cx| {
            (composer.tray(cx), composer.state.clone())
        });
        gpui::div()
            .w(gpui::px(300.))
            .children(tray)
            .child(onehand_ui::text_area(&field, cx))
    }
}

/// The plate the keys reach comes into view, and one taken off while it holds
/// them gives them to the field.
#[gpui::test]
fn a_staged_file_the_keys_reach_is_seen_and_never_keeps_them(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;
    let dir = crate::shell::rig::folder("tray-keys");
    cx.update(onehand_ui::init);
    let (tray, cx) =
        cx.add_window_view(|window, cx| Tray(cx.new(|cx| super::Composer::new(window, cx))));
    let composer = tray.read_with(cx, |tray, _| tray.0.clone());
    composer.update(cx, |composer, cx| {
        for i in 0..8 {
            let path = dir.join(format!("{i}.txt"));
            std::fs::write(&path, "words").unwrap();
            composer.stage_picked(path, cx);
        }
        composer.stage_picked(dir.join("gone.txt"), cx);
    });
    let settle = |cx: &mut gpui::VisualTestContext| {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    settle(cx);
    assert_eq!(
        composer.read_with(cx, |c, _| c.tray_scroll.offset().x),
        gpui::px(0.)
    );
    // How far plate `at` stands from the row's end.
    let room = |cx: &mut gpui::VisualTestContext, at: usize| {
        composer.read_with(cx, |c, _| {
            let plate = c.tray_scroll.bounds_for_item(at).expect("drawn") + c.tray_scroll.offset();
            c.tray_scroll.bounds().right() - plate.right()
        })
    };
    let edge = -gpui::px(1.);
    let (_, middle) = composer.read_with(cx, |c, _| c.plate_focus[4].clone());
    let (id, last) = composer.read_with(cx, |c, _| c.plate_focus[7].clone());
    let (gone, _) = composer.read_with(cx, |c, _| c.plate_focus[8].clone());
    cx.simulate_keystrokes("shift");
    cx.update(|window, cx| middle.focus(window, cx));
    settle(cx);
    let fade = cx.update(|window, _| super::attachments::TRAY_FADE.to_pixels(window.rem_size()));
    assert!(
        room(cx, 4) >= fade + edge,
        "the row moves to the plate, clear of its fade"
    );
    cx.update(|window, cx| last.focus(window, cx));
    settle(cx);
    // The next two stops are its own × and that of a file nobody can read,
    // whose plate opens nothing and is no stop itself.
    for _ in 0..2 {
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
    }
    assert!(room(cx, 8) >= edge, "the row moves to the last plate");
    let typed = |cx: &mut gpui::VisualTestContext| {
        cx.update(|_, cx| composer.read(cx).state.value(cx).to_string())
    };
    cx.update(|window, cx| composer.update(cx, |c, cx| c.unstage(gone, window, cx)));
    settle(cx);
    cx.simulate_input("on");
    assert_eq!(typed(cx), "on", "the keys are the prompt's again");
    cx.update(|window, cx| last.focus(window, cx));
    settle(cx);
    cx.update(|window, cx| composer.update(cx, |c, cx| c.unstage(id, window, cx)));
    settle(cx);
    cx.simulate_input("e");
    assert_eq!(typed(cx), "one");
}
