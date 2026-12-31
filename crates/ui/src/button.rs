//! The button every crate draws: the pointer it answers, the refusal that
//! says why, the name an icon alone carries, and the quiet ghost.

mod look;

#[cfg(test)]
pub(crate) use look::Step;
pub(crate) use look::{Colors, quiet_hover};
pub(crate) use look::{Held, Variant};

use crate::{Glyph, Icon, Layout as _, Paint as _, Short as _, tokens};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, Interactivity, IntoElement,
    MouseButton, ParentElement, Refineable as _, Rems, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Toggled, Window, div, px,
    relative,
};
use std::rc::Rc;

/// What a press runs.
pub(crate) type Press = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A tooltip's words, and the key bound to an action in a context after them.
type Tooltip = (
    SharedString,
    Option<(Rc<Box<dyn gpui::Action>>, Option<SharedString>)>,
);

/// How big a button stands: its height, inset, words and icon. Each is a role
/// [`crate::control_size`] names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Size {
    /// An icon in a fixed object smaller than a row of controls.
    Plate,
    /// Dense chrome.
    Short,
    /// An icon alone beside [`Self::Short`].
    ShortIcon,
    /// A page's form, a dialog's foot.
    Tall,
    /// An icon alone beside [`Self::Tall`].
    TallIcon,
}

/// The icon of a plate or a short button, of an icon alone and a tall button,
/// and of a tall icon alone: 12, 14 and 16.
const ICON_XS: Rems = gpui::rems(0.75);
pub(crate) const ICON_S: Rems = gpui::rems(0.875);
const ICON_M: Rems = gpui::rems(1.);

/// The plate's height, and the room at each side of a short button's words and
/// of a tall one's.
const PLATE_H: Rems = gpui::rems(1.25);
const SHORT_INSET: Rems = gpui::rems(0.5);
const TALL_INSET: Rems = gpui::rems(0.75);

/// A short button's words, a step under the interface's.
const SHORT_TEXT: Rems = gpui::rems(0.75);

/// Between a button's icon, its words and its caret.
const GAP: Rems = gpui::rems(0.25);

impl Size {
    /// The size a button of icons alone takes: the square beside its own.
    fn alone(self) -> Self {
        match self {
            Self::Short => Self::ShortIcon,
            Self::Tall => Self::TallIcon,
            size => size,
        }
    }

    fn height(self) -> Rems {
        match self {
            Self::Plate => PLATE_H,
            Self::Short | Self::ShortIcon => tokens::CONTROL_H,
            Self::Tall | Self::TallIcon => tokens::FIELD_H,
        }
    }

    /// Its room at each side of its words; none round an icon alone, which
    /// stands in the middle of its square.
    fn inset(self) -> Rems {
        match self {
            Self::Short => SHORT_INSET,
            Self::Tall => TALL_INSET,
            Self::Plate | Self::ShortIcon | Self::TallIcon => gpui::rems(0.),
        }
    }

    fn icon(self) -> Rems {
        match self {
            Self::Plate | Self::Short => ICON_XS,
            Self::ShortIcon | Self::Tall => ICON_S,
            Self::TallIcon => ICON_M,
        }
    }

    fn words(self) -> Rems {
        match self {
            Self::Tall | Self::TallIcon => tokens::CHROME_TEXT,
            Self::Plate | Self::Short | Self::ShortIcon => SHORT_TEXT,
        }
    }

    /// The least it stands at where it gives way: as wide as it is high, and
    /// never less than its insets and its `marks` (an icon, a caret) with a
    /// gap beside each, so its words go before anything else does.
    fn least(self, marks: usize) -> Rems {
        let marks = marks as f32 * (self.icon().0 + GAP.0);
        gpui::rems(self.height().0.max(2. * self.inset().0 + marks))
    }
}

/// How a button takes the room its container has.
#[derive(Clone, Copy, PartialEq)]
enum Room {
    /// Its own width, whatever is beside it.
    Own,
    /// Its own width, less where there is less: its words are cut.
    GivesWay(Option<Rems>),
    /// Its own width, less where there is less: its words take more lines.
    Wraps,
}

