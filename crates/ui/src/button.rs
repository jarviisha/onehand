//! The button every crate draws: the pointer it answers, the refusal that
//! says why, the name an icon alone carries, and the quiet ghost.

use crate::{Glyph, Icon, Short as _};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement, RenderOnce, SharedString, StyleRefinement, Styled, Window,
};
use gpui_component::button::{Button, ButtonRounded, ButtonVariants as _};
use gpui_component::{Selectable as _, Sizable as _};

/// A button Onehand draws, made by [`action`]: its words, its icon, what it
/// says on a hover and what a press runs, and the role it plays, named for
/// that role.
#[derive(IntoElement)]
pub struct Action(Button);

impl Action {
    fn map(self, f: impl FnOnce(Button) -> Button) -> Self {
        Self(f(self.0))
    }

    /// Its words.
    pub fn label(self, words: impl Into<SharedString>) -> Self {
        self.map(|b| b.label(words))
    }

    /// Its accessible name, where its words are its children.
    pub fn accessibility_label(self, name: impl Into<SharedString>) -> Self {
        self.map(|b| b.accessibility_label(name))
    }

    /// Its icon, before its words.
    pub fn icon(self, icon: impl Into<Glyph>) -> Self {
        let glyph: Glyph = icon.into();
        self.map(|b| b.icon(gpui_component::Icon::from(glyph)))
    }

    /// What it says on a hover.
    pub fn tooltip(self, words: impl Into<SharedString>) -> Self {
        self.map(|b| b.tooltip(words))
    }

    /// What it says on a hover, with the keys bound to `action` in `context`.
    pub fn tooltip_with_action(
        self,
        words: impl Into<SharedString>,
        action: &dyn gpui::Action,
        context: Option<&str>,
    ) -> Self {
        self.map(|b| b.tooltip_with_action(words, action, context))
    }

    /// Its work running: a spinner in place of its icon, presses refused.
    pub fn loading(self, loading: bool) -> Self {
        self.map(|b| b.loading(loading))
    }

    /// What a press runs.
    pub fn on_click(self, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.map(|b| b.on_click(press))
    }

    /// A caret after its words, for a button that opens a menu.
    pub fn dropdown_caret(self, caret: bool) -> Self {
        self.map(|b| b.dropdown_caret(caret))
    }

    /// Marked as the choice in force among its neighbours.
    pub fn selected(self, selected: bool) -> Self {
        self.map(|b| b.selected(selected))
    }

    /// The one action a view is for: the one blue.
    pub fn primary(self) -> Self {
        self.map(|b| b.primary())
    }

    /// An action beside the primary one, on a fill of its own.
    pub fn secondary(self) -> Self {
        self.map(|b| b.secondary())
    }

    /// An action that removes or ends something.
    pub fn danger(self) -> Self {
        self.map(|b| b.danger())
    }

    /// An action that removes something, offered beside others rather than
    /// as a dialog's answer: on the secondary fill, its words in the danger
    /// ink.
    pub fn removes(self, cx: &App) -> Self {
        let danger = crate::status_ink(cx).danger;
        self.secondary().map(|b| b.text_color(danger))
    }

    /// Words that read as a link in a line of text.
    pub fn link(self) -> Self {
        self.map(|b| b.link())
    }

    /// Its tooltip under it rather than over it, for a control whose menu
    /// opens upward over where the tooltip would stand.
    pub fn tip_below(self) -> Self {
        self.map(|b| b.tooltip_placement(gpui_component::Placement::Bottom))
    }

    /// Its words alone, with no fill, edge or padding of a button's: a tab's
    /// name, which its tab already frames.
    pub fn words_only(self) -> Self {
        self.map(|b| b.text())
    }

    /// An icon alone inside a fixed object smaller than a row of controls (an
    /// attachment's plate, a thumbnail), at a size that does not crowd it.
    pub fn on_plate(self) -> Self {
        self.map(|b| b.xsmall())
    }

    /// A row of a popup's list drawn as a button: the library's small step,
    /// with the caller lettering its words and setting its geometry.
    pub fn popup_row(self) -> Self {
        self.map(|b| b.small())
    }

