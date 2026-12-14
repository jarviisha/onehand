use super::shells::{SHELL_LIST_CAP, drawn_row, lists_shells, shell_rows, shown_rows};
use super::{busy_changed, place_of, selection_after};

/// Closing a tab ahead of the selected one must move the selection back by
/// one, not leave the index where it was.
///
/// This is the case clamping got wrong and nothing caught: three shells with
/// the middle one on screen, close the first, and an index of 1 now names
/// the *third* — so the panel silently swapped to the one shell the user had
/// neither been reading nor asked to close.
#[test]
fn selection_follows_its_own_tab() {
    assert_eq!(
        selection_after(1, &[0], 2),
        0,
        "closing ahead pulls it back"
    );
    assert_eq!(
        selection_after(1, &[2], 2),
        1,
        "closing behind moves nothing"
    );
    assert_eq!(
        selection_after(2, &[0, 1], 1),
        0,
        "two ahead, two steps back"
    );
}

/// The selected tab going itself falls to whatever took its place, and to
/// the last tab when it was the last.
#[test]
fn closing_the_selected_tab_falls_to_a_neighbour() {
    assert_eq!(
        selection_after(1, &[1], 2),
        1,
        "the tab that shifted up into it"
    );
    assert_eq!(
        selection_after(2, &[2], 2),
        1,
        "nothing after it, so the one before"
    );
    assert_eq!(
        selection_after(0, &[0], 0),
        0,
        "the last tab leaves nothing to select"
    );
}

/// A sweep is the same rule: what matters is how many went *ahead* of the
/// selection, not how many went.
#[test]
fn a_sweep_counts_only_what_was_ahead() {
    assert_eq!(selection_after(3, &[0, 4], 3), 2);
    assert_eq!(selection_after(3, &[4, 5], 4), 3);
}

/// A closing question answered after the strip changed finds the shell
/// it asked about, or nothing at all, and the selection stays on the shell
/// it was on either way.
#[test]
fn an_answer_finds_its_tab_by_id_or_nothing() {
    // Three shells with ids 1, 2 and 3, the third selected; the question
    // is about the second.
    let (mut ids, mut active) = (vec![1, 2, 3], 2);
    // The first exits while the question is open.
    ids.remove(0);
    active = selection_after(active, &[0], ids.len());
    assert_eq!((ids[active], place_of(&ids, 2)), (3, Some(0)));
    // The answer closes the second, and the third stays selected.
    let at = place_of(&ids, 2).unwrap();
    ids.remove(at);
    active = selection_after(active, &[at], ids.len());
    assert_eq!(ids[active], 3);
    // A tab already gone answers nothing, so nothing else closes.
    assert_eq!(place_of(&ids, 2), None);
}

mod on_host {
    use super::super::TerminalPanel;
    use gpui::{Entity, TestAppContext};
    use onehand_core::host::client::{HostConn, Recorded};
    use onehand_core::host::wire::{Call, HostTerm};
    use onehand_core::workspace::HostName;
    use std::path::PathBuf;

    const TERM: HostTerm = HostTerm(7);

    /// A dock in a window, on a host project holding one tab for [`TERM`],
    /// read and written over a connection that writes down what it is told.
    ///
    /// The grid reads its stream on a thread of its own, and a wake from it
    /// is activity the test executor refuses unless parking is allowed.
    fn dock(cx: &mut TestAppContext) -> (Entity<TerminalPanel>, gpui::AnyWindowHandle, Recorded) {
        cx.executor().allow_parking();
        cx.update(onehand_ui::init);
        let panel = cx.update(TerminalPanel::new);
        let window = onehand_ui::add_root_window(cx, {
            let panel = panel.clone();
            |_window, _cx| panel
        });
        let (conn, recorded) = HostConn::recording("vps");
        panel.update(cx, |panel, cx| {
            let home = (Some(HostName("vps".into())), PathBuf::from("/srv/app"));
            panel.root = Some(home.clone());
            panel.add_host_tab(home, conn, TERM, cx);
        });
        (panel, window, recorded)
    }

    /// Let the tab go, then the connection, so the reader's end wakes nothing.
    fn let_go(panel: &Entity<TerminalPanel>, recorded: Recorded, cx: &mut TestAppContext) {
        panel.update(cx, |panel, cx| {
            panel.forget_root(&PathBuf::from("/srv/app"), Some(HostName("vps".into())), cx)
        });
        cx.run_until_parked();
        drop(recorded);
    }

