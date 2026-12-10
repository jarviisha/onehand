//! The small parts the app draws with, in onehand's own types: a key cap, a
//! tooltip, a waiting mark, a meter's ring, a prompt's bubble, a badge, the
//! surface a popup floats on, and the scope a text selection keeps to.

use crate::Paint as _;
use gpui::{
    Action as GpuiAction, AnyElement, AnyView, App, ElementId, Hsla, IntoElement, KeyContext,
    Keystroke, ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, Window,
};
use gpui_component::{Sizable as _, StyledExt as _};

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
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        gpui_component::kbd::Kbd::new(self.stroke)
            .appearance(!self.bare)
            .refine_style(&self.style)
    }
}

/// A tooltip's words, and the key bound to what it names: built inside
/// [`crate::tip`], for anything that is not a library control.
pub struct Tip(gpui_component::tooltip::Tooltip);

impl Tip {
    /// A tooltip saying `words`.
    pub fn new(words: impl Into<SharedString>) -> Self {
        let words: SharedString = words.into();
        Self(gpui_component::tooltip::Tooltip::new(words))
    }

    /// A tooltip drawn by `render`.
    pub fn element<E: IntoElement>(render: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self {
        Self(gpui_component::tooltip::Tooltip::element(render))
    }

    /// With the key bound to `action` in `context` after its words.
    pub fn action(self, action: &dyn GpuiAction, context: Option<&str>) -> Self {
        Self(self.0.action(action, context))
    }

    /// The tooltip, as its window draws it.
    pub fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
        self.0.build(window, cx)
    }
}

/// A mark that turns while something runs.
#[derive(IntoElement)]
pub struct Waiting(gpui_component::spinner::Spinner);

/// What runs, said by a turning mark.
pub fn spinner() -> Waiting {
    Waiting(gpui_component::spinner::Spinner::new())
}

impl Waiting {
    /// As tall as a line of meta text.
    pub fn beside_meta(self) -> Self {
        Self(self.0.xsmall())
    }

    /// As tall as a line of chrome text.
    pub fn beside_chrome(self) -> Self {
        Self(self.0.small())
    }

    /// In `ink`.
    pub fn ink(self, ink: Hsla) -> Self {
        Self(self.0.color(ink))
    }
}

impl RenderOnce for Waiting {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A ring filled to `percent`, in `ink`, named `name` to a screen reader: how
/// much of a budget a session has spent.
pub fn progress_ring(
    id: impl Into<ElementId>,
    percent: f32,
    ink: Hsla,
    name: impl Into<SharedString>,
) -> AnyElement {
    gpui_component::progress::ProgressCircle::new(id)
        .small()
        .color(ink)
        .value(percent)
        .accessibility_label(name)
        .into_any_element()
}

/// The bubble a person's prompt is drawn in: the library's muted bubble, its
/// words at `text_size` and no wider than `max_w`.
#[derive(IntoElement)]
pub struct PromptBubble(gpui_component::bubble::Bubble);

/// A prompt's bubble.
pub fn prompt_bubble(max_w: gpui::Rems, text_size: gpui::Rems) -> PromptBubble {
    use gpui_component::bubble::{Bubble, BubbleContent, BubbleVariant};
    PromptBubble(
        Bubble::new()
            .with_variant(BubbleVariant::Muted)
            .content(BubbleContent::new().max_w(max_w).text_size(text_size)),
    )
}

impl Styled for PromptBubble {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for PromptBubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for PromptBubble {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A small label: what [`crate::badge`] and its neighbours make.
#[derive(IntoElement)]
pub struct Badge(pub(crate) gpui_component::tag::Tag);

/// A tag in `fill` and `ink` edged in `edge`, at the library's small step,
/// the caller shaping it: a pill answering a card.
pub fn outlined_tag(fill: Hsla, ink: Hsla, edge: Hsla) -> Badge {
    Badge(gpui_component::tag::Tag::custom(fill, ink, edge).small())
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for Badge {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl RenderOnce for Badge {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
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

/// A scope a text selection keeps to: text drawn under one takes part in a
/// selection only while that scope is the window's active one.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct SelectionScope(gpui_base::TextSelectionScopeId);

impl SelectionScope {
    /// A scope of its own, never the window's active one unless made so.
    pub fn new() -> Self {
        Self(gpui_base::TextSelectionScopeId::new())
    }
}

/// Drawing a part under a selection scope.
pub trait InSelectionScope: ParentElement + IntoElement + Sized {
    /// Drawn under `scope`.
    fn in_selection_scope(self, scope: SelectionScope) -> AnyElement {
        gpui_base::ElementExt::text_selection_scope(self, scope.0).into_any_element()
    }
}

impl<T: ParentElement + IntoElement> InSelectionScope for T {}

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

#[cfg(test)]
mod tests;
