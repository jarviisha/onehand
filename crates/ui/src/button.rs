//! The button every crate draws: the pointer it answers, the refusal that
//! says why, the name an icon alone carries, and the quiet ghost.

mod look;

pub(crate) use look::Colors;
use look::Variant;

use crate::{Glyph, Icon, Layout as _, Paint as _, Short as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    MouseButton, ParentElement, Refineable as _, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, px, relative,
};
use std::rc::Rc;

/// What a press runs.
type Press = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A tooltip's words, and the key bound to an action in a context after them.
type Tooltip = (
    SharedString,
    Option<(Rc<Box<dyn gpui::Action>>, Option<SharedString>)>,
);

/// How big a button stands: its height, inset, words, icon and gap.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    /// 20 high, words 12, icon 12.
    XSmall,
    /// 24 high, words 14, icon 14.
    Small,
    /// 32 high, words 14, icon 16.
    Medium,
}

/// The icon of an extra-small, small and medium button: 12, 14 and 16.
const ICON_XS: gpui::Rems = gpui::rems(0.75);
pub(crate) const ICON_S: gpui::Rems = gpui::rems(0.875);
const ICON_M: gpui::Rems = gpui::rems(1.);

/// How far into a keyboard-focused button its ring reaches from its edge, and
/// how strongly it shows. On a link or words alone it is
/// [`tokens::BARE_RING_W`](crate::tokens::BARE_RING_W).
const RING_W: gpui::Pixels = px(3.);
const RING_ALPHA: f32 = 0.5;

/// A button Onehand draws, made by [`action`]: its words, its icon, what it
/// says on a hover and what a press runs, and the role it plays, named for
/// that role.
#[derive(IntoElement)]
pub struct Action {
    id: ElementId,
    base: Stateful<Div>,
    style: StyleRefinement,
    label: Option<SharedString>,
    name: Option<SharedString>,
    icon: Option<Glyph>,
    children: Vec<AnyElement>,
    tooltip: Option<Tooltip>,
    press: Option<Press>,
    variant: Variant,
    size: Size,
    caret: bool,
    selected: bool,
    open: bool,
    refused: bool,
    loading: bool,
    pointer_only: bool,
    /// Shows no ring, as a list whose arrows move its own fill.
    ringless: bool,
}