    fn closes(calls: &[Call]) -> Vec<HostTerm> {
        calls
            .iter()
            .filter_map(|call| match call {
                Call::TermClose { term } => Some(*term),
                Call::Hello { .. }
                | Call::Shutdown
                | Call::List
                | Call::Open { .. }
                | Call::Watch { .. }
                | Call::End { .. }
                | Call::Request { .. }
                | Call::Probe { .. }
                | Call::ReadDir { .. }
                | Call::ReadFile { .. }
                | Call::SaveFile { .. }
                | Call::GitStatus { .. }
                | Call::Home
                | Call::Clone { .. }
                | Call::TermOpen { .. }
                | Call::TermList
                | Call::Bypass { .. }
                | Call::Mirror { .. }
                | Call::MirrorKey { .. }
                | Call::MirrorFiles { .. }
                | Call::MirrorUpdate { .. }
                | Call::TermWatch { .. }
                | Call::TermWrite { .. }
                | Call::TermResize { .. } => None,
            })
            .collect()
    }

    /// A tab whose stream ended (the shell exited, the attach was lost) goes,
    /// and asks the host to end nothing: whatever is still there runs on.
    #[gpui::test]
    fn a_host_tab_that_exits_closes_nothing_on_the_host(cx: &mut TestAppContext) {
        let (panel, _window, recorded) = dock(cx);
        assert!(panel.read_with(cx, |panel, _| panel.has_shell()));
        // Reading what was fired drops the watch's end, which ends the stream.
        let mut fired = recorded.fired();
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(5) {
            cx.run_until_parked();
            if !panel.read_with(cx, |panel, _| panel.has_shell()) {
                break;
            }
            std::thread::yield_now();
        }
        assert!(!panel.read_with(cx, |panel, _| panel.has_shell()));
        fired.extend(recorded.fired());
        assert_eq!(closes(&fired), []);
    }

    /// Closing a tab ends its shell on the host, once.
    #[gpui::test]
    fn closing_a_host_tab_closes_its_terminal(cx: &mut TestAppContext) {
        let (panel, window, recorded) = dock(cx);
        cx.run_until_parked();
        let home = panel.read_with(cx, |panel, _| panel.root.clone().unwrap());
        window
            .update(cx, |_, window, cx| {
                panel.update(cx, |panel, cx| {
                    let id = panel.shells[&home].tabs[0].id;
                    panel.close_tab_id(&home, id, window, cx);
                })
            })
            .unwrap();
        assert!(!panel.read_with(cx, |panel, _| panel.has_shell()));
        cx.run_until_parked();
        assert_eq!(closes(&recorded.fired()), [TERM]);
    }

    /// A shell on a host is no process of this machine's, so removing a
    /// folder here never warns about it.
    #[gpui::test]
    fn host_tabs_are_not_running_processes(cx: &mut TestAppContext) {
        let (panel, _window, recorded) = dock(cx);
        cx.run_until_parked();
        assert!(panel.read_with(cx, |panel, _| panel.has_shell()));
        assert_eq!(panel.read_with(cx, |panel, _| panel.processes()), []);
        let_go(&panel, recorded, cx);
    }
}

/// A listing of a host's terminals becomes tabs for the terminals in the
/// project's folder not already shown, and a shell asked for is started only
/// when there is none at all.
#[test]
fn a_listing_adds_its_folders_terminals_and_opens_one_only_when_none() {
    use super::host::from_listing;
    use onehand_core::host::wire::{HostTerm, TermInfo};
    use std::path::{Path, PathBuf};

    let info = |term, cwd: &str| TermInfo {
        term: HostTerm(term),
        cwd: PathBuf::from(cwd),
    };
    let folder = Path::new("/srv/app");
    let listed = [
        info(1, "/srv/app"),
        info(2, "/srv/other"),
        info(3, "/srv/app"),
    ];
    // Another folder's terminal is not this project's; one already a tab is
    // not added twice; and with some found, none is started.
    assert_eq!(
        from_listing(&listed, folder, &[HostTerm(1)], true),
        (vec![HostTerm(3)], false)
    );
    assert_eq!(
        from_listing(&listed, folder, &[], true),
        (vec![HostTerm(1), HostTerm(3)], false)
    );
    // None in this folder: one is started if it was asked for, else none.
    let elsewhere = [info(2, "/srv/other")];
    assert_eq!(from_listing(&elsewhere, folder, &[], true), (vec![], true));
    assert_eq!(
        from_listing(&elsewhere, folder, &[], false),
        (vec![], false)
    );
    // A tab already open is a shell: none is started beside it.
    assert_eq!(
        from_listing(&elsewhere, folder, &[HostTerm(1)], true),
        (vec![], false)
    );
}

