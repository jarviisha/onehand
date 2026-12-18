//! The small parts the app draws with, in onehand's own types: a key cap, a
//! waiting mark, a meter's ring, a prompt's bubble, a badge and the surface a
//! popup floats on.

use crate::Paint as _;
use gpui::{
    Action as GpuiAction, AnyElement, App, Hsla, IntoElement, KeyContext, Keystroke, ParentElement,
    RenderOnce, StyleRefinement, Styled, Window,
};

/// A key drawn as the app draws one: what a control or a row shows of the
/// key that reaches it.
#[derive(IntoElement)]
pub struct KeyCap {
    stroke: Keystroke,
    bare: bool,
    style: StyleRefinement,
}

/// `stroke` drawn as a key cap.
pub fn key_cap(stroke: Keystroke) -> KeyCap {
    KeyCap {
        stroke,
        bare: false,
        style: StyleRefinement::default(),
    }
}

/// The key bound to `action` in `context` now, as a key cap; none while
/// nothing binds it. Looked up as the keymap stands, so a rebound key shows.
pub fn key_cap_for(
    action: &dyn GpuiAction,
    context: Option<&str>,
    window: &Window,
) -> Option<KeyCap> {
    let binding = match context.and_then(|context| KeyContext::parse(context).ok()) {
        Some(context) => window.highest_precedence_binding_for_action_in_context(action, context),
        None => window.highest_precedence_binding_for_action(action),
    }?;
    let stroke = gpui::AsKeystroke::as_keystroke(binding.keystrokes().first()?).clone();
    Some(key_cap(stroke))
}

impl KeyCap {
    /// With no fill or edge of its own: a key in a line of words.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    #[cfg(test)]
    pub(crate) fn keystroke(&self) -> &Keystroke {
        &self.stroke
    }
}

impl Styled for KeyCap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for KeyCap {
    /// The key's words, bare as they are; or in a cap of the muted fill at
    /// half the theme's corner, the caller's style over it.
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::{InteractiveElement as _, Refineable as _};
        let words = key_label(&self.stroke);
        if self.bare {
            return words.into_any_element();
        }
        let theme = cx.palette();
        let named = self.stroke.unparse();
        let mut cap = gpui::div()
            .debug_selector(move || format!("kbd:{named}"))
            .text_color(theme.muted_foreground)
            .bg(theme.muted)
            .py_0p5()
            .px_1()
            .min_w_5()
            .text_center()
            .rounded(theme.radius / 2.)
            .line_height(gpui::relative(1.))
            .text_xs()
            .whitespace_normal()
            .flex_shrink_0();
        cap.style().refine(&self.style);
        cap.child(words).into_any_element()
    }
}

/// A key as words: its modifiers in the platform's order, then the key, each
/// spelt as the platform spells it.
pub(crate) fn key_label(stroke: &Keystroke) -> String {
    let mac = cfg!(target_os = "macos");
    let held = &stroke.modifiers;
    let modifiers = [
        (held.control, "\u{2303}", "Ctrl"),
        (held.alt, "\u{2325}", "Alt"),
        (held.shift, "\u{21e7}", "Shift"),
        (held.platform, "\u{2318}", "Win"),
    ];
    let mut parts: Vec<String> = modifiers
        .into_iter()
        .filter(|(on, ..)| *on)
        .map(|(_, on_mac, elsewhere)| if mac { on_mac } else { elsewhere }.to_string())
        .collect();
    parts.push(key_name(&stroke.key, mac));
    parts.join(if mac { "" } else { "+" })
}

