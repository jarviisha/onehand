//! The sizes and the lift the app and its feature crates share.
//!
//! A size used in one place is a `const` beside that use. One that two places
//! have to agree on lives here, because the second place is often a feature
//! crate, which cannot reach into the binary hosting it — and two copies of
//! one number are two places for it to drift.

use gpui::{App, BoxShadow, Pixels, Rems, px, rems};
use gpui_component::ActiveTheme as _;

/// The height every bar along the top of a region shares: the conversation's
/// header, the Workbench's mode strip and a page's column heads, so bars side
/// by side line up across the window.
/// A small control and a little room over and under it, as an editor's
/// title bars stand: taller and the bars read as a band of their own.
pub const BAR_H: Rems = rems(2.25);

/// The gap between the regions' boxes, and between them and the window's
/// edge: the window's fill shows through it, which is all that parts one box
/// from the next. A dock's or a split's grip sits in it.
pub const REGION_GAP: Rems = rems(0.375);

/// How far a box's fill fades into or out of the content under a bar or past
/// a field's end, in place of a line.
pub const BAR_FADE: Rems = rems(0.75);

/// A mode's own bar, under the Workbench's strip: the Editor's open file, the
/// reader's bar. A step under [`BAR_H`], so the second bar reads as the
/// mode's rather than as the panel's a second time; its controls keep their
/// size and stand on it with a little room.
pub const MODE_BAR_H: Rems = rems(1.875);

/// A single-line list row: a rail row, a choice in the composer's popup. A
/// Workbench tree takes [`TREE_ROW_H`] instead. A step over a small control,
/// so a row holding one keeps a little room round it, and one figure, so
/// every list in the window stands at one pitch.
pub const ROW_H: Rems = rems(1.75);

/// The column a row's leading word stands in (an age, a five-digit
/// reference, *Draft*), so every name after it starts on one edge. Wide
/// enough for the longest age, *999d ago*, on one line.
pub const ROW_LEAD_W: Rems = rems(4.);

/// A small control the pointer has to hit: a transcript button, a composer
/// chip, a blocking card's answers.
///
/// Fixed, because otherwise the *content* decides it and the content is not
/// the same shape: a chip with a word in it is as tall as that word's line
/// box, one holding only an icon as tall as the icon, and side by side they
/// came out about seven pixels apart on the same row.
///
/// The library's small row, 24 at the base rem: room round a line of chrome
/// text without a strip of chips standing as a band of its own. Every control
/// the app sizes as small is pinned to this, so controls a few inches apart
/// keep one floor rather than a library size beside an app one.
pub const CONTROL_H: Rems = rems(1.5);

/// A page's control: its head, its form, its choices and its actions. Under
/// the library's medium 32, which stood large beside rows of 13px text; set
/// by [`crate::Tall`] over the library's small size.
pub const FIELD_H: Rems = rems(1.75);

/// Where a tree row's content starts from a dock's edge, and how far each
/// level of the tree steps in: Files and Markdown share both, so their trees
/// stand on one axis.
/// The inset is also where a Workbench bar's words start, so a bar and the
/// rows under it read down one edge.
pub const ROW_INSET: Rems = rems(1.);
pub const TREE_INDENT: Rems = rems(0.875);

/// How far a tree row's fill stands off the dock's side edges, so a hovered or
/// picked row reads as a block inside the dock rather than a band across it.
/// Inside [`ROW_INSET`], which leaves the words a row's own inset from the fill.
pub const ROW_GUTTER: Rems = rems(0.5);

/// A tree row's pitch (Files, Markdown): tighter than [`ROW_H`], since a tree
/// is a long run of one-line names scanned down a narrow dock.
pub const TREE_ROW_H: Rems = rems(1.625);

/// A tree row's fill, an odd number of pixels at the base rem. The text
/// system lays the baseline on a whole pixel, rounding down: at the chrome
/// size an even fill loses most of a pixel and the name sits a pixel high in
/// it, an odd one loses about a quarter. Only the base rem lands on whole
/// pixels; under another zoom the name may still sit a pixel off.
pub const TREE_ROW_FILL: Rems = rems(1.4375);