/// How far a button reaches past its words.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    Words,
    /// Its container's width.
    Row,
    /// Its container's width and height.
    Slot,
}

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
    /// Laid over the look by a builder of this crate, and by nothing else.
    style: StyleRefinement,
    label: Option<SharedString>,
    name: Option<SharedString>,
    icon: Option<Glyph>,
    children: Vec<AnyElement>,
    tooltip: Option<Tooltip>,
    press: Option<Press>,
    variant: Variant,
    /// None until a size is asked for: a framed button is then short, and
    /// bare words take no more room than themselves.
    size: Option<Size>,
    room: Room,
    reach: Reach,
    caret: bool,
    /// Whether it is the choice in force, where it can be one.
    selected: Option<bool>,
    /// Whether what it opens is showing, where it opens something.
    open: Option<bool>,
    /// Whether a list's keys stand on it.
    highlighted: bool,
    refused: bool,
    loading: bool,
    pointer_only: bool,
    /// What it is one of several of, and whether it is the one in force.
    one_of: Option<(Role, bool)>,
}

impl Action {
    fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub(crate) fn sized(mut self, size: Size) -> Self {
        self.size = Some(size);
        self
    }

    /// `with` over the button's own look, for a builder of this crate.
    pub(crate) fn styled(mut self, with: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.style = with(self.style);
        self
    }

    /// As an option of a list picked from, `chosen` while it is the value in
    /// force: said to a screen reader, and drawn by the list's row.
    pub(crate) fn option(mut self, chosen: bool) -> Self {
        self.one_of = Some((Role::ListBoxOption, chosen));
        self
    }

