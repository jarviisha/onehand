//! A project's page under strain: its past conversations none, one and past
//! the cap, titled long, in the narrowest pane and zoomed, in the box that
//! scrolls them.

use super::{HOME_ROWS, HOME_VIEW};
use crate::shell::rig::strain::{
    NARROWEST, SHORT, SLACK, TO_150, WIDE, assert_inside, assert_one_height, bounds, long, same,
    selector, unbroken, width, zoom_steps,
};
use crate::shell::rig::{
    folder, keep_projects, kept_conversation, nowhere, say_git, shell_on, zoom_pane,
};
use gpui::{
    Bounds, Entity, Modifiers, Pixels, ScrollDelta, ScrollWheelEvent, TestAppContext, TouchPhase,
    VisualTestContext, point, px, rems, size,
};
use onehand_core::config::PanelLayout;
use onehand_core::project::{Project, ProjectId};
use onehand_core::workspace::Workspace;
use std::time::Duration;

/// A project page of a project holding `titles`' conversations, beside the
/// narrowest rail, drawn once they are read.
fn page<'a>(
    name: &str,
    seed: u64,
    titles: &[String],
    cx: &'a mut TestAppContext,
) -> (Entity<crate::shell::Shell>, &'a mut VisualTestContext) {
    page_with(name, seed, titles, None, cx)
}

