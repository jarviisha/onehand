//! The rows a scrolling box draws of a long list: a window of them that moves
//! along as the reader does, so all of the list can be reached and no more
//! than [`DRAWN`] rows ever stand at once.
//!
//! At an end the window cuts stands a control that moves it, and scrolling to
//! within a box's height of that end moves it too. Half the rows are in both
//! windows, so the row at the reader's top edge is still there and keeps its
//! place, whatever the ones put in above it turn out to measure.
//!
//! Of those only the ones about to be seen are built; the rest stand as empty
//! boxes of the height they last had, so a frame costs what is in sight and
//! not what the window holds. A row never drawn is built once to learn its
//! height, and all are again where the box has another width or zoom.
//!
//! **A row is known by its place, never by its count from the start.** Rows
//! come and go in the middle of a list as stretches of it open and close by
//! themselves, and the one being read is held to through all of it, back to
//! where it stood when it returns.

use super::bar;
use crate::button::{Quiet as _, action};
use crate::{Layout as _, Short as _};
use gpui::{
    AnyElement, App, Bounds, Div, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, Rems, ScrollHandle, Size, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, px, rems,
};
use onehand_core::cut::{Cut, Noun};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// The most rows drawn at once.
const DRAWN: usize = 200;
/// How far the window moves at a time: half of it, so half stays.
const STEP: usize = DRAWN / 2;
/// How near an edge counts as at it: measures round apart by a fraction of a
/// pixel, and an offset of `-0` is under one of `0`.
const SLACK: Pixels = px(0.5);
/// The least a row is: what one line of words takes.
const LINE: Rems = rems(1.25);
/// How tall a box of rows may stand that is low now, near enough: a cluster's
/// ceiling.
const GROWS_TO: Rems = rems(25.);
/// How far apart the rows stand.
const ROW_GAP: Rems = rems(0.5);
/// What the list holds, in its controls' words.
const ROWS: Noun = Noun::new("row", "rows");

/// Where a box of rows is scrolled to and which of them it draws, kept by
/// whoever draws it for as long as the box is open: the box itself is dropped
/// whenever it leaves the screen.
#[derive(Clone)]
pub struct RowScroll {
    pub(super) handle: ScrollHandle,
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// Kept at its end as rows arrive.
    follows: bool,
    /// Opened that way.
    followed: bool,
    /// The place of the first row drawn.
    first: usize,
    /// Where the list ended when the reader last had its end in sight; none
    /// before the first frame.
    seen: Option<usize>,
    /// The row the reader left at the top edge; none at the start and while
    /// it follows.
    reading: Option<Reading>,
    /// Where it stood once last laid out: anything else is the reader's doing.
    stood: Point<Pixels>,
    /// What was last laid out.
    laid: Option<Laid>,
    /// The end a press asked for the window to move toward.
    asked: Option<End>,
    /// The bar's thumb is held, or was let go since the last frame. Where a
    /// held thumb stands is the pointer's to say, so a window moved under it
    /// would be at its cut end again with the next pixel.
    thumb: Thumb,
    /// Where the bar last put it.
    barred: Option<Point<Pixels>>,
    /// How tall each row was when it was last built, by its place, the gap
    /// over it left out.
    heights: HashMap<usize, Pixels>,
    /// The box's width and the rem size those heights were read at.
    fit: (Pixels, Pixels),
}

/// An end of the list.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Start,
    Newest,
}

/// Where a key takes what scrolls.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Travel {
    Up,
    Down,
    PageUp,
    PageDown,
    Start,
    End,
}

impl Travel {
    /// How far down it goes in a view `page` tall whose lines are `line`
    /// apart, a line of the last page kept in sight; none to an end.
    pub fn distance(self, page: Pixels, line: Pixels) -> Option<Pixels> {
        let page = (page - line).max(line);
        match self {
            Self::Up => Some(-line),
            Self::Down => Some(line),
            Self::PageUp => Some(-page),
            Self::PageDown => Some(page),
            Self::Start | Self::End => None,
        }
    }