    /// As one tab of several, `chosen` while its content shows: muted, on the
    /// chosen fill in the content ink while chosen, at the chrome size.
    pub(crate) fn tab(mut self, chosen: bool) -> Self {
        self.one_of = Some((Role::Tab, chosen));
        self.quiet_muted()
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

    /// Its work running: a spinner in its icon's place, or over the room its
    /// words keep, so neither its width nor its height changes; presses
    /// refused, its name and tooltip kept.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// What a press runs now; none while it refuses or works.
    pub(crate) fn live_press(&self) -> Option<Press> {
        self.press
            .clone()
            .filter(|_| !(self.refused || self.loading))
    }

    /// What a press runs handed to `through` rather than run.
    pub(crate) fn pressed_through(
        mut self,
        through: impl Fn(Press, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.press = self.press.map(|press| {
            Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                through(press.clone(), window, cx)
            }) as Press
        });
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

    /// Whether it is the choice in force among its neighbours, or a mode it
    /// switches on.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Whether what it opens is showing, for a caller that holds its own
    /// popup; a menu or a popup of this crate says so itself.
    pub fn opened(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether the keys of the list it stands in are on it: what Enter would
    /// take, which is not yet a choice.
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// Where its row runs out of room it narrows, its words cut with an
    /// ellipsis: never under its own height, nor under what its icon and
    /// caret need. Cut, and with no tooltip of its own, it says its words
    /// whole in one.
    /// Beside [`Self::wraps`] it does nothing: words that wrap are not cut.
    pub fn gives_way(self) -> Self {
        self.narrowing(None)
    }

    /// [`Self::gives_way`], and never wider than `max`.
    pub fn gives_way_to(self, max: Rems) -> Self {
        self.narrowing(Some(max))
    }

    /// The least it narrows to, where it gives way: what a box round it alone
    /// has to keep for it.
    pub(crate) fn least(&self) -> Option<Rems> {
        let marks = usize::from(self.icon.is_some()) + usize::from(self.caret);
        match self.room {
            Room::GivesWay(_) if self.framed() => Some(self.stands().least(marks)),
            Room::GivesWay(_) => Some(gpui::rems(0.)),
            Room::Own | Room::Wraps => None,
        }
    }

    /// Whether a list's keys are on it.
    #[cfg(test)]
    pub(crate) fn is_highlighted(&self) -> bool {
        self.highlighted
    }

    /// Whether it is as wide as its container.
    pub(crate) fn fills_row(&self) -> bool {
        self.reach == Reach::Row
    }

    /// Whether it has a button's box: bare words asked for no size stand in a
    /// line of text, and take its room and no more.
    fn framed(&self) -> bool {
        !self.variant.bare() || self.size.is_some()
    }

    /// The size it stands at.
    fn stands(&self) -> Size {
        let size = self.size.unwrap_or(Size::Short);
        match self.icon_only() {
            true => size.alone(),
            false => size,
        }
    }

    fn narrowing(mut self, max: Option<Rems>) -> Self {
        if self.room != Room::Wraps {
            self.room = Room::GivesWay(max);
        }
        self
    }

    /// Its words take as many lines as they need, its height with them: for
    /// words the app did not write, an agent's choice.
    pub fn wraps(mut self) -> Self {
        self.room = Room::Wraps;
        self
    }

    /// As wide as its container: a row of answers, a choice across a track.
    pub fn fills(mut self) -> Self {
        self.reach = Reach::Row;
        self
    }

    /// Over the whole of the box it stands in, with no room of its own: the
    /// press area of a mark smaller than a control.
    pub fn covers(mut self) -> Self {
        self.reach = Reach::Slot;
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
    /// ink, and in the refusing one while it refuses.
    pub fn removes(self) -> Self {
        self.variant(Variant::Removes)
    }

    /// A quiet action beside louder ones, in the muted ink: *12 more*.
    pub fn quiet_muted(self) -> Self {
        self.variant(Variant::QuietMuted)
    }

    /// A quiet action standing for what waits on the person, in the warning
    /// ink.
    pub fn quiet_warning(self) -> Self {
        self.variant(Variant::QuietWarning)
    }

    /// Words that read as a link in a line of text.
    pub fn link(self) -> Self {
        self.variant(Variant::Link)
    }

    /// Its words alone, with no fill or edge of a button's: a tab's name,
    /// which its tab already frames, at the chrome size whatever the button's,
    /// in the muted ink and, selected, in the content one.
    pub fn words_only(self) -> Self {
        self.variant(Variant::Text)
    }

    /// An icon alone inside a fixed object smaller than a row of controls (an
    /// attachment's plate, a thumbnail), at a size that does not crowd it.
    pub fn on_plate(self) -> Self {
        self.sized(Size::Plate)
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

    /// Its icon alone, with no words or children.
    fn icon_only(&self) -> bool {
        self.label.is_none() && self.children.is_empty()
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
    /// pressed; held (selected, open, or under a list's keys) or refusing,
    /// that step's colours over them. What a builder of this crate lays over
    /// it comes last. A press neither focuses it nor starts a selection; a
    /// refusing one keeps the press from what is under it, and a loading one
    /// too, keeping its focus. Focused from the keyboard, a ring stands just
    /// inside its edge, over any of these.
    #[expect(
        clippy::disallowed_methods,
        reason = "the button itself: its words at its size's step, the pointer while a press acts"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        let variant = self.variant;
        let (refused, loading) = (self.refused, self.loading);
        let tab_stop = !refused && !self.pointer_only;
        let live = !(refused || loading);
        let is_tab = self.one_of.is_some_and(|(role, _)| role == Role::Tab);
        let held = Held::of(
            self.selected == Some(true) || self.one_of == Some((Role::Tab, true)),
            self.open == Some(true),
            self.highlighted,
        );
        let rest = variant.rest(&p);
        let hovered = variant.hovered(&p);
        let pressed = variant.pressed(&p);
        let icon_only = self.icon_only();
        let (framed, size, least) = (self.framed(), self.stands(), self.least());
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window) && window.last_input_was_keyboard();
        let laid_over = self.style;
        let wraps = self.room == Room::Wraps;

        let mut root = self
            .base
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .map(|root| match live {
                true => root.cursor_pointer(),
                false => root.cursor_default(),
            })
            .when(framed && self.reach != Reach::Slot, |root| {
                root.min_w(size.height())
                    .px(size.inset())
                    .map(|root| match wraps {
                        true => root.min_h(size.height()).py_1(),
                        false => root.h(size.height()),
                    })
                    .when(size.inset().0 == 0., |root| root.w(size.height()))
            })
            .map(|root| match self.room {
                Room::Own => root,
                Room::GivesWay(max) => root
                    .flex_shrink_1()
                    .min_w(least.unwrap_or_default())
                    .max_w_full()
                    .when_some(max, |root, max| root.max_w(max)),
                Room::Wraps => root.flex_shrink_1().max_w_full(),
            })
            .map(|root| match self.reach {
                Reach::Words => root,
                Reach::Row => root.w_full(),
                Reach::Slot => root.size_full(),
            })
            .rounded(p.radius)
            // Set here, so a button inside a well of code still speaks in the
            // interface's own face.
            .font_family(p.font_family.clone())
            .when(!refused && held.is_none(), |root| {
                root.bg(rest.bg)
                    .text_color(rest.fg)
                    .when(rest.underline, |root| root.text_decoration_1())
                    .when(live, |root| {
                        root.active(move |s| s.bg(pressed.bg).text_color(pressed.fg))
                    })
            })
            // Registered even when it changes nothing: GPUI refreshes a hover
            // only while there is one, and a held button let go would keep
            // its hover colours.
            .hover(move |s| match live && held.is_none() {
                true => s.bg(hovered.bg).text_color(hovered.fg),
                false => s,
            })
            .line_height(relative(1.25));
        if let Some(held) = held {
            let step = variant.held(held, &p);
            root = root
                .bg(step.bg)
                .text_color(step.fg)
                .when(step.underline, |root| root.text_decoration_1());
        }
        if refused {
            let step = variant.refusing(held, &p);
            root = root.bg(step.bg).text_color(step.fg);
        }
        root.style().refine(&laid_over);
        if refused {
            root = root.shadow_none();
        }

        let ring_w = match variant.bare() {
            true => tokens::BARE_RING_W,
            false => RING_W,
        };
        let ring = focused.then(|| ring(root.style(), ring_w, variant.ring(&p).alpha(RING_ALPHA)));

        let name = self.name.or_else(|| self.label.clone());
        let tooltip = self.tooltip;
        // Cut, its words are read in a tooltip, where it has none of its own;
        // not while what it opens stands where that tooltip would.
        let says_whole = tooltip.is_none() && self.open != Some(true);
        let (words, whole) = match self.label {
            Some(label) if wraps => {
                let line = div().min_w_0().whitespace_normal().child(label);
                (Some(line), None)
            }
            Some(label) => {
                let (line, whole) = crate::cut_words::cut_words("whole", label);
                (Some(line), says_whole.then_some(whole))
            }
            None => (None, None),
        };
        let icon_size = size.icon();
        let has_content = self.icon.is_some() || !icon_only;
        // With no icon to stand for, the spinner goes over the words' room.
        let over = (loading && self.icon.is_none()).then(|| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .when(cfg!(test), |over| over.debug_selector(|| "busy".into()))
                .child(crate::spinner().at(icon_size))
        });
        let content = div()
            .id("label")
            .h_flex()
            .w_full()
            .when(!wraps, |content| {
                content.h_full().overflow_hidden().whitespace_nowrap()
            })
            .min_w_0()
            .justify_center()
            .text_size(match variant {
                Variant::Text => tokens::CHROME_TEXT,
                _ if is_tab => tokens::CHROME_TEXT,
                _ => size.words(),
            })
            .gap(GAP)
            .when(over.is_some(), |content| content.invisible())
            .when_some(self.icon, |content, icon| {
                content.child(
                    div()
                        .flex_none()
                        .when(cfg!(test), |slot| slot.debug_selector(|| "icon".into()))
                        .map(|slot| match loading {
                            true => slot.child(crate::spinner().at(icon_size)),
                            false => slot.child(icon.at(icon_size)),
                        }),
                )
            })
            .children(words)
            .children(self.children)
            .when(self.caret, |content| {
                content.when(has_content, |c| c.justify_between()).child(
                    crate::glyph(Icon::ChevronDown)
                        .at(icon_size)
                        .flex_none()
                        .text_color(rest.fg.opacity(0.75)),
                )
            });

        let root = root
            .role(match (self.one_of, variant) {
                (Some((role, _)), _) => role,
                (None, Variant::Link) => Role::Link,
                (None, _) => Role::Button,
            })
            .when_some(self.one_of, |root, (_, chosen)| root.aria_selected(chosen))
            .when_some(name, |root, name| root.aria_label(name))
            .when_some(self.selected, |root, on| {
                root.aria_toggled(match on {
                    true => Toggled::True,
                    false => Toggled::False,
                })
            })
            .when_some(self.open, |root, open| root.aria_expanded(open))
            .when(tab_stop, |root| {
                root.track_focus(&focus.tab_index(0).tab_stop(true))
            })
            .child(content)
            .children(over)
            .children(whole)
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
            .when_some(tooltip, |root, (words, key)| {
                root.tooltip(crate::held_tip(move |window, cx| {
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

/// A button that answers the pointer, which is every button Onehand draws, in
/// the secondary role at the short size until a caller names another.
///
/// Every button answers the pointer, not the arrow most toolkits draw over a
/// button: a session row, a completion candidate, a selector chip and an ask
/// choice all show a pointer, because that is the one feedback a control gets
/// *before* it is pressed. Half the actions on screen answering the pointer
/// and half not is worse than either rule applied whole: the cursor stops
/// meaning anything, and the only way left to find out whether something is
/// clickable is to click it.
///
/// **It lives here rather than in the app** because a feature crate draws
/// buttons too and cannot reach into the binary that hosts it.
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
        variant: Variant::Secondary,
        size: None,
        room: Room::Own,
        reach: Reach::Words,
        caret: false,
        selected: None,
        open: None,
        highlighted: false,
        refused: false,
        loading: false,
        pointer_only: false,
        one_of: None,
    }
}

/// Refusing, and looking like it, in one call: the press, the pointer, the
/// colours and the reason together, so none can go without the others.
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
                let mut refused = self.tooltip(why.into());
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
        // Off, it is not said to be a switch: most of these switch nothing.
        match on {
            true => self.quiet(cx).selected(true),
            false => self.quiet(cx),
        }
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