/// [`page`], each conversation having continued the one titled `continued`
/// when it is given.
fn page_with<'a>(
    name: &str,
    seed: u64,
    titles: &[String],
    continued: Option<&str>,
    cx: &'a mut TestAppContext,
) -> (Entity<crate::shell::Shell>, &'a mut VisualTestContext) {
    let dir = folder(name);
    let home = dir.join("p");
    std::fs::create_dir_all(&home).unwrap();
    let home = std::fs::canonicalize(home).unwrap();
    let mut ws = Workspace::seeded("/tmp");
    ws.layout.rail_w = PanelLayout::RAIL_MIN;
    // A preset's agent, so the page offers its Plan switch.
    let agent = onehand_core::config::AgentSpec {
        preset: Some(onehand_core::config::Preset::ClaudeCode.into()),
        ..nowhere()
    };
    let (handle, shell, cx) = shell_on(cx, dir.join("tasks"), vec![agent], ws);
    let project = Project::new(ProjectId::mint(seed), None, home.clone());
    keep_projects(handle, &shell, vec![project.clone()], cx);
    for (i, title) in titles.iter().enumerate() {
        let sid = format!("{name}-{i}-{}", std::process::id());
        kept_conversation(&sid, &home, &project.id, Some(title));
        if let Some(earlier) = continued {
            let at = onehand_core::chat::conversations_dir()
                .join(&sid)
                .join("meta.json");
            let mut meta: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&at).unwrap()).unwrap();
            meta["prefs"]["continued"] = earlier.into();
            std::fs::write(&at, meta.to_string()).unwrap();
        }
    }
    let at = home.clone();
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.open_root(at, window, cx)));
    let idx = cx.update(|_, cx| {
        shell
            .read(cx)
            .workspace_window()
            .workspace
            .roots
            .iter()
            .position(|root| root.path == home)
            .expect("the project's row")
    });
    cx.update(|window, cx| shell.update(cx, |shell, cx| shell.show_project_page(idx, window, cx)));
    let want = titles.len().min(HOME_ROWS);
    for _ in 0..300 {
        cx.run_until_parked();
        let drawn = (0..want)
            .filter(|i| cx.debug_bounds(selector(format!("home-row-{i}"))).is_some())
            .count();
        if drawn == want && cx.debug_bounds("project-page").is_some() {
            return (shell, cx);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the page never drew its {want} rows");
}

fn rows(n: usize, cx: &mut VisualTestContext) -> Vec<(Bounds<Pixels>, Bounds<Pixels>)> {
    (0..n)
        .map(|i| {
            (
                bounds(cx, selector(format!("home-row-{i}"))),
                bounds(cx, selector(format!("home-row-{i}-slot"))),
            )
        })
        .collect()
}

fn titled(n: usize, title: &str) -> Vec<String> {
    vec![title.to_string(); n]
}

#[gpui::test]
fn a_project_page_with_no_conversations_draws_no_rows(cx: &mut TestAppContext) {
    let (_, cx) = page("strain-home-none", 913_001, &[], cx);
    assert!(cx.debug_bounds("home-row-0").is_none());
    assert!(cx.debug_bounds("Past conversations-cut").is_none());
}

/// The page lists a run of conversations and says how many are left; scrolled
/// to its end it lists the next, until none is left.
#[gpui::test]
fn scrolling_on_lists_every_conversation(cx: &mut TestAppContext) {
    let n = HOME_ROWS * 6 + 1;
    let (_, cx) = page("strain-home-cap", 913_002, &titled(n, SHORT), cx);
    let listed = |cx: &mut VisualTestContext| {
        (0..n)
            .take_while(|i| cx.debug_bounds(selector(format!("home-row-{i}"))).is_some())
            .count()
    };
    let at_rest = listed(cx);
    assert!(
        // What fills the view and one more under it, in runs.
        at_rest <= HOME_ROWS * 2,
        "{at_rest} listed before any scroll"
    );
    bounds(cx, "Past conversations-cut");
    for _ in 0..n {
        if listed(cx) == n {
            break;
        }
        scroll_to_end(cx);
    }
    assert_eq!(listed(cx), n);
    assert!(cx.debug_bounds("Past conversations-cut").is_none());
}

/// The conversations show ten at a time in a view of their own.
#[gpui::test]
fn ten_conversations_show_at_a_time(cx: &mut TestAppContext) {
    // Every zoom between too: a row's height is a whole pixel at few of them.
    for steps in 0..=TO_150 {
        let mut cx = TestAppContext::single();
        let (shell, cx) = page(
            "strain-home-view",
            913_004,
            &titled(HOME_ROWS, SHORT),
            &mut cx,
        );
        zoom_pane(&shell, steps, cx);
        let view = bounds(cx, "Past conversations-view");
        let rows = rows(HOME_VIEW + 1, cx);
        let (last, next) = (rows[HOME_VIEW - 1].0, rows[HOME_VIEW].0);
        assert!(same(last.bottom(), view.bottom()), "{last:?} ends {view:?}");
        assert!(
            next.top() >= view.bottom() - px(0.5),
            "{next:?} under {view:?}"
        );
    }
    // Ten of them fill it and scroll nowhere, with no bar over their actions.
    for steps in 0..=TO_150 {
        let mut cx = TestAppContext::single();
        let (shell, cx) = page(
            "strain-home-ten",
            913_006,
            &titled(HOME_VIEW, SHORT),
            &mut cx,
        );
        zoom_pane(&shell, steps, cx);
        let room = cx.update(|_, cx| {
            let pane = shell.read(cx).chat_pane().read(cx);
            pane.empty.as_ref().unwrap().list_scroll.max_offset().y
        });
        assert!(room < px(0.5), "{room:?} to scroll at step {steps}");
    }
    let (_, cx) = page("strain-home-few", 913_005, &titled(3, SHORT), cx);
    let (view, last) = (bounds(cx, "Past conversations-view"), rows(3, cx)[2].0);
    assert!(same(last.bottom(), view.bottom()), "no room held for more");
}

/// The keyboard reaches every conversation: the row it comes to is brought
/// into view, and the next are listed as it nears the last.
#[gpui::test]
fn the_keyboard_reaches_every_conversation(cx: &mut TestAppContext) {
    let n = HOME_ROWS * 2 + 5;
    let (shell, cx) = page("strain-home-keys", 913_003, &titled(n, SHORT), cx);
    cx.simulate_resize(size(NARROWEST, crate::shell::rig::strain::SHORT_WINDOW_H));
    cx.run_until_parked();
    for i in 0..n {
        // A key first, so the keyboard is what moved the focus.
        cx.simulate_keystrokes("tab");
        cx.update(|window, cx| {
            let pane = shell.read(cx).chat_pane().clone();
            let row = pane.read(cx).empty.as_ref().unwrap().rows[i].clone();
            row.focus(window, cx);
        });
        cx.run_until_parked();
        let (row, page) = (
            bounds(cx, selector(format!("home-row-{i}"))),
            bounds(cx, "project-page"),
        );
        let view = bounds(cx, "Past conversations-view");
        assert!(
            row.top() >= view.top() && row.bottom() <= view.bottom() + px(0.5),
            "row {i} out of its view: {row:?} in {view:?}"
        );
        assert!(
            row.top() >= page.top() && row.bottom() <= page.bottom(),
            "row {i} out of view: {row:?} in {page:?}"
        );
    }
    // Scrolled away from by the wheel, it does not pull the list back.
    let offset = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let pane = shell.read(cx).chat_pane().read(cx);
            pane.empty.as_ref().unwrap().list_scroll.offset().y
        })
    };
    let at = offset(cx);
    let view = bounds(cx, "Past conversations-view");
    cx.simulate_event(ScrollWheelEvent {
        position: view.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(400.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
    let scrolled = offset(cx);
    assert!(scrolled > at, "the wheel moves the list");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(offset(cx), scrolled);
}

/// The zooms and the widths the rows are drawn at.
const DRAWN: &[(&str, usize, &[Pixels])] = &[
    ("100", 0, &[NARROWEST, WIDE]),
    ("150", TO_150, &[NARROWEST, WIDE]),
];

fn rows_hold(
    name: &str,
    seed: u64,
    n: usize,
    drawn: &[(&str, usize, &[Pixels])],
    cx: &mut TestAppContext,
) {
    let shown = n.min(HOME_ROWS);
    for &(zoom, steps, widths) in drawn {
        for title in [long(), unbroken()] {
            // A fresh page of short titles and one of long, at the same zoom.
            let mut short_cx = TestAppContext::single();
            let (short_shell, short) = page(
                &format!("{name}-s{zoom}"),
                seed,
                &titled(n, SHORT),
                &mut short_cx,
            );
            zoom_pane(&short_shell, steps, short);
            let (shell, cx) = page(&format!("{name}-l{zoom}"), seed + 1, &titled(n, &title), cx);
            zoom_pane(&shell, steps, cx);
            for &w in widths {
                width(short, w);
                width(cx, w);
                let want = rows(shown, short);
                let got = rows(shown, cx);
                let page = bounds(cx, "project-page");
                for (i, ((row, more), (short_row, short_more))) in got.iter().zip(&want).enumerate()
                {
                    assert!(
                        same(row.size.height, short_row.size.height),
                        "row {i} at {w:?}, {zoom}%: {row:?} against a short title's {short_row:?}"
                    );
                    assert!(
                        same(more.size.width, short_more.size.width),
                        "row {i}'s trailing slot at {w:?}, {zoom}% gave way to its title"
                    );
                    assert_inside(
                        *more,
                        *row,
                        &format!(
                            "a row's trailing slot at {w:?}, {zoom}% (a short title's: {short_more:?} in {short_row:?})"
                        ),
                    );
                    assert_eq!(
                        row.left().max(page.left()),
                        row.left(),
                        "row {i} starts outside the page"
                    );
                    assert!(
                        row.right() <= page.right(),
                        "row {i} runs past the page: {row:?} {page:?}"
                    );
                }
                assert_one_height(
                    &got.iter().map(|(row, _)| *row).collect::<Vec<_>>(),
                    "the rows",
                );
            }
            short_cx.quit();
        }
    }
}

/// A title of a few words: longer than a short one, shorter than a wide row.
fn medium() -> String {
    "word ".repeat(8).trim_end().to_string()
}

/// The widths a row is drawn at, narrowest last.
const ROW_WIDTHS: [Pixels; 4] = [WIDE, px(1100.), px(900.), NARROWEST];

/// Each zoom the page is drawn at, its titles short, medium, long and
/// unbroken, each with and without what it continued, on a page of its own:
/// `check` is given the zoom's factor, the title, whether it continued
/// another and its page.
fn each_page(name: &str, seed: u64, check: impl Fn(&str, f32, &str, bool, &mut VisualTestContext)) {
    let mut seed = seed;
    for &(zoom, steps, _) in DRAWN {
        let factor = zoom.parse::<f32>().unwrap() / 100.;
        for title in [SHORT.to_string(), medium(), long(), unbroken()] {
            for continued in [None, Some(medium())] {
                seed += 1;
                let mut app = TestAppContext::single();
                let (shell, cx) = page_with(
                    &format!("{name}-{seed}"),
                    seed,
                    std::slice::from_ref(&title),
                    continued.as_deref(),
                    &mut app,
                );
                zoom_pane(&shell, steps, cx);
                check(zoom, factor, &title, continued.is_some(), cx);
                app.quit();
            }
        }
    }
}

/// How wide `text` draws at `size` in the theme's font.
fn drawn(text: &str, size: Pixels, cx: &mut VisualTestContext) -> Pixels {
    cx.update(|window, cx| {
        let mut style = window.text_style();
        style.font_family = onehand_ui::Paint::palette(cx).font_family.clone();
        window
            .text_system()
            .shape_line(
                text.to_string().into(),
                size,
                &[style.to_run(text.len())],
                None,
            )
            .width
    })
}

/// A past conversation's row under strain: one line high at every width and
/// zoom, its facts whole at its end or gone whole, its name cut before them
/// and never under its least, its `⋯` inside it.
#[gpui::test]
fn a_rows_facts_stand_whole_beside_its_cut_name(_: &mut TestAppContext) {
    each_page(
        "strain-home-facts",
        913_100,
        |zoom, factor, title, _, cx| {
            let rem = cx.update(|window, _| window.rem_size() * factor);
            let line = onehand_ui::tokens::ROW_H.to_pixels(rem);
            // The name's least, the row's own: a short one's whole width.
            let least = rems(5.).to_pixels(rem).min(drawn(
                title,
                crate::tokens::CHROME_TEXT.to_pixels(rem),
                cx,
            ));
            width(cx, WIDE);
            let whole = bounds(cx, "home-row-0-facts").size.width;
            for w in ROW_WIDTHS {
                width(cx, w);
                let (row, named) = (bounds(cx, "home-row-0"), bounds(cx, "home-row-0-title"));
                assert!(
                    same(row.size.height, line),
                    "a row stands {:?} high, not one line's {line:?}, at {w:?}, {zoom}%",
                    row.size.height
                );
                assert_inside(named, row, &format!("the row's name at {w:?}, {zoom}%"));
                if let Some(facts) = cx.debug_bounds("home-row-0-facts") {
                    assert!(
                        same(facts.size.width, whole),
                        "a row's facts are drawn at {facts:?}, narrower than their words' {whole:?}, at {w:?}, {zoom}%"
                    );
                    assert!(
                        facts.left() + SLACK >= named.right(),
                        "the facts run over the name at {w:?}, {zoom}%"
                    );
                    assert_inside(facts, row, &format!("the row's facts at {w:?}, {zoom}%"));
                }
                assert!(
                    named.size.width + SLACK >= least,
                    "the name is down to {named:?} under its least {least:?} at {w:?}, {zoom}%"
                );
                if let Some(more) = cx.debug_bounds("home-row-0-slot") {
                    assert_inside(more, row, &format!("the row's ⋯ at {w:?}, {zoom}%"));
                }
            }
        },
    );
}

#[gpui::test]
fn the_heads_place_stays_on_one_line_beside_its_actions(_: &mut TestAppContext) {
    for (seed, &(zoom, steps, _)) in (913_080..).zip(DRAWN) {
        let mut app = TestAppContext::single();
        let (shell, cx) = page(&format!("strain-home-head-{zoom}"), seed, &[], &mut app);
        zoom_pane(&shell, steps, cx);
        width(cx, WIDE);
        let line = bounds(cx, "project-page-path").size.height;
        width(cx, NARROWEST);
        let (path, head, actions) = (
            bounds(cx, "project-page-path"),
            bounds(cx, "page-head"),
            bounds(cx, "page-head-actions"),
        );
        assert!(
            same(path.size.height, line),
            "the path breaks onto a second line at {zoom}%: {path:?}"
        );
        assert_inside(path, head, "the head's path");
        assert!(
            path.right() <= actions.left() + SLACK,
            "the path runs under the head's actions at {zoom}%: {path:?} {actions:?}"
        );
        app.quit();
    }
}

/// The board's link ends the head's line of facts after a long branch, clear
/// of the head's actions at every width, and is cut where the line runs short.
#[gpui::test]
fn the_board_link_stands_in_the_heads_line(_: &mut TestAppContext) {
    for (seed, &(zoom, steps, _)) in (913_120..).zip(DRAWN) {
        let mut app = TestAppContext::single();
        let (shell, cx) = page(&format!("strain-home-board-{zoom}"), seed, &[], &mut app);
        zoom_pane(&shell, steps, cx);
        let id = ProjectId::mint(seed);
        cx.update(|window, cx| {
            use gpui::BorrowAppContext as _;
            let todo: Vec<u64> = (1..=12).collect();
            let board = onehand_core::board::Board::made("builtin:branch".into(), 2, &todo, 0);
            cx.update_global::<crate::state::Shared, _>(|shared, _| {
                shared.boards.set_board(&id, Some(board))
            });
            window.refresh();
        });
        say_git(&shell, "a-long-branch-name-".repeat(8), cx);
        width(cx, WIDE);
        let whole = bounds(cx, "project-page-board").size.width;
        for w in [WIDE, NARROWEST] {
            width(cx, w);
            let git = bounds(cx, "project-page-git");
            let (link, path, head, actions) = (
                bounds(cx, "project-page-board"),
                bounds(cx, "project-page-path"),
                bounds(cx, "page-head"),
                bounds(cx, "page-head-actions"),
            );
            assert_inside(link, head, &format!("the board's link at {w:?}, {zoom}%"));
            assert!(link.size.width > px(0.), "{link:?} at {w:?}, {zoom}%");
            assert!(
                link.right() <= actions.left() + SLACK
                    && path.right() <= git.left() + SLACK
                    && git.right() <= link.left() + SLACK,
                "{path:?} {git:?} {link:?} {actions:?} at {w:?}, {zoom}%"
            );
        }
        let cut = bounds(cx, "project-page-board").size.width;
        assert!(cut < whole, "{cut:?} of {whole:?} at {zoom}%");
        app.quit();
    }
}

#[gpui::test]
fn the_composers_controls_stay_inside_their_boxes(_: &mut TestAppContext) {
    for (seed, &(zoom, steps, _)) in (913_090..).zip(DRAWN) {
        let mut app = TestAppContext::single();
        let (shell, cx) = page(&format!("strain-home-composer-{zoom}"), seed, &[], &mut app);
        zoom_pane(&shell, steps, cx);
        width(cx, NARROWEST);
        width(cx, WIDE);
        // Drawn in a wide pane, or this fails here.
        bounds(cx, "page-agent-default");
        width(cx, NARROWEST);
        let (card, column, send) = (
            bounds(cx, "page-card"),
            bounds(cx, "project-page-column"),
            bounds(cx, "page-send"),
        );
        // The agent's default line is left out whole once it does not fit
        // beside the agent's name, and the row keeps its height.
        let line = bounds(cx, "page-agent-row");
        let agent = bounds(cx, "page-agent");
        assert!(
            same(line.size.height, agent.size.height),
            "the agent's row grows to {line:?} beside its picker's {agent:?} at {zoom}%"
        );
        let words = cx.debug_bounds("page-agent-default");
        let parts = std::iter::once(("page-agent", agent))
            .chain(words.map(|at| ("page-agent-default", at)));
        for (part, at) in parts {
            assert!(
                at.right() <= line.right() + SLACK,
                "{part} is cut at {zoom}%: {at:?} in {line:?}"
            );
            assert_inside(at, card, &format!("{part} at {zoom}%"));
            assert!(
                at.right() <= send.left() + SLACK,
                "{part} runs under Send at {zoom}%: {at:?} {send:?}"
            );
        }
        for part in ["page-start-in", "page-plan", "page-permissions"] {
            assert_inside(bounds(cx, part), column, &format!("{part} at {zoom}%"));
        }
        assert!(
            same(
                bounds(cx, "page-plan").top(),
                bounds(cx, "page-permissions").top()
            ),
            "Plan leaves the strip's line at {zoom}%"
        );
        // With no branch field the strip keeps one line.
        assert!(
            same(
                bounds(cx, "page-start-in").top(),
                bounds(cx, "page-permissions").top()
            ),
            "the strip breaks onto a second line at {zoom}%"
        );
        // A new worktree's branch field beside them, or under them when the
        // strip is short of room: it keeps its width, or the column's
        // whole, and squeezes neither chip.
        let pane = cx.update(|_, cx| shell.read(cx).chat_pane().clone());
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.set_page_start(crate::chat::pane::StartIn::NewWorktree, None, window, cx);
                let long = onehand_core::base::Base {
                    remote: Some("origin".into()),
                    branch: unbroken(),
                };
                pane.set_page_base(onehand_core::base::StartFrom::Branch(long), window, cx);
            })
        });
        cx.run_until_parked();
        width(cx, WIDE);
        let wide =
            ["page-branch", "page-start-in", "page-permissions"].map(|part| bounds(cx, part));
        width(cx, NARROWEST);
        let column = bounds(cx, "project-page-column");
        let field = bounds(cx, "page-branch");
        assert_inside(field, column, &format!("the branch field at {zoom}%"));
        assert!(
            field.size.width + SLACK >= wide[0].size.width.min(column.size.width),
            "the branch field is down to {field:?} at {zoom}%"
        );
        assert_inside(
            bounds(cx, "base-picker"),
            column,
            &format!("a long From at {zoom}%"),
        );
        let chip = bounds(cx, "page-permissions");
        assert!(
            same(chip.right(), column.right()),
            "the Permissions chip leaves the strip's end at {zoom}%: {chip:?} in {column:?}"
        );
        for (part, wide) in ["page-start-in", "page-permissions"]
            .into_iter()
            .zip(&wide[1..])
        {
            let at = bounds(cx, part);
            assert_inside(
                at,
                column,
                &format!("{part} beside the branch field at {zoom}%"),
            );
            assert!(
                same(at.size.width, wide.size.width),
                "{part} is squeezed to {at:?} beside the branch field at {zoom}%"
            );
        }
        app.quit();
    }
}