    fn is_down(self) -> bool {
        matches!(self, Self::Down | Self::PageDown | Self::End)
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Thumb {
    #[default]
    Free,
    Held,
    LetGo,
}

/// A row by its place, and how far above the box's top edge its own top
/// stands.
#[derive(Clone, Copy)]
struct Reading {
    place: usize,
    past: Pixels,
}

/// The row a frame holds in place: its count among those drawn, and how far
/// above the box's top edge its own top stands.
#[derive(Clone, Copy)]
struct Hold {
    row: usize,
    past: Pixels,
}

/// A frame's rows, and where they stand among the box's children.
#[derive(Clone, Default)]
struct Laid {
    /// The places of the rows drawn.
    places: Vec<usize>,
    /// Where the list ended.
    end: usize,
    /// Whether rows were left out before these.
    cut_start: bool,
    /// Whether rows were left out after them.
    cut_newest: bool,
    /// The child that put a row in its place, if the frame had one.
    mark: Option<usize>,
    /// Whether the reader's row stood where they left it: not while it is out
    /// of the list, or while too little is left under it.
    held: bool,
    /// Which of the rows were built rather than left standing empty.
    built: Vec<usize>,
    /// The places of the first and last rows in sight, if any was.
    sight: Option<(usize, usize)>,
}

impl Laid {
    /// Which child the `row`th drawn is: after the control over a cut start,
    /// and the mark.
    fn child(&self, row: usize) -> usize {
        let child = usize::from(self.cut_start) + row;
        child + usize::from(self.mark.is_some_and(|mark| mark <= child))
    }
}

/// Where the window that starts at row `first` of `total` starts once moved a
/// [`STEP`] toward `end`.
fn moved(first: usize, total: usize, end: End) -> usize {
    match end {
        End::Start => first.saturating_sub(STEP),
        End::Newest => (first + STEP).min(total.saturating_sub(DRAWN)),
    }
}

impl State {
    /// The height the row at `place` last had, where it stood empty in the
    /// last frame.
    fn returning(&self, place: usize) -> Option<Pixels> {
        let laid = self.laid.as_ref()?;
        let at = laid.places.binary_search(&place).ok()?;
        match laid.built.binary_search(&at) {
            Ok(_) => None,
            Err(_) => self.heights.get(&place).copied(),
        }
    }
}

impl RowScroll {
    /// A box just opened: at the end of rows still arriving where it
    /// `follows` them, else at its start.
    pub fn new(follows: bool) -> Self {
        Self {
            handle: ScrollHandle::new(),
            state: Rc::new(RefCell::new(State {
                follows,
                followed: follows,
                ..State::default()
            })),
        }
    }

    /// Stay where it is whatever arrives, until the reader scrolls to its end
    /// again: they opened a row, and it is what they are looking at.
    pub fn stay(&self) {
        let mut state = self.state.borrow_mut();
        if std::mem::take(&mut state.follows) {
            state.reading = self.top(&state);
        }
        // What the row they opened holds was in the list all along.
        if let Some(end) = self.ended(&state).map(|laid| laid.end) {
            state.seen = state.seen.max(Some(end));
        }
    }

    /// Whether the reader left the end it was opened to follow, by scrolling
    /// up from it or by opening a row.
    pub fn is_left(&self) -> bool {
        let state = self.state.borrow();
        state.followed && !state.follows
    }

    /// How far it is scrolled, as a scroll handle says it.
    pub fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    /// How tall the box last stood.
    pub fn height(&self) -> Pixels {
        self.handle.bounds().size.height
    }

    /// The rows this frame draws of `total` that only ever grow at their end,
    /// each built by `row`.
    pub fn show<E: IntoElement>(&self, total: usize, row: impl FnMut(usize) -> E) -> Rows {
        self.show_at(&(0..total).collect::<Vec<_>>(), total, row)
    }

    /// The rows this frame draws of those standing at `places`, each built by
    /// `row` from its count among them, once the reader's scrolling since the
    /// last frame is taken into account.
    ///
    /// A place is a row's own whatever comes and goes around it, and rises
    /// from row to row; what arrives next stands at `end` or past it.
    pub fn show_at<E: IntoElement>(
        &self,
        places: &[usize],
        end: usize,
        mut row: impl FnMut(usize) -> E,
    ) -> Rows {
        let (first, hold) = self.settle(places, end);
        let total = places.len();
        let drawn = first..total.min(first + DRAWN);
        let stand = self.standing(&places[drawn.clone()], hold);
        let mut built = Vec::new();
        let elements = drawn
            .clone()
            .zip(stand)
            .enumerate()
            .map(|(at, (ix, stands))| match stands {
                Some(height) => div().h(height).into_any_element(),
                None => {
                    built.push(at);
                    let row = row(ix);
                    let returning = self.state.borrow().returning(places[ix]);
                    match returning {
                        // At least as tall as it was, for the frame in which
                        // it finds out how tall it is.
                        Some(height) => div().min_h(height).child(row).into_any_element(),
                        None => row.into_any_element(),
                    }
                }
            })
            .collect();
        // Read before any row is built: a row may reach for this too.
        let (follows, seen) = {
            let state = self.state.borrow();
            (state.follows, state.seen.unwrap_or(end))
        };
        Rows {
            scroll: self.clone(),
            elements,
            laid: Laid {
                places: places[drawn.clone()].to_vec(),
                end,
                cut_start: drawn.start > 0,
                cut_newest: drawn.end < total,
                mark: None,
                held: false,
                built,
                sight: None,
            },
            hold,
            fresh: match !follows && self.more_below() {
                true => total - places.partition_point(|place| *place < seen),
                false => 0,
            },
            drawn,
            total,
        }
    }

    /// For each of the rows at `places`, the height it stands empty at, or
    /// none where it has to be built: about to be seen, or never measured.
    ///
    /// Half a view past either edge counts as about to be: a row that changed
    /// out of sight is measured again before it comes into it. And no row is
    /// taken for taller than a line, nor the box for lower than it can grow:
    /// either may change in the very frame this is asked for, a tall row
    /// closing or a low box opening, and what it uncovers has to be there.
    /// Where the box then has no room to put a row where it is wanted, what is
    /// in sight is not what was counted on: what last was is always built.
    fn standing(&self, places: &[usize], hold: Option<Hold>) -> Vec<Option<Pixels>> {
        let state = self.state.borrow();
        let height = |at: usize| state.heights.get(&places[at]).copied();
        let mut stand: Vec<Option<Pixels>> = (0..places.len()).map(height).collect();
        let rem = state.fit.1;
        let line = LINE.to_pixels(rem);
        let view = self
            .handle
            .bounds()
            .size
            .height
            .max(GROWS_TO.to_pixels(rem));
        let past = view / 2.;
        // The row at an edge of the view, and how much of the rows from it on
        // is to be built each way.
        let (from, up, down) = match (state.follows, hold) {
            (true, _) => (places.len(), view + past, px(0.)),
            (false, Some(hold)) => (hold.row, past, view + past),
            (false, None) => (0, px(0.), view + past - self.handle.offset().y),
        };
        let mut build = |rows: &mut dyn Iterator<Item = usize>, mut left: Pixels| {
            for at in rows {
                if left < px(0.) {
                    break;
                }
                left -= stand[at].take().unwrap_or(px(0.)).min(line);
            }
        };
        build(&mut (0..from).rev(), up);
        build(&mut (from..places.len()), down);
        if let Some((first, last)) = state.laid.as_ref().and_then(|laid| laid.sight) {
            let from = places.partition_point(|place| *place < first);
            let to = places.partition_point(|place| *place <= last);
            stand[from..to].fill(None);
        }
        stand
    }

    /// The first row to draw, and the one to hold in place.
    ///
    /// Asked more than once a frame, it settles the same way: it moves only
    /// the window last laid out.
    fn settle(&self, places: &[usize], end: usize) -> (usize, Option<Hold>) {
        let mut state = self.state.borrow_mut();
        let total = places.len();
        let last = total.saturating_sub(DRAWN);
        // A box's own listener adds a wheel up past either end, where nothing
        // can go: a scroll that went nowhere is not the reader's.
        let mut offset = self.handle.offset();
        let room = self.handle.max_offset().y.max(px(0.));
        offset.y = offset.y.clamp(-room, px(0.));
        self.handle.set_offset(offset);
        let scrolled = offset != state.stood;
        // A release the bar never heard, its box gone from the screen.
        if scrolled && state.barred != Some(offset) {
            state.thumb = Thumb::Free;
        }
        let ended = self.ended(&state).map(|laid| laid.places.last().copied());
        if scrolled {
            state.follows = ended.is_some();
            state.reading = self.top(&state);
        }
        let asked = state.asked.take();
        let let_go = state.thumb == Thumb::LetGo;
        if let_go {
            state.thumb = Thumb::Free;
        }
        if state.follows {
            state.first = places.get(last).copied().unwrap_or(0);
            state.seen = Some(end);
            state.reading = None;
            self.handle.scroll_to_bottom();
            return (last, None);
        }
        // Only what is drawn: rows gone with a stretch that closed by itself
        // may hold some the reader has not come to.
        let shown = ended.flatten().map(|place| place + 1);
        state.seen = state.seen.or(Some(end)).max(shown);

        let at = |place: usize| places.partition_point(|seen| *seen < place);
        let mut first = at(state.first).min(last);
        let current = state
            .laid
            .as_ref()
            .is_some_and(|laid| laid.places.first() == places.get(first));
        let reached = (scrolled && state.thumb != Thumb::Held) || let_go;
        let toward = asked.or_else(|| self.near().filter(|_| reached));
        if let Some(toward) = toward.filter(|_| current) {
            first = moved(first, total, toward);
            state.first = places.get(first).copied().unwrap_or(0);
            // Pressed from further off than the two windows share.
            let shown = first..first + DRAWN;
            if !state
                .reading
                .is_some_and(|at_| shown.contains(&at(at_.place)))
            {
                state.reading = Some(Reading {
                    place: state.first,
                    past: px(0.),
                });
            }
        }

        let Some(reading) = state.reading.filter(|_| total > 0) else {
            return (first, None);
        };
        // Gone with a stretch that closed, it leaves the line it was under.
        let row = at(reading.place);
        let (row, past) = match places.get(row) == Some(&reading.place) {
            true => (row, reading.past),
            false => (row.saturating_sub(1), px(0.)),
        };
        if !(first..first + DRAWN).contains(&row) {
            first = row.saturating_sub(STEP).min(last);
        }
        let row = row - first;
        (first, Some(Hold { row, past }))
    }

    /// What was last laid out, where the end of the list was in sight.
    fn ended<'a>(&self, state: &'a State) -> Option<&'a Laid> {
        state
            .laid
            .as_ref()
            .filter(|laid| !laid.cut_newest && !self.more_below())
    }