impl Action {
    fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    fn sized(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Its words.
    pub fn label(mut self, words: impl Into<SharedString>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Its accessible name, where its words are its children.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Its icon, before its words.
    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// What it says on a hover.
    pub fn tooltip(mut self, words: impl Into<SharedString>) -> Self {
        self.tooltip = Some((words.into(), None));
        self
    }

    /// What it says on a hover, with the keys bound to `action` in `context`.
    pub fn tooltip_with_action(
        mut self,
        words: impl Into<SharedString>,
        action: &dyn gpui::Action,
        context: Option<&str>,
    ) -> Self {
        let key = (
            Rc::new(action.boxed_clone()),
            context.map(|c| SharedString::from(c.to_string())),
        );
        self.tooltip = Some((words.into(), Some(key)));
        self
    }

    /// Its work running: a spinner in place of its icon, presses refused.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Pressed only by the pointer: no tab stop, as on a toast, or where
    /// a command of its own does the same.
    pub fn pointer_only(mut self) -> Self {
        self.pointer_only = true;
        self
    }

    /// What a press runs.
    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = Some(Rc::new(press));
        self
    }

    /// A caret after its words, for a button that opens a menu.
    pub fn dropdown_caret(mut self, caret: bool) -> Self {
        self.caret = caret;
        self
    }

    /// Marked as the choice in force among its neighbours.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// The one action a view is for: the one blue.
    pub fn primary(self) -> Self {
        self.variant(Variant::Primary)
    }

    /// An action beside the primary one, on a fill of its own.
    pub fn secondary(self) -> Self {
        self.variant(Variant::Secondary)
    }

    /// An action that removes or ends something.
    pub fn danger(self) -> Self {
        self.variant(Variant::Danger)
    }

    /// An action that removes something, offered beside others rather than
    /// as a dialog's answer: on the secondary fill, its words in the danger
    /// ink.
    pub fn removes(self, cx: &App) -> Self {
        let danger = crate::status_ink(cx).danger;
        self.secondary().text_color(danger)
    }

    /// Words that read as a link in a line of text.
    pub fn link(self) -> Self {
        self.variant(Variant::Link)
    }

    /// Its words alone, with no fill, edge or padding of a button's: a tab's
    /// name, which its tab already frames.
    pub fn words_only(self) -> Self {
        self.variant(Variant::Text)
    }

    /// An icon alone inside a fixed object smaller than a row of controls (an
    /// attachment's plate, a thumbnail), at a size that does not crowd it.
    pub fn on_plate(self) -> Self {
        self.sized(Size::XSmall)
    }

    /// A row of a popup's list drawn as a button: the small step, with the
    /// caller lettering its words and setting its geometry. It shows no focus
    /// ring: the list's own fill says where the arrow keys are.
    pub fn popup_row(mut self) -> Self {
        self.ringless = true;
        self.sized(Size::Small)
    }

    /// Words at the size of the meta text they stand in: a link in a line of
    /// facts.
    pub fn beside_meta(self) -> Self {
        self.sized(Size::XSmall)
    }

    /// Colours of its own, for a builder in this crate that draws a choice or
    /// a picker.
    pub(crate) fn custom_step(self, colors: Colors) -> Self {
        self.variant(Variant::Own(colors))
    }

    /// A menu of `build`'s rows opened from its `anchor` corner when pressed.
    pub fn menu(
        self,
        anchor: gpui::Anchor,
        build: impl Fn(crate::Menu, &mut Window, &mut crate::MenuCx) -> crate::Menu + 'static,
    ) -> AnyElement {
        let id = ElementId::Name(format!("dropdown-menu:{:?}", self.id).into());
        crate::menu_below(id, self, build)
            .anchor(anchor)
            .into_any_element()
    }

    /// Drawn as chosen while what it opens is open, whatever else marks it.
    pub(crate) fn opened(mut self, open: bool) -> Self {
        self.open = self.open || open;
        self
    }

    /// The extra-small step, which every short size builds on.
    pub(crate) fn xsmall_step(self) -> Self {
        self.sized(Size::XSmall)
    }

    /// The small step, which the tall size and a short icon build on.
    pub(crate) fn small_step(self) -> Self {
        self.sized(Size::Small)
    }

    /// Its icon alone, with no words or children.
    fn icon_only(&self) -> bool {
        self.label.is_none() && self.children.is_empty()
    }
}

impl Styled for Action {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Action {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl InteractiveElement for Action {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for Action {
    /// The box at its size with its colours at rest, under the pointer and
    /// pressed, the caller's style over them; chosen or refusing, that
    /// step's colours over all of it, the caller's style still last. A press
    /// neither focuses it nor starts a selection; a refusing one keeps the
    /// press from what is under it, and a loading one too, keeping its
    /// focus. Focused from the keyboard, a ring stands just inside its edge.
    #[expect(
        clippy::disallowed_methods,
        reason = "the button itself: words a step over chrome at its two larger sizes, the pointer on a link"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let variant = self.variant;
        let (refused, loading) = (self.refused, self.loading);
        let tab_stop = !refused && !self.pointer_only;
        let live = !(refused || loading);
        let chosen = self.selected || self.open;
        let rest = variant.rest(&p);
        let hovered = variant.hovered(&p);
        let pressed = variant.pressed(&p);
        let icon_only = self.icon_only();
        let size = self.size;
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused =
            !self.ringless && focus.is_focused(window) && window.last_input_was_keyboard();
        let caller = self.style;

