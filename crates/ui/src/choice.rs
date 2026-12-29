//! Picking one of a few: a picker's trigger, a choice, a segment, and the
//! switch and the track that hold segments side by side.

use crate::Action;
use crate::Layout as _;
use crate::Paint as _;
use crate::button::quiet_hover;
use crate::palette::Mix as _;
use crate::{ControlSize, Quiet as _, action};
use gpui::{
    AnyElement, App, BoxShadow, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Rems, SharedString, Styled as _, Window, div, point, px, rems,
};
use std::rc::Rc;

/// A picker's trigger: a button naming what it is set to, then the caret that
/// opens its menu, so it reads as a control. Unset, it names what it picks,
/// as a ghost in the muted ink, its caret with it, as a label at rest is;
/// `set` away from where it starts, it names the choice on the secondary fill
/// in that fill's ink, so the picker narrowing a list is the one that stands
/// out. `size` is the role's.
pub fn picker(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    set: bool,
    size: ControlSize,
    cx: &App,
) -> Action {
    let button = action(id).label(label).dropdown_caret(true);
    size.on(match set {
        true => button.secondary(),
        false => unset(button, cx.palette().muted_foreground, cx),
    })
}

/// A [`picker`] whose choice needs the person, left unset: its unset look in
/// the warning ink.
pub fn warned_picker(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    size: ControlSize,
    cx: &App,
) -> Action {
    let button = action(id).label(label).dropdown_caret(true);
    size.on(unset(button, crate::status_ink(cx).warning, cx))
}

/// A picker's unset look in `ink`: the variant's own ink rather than one laid
/// over it, so the caret, inked from the variant, rests with the words.
fn unset(button: Action, ink: gpui::Hsla, cx: &App) -> Action {
    button.custom_step(
        crate::button::Colors::new(cx)
            .foreground(ink)
            .hover(quiet_hover(&cx.palette()))
            .active(cx.palette().selected),
    )
}

/// One of a few choices, the one taken among them filled: a ghost button,
/// `selected` on the choice that holds. A row of filter chips draws its
/// choices with this; a choice inside a track is a [`segment`].
///
/// A [`Quiet`](crate::Quiet) ghost: a hovered one takes a wash short of the
/// selected step. Selected, it has no edge and no reaction to the pointer: a
/// fill that differs lifts by itself, and pressing what is already chosen
/// changes nothing.
pub fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    size: ControlSize,
    cx: &App,
) -> Action {
    size.on(action(id).quiet(cx).label(label).selected(on))
}

/// One choice inside a track, a [`switch`]'s or a [`choice_track`]'s: chosen,
/// it stands on the pick's fill ([`segment_fills`]), in the prose ink, under a
/// tight lift, and
/// pressing it changes nothing; the others are bare words in the muted ink
/// on the track's sunk fill, a hover a step between the two fills, never the
/// chosen look.
///
/// Colours of its own through [`action`], so the cursor, the focus ring and a
/// refusal stay every button's.
pub fn segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    size: ControlSize,
    cx: &App,
) -> Action {
    let theme = cx.palette();
    let ink = match on {
        true => theme.foreground,
        false => theme.muted_foreground,
    };
    inked_segment((id.into(), label.into()), on, ink, size, cx)
}

/// A [`segment`] whose choice needs the person (a value no longer offered): the
/// same, in the warning ink.
pub fn warned_segment(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    size: ControlSize,
    cx: &App,
) -> Action {
    let ink = crate::status_ink(cx).warning;
    inked_segment((id.into(), label.into()), on, ink, size, cx)
}

fn inked_segment(
    (id, label): (ElementId, SharedString),
    on: bool,
    ink: Hsla,
    size: ControlSize,
    cx: &App,
) -> Action {
    let theme = cx.palette();
    let fills = segment_fills(&theme);
    let button = action(id).label(label).selected(on);
    let button = size.on(match on {
        true => button
            .custom_step(
                crate::button::Colors::new(cx)
                    .color(fills.pick)
                    .foreground(ink)
                    .hover(fills.pick)
                    .active(fills.pick),
            )
            .styled(|style| style.shadow(segment_lift(cx))),
        false => {
            let step = fills.track.mix_oklab(fills.pick, 0.5);
            button.custom_step(
                crate::button::Colors::new(cx)
                    .foreground(ink)
                    .hover(step)
                    .active(step),
            )
        }
    });
    // The track stands at the role's height; a segment fills it less its inset.
    button.styled(|style| style.h(rems(size.height().0 - 2. * SEGMENT_INSET.0)))
}

/// How far a track holds its segments in from its rim: enough that the pick
/// reads as standing on the track rather than filling it.
const SEGMENT_INSET: Rems = rems(0.1875);

/// How far the chosen segment's lift falls, in pixels as a hairline is.
const LIFT_DROP: gpui::Pixels = gpui::px(0.5);

/// How soft the chosen segment's lift is: a blur as thin as a hairline.
const LIFT_BLUR: gpui::Pixels = gpui::px(1.);

/// A pick-one track's two fills.
pub struct SegmentFills {
    /// The track's: the well, a step off the page and off a floating surface.
    pub track: Hsla,
    /// The chosen segment's: a step lighter than the track in both palettes,
    /// so it reads as raised. The page fill by day; by night the page is
    /// darker than the well, and the pick takes the selected step instead.
    pub pick: Hsla,
}

