//! Waiting that ends at once never shows: a waiting line appears only once
//! its work has run [`SHOW_AFTER`], and once shown it stays
//! [`SHOW_AT_LEAST`], so a quick answer never flashes it.
//!
//! The work's start is not kept by whoever started it: most places know
//! only whether they are waiting this frame. So the start is noted here, the
//! first frame a place is drawn waiting, under the key the caller names it
//! by, and a redraw is asked for at the moment the answer changes, since
//! nothing else would draw the frame the line is due in.

use gpui::{
    AnyElement, App, ElementId, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    div,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long work runs before its waiting shows.
const SHOW_AFTER: Duration = Duration::from_millis(200);

/// How long waiting stays once it has shown, its work done or not.
const SHOW_AT_LEAST: Duration = Duration::from_millis(400);

/// A place found idle this soon after another drew the same key busy is
/// drawn in that frame: it leaves the other's wait be, since one of the two
/// still waits. Only that order: an idle place drawn first in the frame ends
/// the wait, so places that can be drawn together take keys of their own.
const SAME_FRAME: Duration = Duration::from_millis(2);

/// A place not drawn for this long before its waiting showed starts its next
/// wait afresh: it left the screen, since the redraw asked for when its line
/// was due would have drawn it, and a start noted before that is not this
/// wait's. One that showed is kept however long no frame is drawn: a line
/// that does not move draws none.
const FORGOTTEN_AFTER: Duration = Duration::from_secs(1);

/// One place's wait.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Wait {
    /// When the place was first drawn waiting.
    started: Instant,
    /// When its waiting first showed.
    shown: Option<Instant>,
    /// When the place was last drawn.
    seen: Instant,
    /// The redraw already asked for, so a frame drawn meanwhile asks no other.
    asked: Option<Instant>,
}

/// Whether a place shows its waiting at `now`, the wait it keeps after, and
/// when the answer next changes, for a redraw then.
fn step(wait: Option<Wait>, busy: bool, now: Instant) -> (bool, Option<Wait>, Option<Instant>) {
    let wait = wait.filter(|w| w.shown.is_some() || now.duration_since(w.seen) < FORGOTTEN_AFTER);
    match (busy, wait) {
        (true, wait) => {
            let mut wait = wait.unwrap_or(Wait {
                started: now,
                shown: None,
                seen: now,
                asked: None,
            });
            wait.seen = now;
            if wait.shown.is_none() && now.duration_since(wait.started) >= SHOW_AFTER {
                wait.shown = Some(now);
            }
            let due = wait.shown.is_none().then(|| wait.started + SHOW_AFTER);
            let wake = ask(&mut wait, due);
            (wait.shown.is_some(), Some(wait), wake)
        }
        (false, Some(mut wait)) => match wait.shown {
            Some(at) if now.duration_since(at) < SHOW_AT_LEAST => {
                wait.seen = now;
                let wake = ask(&mut wait, Some(at + SHOW_AT_LEAST));
                (true, Some(wait), wake)
            }
            None if now.duration_since(wait.seen) < SAME_FRAME => (false, Some(wait), None),
            _ => (false, None, None),
        },
        (false, None) => (false, None, None),
    }
}

/// The redraw to ask for at `due`, unless it is the one already asked for.
fn ask(wait: &mut Wait, due: Option<Instant>) -> Option<Instant> {
    let wake = due.filter(|due| wait.asked != Some(*due));
    if wake.is_some() {
        wait.asked = wake;
    }
    wake
}

thread_local! {
    /// Every place's wait, by its key. The UI is drawn on one thread.
    static WAITS: RefCell<HashMap<ElementId, Wait>> = RefCell::new(HashMap::new());
}