    /// The end of what is drawn the box is within its own height of.
    fn near(&self) -> Option<End> {
        let near = self.handle.bounds().size.height;
        let above = -self.handle.offset().y;
        let below = self.handle.max_offset().y - above;
        match (above < near, below < near) {
            (true, _) => Some(End::Start),
            (false, true) => Some(End::Newest),
            (false, false) => None,
        }
    }

    /// The row at the box's top edge, as last laid out and scrolled since.
    fn top(&self, state: &State) -> Option<Reading> {
        let laid = state.laid.as_ref()?;
        let top = self.handle.bounds().top() - self.handle.offset().y;
        laid.places.iter().enumerate().find_map(|(row, place)| {
            let bounds = self.handle.bounds_for_item(laid.child(row))?;
            (bounds.bottom() > top + SLACK).then(|| Reading {
                place: *place,
                past: top - bounds.top(),
            })
        })
    }

    /// Asks for the window to move toward `end`.
    fn ask(&self, end: End) {
        let mut state = self.state.borrow_mut();
        if state.reading.is_none() {
            state.reading = self.top(&state);
        }
        state.follows = false;
        state.asked = Some(end);
    }

    /// Goes to the newest row, and follows on from there.
    fn to_end(&self) {
        let mut state = self.state.borrow_mut();
        state.follows = true;
        // What the reader scrolled before the press is no longer theirs.
        state.stood = self.handle.offset();
    }