/// One key's name: a named key as the platform spells it, a single letter in
/// capitals, any other name with its first letter raised.
fn key_name(key: &str, mac: bool) -> String {
    let named = match key {
        "ctrl" => Some(("\u{2303}", "Ctrl")),
        "alt" => Some(("\u{2325}", "Alt")),
        "shift" => Some(("\u{21e7}", "Shift")),
        "cmd" => Some(("\u{2318}", "Win")),
        "backspace" => Some(("\u{232b}", "Backspace")),
        "delete" => Some(("\u{232b}", "Delete")),
        "escape" => Some(("\u{238b}", "Esc")),
        "enter" => Some(("\u{23ce}", "Enter")),
        "left" => Some(("\u{2190}", "Left")),
        "right" => Some(("\u{2192}", "Right")),
        "up" => Some(("\u{2191}", "Up")),
        "down" => Some(("\u{2193}", "Down")),
        "pagedown" => Some(("Page Down", "Page Down")),
        "pageup" => Some(("Page Up", "Page Up")),
        _ => None,
    };
    if let Some((on_mac, elsewhere)) = named {
        return if mac { on_mac } else { elsewhere }.to_string();
    }
    if key.len() == 1 {
        return key.to_uppercase();
    }
    let mut chars = key.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// A mark that turns while something runs.
#[derive(IntoElement)]
pub struct Waiting(crate::Glyph);

/// How long the waiting mark takes to turn once.
const SPIN_PERIOD: std::time::Duration = std::time::Duration::from_millis(800);

/// What runs, said by a turning mark.
pub fn spinner() -> Waiting {
    Waiting(crate::glyph(crate::Icon::Loader).size_4())
}

impl Waiting {
    /// As tall as a line of meta text.
    pub fn beside_meta(self) -> Self {
        Self(self.0.beside_meta())
    }

    /// As tall as a line of chrome text.
    pub fn beside_chrome(self) -> Self {
        Self(self.0.beside_chrome())
    }

    /// At `size`: a button's spinner, at its icon's size.
    pub(crate) fn at(self, size: gpui::Rems) -> Self {
        Self(self.0.at(size))
    }

    /// In `ink`.
    pub fn ink(self, ink: Hsla) -> Self {
        Self(self.0.text_color(ink))
    }
}

impl RenderOnce for Waiting {
    /// The loader turning once a period, easing in and out of each turn.
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        use gpui::{Animation, AnimationExt as _};
        gpui::div().child(
            self.0.with_animation(
                "circle",
                Animation::new(SPIN_PERIOD)
                    .repeat()
                    .with_easing(gpui::ease_in_out),
                |mark, turn| mark.turned(gpui::percentage(turn).into()),
            ),
        )
    }
}