/// The room over and under a tree row's fill. Rows stack, so every gap between
/// two fills is the sum and no fill touches its neighbour; split one and two
/// rather than in halves, which would land the fill's edges between pixels.
pub const TREE_ROW_ABOVE: Rems = rems(0.0625);
pub const TREE_ROW_BELOW: Rems = rems(0.125);

/// The room held clear beside text the library's scrollbar scrolls, so the
/// thumb never lies over the words. In pixels, as the library draws the thumb:
/// its width and inset do not follow a panel's zoom, so neither does this.
pub const SCROLLBAR_W: Pixels = px(16.);

/// The scrollbar's thumb at rest, and under the pointer or dragged. A step
/// thinner than the library's own, which drew a bar heavier than the text it
/// scrolls; in pixels, as [`SCROLLBAR_W`] is, since the library draws it so.
pub const SCROLLBAR_THUMB: Pixels = px(4.);
pub const SCROLLBAR_THUMB_ACTIVE: Pixels = px(6.);

/// Chrome text: a panel's rows, boxes, forms and strips, and the words on
/// every control the app sizes, so a row and the controls in it letter
/// alike. A step under the library's `text_sm`, which read heavy across a
/// window this full of rows.
pub const CHROME_TEXT: Rems = rems(0.8125);

/// A title at the top of a surface: a page's in its head, a dialog's. A step
/// over the chrome size, so the title of the whole stands over the headings
/// of the boxes under it, which share its weight; under the library's 16,
/// which stood loud over rows at this density.
pub const TITLE_TEXT: Rems = rems(0.9375);

/// The weight of the title of a whole surface: a page's, a dialog's, the title
/// of one thing read in full, the display heading. The heaviest text there
/// is, and written here alone, so the heading of a box under a title, which
/// is semibold, never stands as heavy as the title over it.
pub const TITLE_WEIGHT: gpui::FontWeight = gpui::FontWeight::BOLD;

/// A document's first heading: the size the title of one thing read whole
/// takes, so the top of a document stands as that title does.
pub const HEADING_TEXT: Rems = rems(1.125);

/// The size a heading takes in a document read on a page or a dock, by its
/// level: two steps of the type scale over the body, then one, then the
/// body's own size, where weight alone tells a deep heading from its prose.
/// A heading never prints at a size no other role takes.
pub fn doc_heading(level: u8) -> Rems {
    match level {
        1 => HEADING_TEXT,
        2 => TITLE_TEXT,
        _ => CHROME_TEXT,
    }
}

/// Text inside a small object, a step under the meta size: a plate's caption.
/// The floor of chrome is the meta size, but what a small object holds scales
/// with the object rather than stopping at that floor.
pub const MICRO_TEXT: Rems = rems(0.6875);

/// Machine text: code, a command, a tool's output, a path.
///
/// A step under the secondary size, so what a program printed reads quieter
/// than what a person or the agent wrote, and one figure wherever it appears.
pub const CODE_TEXT: Rems = rems(0.75);

/// Line height for reading text, as a multiple of its size: set as a ratio so
/// a well a step smaller keeps the same rhythm as the prose around it.
pub const LEADING: f32 = 1.6;

/// Line height for a title or a question that may wrap: looser than a
/// control's and tighter than prose, because it is one sentence read once —
/// and enough that a clipped line keeps its descenders.
pub const LEADING_TIGHT: f32 = 1.4;

/// The column a one-column page keeps to: the resume picker and the
/// workspace page's list. One figure, so moving between them
/// does not move the column.
pub const PAGE_NARROW: Rems = rems(35.);

/// The column for one thing read or written in full: a workflow's editor, an
/// issue, a project's page. Wider than [`PAGE_NARROW`], since what is in it reads as prose, and
/// no wider, or a line runs too long to find the start of the next.
pub const PAGE_PROSE: Rems = rems(48.);

/// The widest a workspace-wide page grows (the overview, Tasks, Workflows'
/// cards, Schedules): room for two cards side by side, or a row's facts in columns,
/// without lines too long to read. One figure, so moving between the pages
/// does not move the column.
pub const PAGE_WIDE: Rems = rems(64.);