    /// Goes where a key says, by lines `line` apart; whether there was
    /// anywhere to go.
    pub fn travel(&self, to: Travel, line: Pixels, window: &mut Window) -> bool {
        let (cut_start, cut_newest) = {
            let state = self.state.borrow();
            let laid = state.laid.as_ref();
            (
                laid.is_some_and(|laid| laid.cut_start),
                laid.is_some_and(|laid| laid.cut_newest),
            )
        };
        let room = match to.is_down() {
            true => self.more_below() || cut_newest,
            false => self.more_above() || cut_start,
        };
        if !room {
            return false;
        }
        // A page overlaps the last by a line more than elsewhere: a row at an
        // edge is faded there, and has to be read whole once.
        match to.distance(self.handle.bounds().size.height - line, line) {
            Some(by) => {
                let mut offset = self.handle.offset();
                offset.y -= by;
                self.handle.set_offset(offset);
            }
            None if to == Travel::End => self.to_end(),
            None => {
                let mut state = self.state.borrow_mut();
                state.follows = false;
                state.first = 0;
                state.reading = None;
                state.stood = Point::default();
                self.handle.set_offset(state.stood);
            }
        }
        window.refresh();
        true
    }

    /// Takes in `laid`, just laid out, and puts right a row `hold` did not
    /// find where it was put: the box itself moved in this frame, or a row
    /// over it grew. Whether it had to.
    fn take_in(&self, mut laid: Laid, hold: Option<Hold>, rem: Pixels) -> bool {
        let mut offset = self.handle.offset();
        let mut wrong = false;
        laid.held = hold.is_none();
        if let Some((hold, row)) = hold.and_then(|hold| {
            let row = self.handle.bounds_for_item(laid.child(hold.row))?;
            Some((hold, row))
        }) {
            let wanted = self.handle.bounds().top() - row.top() - hold.past;
            // As far as there is room for.
            let to = wanted.clamp(-self.handle.max_offset().y.max(px(0.)), px(0.));
            wrong = (to - offset.y).abs() > SLACK;
            if wrong {
                offset.y = to;
                self.handle.set_offset(offset);
            }
            laid.held = (to - wanted).abs() <= SLACK;
        }
        let mut state = self.state.borrow_mut();
        let fit = (self.handle.bounds().size.width, rem);
        if state.fit != fit {
            state.fit = fit;
            state.heights.clear();
            // What stood empty stood at a height of another width.
            wrong |= laid.built.len() < laid.places.len();
        }
        let gap = ROW_GAP.to_pixels(rem);
        // What stands empty in sight all the same is built in the next frame,
        // and what only just came back is drawn no taller than it is.
        let view = self.handle.bounds();
        let mut in_sight = (0..laid.places.len()).filter(|at| {
            let row = self.handle.bounds_for_item(laid.child(*at));
            row.is_some_and(|row| {
                row.top() + offset.y < view.bottom() && row.bottom() + offset.y > view.top()
            })
        });
        let first = in_sight.next();
        let last = in_sight.next_back().or(first);
        laid.sight = first.zip(last).map(|(first, last)| {
            wrong |= (first..=last).any(|at| {
                laid.built.binary_search(&at).is_err() || state.returning(laid.places[at]).is_some()
            });
            (laid.places[first], laid.places[last])
        });
        for &at in &laid.built {
            if let Some(row) = self.handle.bounds_for_item(laid.child(at)) {
                let first = at == 0 && !laid.cut_start;
                let gap = if first { px(0.) } else { gap };
                state.heights.insert(laid.places[at], row.size.height - gap);
            }
        }
        laid.held &= state.reading.is_none_or(|reading| {
            hold.is_some_and(|hold| laid.places.get(hold.row) == Some(&reading.place))
        });
        state.stood = offset;
        state.laid = Some(laid);
        wrong
    }