    /// Words at the size of the meta text they stand in: a link in a line of
    /// facts.
    pub fn beside_meta(self) -> Self {
        self.map(|b| b.xsmall())
    }

    /// A variant of its own colours, for a builder in this crate that draws a
    /// choice or a picker.
    pub(crate) fn custom_step(self, variant: gpui_component::button::ButtonCustomVariant) -> Self {
        self.map(|b| b.custom(variant))
    }

    /// A menu of `build`'s rows opened from its `anchor` corner when pressed.
    pub fn menu(
        self,
        anchor: gpui::Anchor,
        build: impl Fn(crate::Menu, &mut Window, &mut crate::MenuCx) -> crate::Menu + 'static,
    ) -> AnyElement {
        use gpui_component::menu::DropdownMenu as _;
        let build: crate::menu::Build = std::rc::Rc::new(build);
        self.0
            .dropdown_menu_with_anchor(anchor, crate::menu::built(build))
            .into_any_element()
    }

    /// The library's button inside, for a part of this crate the library
    /// hands a button to.
    pub(crate) fn into_inner(self) -> Button {
        self.0
    }

    /// The library's extra-small step, which every short size builds on.
    pub(crate) fn xsmall_step(self) -> Self {
        self.map(|b| b.xsmall())
    }

    /// The library's small step, which the tall size and a short icon build on.
    pub(crate) fn small_step(self) -> Self {
        self.map(|b| b.small())
    }
}

impl Styled for Action {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl ParentElement for Action {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.0.extend(elements)
    }
}

impl InteractiveElement for Action {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0.interactivity()
    }
}

impl RenderOnce for Action {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A button that answers the pointer, which is every button Onehand draws.
///
/// The component library draws every button variant except `link` and `text`
/// with the **arrow** cursor. That is the platform convention this app is not
/// following: a session row, a completion candidate, a selector chip and an ask
/// choice are all hand-made `div`s that show a pointer, because that is the one
/// feedback a control gets *before* it is pressed. Half the actions on screen
/// answering the pointer and half not is worse than either rule applied whole —
/// the cursor stops meaning anything, and the only way left to find out whether
/// something is clickable is to click it.
///
/// The library re-applies the caller's own style refinement last, after its
/// `cursor_default`, so setting the cursor here wins — which is the whole reason
/// this can be a wrapper rather than a fork of the control.
///
/// **It also sets the theme's corner**, the library's `radius`: the library's
/// buttons default to it, but a size can change it, and every button passes
/// through here and nowhere else.
///
/// **It lives here rather than in the app** because a feature crate draws
/// buttons too and cannot reach into the binary that hosts it. A second copy in
/// each half is two places for the library's default to be let through, and the
/// bypass is one line and looks exactly like ordinary code — which is why the
/// library's constructor is banned everywhere but here, and why there must be
/// only one of these to make it lawful.
#[expect(
    clippy::disallowed_methods,
    reason = "the wrapper every button is made through, which gives it the pointer"
)]
pub fn action(id: impl Into<ElementId>) -> Action {
    Action(
        Button::new(id)
            .cursor_pointer()
            .rounded(ButtonRounded::Medium),
    )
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
/// It has to be explicit because the library re-applies the caller's own style
/// refinement *after* the cursor it picks, so [`action`]'s pointer outlives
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
    #[expect(
        clippy::disallowed_methods,
        reason = "the refusal is the one way a button is disabled, and it says why"
    )]
    fn refuses(self, why: Option<impl Into<SharedString>>) -> Self {
        use gpui_component::Disableable as _;

        match why {
            Some(why) => resting(self).map(|b| b.disabled(true)).tooltip(why.into()),
            None => self,
        }
    }
}

/// An icon with no words named twice: in its tooltip, for the pointer, and as
/// its accessible name, for a screen reader. The library names a button by its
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
    /// Named, never left to the window: the library then reads the context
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

/// The quiet button: the library's own ghost, with no fill or edge at rest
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
    /// on: the library draws its mark in the ghost's ink, at rest as under the
    /// pointer, and marks it selected on its own fill.
    fn quiet_icon(self, on: bool, cx: &App) -> Self;
}

impl Quiet for Action {
    fn quiet(self, _: &App) -> Self {
        self.map(|b| b.ghost())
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