        let mut root = self
            .base
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .cursor_default()
            .when(live && variant.bare(), |root| root.cursor_pointer())
            .when(!variant.bare(), |root| match (icon_only, size) {
                (true, Size::XSmall) => root.size_5(),
                (true, Size::Small) => root.size_6(),
                (true, Size::Medium) => root.size_8(),
                (false, Size::XSmall) => root.h_5().px_1(),
                (false, Size::Small) => root.h_6().px_2(),
                (false, Size::Medium) => root.h_8().px_2p5(),
            })
            .rounded(p.radius)
            .when(variant.edged(), |root| root.border_1())
            .when(!refused && !chosen, |root| {
                root.border_color(rest.border)
                    .bg(rest.bg)
                    .text_color(rest.fg)
                    .when(rest.underline, |root| root.text_decoration_1())
                    .when(live, |root| {
                        root.active(move |s| {
                            s.bg(pressed.bg)
                                .border_color(pressed.border)
                                .text_color(pressed.fg)
                        })
                    })
            })
            // Registered even when it changes nothing: GPUI refreshes a hover
            // only while there is one, and a chosen button let go would keep
            // its hover colours.
            .hover(move |s| match live && !chosen {
                true => s
                    .bg(hovered.bg)
                    .border_color(hovered.border)
                    .text_color(hovered.fg),
                false => s,
            })
            .line_height(relative(1.25));
        root.style().refine(&caller);

        if focused {
            root = root.border_color(p.ring);
        }
        let ring_w = match variant.bare() {
            true => crate::tokens::BARE_RING_W,
            false => RING_W,
        };
        let ring = focused.then(|| ring(root.style(), ring_w, variant.ring(&p).alpha(RING_ALPHA)));
        if chosen {
            let step = variant.chosen(&p);
            root = root
                .bg(step.bg)
                .border_color(step.border)
                .text_color(step.fg);
            root.style().refine(&caller);
        }
        if refused {
            let step = variant.refusing(&p);
            root = root
                .bg(step.bg)
                .text_color(step.fg)
                .border_color(step.border)
                .shadow_none();
            root.style().refine(&caller);
        }