    /// Whether what stands over the `row`th of `next` is not what last did,
    /// or it was not where the reader left it.
    fn unsettled(&self, next: &Laid, row: usize) -> bool {
        self.state.borrow().laid.as_ref().is_none_or(|laid| {
            !laid.held
                || laid.cut_start != next.cut_start
                || laid.places.get(..=row) != next.places.get(..=row)
        })
    }

    pub(super) fn more_above(&self) -> bool {
        self.handle.offset().y < -SLACK
    }

    pub(super) fn more_below(&self) -> bool {
        self.handle.max_offset().y + self.handle.offset().y > SLACK
    }

    /// Whether rows go on past the top edge and past the bottom one, as last
    /// laid out.
    pub(super) fn edges(&self) -> (bool, bool) {
        (self.more_above(), self.more_below())
    }
}

/// Its thumb holds the window where it is until it is let go.
impl bar::Handle for RowScroll {
    fn viewport(&self) -> Bounds<Pixels> {
        self.handle.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.handle.set_offset(offset);
        self.state.borrow_mut().barred = Some(offset);
    }

    fn content(&self) -> Size<Pixels> {
        bar::Handle::content(&self.handle)
    }

    fn drag_started(&self) {
        self.state.borrow_mut().thumb = Thumb::Held;
    }

    fn drag_ended(&self) {
        self.state.borrow_mut().thumb = Thumb::LetGo;
    }
}

/// A window of rows, as [`RowScroll::show`] built them for one frame.
pub struct Rows {
    pub(super) scroll: RowScroll,
    drawn: Range<usize>,
    total: usize,
    laid: Laid,
    hold: Option<Hold>,
    /// How many arrived past the reader.
    fresh: usize,
    elements: Vec<AnyElement>,
}