/// What the agent offers gives way the least needed first: each chip whole,
/// the model down to its mark, and the agent's name cut last.
#[gpui::test]
fn the_composers_chips_go_one_by_one_and_none_is_cut(_: &mut TestAppContext) {
    let choice = |value: &str| onehand_core::acp::ConfigChoice {
        value: value.into(),
        name: value.into(),
        description: None,
    };
    let option = |id: &str, values: [&str; 2]| onehand_core::acp::ConfigOption {
        id: id.into(),
        name: id.into(),
        category: None,
        current: Some(values[0].into()),
        choices: values.map(choice).to_vec(),
    };
    // Offered in an order of the agent's own.
    let facts = onehand_core::config::AgentFacts {
        options: vec![
            option("fast", ["off", "on"]),
            option("effort", ["Default", "High"]),
            option("model", ["Opus 4.8 with a context of 1M", "Sonnet 5.6"]),
        ],
        ..Default::default()
    };
    const CHIPS: [&str; 4] = [
        "page-group-model",
        "page-group-effort",
        "page-fast",
        "page-group-model-mark",
    ];
    for (seed, &(zoom, steps, _)) in (913_190..).zip(DRAWN) {
        let mut app = TestAppContext::single();
        let (shell, cx) = page(&format!("strain-home-chips-{zoom}"), seed, &[], &mut app);
        let facts = facts.clone();
        cx.update(|_, cx| {
            gpui::BorrowAppContext::update_global::<crate::state::Shared, _>(cx, |shared, _| {
                let _ = shared.settings.saw_facts("nowhere".into(), facts);
            })
        });
        zoom_pane(&shell, steps, cx);
        width(cx, WIDE);
        let whole = CHIPS.map(|chip| cx.debug_bounds(chip).map(|at| at.size.width));
        assert!(
            whole[..3].iter().all(Option::is_some) && whole[3].is_none(),
            "{whole:?} in a wide pane at {zoom}%"
        );
        let agent = bounds(cx, "page-agent").size.width;
        let mut stood = 3;
        for w in (720..1500).rev().step_by(20) {
            width(cx, px(w as f32));
            let send = bounds(cx, "page-send");
            let drawn = CHIPS.map(|chip| cx.debug_bounds(chip));
            for (chip, (at, whole)) in CHIPS.iter().zip(drawn.iter().zip(&whole)) {
                let Some(at) = at else { continue };
                assert!(
                    whole.is_none_or(|whole| same(at.size.width, whole)),
                    "{chip} is cut to {at:?} at {w}, {zoom}%"
                );
                assert!(at.right() <= send.left() + SLACK, "{chip} at {w}, {zoom}%");
            }
            let stand = drawn[..3].iter().take_while(|at| at.is_some()).count();
            assert!(
                drawn[..3].iter().flatten().count() == stand && stand <= stood,
                "{drawn:?} at {w}, {zoom}%"
            );
            assert_eq!(drawn[3].is_some(), stand == 0, "the mark at {w}, {zoom}%");
            assert!(
                same(bounds(cx, "page-agent").size.width, agent),
                "the agent is cut at {w}, {zoom}%"
            );
            stood = stand;
        }
        assert!(
            stood < 3,
            "every chip still fits at {zoom}%: no strain here"
        );
        if steps != TO_150 {
            app.quit();
            continue;
        }
        // Down to the mark, its menu still offers all the rest: the last row
        // is the fast switch's other side.
        assert_eq!(stood, 0, "the model's words still fit at {zoom}%");
        let mark = bounds(cx, "page-group-model-mark").center();
        cx.simulate_click(mark, Modifiers::none());
        cx.run_until_parked();
        // Off the menu, which may stand over its mark in a short window.
        cx.simulate_mouse_move(gpui::point(px(1.), px(1.)), None, Modifiers::none());
        cx.simulate_keystrokes("up enter");
        let picks = cx.update(|_, cx| {
            let pane = shell.read(cx).chat_pane().read(cx);
            pane.page_picks(&pane.page_root().expect("a page"))
        });
        assert_eq!(picks, [("fast".to_string(), "on".to_string())]);
        app.quit();
    }
}