        let name = self.name.or_else(|| self.label.clone());
        let icon_size = match size {
            Size::XSmall => ICON_XS,
            Size::Small => ICON_S,
            Size::Medium => ICON_M,
        };
        let has_content = self.icon.is_some() || !icon_only;
        let content = div()
            .id("label")
            .h_flex()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .justify_center()
            .map(|content| match size {
                Size::XSmall => content.text_xs().gap_1(),
                Size::Small => content.text_sm().gap_1(),
                Size::Medium => content.text_sm().gap_2(),
            })
            .when_some(self.icon, |content, icon| match loading {
                true => content.child(crate::spinner().at(icon_size)),
                false => content.child(icon.at(icon_size)),
            })
            .when_some(self.label, |content, label| {
                content.child(
                    div()
                        .min_w_0()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
            })
            .children(self.children)
            .when(self.caret, |content| {
                content.when(has_content, |c| c.justify_between()).child(
                    crate::glyph(Icon::ChevronDown)
                        .at(icon_size)
                        .text_color(rest.fg.opacity(0.75)),
                )
            });

        let root = root
            .role(match variant {
                Variant::Link => Role::Link,
                _ => Role::Button,
            })
            .when_some(name, |root, name| root.aria_label(name))
            .when(tab_stop, |root| {
                root.track_focus(&focus.tab_index(0).tab_stop(true))
            })
            .child(content)
            .children(ring)
            .when(loading && !refused, |root| root.opacity(0.8))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !live {
                    cx.stop_propagation();
                    return;
                }
                // A press does not focus it, nor start a selection.
                window.prevent_default();
                crate::selection::hold_off(window, cx);
            })
            .map(|root| match (loading, self.press) {
                (false, Some(press)) if !refused => {
                    root.on_click(move |event, window, cx| press(event, window, cx))
                }
                (true, _) if !refused => root.on_click(|_, _, cx| cx.stop_propagation()),
                _ => root,
            })
            .when_some(self.tooltip, |root, (words, key)| {
                root.tooltip(crate::tip(move |window, cx| {
                    let tip = crate::Tip::new(words.clone());
                    match &key {
                        Some((action, context)) => {
                            tip.action(action.as_ref().as_ref(), context.as_deref())
                        }
                        None => tip,
                    }
                    .build(window, cx)
                }))
            });
        crate::inert::inert(root, refused)
    }
}

/// A focus ring for a box of `style`: a band `width` wide laid over its edge
/// and reaching inwards, at its own corners. Nothing of it stands outside the
/// box, so a scroll area or a cut flush against the button never cuts it.
fn ring(style: &StyleRefinement, width: gpui::Pixels, color: gpui::Hsla) -> Div {
    let edge = &style.border_widths;
    // Placed from inside the box's own line, so it steps back over that line.
    let over = |line: Option<gpui::AbsoluteLength>| -line.unwrap_or_default();
    let mut band = div()
        .when(cfg!(test), |band| {
            band.debug_selector(|| "focus-ring".into())
        })
        .flex_none()
        .absolute()
        .top(over(edge.top))
        .left(over(edge.left))
        .right(over(edge.right))
        .bottom(over(edge.bottom))
        .border(width)
        .border_color(color);
    band.style().corner_radii = style.corner_radii.clone();
    band
}

/// A button that answers the pointer, which is every button Onehand draws.
///
/// Every button answers the pointer, not the arrow most toolkits draw over a
/// button: a session row, a completion candidate, a selector chip and an ask
/// choice are all hand-made `div`s that show a pointer, because that is the one
/// feedback a control gets *before* it is pressed. Half the actions on screen
/// answering the pointer and half not is worse than either rule applied whole —
/// the cursor stops meaning anything, and the only way left to find out whether
/// something is clickable is to click it. The pointer is set as the caller's
/// own style, which is laid over the button's last, so [`Refuses`] can take it
/// back.
///
/// **It lives here rather than in the app** because a feature crate draws
/// buttons too and cannot reach into the binary that hosts it.
#[expect(
    clippy::disallowed_methods,
    reason = "the constructor every button is made through, which gives it the pointer"
)]
pub fn action(id: impl Into<ElementId>) -> Action {
    let id = id.into();
    Action {
        base: div().id(id.clone()),
        id,
        style: StyleRefinement::default(),
        label: None,
        name: None,
        icon: None,
        children: Vec::new(),
        tooltip: None,
        press: None,
        variant: Variant::Plain,
        size: Size::Medium,
        caret: false,
        selected: false,
        open: false,
        refused: false,
        loading: false,
        pointer_only: false,
        ringless: false,
    }
    .cursor_pointer()
}

/// The cursor for an action that is currently refusing.
///
/// Applied on the disabled branch, so the pointer is a promise the control can
/// keep: it appears over things that will act on a click and nowhere else.
fn resting(button: Action) -> Action {
    button.cursor_default()
}

/// Refusing, and looking like it, in one call.
///
/// [`resting`] is the cursor half of a refusal and `disabled` is the behaviour
/// half, and while they were two separate calls six controls in the app had
/// made one without the other: a Save with nothing to save, a Submit with
/// nothing chosen, an Unbind with nothing bound, a Cancel already cancelling.
/// Every one of them sat under a pointer promising a press would do something.
///
/// It has to be explicit because the caller's own style is laid over the
/// button's *after* the cursor it picks, so [`action`]'s pointer outlives
/// being disabled — the control goes quiet, refuses the click, and still
/// beckons. Taking the pointer back in the same call that refuses is what stops
/// the two halves drifting apart again.
///
/// **It takes the reason, and shows it as the tooltip**, so a refusal cannot
/// go without saying why: a control that only goes quiet leaves the person
/// to guess what it waits for. So the refusal is the reason being there, and
/// it is called after the control's own tooltip, which it replaces for as
/// long as it refuses.
///
/// Here rather than in the app for the reason [`action`] is: a feature crate
/// draws buttons that refuse while they work.
pub trait Refuses: Sized {
    /// Refuse presses while there is a reason to, say so in the cursor, and
    /// say why in the tooltip.
    fn refuses(self, why: Option<impl Into<SharedString>>) -> Self;
}