impl Rows {
    /// The rows in `body`, which scrolls them, under what counts the ones that
    /// arrived past the reader. The box is as tall as `body`, and gives way
    /// as it does.
    pub fn scrolled(self, body: Stateful<Div>, cx: &App) -> Div {
        let (body, fresh) = self.parts(body, cx);
        div()
            .relative()
            .v_flex()
            .min_h_0()
            .min_w_0()
            .children(body)
            .children(fresh)
    }

    /// The rows a step apart in `body`, with what measures it after it; and
    /// what counts the ones that arrived past the reader, to stand over them.
    pub(super) fn parts(
        self,
        body: Stateful<Div>,
        cx: &App,
    ) -> ([AnyElement; 2], Option<impl IntoElement + use<>>) {
        let elements = self.elements;
        let (scroll, drawn, total) = (self.scroll, self.drawn, self.total);
        let (mut laid, hold, fresh) = (self.laid, self.hold, self.fresh);
        // Last frame's measure; one more frame is asked for only where this
        // one's differs.
        let edges = scroll.edges();

        let step = |end: End| {
            let adds = moved(drawn.start, total, end).abs_diff(drawn.start);
            let (id, which, cut) = match end {
                End::Start => ("rows-earlier", "earlier", Cut::earlier(drawn.start).above()),
                End::Newest => ("rows-later", "later", Cut::more(total - drawn.end)),
            };
            let scroll = scroll.clone();
            div()
                .h_flex()
                .gap_2()
                .min_w_0()
                .child(
                    div().debug_selector(move || id.into()).flex_none().child(
                        // Filled, since it starts its line.
                        action(id)
                            .secondary()
                            .short()
                            .label(format!("Show {}", ROWS.count(adds, which)))
                            .on_click(move |_, window, _| {
                                scroll.ask(end);
                                window.refresh();
                            }),
                    ),
                )
                // Where one press does not bring them all.
                .children((cut.left_out() > adds).then(|| {
                    div()
                        .min_w_0()
                        .truncate()
                        .children(crate::cut_line(&cut.of(ROWS), cx))
                }))
                .into_any_element()
        };
        let mut children: Vec<AnyElement> = laid
            .cut_start
            .then(|| step(End::Start))
            .into_iter()
            .chain(elements)
            .chain(laid.cut_newest.then(|| step(End::Newest)))
            .enumerate()
            .map(|(i, row)| {
                let row = div().w_full().min_w_0().child(row);
                match i {
                    0 => row,
                    _ => row.pt(ROW_GAP),
                }
                .into_any_element()
            })
            .collect();
        // Stands at the point of the row that is to be at the top edge, which
        // is the one thing a scroll handle can be told to put there before
        // the rows over it are measured. Only where those are not last
        // frame's: it goes by where the box itself stood then.
        if let Some(hold) = hold.filter(|hold| scroll.unsettled(&laid, hold.row)) {
            let at = laid.child(hold.row);
            children.insert(
                at,
                div()
                    .w_full()
                    .h_0()
                    .relative()
                    .top(hold.past)
                    .into_any_element(),
            );
            scroll.handle.scroll_to_top_of_item(at);
            laid.mark = Some(at);
        }

        let measured = {
            let scroll = scroll.clone();
            canvas(
                move |_, window, cx| {
                    if scroll.take_in(laid, hold, window.rem_size()) || scroll.edges() != edges {
                        // After this frame: a refresh asked for mid-draw is
                        // dropped.
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        };
        let body = body.track_scroll(&scroll.handle).children(children);
        (
            // Measured after the rows, whose offset this frame settles.
            [body.into_any_element(), measured.into_any_element()],
            (fresh > 0).then(|| new_rows(fresh, scroll, cx)),
        )
    }
}

/// What arrived past the reader, over the rows' foot so it moves none of
/// them; pressed, it goes there.
fn new_rows(count: usize, scroll: RowScroll, cx: &App) -> Div {
    super::afloat(
        action("rows-new")
            .quiet(cx)
            .short()
            .label(ROWS.count(count, "new"))
            .tooltip("Jump to the newest row")
            .on_click(move |_, window, _| {
                scroll.to_end();
                window.refresh();
            }),
        cx,
    )
    .debug_selector(|| "rows-new".into())
    .bottom_1()
}

#[cfg(test)]
mod tests;
