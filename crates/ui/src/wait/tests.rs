use super::*;

/// Steps one place through `frames`, each `(ms from the start, busy)`, and
/// says whether it showed at each.
fn run(frames: &[(u64, bool)]) -> Vec<bool> {
    let start = Instant::now();
    let mut wait = None;
    frames
        .iter()
        .map(|&(ms, busy)| {
            let (shows, next, _) = step(wait, busy, start + Duration::from_millis(ms));
            wait = next;
            shows
        })
        .collect()
}

#[test]
fn work_that_ends_at_once_never_shows() {
    assert_eq!(
        run(&[(0, true), (150, true), (190, false)]),
        [false, false, false]
    );
}

#[test]
fn work_that_runs_shows_once_its_time_is_up() {
    assert_eq!(
        run(&[(0, true), (199, true), (200, true)]),
        [false, false, true]
    );
}

#[test]
fn once_shown_it_stays_its_least_then_goes() {
    assert_eq!(
        run(&[
            (0, true),
            (200, true),
            (250, false),
            (599, false),
            (600, false)
        ]),
        [false, true, true, true, false]
    );
}

#[test]
fn a_place_gone_from_the_screen_starts_afresh() {
    // Busy, then not drawn for longer than a place is remembered: its next
    // wait waits its own time again.
    assert_eq!(run(&[(0, true), (5000, true)]), [false, false]);
}

#[test]
fn a_redraw_is_asked_for_once_per_change() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let (_, wait, wake) = step(None, true, at(0));
    assert_eq!(wake, Some(at(200)), "the line is due");
    let (_, wait, wake) = step(wait, true, at(50));
    assert_eq!(wake, None, "already asked");
    let (_, wait, _) = step(wait, true, at(200));
    let (_, _, wake) = step(wait, false, at(210));
    assert_eq!(wake, Some(at(600)), "the line's least is up");
}

#[test]
fn a_shown_line_stays_though_no_frame_was_drawn_for_long() {
    // A still line draws no frames; a redraw seconds later, the work still
    // running, keeps it rather than hiding it to wait again.
    assert_eq!(
        run(&[(0, true), (200, true), (5000, true)]),
        [false, true, true]
    );
}

#[test]
fn work_done_then_started_again_waits_afresh() {
    // Quick work that ended is forgotten, so the next waits its own time.
    assert_eq!(
        run(&[
            (0, true),
            (100, false),
            (150, true),
            (300, true),
            (350, true)
        ]),
        [false, false, false, false, true]
    );
}

#[test]
fn one_place_idle_beside_another_waiting_leaves_its_wait_be() {
    // Two places under one key, drawn in one frame: the idle one does not
    // start the waiting one's time again.
    let start = Instant::now();
    let at = |us: u64| start + Duration::from_micros(us);
    let (_, wait, _) = step(None, true, at(0));
    let (shows, wait, _) = step(wait, false, at(100));
    assert!(!shows, "the idle place draws its content");
    let (shows, _, _) = step(wait, true, at(200_000));
    assert!(shows, "the waiting place shows on time");
}

#[test]
fn a_line_kept_past_its_wait_says_its_last_words() {
    let words = |w: &str| Some(SharedString::from(w.to_string()));
    // Waiting, not yet shown: nothing said, the words kept.
    assert_eq!(
        said_step(None, words("Opening…"), Line::Due),
        (Said::Due, words("Opening…"))
    );
    // Shown with new words: the new ones.
    assert_eq!(
        said_step(words("Opening…"), words("Connecting…"), Line::Shows),
        (Said::Shows("Connecting…".into()), words("Connecting…"))
    );
    // The wait over but the line standing its least: the last words.
    assert_eq!(
        said_step(words("Connecting…"), None, Line::Shows),
        (Said::Shows("Connecting…".into()), words("Connecting…"))
    );
    // Done: nothing said, nothing kept.
    assert_eq!(
        said_step(words("Connecting…"), None, Line::Done),
        (Said::Done, None)
    );
}