impl Refuses for Action {
    fn refuses(self, why: Option<impl Into<SharedString>>) -> Self {
        match why {
            Some(why) => {
                let mut refused = resting(self).tooltip(why.into());
                refused.refused = true;
                refused
            }
            None => self,
        }
    }
}

/// An icon with no words named twice: in its tooltip, for the pointer, and as
/// its accessible name, for a screen reader. A button is named by its
/// label, and an icon alone has none, so a tooltip by itself left the button
/// announced as nothing. Every icon-only button says what it does through this,
/// never a bare `tooltip`.
///
/// A refusal still shows its reason in the tooltip ([`Refuses`]) and keeps the
/// name, which says what the button does rather than why it waits.
pub trait Named: Sized {
    /// The tooltip and the accessible name, one string.
    fn named(self, name: impl Into<SharedString>) -> Self;

    /// The same, with the key bound to `action` shown beside the tooltip,
    /// looked up as `action` is bound in `context` (for a window command,
    /// `Shell`).
    ///
    /// Named, never left to the window: the tooltip then reads the context
    /// stack the last frame's drawing left behind, which while a tooltip
    /// shows is the tooltip's own, outside every context the app binds in,
    /// so the key went missing.
    fn named_with_action(
        self,
        name: impl Into<SharedString>,
        action: &dyn gpui::Action,
        context: &str,
    ) -> Self;
}

impl Named for Action {
    fn named(self, name: impl Into<SharedString>) -> Self {
        let name = name.into();
        self.accessibility_label(name.clone()).tooltip(name)
    }

    fn named_with_action(
        self,
        name: impl Into<SharedString>,
        action: &dyn gpui::Action,
        context: &str,
    ) -> Self {
        let name = name.into();
        self.accessibility_label(name.clone())
            .tooltip_with_action(name, action, Some(context))
    }
}

/// The quiet button: the ghost, with no fill or edge at rest
/// and its hover fill under the pointer, for familiar, low-emphasis commands
/// in a toolbar, a strip or a row.
///
/// **One call for every ghost**, so a change to how a quiet command looks is
/// made here once rather than at each call site. The `cx` is kept for the
/// call sites, which pass it already.
pub trait Quiet {
    /// The ghost variant.
    fn quiet(self, cx: &App) -> Self;

    /// The ghost of an icon with no words, `on` while what it switches is
    /// on: its mark in the ghost's ink, at rest as under the pointer, and
    /// marked selected on its own fill.
    fn quiet_icon(self, on: bool, cx: &App) -> Self;
}

impl Quiet for Action {
    fn quiet(self, _: &App) -> Self {
        self.variant(Variant::Ghost)
    }

    fn quiet_icon(self, on: bool, cx: &App) -> Self {
        self.quiet(cx).selected(on)
    }
}

/// What opens a block held folded under it: its chevron first, then its
/// words, a button at a control's size, so the keyboard reaches it too.
/// The caller says what a press does, and refuses it where there is nothing
/// to open.
///
/// On the secondary variant rather than a ghost: it starts its own line at the
/// block's edge, where a ghost's padding would set its chevron in from the
/// text above it with nothing drawn to say where it begins.
pub fn fold_toggle(id: impl Into<ElementId>, label: impl Into<SharedString>, open: bool) -> Action {
    action(id)
        .secondary()
        .short()
        .icon(match open {
            true => Icon::ChevronDown,
            false => Icon::ChevronRight,
        })
        .label(label.into())
}

#[cfg(test)]
mod tests;