#[gpui::test]
fn one_history_row_keeps_its_height_and_its_trailing_slot(cx: &mut TestAppContext) {
    rows_hold("strain-home-one", 913_010, 1, DRAWN, cx);
}

#[gpui::test]
fn every_history_row_keeps_its_height_and_its_trailing_slot(cx: &mut TestAppContext) {
    rows_hold("strain-home-full", 913_020, HOME_ROWS + 1, DRAWN, cx);
}

/// Scroll the page's box to its end, from a point inside it.
fn scroll_to_end(cx: &mut VisualTestContext) {
    let page = bounds(cx, "project-page");
    cx.simulate_event(ScrollWheelEvent {
        position: page.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-100_000.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
    });
    cx.run_until_parked();
}

/// A page taller than its window: past the cap, titled long, in a short window.
fn overfull<'a>(name: &str, seed: u64, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    let (_, cx) = page(name, seed, &titled(HOME_ROWS + 1, &long()), cx);
    cx.simulate_resize(size(NARROWEST, crate::shell::rig::strain::SHORT_WINDOW_H));
    cx.run_until_parked();
    let (page, column) = (
        bounds(cx, "project-page"),
        bounds(cx, "project-page-column"),
    );
    assert!(
        column.bottom() > page.bottom(),
        "the page fits its window, so nothing here scrolls: {column:?} in {page:?}"
    );
    cx
}