/// The bubble a person's prompt is drawn in: a muted, well-rounded surface,
/// its words at `text_size` and no wider than `max_w`.
#[derive(IntoElement)]
pub struct PromptBubble {
    max_w: gpui::Rems,
    text_size: gpui::Rems,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

/// A prompt's bubble.
pub fn prompt_bubble(max_w: gpui::Rems, text_size: gpui::Rems) -> PromptBubble {
    PromptBubble {
        max_w,
        text_size,
        style: StyleRefinement::default(),
        children: Vec::new(),
    }
}

/// How much rounder a prompt's bubble is than a control's corner.
const BUBBLE_ROUNDING: f32 = 2.5;

impl Styled for PromptBubble {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for PromptBubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for PromptBubble {
    /// A column at most four fifths of its parent, the caller's style over
    /// it, holding the surface: clipped, a clear border, the words at a
    /// loose leading.
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::Refineable as _;
        let palette = cx.palette();
        let surface = gpui::div()
            .min_w_0()
            .max_w_full()
            .overflow_hidden()
            .rounded(palette.radius * BUBBLE_ROUNDING)
            .border_1()
            .border_color(palette.transparent)
            .px_3()
            .py_2()
            .line_height(gpui::relative(1.625))
            .bg(palette.bubble_fill)
            .text_color(palette.foreground)
            .max_w(self.max_w)
            .text_size(self.text_size)
            .children(self.children);
        let mut column = gpui::div()
            .relative()
            .flex()
            .min_w_0()
            .flex_col()
            .flex_none()
            .gap_1()
            .max_w(gpui::relative(0.8));
        column.style().refine(&self.style);
        column.child(surface)
    }
}

/// A small label: what [`crate::badge`] and its neighbours make.
#[derive(IntoElement)]
pub struct Badge {
    fill: Hsla,
    ink: Hsla,
    edge: Hsla,
    small: bool,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

/// The line height a badge's words stand in, as a share of their size.
const BADGE_LEADING: f32 = 1.25;
/// A small badge's words.
const BADGE_SMALL_TEXT: gpui::Rems = gpui::rems(0.625);

impl Badge {
    /// A badge in `fill` and `ink`, edged in `edge`, at the plain step.
    pub(crate) fn new(fill: Hsla, ink: Hsla, edge: Hsla) -> Self {
        Self {
            fill,
            ink,
            edge,
            small: false,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

/// A tag in `fill` and `ink` edged in `edge`, at the small step, the caller
/// shaping it: a pill answering a card.
pub fn outlined_tag(fill: Hsla, ink: Hsla, edge: Hsla) -> Badge {
    Badge {
        small: true,
        ..Badge::new(fill, ink, edge)
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Badge {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Badge {
    /// Words on the fill inside the edge, at the step's size and inset, its
    /// corner half the theme's when small; the caller's style over all that.
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui::{InteractiveElement as _, Refineable as _, prelude::FluentBuilder as _};
        let radius = cx.palette().radius;
        let mut tag = gpui::div()
            .flex()
            .items_center()
            .border_1()
            .line_height(gpui::relative(BADGE_LEADING))
            .map(|tag| match self.small {
                true => tag.text_size(BADGE_SMALL_TEXT).px_1p5().py_0p5(),
                false => tag.text_xs().px_2p5().py_1(),
            })
            .bg(self.fill)
            .text_color(self.ink)
            .border_color(self.edge)
            .rounded(match self.small {
                true => radius / 2.,
                false => radius,
            })
            .hover(|tag| tag.opacity(0.9));
        tag.style().refine(&self.style);
        tag.children(self.children)
    }
}

/// The surface a popup floats on: the popover's fill, ink and corner, and no
/// border: its edge is the hairline ring in [`floating_lift`].
pub trait FloatingSurface: Styled + Sized {
    /// On the popover's surface.
    fn floating_surface(self, cx: &App) -> Self {
        let palette = cx.palette();
        self.bg(palette.popover)
            .text_color(palette.popover_foreground)
            .shadow(floating_lift(palette.foreground))
            .rounded(palette.radius)
    }
}

/// How much of the ink the ring around a floating surface takes, and how much
/// black its two shadows do.
const FLOATING_RING_INK: f32 = 0.1;
const FLOATING_SHADOW_INK: f32 = 0.1;

/// A floating surface's lift: a crisp 1px ring of thinned `ink` drawn where a
/// border would be, then a tight shadow and a tighter one under it.
#[expect(
    clippy::disallowed_methods,
    reason = "the lift is black thinned, the one colour a shadow is made of"
)]
fn floating_lift(ink: Hsla) -> Vec<gpui::BoxShadow> {
    let layer = |color: Hsla, y: f32, blur: f32, spread: f32| gpui::BoxShadow {
        color,
        offset: gpui::point(gpui::px(0.), gpui::px(y)),
        blur_radius: gpui::px(blur),
        spread_radius: gpui::px(spread),
        inset: false,
    };
    let shade = gpui::black().alpha(FLOATING_SHADOW_INK);
    vec![
        layer(ink.alpha(FLOATING_RING_INK), 0., 0., 1.),
        layer(shade, 4., 3., -1.),
        layer(shade, 2., 2., -2.),
    ]
}

impl<T: Styled> FloatingSurface for T {}

/// Hearing where a part lands, for a test that measures it.
#[cfg(any(test, feature = "test-support"))]
pub trait OnLanded: ParentElement + Sized {
    /// Calls `landed` with the part's bounds once laid out.
    fn on_landed(
        self,
        landed: impl FnOnce(gpui::Bounds<gpui::Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        use gpui::Styled as _;
        // A canvas over the whole part hears its bounds in prepaint and paints
        // nothing.
        self.child(
            gpui::canvas(
                move |bounds, window, cx| landed(bounds, window, cx),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
    }
}

#[cfg(any(test, feature = "test-support"))]
impl<T: ParentElement> OnLanded for T {}

pub(crate) mod ring;
pub use ring::progress_ring;

#[cfg(test)]
mod tests;