/// The widest the title bar's search grows: room for a session's title
/// and the key that reaches it, centred between the workspace and the dock
/// toggles, and narrowing with the window.
pub const TITLE_SEARCH_W: Rems = rems(24.);

/// The workspace's letter tile in the title bar: a step under the short
/// control it stands beside, so the two sit on one line.
pub const WORKSPACE_TILE: Rems = rems(1.25);

/// How wide the terminal's list of shells stands beside the grid: a name
/// and its number with room for the live dot and the close. Fixed, neither
/// dragged nor saved, since the list only ever holds short names.
pub const SHELL_LIST_W: Rems = rems(10.);

/// How wide a dialog that holds a form stands, its controls at a page
/// form's height: one that starts a run says what the workflow does, where
/// it works and what blocks it before its fields, and at the library's own
/// width that reads as a narrow column of wrapped lines. A dialog that asks
/// one thing keeps the library's width and its controls short.
pub const DIALOG_FORM: Rems = rems(40.);

/// The shadow a surface takes when it floats over another surface.
///
/// **Because the component ladder's shadows cannot be seen on this palette.**
/// Every step of gpui's `shadow_*` is pure black at a tenth of an alpha, which
/// is a sensible cue on a white page and nothing at all on a dark one: against
/// the floating surface that is a difference of three parts in 255, and the
/// popup drawn over a parked card came out looking like one tall panel with a
/// rule across it. That is the whole of what "a drop shadow over near-black is
/// invisible" has always meant here — not that shadow is the wrong idea, but
/// that *that* shadow is too faint to be one.
///
/// So the alpha is chosen per palette rather than shared. It has to be, and
/// this is the direction that surprises: the dark palette needs **more** than
/// four times the light one, because a black shadow on white has the whole
/// range to fall through while on near-black it has almost none. One value
/// tuned by eye in either mode is invisible in the other — the same trap the
/// selected fill fell into, in the other direction.
///
/// Two shadows for the reason the component library uses two: the tight one
/// draws the edge and the broad one carries the elevation. Blur costs the peak
/// opacity, so the number that matters is not the alpha written here but what
/// lands on the surface underneath — which is what the app's palette test
/// measures.
#[expect(
    clippy::disallowed_methods,
    reason = "the lift is black thinned, the one colour a shadow is made of"
)]
pub fn lift(cx: &App) -> Vec<BoxShadow> {
    let alpha = lift_alpha(cx.theme().mode.is_dark());
    let shadow = |y: f32, blur: f32, spread: f32, alpha: f32| BoxShadow {
        color: gpui::black().alpha(alpha),
        offset: gpui::point(gpui::px(0.), gpui::px(y)),
        blur_radius: gpui::px(blur),
        spread_radius: gpui::px(spread),
        inset: false,
    };
    vec![
        shadow(2., 4., -1., alpha),
        shadow(10., 20., -4., alpha * 0.8),
    ]
}

/// The tight shadow's alpha on the dark palette or the light one. Exposed for
/// the palette's contrast test, which works from a resolved ramp rather than
/// the theme in force; a call site wants [`lift`].
pub fn lift_alpha(dark: bool) -> f32 {
    match dark {
        true => 0.6,
        false => 0.14,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At the base rem of 16px.
    fn px(r: Rems) -> f32 {
        r.0 * 16.
    }

    #[test]
    fn tree_row_fill_is_odd_and_rows_stack_at_the_pitch() {
        assert_eq!(
            px(TREE_ROW_FILL) % 2.,
            1.,
            "the fill is not an odd number of pixels"
        );
        assert_eq!(
            px(TREE_ROW_ABOVE) + px(TREE_ROW_FILL) + px(TREE_ROW_BELOW),
            px(TREE_ROW_H)
        );
        assert_eq!(px(TREE_ROW_H), 26.);
    }

    #[test]
    fn words_stand_inside_the_fill() {
        assert_eq!(px(ROW_GUTTER), 8.);
        assert_eq!(px(ROW_INSET), 16.);
    }
}