/// [`SegmentFills`] from a palette.
pub(crate) fn segment_fills(theme: &crate::Palette) -> SegmentFills {
    SegmentFills {
        track: theme.well,
        pick: match theme.dark {
            true => theme.selected,
            false => theme.background,
        },
    }
}

/// The chosen segment's lift, in pixels as a hairline is: one tight shadow
/// where an edge would be. The prose ink, thinned, on the light page; on the
/// dark one, where no shadow shows, the hairline's colour.
fn segment_lift(cx: &App) -> Vec<BoxShadow> {
    let theme = cx.palette();
    let color = match theme.dark {
        true => theme.border,
        false => theme.foreground.alpha(0.16),
    };
    vec![BoxShadow {
        color,
        offset: point(px(0.), LIFT_DROP),
        blur_radius: LIFT_BLUR,
        spread_radius: px(0.),
        inset: false,
    }]
}

/// A choice between a few views of one panel: a [`segment`] per view, the
/// row's room shared out evenly over what their words take.
///
/// **Drawn here, after both of gpui-component 0.8.0's answers were tried.** A
/// `ButtonGroup` joined its buttons into one outlined block. A segmented
/// `TabBar` sized every tab to its own label inside a `flex_shrink_0` nothing
/// outside the library could stretch, so one label came out two thirds the width
/// of the other, both against the left edge of a bar as wide as its panel. So
/// each view is a choice that grows.
///
/// **Here rather than in the app** for the reason [`action`] is: the app and a
/// feature crate both draw one, and a feature crate cannot reach into the binary
/// hosting it.
///
/// **One filled track.** Loose ghosts side by side read as two words, the
/// unchosen one as plain text: nothing said they were one control with one
/// choice standing. The choices sit on one sunk fill, no edge, the chosen one
/// raised off it, so the track says "one of these" before anything is
/// pressed; an edge inside a settings box read as a box in a box.
///
/// **No two fills touch.** A hovered choice beside the chosen one would run
/// into it as one band, and either into the track's rim: the track pads its
/// choices in from its rim and parts them by a gap.
///
/// `size` is the role's, so the track stands at the height of that role's
/// buttons and inputs and its choices inside it, held in by its inset.
pub fn switch(
    id: &'static str,
    labels: &[SharedString],
    active: usize,
    size: ControlSize,
    pick: impl Fn(&usize, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let pick = Rc::new(pick);

    div()
        .h_flex()
        .w_full()
        .rounded(cx.palette().radius)
        .bg(segment_fills(&cx.palette()).track)
        .p(SEGMENT_INSET)
        .gap_0p5()
        .children(labels.iter().enumerate().map(|(i, label)| {
            let pick = pick.clone();
            segment((id, i), label.clone(), i == active, size, cx)
                // An even share, and never under its words while the track has
                // room for all of them.
                .gives_way()
                .styled(|style| style.flex_grow(1.))
                .on_click(move |_, window, cx| pick(&i, window, cx))
        }))
        .into_any_element()
}

/// `switch`, a [`switch`], locked while `locked` holds: its choice stands and
/// none is picked, as what it chose is being done.
pub fn locked_switch(switch: AnyElement, locked: bool) -> impl IntoElement {
    let cover = locked.then(|| {
        // Over it, so neither the pointer nor a press reaches a choice.
        div().absolute().inset_0().occlude().cursor_not_allowed()
    });
    div()
        .w_full()
        .relative()
        .child(crate::inert::inert(switch, locked))
        .children(cover)
}

/// One of more choices than a [`switch`] holds, each at its own width: the
/// same filled track, padded and parted as a switch's, its [`segment`]s
/// wrapping onto further lines in a narrow container. The fill is what
/// makes a row of loose words read as one setting; stacked settings stand
/// apart as boxes rather than running into one paragraph. The track holds
/// its choices and no more: run on past the last, it is an empty stretch
/// that reads as room for one still to come.
pub fn choice_track(choices: impl IntoIterator<Item = impl IntoElement>, cx: &App) -> AnyElement {
    div()
        .h_flex()
        .flex_wrap()
        .self_start()
        .max_w_full()
        .rounded(cx.palette().radius)
        .bg(segment_fills(&cx.palette()).track)
        .p(SEGMENT_INSET)
        .gap_0p5()
        .children(choices)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Context, Modifiers, Render, TestAppContext, point};
    use std::cell::Cell;

    struct Probe {
        locked: bool,
        picked: Rc<Cell<Option<usize>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let picked = self.picked.clone();
            let labels = ["One".into(), "Two".into()];
            let pick = move |at: &usize, _: &mut Window, _: &mut App| picked.set(Some(*at));
            let switch = switch("probe", &labels, 0, ControlSize::Tall, pick, cx);
            div().w(px(200.)).child(locked_switch(switch, self.locked))
        }
    }

    /// Its choice stands and none is picked while it is locked.
    #[gpui::test]
    fn a_locked_switch_picks_nothing(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for locked in [false, true] {
            let picked = Rc::new(Cell::new(None));
            let probe = picked.clone();
            let (_, cx) = cx.add_window_view(move |_, _| Probe {
                locked,
                picked: probe,
            });
            cx.run_until_parked();
            cx.simulate_click(point(px(150.), px(12.)), Modifiers::none());
            assert_eq!(picked.get(), (!locked).then_some(1), "locked: {locked}");
        }
    }
}