#[gpui::test]
fn the_last_row_stands_off_the_end_of_its_box(cx: &mut TestAppContext) {
    let cx = overfull("strain-home-end", 913_030, cx);
    let (page, column) = (
        bounds(cx, "project-page"),
        bounds(cx, "project-page-column"),
    );
    let top = column.top() - page.top();
    scroll_to_end(cx);
    let (page, column) = (
        bounds(cx, "project-page"),
        bounds(cx, "project-page-column"),
    );
    let bottom = page.bottom() - column.bottom();
    assert!(
        bottom > Pixels::ZERO && same(bottom, top),
        "scrolled to its end, the page's last part stands {bottom:?} off the box's end, against {top:?} at its top"
    );
}

#[gpui::test]
fn rows_in_a_scrolling_box_keep_a_lane_beside_its_scrollbar(cx: &mut TestAppContext) {
    let cx = overfull("strain-home-lane", 913_040, cx);
    let page = bounds(cx, "project-page");
    let view = bounds(cx, "Past conversations-view");
    for (i, (row, _)) in rows(HOME_ROWS, cx).into_iter().enumerate() {
        assert!(
            row.right() + onehand_ui::tokens::SCROLLBAR_W <= page.right()
                && row.right() + onehand_ui::tokens::SCROLLBAR_W <= view.right(),
            "row {i} runs under the scrollbar: {row:?} in {page:?}"
        );
    }
}