/// A lone shell has nothing to be picked from, so the dock draws no list.
#[test]
fn one_shell_draws_no_list() {
    assert!(!lists_shells(0));
    assert!(!lists_shells(1));
    assert!(lists_shells(2));
}

/// The dot is the shell's, not the selection's: a command running in a shell
/// the user is not looking at is the one the dot is there to tell of.
#[test]
fn a_busy_shell_that_is_not_chosen_keeps_its_dot() {
    let rows = shell_rows(
        &[("zsh".into(), Some(false)), ("zsh".into(), Some(true))],
        0,
    );
    assert_eq!(rows.len(), 2);
    assert!(rows[0].chosen && !rows[0].live);
    assert!(rows[1].live, "the running shell keeps its dot");
    assert!(!rows[1].chosen);
    assert_eq!(rows[1].name.as_ref(), "zsh 2");
    // A lone shell is named by its program alone; one that will not say
    // whether it is busy is not counted as running.
    let lone = shell_rows(&[("zsh".into(), None)], 0);
    assert_eq!(lone[0].name.as_ref(), "zsh");
    assert!(!lone[0].live);
}

/// The watch has to see a second shell start or end a command while the first
/// stays busy: the dock-wide answer does not flip then, and a row's dot would
/// keep whatever it last read.
#[test]
fn a_second_shell_turning_busy_beside_a_busy_one_is_a_change() {
    let before = [(0, true), (1, false)];
    assert!(busy_changed(&before, &[(0, true), (1, true)]));
    assert!(busy_changed(&[(0, true), (1, true)], &before));
    assert!(!busy_changed(&before, &before));
    assert!(
        busy_changed(&before, &[(0, true)]),
        "a shell gone is a change"
    );
}

/// The list draws at most its cap and says how many it left out.
#[test]
fn the_list_stops_at_its_cap_and_counts_the_rest() {
    assert_eq!(shown_rows(3), (3, 0));
    assert_eq!(shown_rows(SHELL_LIST_CAP), (SHELL_LIST_CAP, 0));
    assert_eq!(shown_rows(SHELL_LIST_CAP + 4), (SHELL_LIST_CAP, 4));
}

/// ↓ on the last drawn row stays there: the rows past the cap are in no frame,
/// so a caret on one would take every key with it.
#[test]
fn the_keys_step_only_through_drawn_rows() {
    let count = SHELL_LIST_CAP + 5;
    assert_eq!(drawn_row(Some(0), count), Some(0));
    assert_eq!(
        drawn_row(Some(SHELL_LIST_CAP - 1), count),
        Some(SHELL_LIST_CAP - 1)
    );
    assert_eq!(drawn_row(Some(SHELL_LIST_CAP), count), None);
    assert_eq!(drawn_row(Some(3), 3), None);
    assert_eq!(drawn_row(None, count), None);
}

mod local {
    use super::super::TerminalPanel;
    use gpui::TestAppContext;

    /// A second shell lists both, the chosen one on the open tab's fill: the
    /// list's rows each set their pointer look once (GPUI refuses a second).
    #[gpui::test]
    fn a_second_shell_draws_the_list(cx: &mut TestAppContext) {
        cx.executor().allow_parking();
        cx.update(onehand_ui::init);
        let panel = cx.update(TerminalPanel::new);
        let window = onehand_ui::add_root_window(cx, {
            let panel = panel.clone();
            |_window, _cx| panel
        });
        let root = std::env::temp_dir();
        panel.update(cx, |panel, cx| panel.set_root(root.clone(), None, cx));
        for _ in 0..2 {
            window
                .update(cx, |_, window, cx| {
                    panel.update(cx, |panel, cx| panel.open_shell(window, cx))
                })
                .unwrap();
            cx.run_until_parked();
            window
                .update(cx, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        }
        let tabs = panel.read_with(cx, |panel, _| panel.active_set().map(|set| set.tabs.len()));
        assert_eq!(tabs, Some(2));
        panel.update(cx, |panel, cx| panel.forget_root(&root, None, cx));
        cx.run_until_parked();
    }
}