/// Whether the place named `key` shows its waiting this frame, `busy` saying
/// whether its work runs. Ask every frame the place is drawn, busy or not:
/// that is how a wait that ended is known to have ended.
///
/// `key` names one place, unique among those on screen together and across
/// windows: a view's place carries the view's entity id in it.
pub fn waiting(key: impl Into<ElementId>, busy: bool, cx: &App) -> bool {
    let key = key.into();
    let now = Instant::now();
    let (shows, wake) = WAITS.with(|waits| {
        let mut waits = waits.borrow_mut();
        let (shows, wait, wake) = step(waits.get(&key).copied(), busy, now);
        match wait {
            Some(wait) => waits.insert(key, wait),
            None => waits.remove(&key),
        };
        (shows, wake)
    });
    if let Some(at) = wake {
        redraw_at(at, cx);
    }
    shows
}

/// What a place that reads before its content can show draws this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// Its content, or nothing: no waiting shows.
    Done,
    /// Its waiting line held unseen: the work runs, but not long enough yet
    /// to say so. The line keeps its place, so the view does not move when
    /// it shows; the content waits.
    Due,
    /// Its waiting line, in place of the content, which may have come but
    /// waits for the line's least to be up.
    Shows,
}

/// [`waiting`] for a place whose waiting is a line in place of its content.
pub fn line(key: impl Into<ElementId>, busy: bool, cx: &App) -> Line {
    match (waiting(key, busy, cx), busy) {
        (true, _) => Line::Shows,
        (false, true) => Line::Due,
        (false, false) => Line::Done,
    }
}

/// The waiting line a place draws in place of its content this frame, if
/// any: `line` while it shows, `line` held unseen in its place while it is
/// due, and `None` when the content draws as it would.
pub fn hold(
    key: impl Into<ElementId>,
    busy: bool,
    cx: &App,
    line: impl FnOnce() -> AnyElement,
) -> Option<AnyElement> {
    match self::line(key, busy, cx) {
        Line::Shows => Some(line()),
        Line::Due => Some(div().invisible().child(line()).into_any_element()),
        Line::Done => None,
    }
}

/// What a place whose waiting is a line of its own words draws this frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// Its content, or nothing: no waiting shows.
    Done,
    /// Its waiting held unseen in its place: the work runs, but not long
    /// enough yet to say so.
    Due,
    /// Its waiting line, with these words: the ones the work says now, or,
    /// once it is over and the line stands its least, the last it said.
    Shows(SharedString),
}

/// What a place says and keeps, from the words it kept, the words its work
/// says now (none once it is over) and how its line stands.
fn said_step(
    kept: Option<SharedString>,
    words: Option<SharedString>,
    line: Line,
) -> (Said, Option<SharedString>) {
    let words = words.or(kept);
    match line {
        Line::Done => (Said::Done, None),
        Line::Due => (Said::Due, words),
        Line::Shows => (Said::Shows(words.clone().unwrap_or_default()), words),
    }
}

thread_local! {
    /// The words each place last said it waits on, by its key, so a line
    /// standing its least past its wait still says them.
    static WORDS: RefCell<HashMap<ElementId, SharedString>> = RefCell::new(HashMap::new());
}

/// [`line`] for a place whose waiting line says what it waits on, in words
/// that may change while it waits: `words` while the work runs, `None` once
/// it is over. A line that showed stands its least with its last words, so
/// the place need not keep them.
pub fn said(key: impl Into<ElementId>, words: Option<SharedString>, cx: &App) -> Said {
    let key = key.into();
    let line = line(key.clone(), words.is_some(), cx);
    WORDS.with(|kept| {
        let mut kept = kept.borrow_mut();
        let (said, keep) = said_step(kept.remove(&key), words, line);
        if let Some(words) = keep {
            kept.insert(key, words);
        }
        said
    })
}

/// Draws every window again at `at`, when a place's waiting changes with
/// nothing else to draw the frame.
fn redraw_at(at: Instant, cx: &App) {
    let wait = at.saturating_duration_since(Instant::now());
    cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

#[cfg(test)]
mod tests;