#[test]
fn the_board_link_says_only_what_there_is() {
    use super::board_label;
    assert_eq!(board_label(0, 0, 0), "Board");
    assert_eq!(board_label(0, 2, 0), "Board · 2 to do");
    assert_eq!(
        board_label(1, 2, 3),
        "Board · 1 running · 2 to do · 3 waiting for you"
    );
}

/// The page's *Permissions* menu grows with the zoom, and stops at the
/// window's edge where the window is narrow.
#[gpui::test]
fn the_permissions_menu_stays_inside_the_window(cx: &mut TestAppContext) {
    let (shell, cx) = page("strain-home-levels", 913_091, &[], cx);
    let mut widest = px(0.);
    for steps in [0, TO_150, zoom_steps(crate::zoom::MAX) - TO_150] {
        zoom_pane(&shell, steps, cx);
        for room in [NARROWEST, WIDE] {
            width(cx, room);
            let chip = bounds(cx, "page-permissions");
            cx.simulate_click(chip.center(), Modifiers::default());
            cx.run_until_parked();
            let row = bounds(cx, "menu-row");
            assert!(
                row.left() >= px(0.) && row.right() <= room,
                "{row:?} leaves a window {room:?} wide"
            );
            if room == WIDE {
                assert!(row.size.width > widest, "{row:?} does not follow the zoom");
                widest = row.size.width;
            }
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
        }
    }
}
