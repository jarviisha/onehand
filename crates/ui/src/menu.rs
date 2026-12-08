//! Popup menus a feature crate can draw as the app does: rows that answer the
//! pointer, and a menu that opens below its trigger.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action, Anchor, AnyElement, App, Context, DismissEvent, ElementId, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Rems, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rems,
};
use gpui_component::StyledExt as _;
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::popover::Popover;
use std::rc::Rc;

/// A popup menu being built: its rows, top to bottom.
pub struct Menu(PopupMenu);

/// What a menu's builder is handed with its window: the app, and the menu
/// itself for a submenu to hang from.
pub struct MenuCx<'a, 'b>(&'a mut Context<'b, PopupMenu>);

impl std::ops::Deref for MenuCx<'_, '_> {
    type Target = App;

    fn deref(&self) -> &App {
        self.0
    }
}

impl std::ops::DerefMut for MenuCx<'_, '_> {
    fn deref_mut(&mut self) -> &mut App {
        self.0
    }
}

/// What builds a menu's rows when it opens, shared by every open.
pub(crate) type Build = Rc<dyn Fn(Menu, &mut Window, &mut MenuCx) -> Menu>;

/// A menu's builder: the rows a menu holds, built when it opens.
///
/// **The rows bound a menu's width, and the menu's own bound stays out of
/// their way.** The library's bound is in pixels, short of the rows at a
/// larger rem, and a row cannot shrink below what it asks for, so a menu
/// narrower than its rows has them run past its edge. A right-click menu is
/// built where no panel's zoom reaches, at the window's rem, while its rows
/// are drawn at the panel's; so the bound here is the rows' and the library's
/// slots around them at the largest zoom a panel takes. The library also
/// reads it to decide which side a submenu opens on, so a submenu opens
/// towards the window's middle a little early rather than off its edge.
pub(crate) fn built(
    build: Build,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| {
        let rem = window.rem_size() * crate::zoom::MAX;
        let menu = menu.max_w(MENU_ROW_MAX.to_pixels(rem) + MENU_CHROME.to_pixels(rem));
        build(Menu(menu), window, &mut MenuCx(cx)).0
    }
}

impl Menu {
    /// `row` under the rows before it.
    pub fn item(self, row: MenuRow) -> Self {
        Self(self.0.item(row.0))
    }

    /// A line parting the rows above from those below.
    pub fn separator(self) -> Self {
        Self(self.0.separator())
    }

    /// A row opening a menu of its own, `build`'s rows, beside this one.
    pub fn submenu(
        self,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut MenuCx,
        build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
    ) -> Self {
        let build: Build = Rc::new(build);
        Self(self.0.submenu(label, window, cx.0, built(build)))
    }

    /// Scrolling its rows once they pass its height.
    pub fn scrollable(self, scrollable: bool) -> Self {
        Self(self.0.scrollable(scrollable))
    }

    /// At most `height` tall.
    pub fn max_h(self, height: impl Into<gpui::Pixels>) -> Self {
        Self(self.0.max_h(height))
    }
}

impl gpui::prelude::FluentBuilder for Menu {}

impl Menu {
    /// A row that removes or deletes, `label` in the danger ink, running
    /// `press`. A removal stands last in its menu.
    pub fn removal(
        self,
        label: impl Into<SharedString>,
        press: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.item(menu_removal(label).on_click(press))
    }

    /// A heading in the library's own lettering, a step over the rows.
    pub fn heading(self, words: impl Into<SharedString>) -> Self {
        Self(self.0.label(words))
    }

    /// What the menu's cap left out, said where its rows end; nothing when
    /// it left nothing out.
    pub fn cut(self, cut: &crate::Cut) -> Self {
        match cut.words() {
            Some(words) => self.heading(words),
            None => self,
        }
    }
}

/// One row of a menu: what [`menu_item`] and its neighbours make.
pub struct MenuRow(PopupMenuItem);

impl MenuRow {
    /// With `icon` leading its words.
    pub fn icon(self, icon: impl Into<crate::Glyph>) -> Self {
        let glyph: crate::Glyph = icon.into();
        Self(self.0.icon(gpui_component::Icon::from(glyph)))
    }

    /// Taking no press while `still`, in the library's resting look.
    pub fn still(self, still: bool) -> Self {
        Self(self.0.disabled(still))
    }

    /// Marked as the choice in force.
    pub fn checked(self, checked: bool) -> Self {
        Self(self.0.checked(checked))
    }

    /// What a press on it runs.
    pub fn on_click(
        self,
        press: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(self.0.on_click(press))
    }
}

/// A menu opened under its trigger: what [`menu_below`] makes.
#[derive(IntoElement)]
pub struct MenuBelow(Popover);

impl MenuBelow {
    /// Opened from `anchor`, the trigger's corner it hangs from.
    pub fn anchor(self, anchor: Anchor) -> Self {
        Self(self.0.anchor(anchor))
    }

    /// How the box holding the trigger is laid out by its parent: a trigger
    /// that fills its slot or gives way takes `flex_1` or `min_w_0` here.
    pub fn trigger_style(self, style: gpui::StyleRefinement) -> Self {
        Self(self.0.trigger_style(style))
    }

    /// What opening or closing it runs, with whether it is now open.
    pub fn on_open_change(self, changed: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        Self(self.0.on_open_change(changed))
    }
}

/// A box of the caller's own opened under its trigger: what [`popup`] makes.
#[derive(IntoElement)]
pub struct Popup(Popover);

/// `trigger`, opening `content` under it on a press, its open state and
/// focus hand-off the library's.
pub fn popup<E: IntoElement + 'static>(
    id: impl Into<ElementId>,
    trigger: crate::Action,
    content: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> Popup {
    Popup(
        Popover::new(id)
            .trigger(trigger.into_inner())
            .content(move |_, window, cx| content(window, cx)),
    )
}

impl Popup {
    /// Held open while `open`, for a caller that keeps the state itself.
    pub fn open(self, open: bool) -> Self {
        Self(self.0.open(open))
    }

    /// What opening or closing it runs, with whether it is now open.
    pub fn on_open_change(self, changed: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        Self(self.0.on_open_change(changed))
    }
}

impl gpui::Styled for Popup {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        gpui::Styled::style(&mut self.0)
    }
}

impl gpui::RenderOnce for Popup {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

impl gpui::Styled for MenuBelow {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        gpui::Styled::style(&mut self.0)
    }
}

impl gpui::RenderOnce for MenuBelow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

/// A right-click opening a menu of `build`'s rows.
pub trait ContextMenu:
    gpui::ParentElement + gpui::InteractiveElement + gpui::Styled + IntoElement + Sized + 'static
{
    /// Its right-click opens `build`'s rows.
    fn context_menu(
        self,
        build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
    ) -> gpui::AnyElement {
        let build: Build = Rc::new(build);
        let build = built(build);
        gpui_component::menu::ContextMenuExt::context_menu(self, move |menu, window, cx| {
            build(menu, window, cx)
        })
        .into_any_element()
    }
}

impl<T: gpui::ParentElement + gpui::InteractiveElement + gpui::Styled + IntoElement + 'static>
    ContextMenu for T
{
}

/// The inset a `PopupMenu` puts between its edge and a row's content.
///
/// The library's own number, hard-coded there in pixels rather than read from a
/// theme, and matched here in pixels for that reason — a rem would follow this
/// panel's zoom while the row it is cancelling out would not, and the two would
/// come apart at every size but one.
const MENU_INSET: gpui::Pixels = px(8.);

/// The widest a menu's row grows, its inset counted: past it, its name is cut.
///
/// Wide enough for an issue's number and a title of a few words, or a
/// session's name, how long ago and its act, uncut; a menu that needs more is
/// a list that wants a page or a dialog.
const MENU_ROW_MAX: Rems = rems(28.);

/// What the library draws around a row inside the menu: the menu's own inset
/// (a quarter rem a side), an icon's or a check's slot before the row (three
/// quarters and its gap) and a check after it (three quarters and its
/// margin), with room to spare. The menu's bound is a row's and this, so the
/// menu never stops short of a row that fits.
const MENU_CHROME: Rems = rems(3.5);

/// One row of a popup menu that does something, drawn with the pointer.
///
/// The same problem [`crate::action`] solves for buttons, in the one other place the
/// library leaves it: a `PopupMenu` row sets no cursor at all, so every menu in
/// this app drew the arrow over rows that act while the buttons an inch away
/// drew the pointer. Half the actions answering the pointer and half not is what
/// makes the cursor stop meaning anything.
///
/// **The content carries the cursor, stretched back over the row's own inset.**
/// The library gives no hook on the row itself — only on what goes inside it —
/// and content sitting within that inset leaves a strip at each end of every row
/// still drawing the arrow, which is the same half-rule one step smaller. So the
/// negative margin is not a layout trick: it is what makes the pointer's region
/// and the clickable region the same shape.
///
/// **Only for a row that acts.** A disabled entry keeps the library's default
/// and should, for the reason [`resting`] exists: a pointer over something that
/// refuses is a promise the control cannot keep.
#[expect(
    clippy::disallowed_methods,
    reason = "a menu row is a shared builder, and it gives the pointer"
)]
pub fn menu_row<E: IntoElement>(render: impl Fn(&mut Window, &mut App) -> E + 'static) -> MenuRow {
    MenuRow(PopupMenuItem::element(move |window, cx| {
        row_box().cursor_pointer().child(render(window, cx))
    }))
}

/// The box a row's content stands in: one line at the chrome size, as the
/// rows and controls around the menu are (the library letters every row a
/// step larger), never wider than [`MENU_ROW_MAX`], and free to shrink below
/// its content, which it clips.
///
/// **The bound is on the row, not only on the menu.** The library wraps each
/// row in boxes that grow to whatever their content asks, and a line of words
/// asks for its whole length, so a menu bounded alone stops at its edge while
/// its rows run on past it. Bounded here, a row asks for no more than the
/// menu gives; inside it, the words that give way ([`worded`], [`menu_entry`]'s
/// name) are cut on an ellipsis, and anything a caller draws that does not
/// give way is clipped at the row's end rather than drawn over the menu's
/// edge.
///
/// **It stretches back over the library's inset at both ends**, grown rather
/// than given the full width: a full width with a negative margin only moves
/// the box, and left a strip at the row's end outside it, drawing the arrow.
/// Inside, its content stands off the start by the inset again, and off the
/// end by the scrollbar's lane ([`crate::tokens::SCROLLBAR_W`]) rather than
/// the inset: the library lays a scrolling menu's scrollbar over the end of
/// its rows, so the end of every row's content is kept clear of it. Every menu
/// keeps the lane, scrolling or not, so a menu that grows long enough to
/// scroll does not move its rows' ends.
fn row_box() -> gpui::Div {
    div()
        .debug_selector(|| "menu-row".into())
        .h_flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .max_w(MENU_ROW_MAX)
        .overflow_hidden()
        .whitespace_nowrap()
        .mx(-MENU_INSET)
        .pl(MENU_INSET)
        .pr(crate::tokens::SCROLLBAR_W)
        .text_size(crate::tokens::CHROME_TEXT)
}

/// A row's words, named for assistive technology, on one line, giving way
/// first and cut on an ellipsis where the row's room ends.
///
/// No tooltip: these are what a press does, not the name of a thing, and a
/// row whose words are cut is a row too long for a menu.
fn worded(label: &SharedString) -> gpui::Stateful<gpui::Div> {
    said(label)
        .debug_selector(|| "menu-words".into())
        .flex_1()
        .min_w_0()
        .truncate()
        .child(label.clone())
}

/// A row that removes or deletes, `label` in the danger ink and cut where
/// the row's room ends, for a menu built row by row rather than through
/// [`Menu::removal`]. A removal stands last in its menu.
pub fn menu_removal(label: impl Into<SharedString>) -> MenuRow {
    let label = label.into();
    menu_row(move |_, cx| removal_words(label.clone(), cx))
}

/// A removal's words, in the danger ink.
pub(crate) fn removal_words(label: SharedString, cx: &App) -> gpui::Div {
    div()
        .debug_selector(|| "menu-words".into())
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(crate::status_ink(cx).danger)
        .child(label)
}

/// A menu row that does not act now: a refusal, or a line that is only
/// read. At the size [`menu_row`] letters its words, and with the library's
/// own cursor, since a pointer over it would promise a press.
pub fn menu_still<E: IntoElement>(
    render: impl Fn(&mut Window, &mut App) -> E + 'static,
) -> MenuRow {
    MenuRow(
        PopupMenuItem::element(move |window, cx| row_box().child(render(window, cx)))
            .disabled(true),
    )
}

/// A worded menu row that refuses, as [`menu_still`] draws one, saying `why`
/// in its tooltip wherever on the row the pointer rests, its inset counted.
pub fn menu_refused(label: impl Into<SharedString>, why: impl Into<SharedString>) -> MenuRow {
    let (label, why) = (label.into(), why.into());
    MenuRow(
        PopupMenuItem::element(move |_, _| {
            row_box()
                .id(ElementId::Name(format!("refused-{label}").into()))
                .child(worded(&label))
                .tooltip(crate::wrapping_tip(why.clone()))
        })
        .disabled(true),
    )
}

/// A plain worded menu row that does something.
///
/// The shape almost every entry in the app's menus has, so it is spelled once:
/// [`menu_row`] is for the rows that draw something other than a line of text.
pub fn menu_item(label: impl Into<SharedString>) -> MenuRow {
    let label = label.into();
    menu_row(move |_, _| worded(&label))
}

/// The box a worded row's words stand in, named for assistive technology.
///
/// The library names its own rows by their label, but a row drawn as an
/// element has none to give, so a menu of the app's rows read as nameless
/// items; the words' box carries the name instead.
fn said(label: &SharedString) -> gpui::Stateful<gpui::Div> {
    div()
        .id(ElementId::Name(label.clone()))
        .aria_label(label.clone())
}

/// A line in a menu that heads a group or says what the menu leaves out:
/// read, never pressed, at the size the menu's rows take. The library's own
/// label letters a step larger, over the rows it heads. It stands as tall as
/// a row, which the library sets for every row drawn as an element.
pub fn menu_label(label: impl Into<SharedString>) -> MenuRow {
    let label = label.into();
    menu_still(move |_, _| worded(&label))
}

/// A worded menu row that runs what a keymap command runs, showing that
/// command's key at its end, as a control bound to a command shows its key.
///
/// The library's own rows show a key only for its plain items, which take no
/// pointer; this is [`menu_item`] with the key looked up the way the library
/// looks it up, so a rebound key is the one shown. The row's press still goes
/// through `on_click`, which acts on what the menu is about. The key is
/// looked up as `action` is bound in `context`, for the reason
/// [`Named::named_with_action`](crate::Named::named_with_action) gives.
pub fn menu_command(
    label: impl Into<SharedString>,
    action: Box<dyn Action>,
    context: &'static str,
) -> MenuRow {
    let label = label.into();
    menu_row(move |window, _| {
        div()
            .h_flex()
            .items_center()
            .w_full()
            .gap_3()
            .min_w_0()
            .child(worded(&label))
            .children(crate::key_cap_for(action.as_ref(), Some(context), window).map(key_hint))
    })
}

/// A key at the end of a row, as a menu row letters it: the library's key in
/// its own quiet ink and small size, bare, with no fill and no edge, so a key
/// reads the same in every list.
pub fn key_hint(key: crate::KeyCap) -> crate::KeyCap {
    key.p_0()
        .flex_nowrap()
        .border_0()
        .bg(gpui::transparent_white())
}

/// What leads a [`menu_entry`]: a mark or a number, drawn on each frame.
type Lead = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// A menu row naming one thing a person picks or acts on: what
/// [`menu_entry`] makes, turned into a row by [`MenuEntry::acts`] or
/// [`MenuEntry::still`].
pub struct MenuEntry {
    id: ElementId,
    name: SharedString,
    lead: Option<Lead>,
    aside: Option<SharedString>,
    act: Option<SharedString>,
    heard: Option<SharedString>,
}

/// A menu row naming one thing a person picks or acts on, keyed `id`: an
/// optional lead (a mark, an issue's number), its name, an optional aside in
/// the meta ink (how long ago, *already open*) and an optional word at its
/// end for what a press does (*Stop*).
///
/// **Only the name gives way.** It is cut where the row's room ends and said
/// whole in its tooltip, as a cut name always is; the lead, the aside and the
/// act keep their widths, so a long name never pushes them past the menu's
/// edge. A row of these is what a menu of sessions, tasks or issues is built
/// from, rather than a [`menu_row`] that has to get each of those right
/// itself.
///
/// Assistive technology hears its act and its name (*Stop sleep 30*), or
/// what [`MenuEntry::heard`] gives.
pub fn menu_entry(id: impl Into<ElementId>, name: impl Into<SharedString>) -> MenuEntry {
    MenuEntry {
        id: id.into(),
        name: name.into(),
        lead: None,
        aside: None,
        act: None,
        heard: None,
    }
}

impl gpui::prelude::FluentBuilder for MenuEntry {}

impl MenuEntry {
    /// Led by `lead`: a mark in a [`crate::mark_slot`], or an issue's number.
    pub fn lead<E: IntoElement>(
        mut self,
        lead: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.lead = Some(Rc::new(move |window, cx| {
            lead(window, cx).into_any_element()
        }));
        self
    }

    /// With `words` after its name, in the meta ink, or the muted ink of a
    /// row that does not act.
    pub fn aside(mut self, words: impl Into<SharedString>) -> Self {
        self.aside = Some(words.into());
        self
    }

    /// Ending on `word`, what a press does.
    pub fn act(mut self, word: impl Into<SharedString>) -> Self {
        self.act = Some(word.into());
        self
    }

    /// Heard by assistive technology as `words`, where its lead is part of
    /// what names it (an issue's number before its title).
    pub fn heard(mut self, words: impl Into<SharedString>) -> Self {
        self.heard = Some(words.into());
        self
    }

    /// A row that acts, as [`menu_row`] draws one.
    pub fn acts(self) -> MenuRow {
        menu_row(self.drawn(true))
    }

    /// A row that does not act now, as [`menu_still`] draws one.
    pub fn still(self) -> MenuRow {
        menu_still(self.drawn(false))
    }

    /// The row's parts. Its aside takes the meta ink only on a row that acts:
    /// the library sets a still row's words in the muted ink, and the aside in
    /// the meta ink there would stand out over the name it is beside.
    fn drawn(self, acting: bool) -> impl Fn(&mut Window, &mut App) -> gpui::Div + 'static {
        let Self {
            id,
            name,
            lead,
            aside,
            act,
            heard,
        } = self;
        let heard = heard.unwrap_or_else(|| match &act {
            Some(act) => format!("{act} {name}").into(),
            None => name.clone(),
        });
        move |window, cx| {
            let lead = lead.as_ref().map(|lead| lead(window, cx));
            let meta = acting.then(|| crate::meta_ink(cx));
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .min_w_0()
                .children(lead.map(|lead| div().flex_none().child(lead)))
                .child(
                    crate::cut_name(id.clone(), name.clone())
                        .debug_selector(|| "menu-words".into())
                        .aria_label(heard.clone())
                        .flex_1(),
                )
                .children(aside.clone().map(|aside| {
                    div()
                        .flex_none()
                        .text_xs()
                        .when_some(meta, |aside, meta| aside.text_color(meta))
                        .child(aside)
                }))
                .children(act.clone().map(|act| {
                    div()
                        .debug_selector(|| "menu-entry-act".into())
                        .flex_none()
                        .child(act)
                }))
        }
    }
}

/// A menu that opens *below* its trigger, left-aligned to it.
///
/// **Below is where the library's top-left anchor already puts it**, with
/// its own quarter-rem nudge between the two, so this adds no offset. The
/// anchor names the trigger's top-left corner, but the positioner holding the
/// menu is an absolutely placed child of the block that also holds the
/// trigger, and its place in that block is under the trigger. An inset of a
/// trigger's height on top of that, written when the menu still landed over
/// its trigger, left every menu a whole button's height away from it.
/// The open state, the second-press close and the focus hand-off stay the
/// library's, and the click-out dismiss is the menu's own mouse-down-out.
///
/// **This mirrors the popover wiring inside
/// [`gpui_component::menu::DropdownMenu`]** -- the slot, the build-on-open,
/// the focus, the dismiss subscription -- and has to, because that wiring is
/// private to the library. Bumping the `gpui-component` rev means diffing
/// this function against it.
///
/// The menu entity is kept in window state and built once per open, not once
/// per frame: the content closure runs on every render while the popup is up,
/// and a menu rebuilt each frame forgets which row the keyboard was on.
/// Emptying the slot on dismiss is what lets the menu entity go, and the slot
/// itself is collected by the window a frame after the popup closes, since
/// nothing accesses it while closed. The dismiss listener holds the slot and
/// the popover only weakly, so a trigger that leaves the frame with its menu
/// open takes the menu with it.
///
/// # The id has to name what the menu acts on
///
/// Both the open state and that held menu are keyed by `id`, and **the rows
/// are frozen at the press**: they close over whatever the builder was handed
/// on the frame the menu opened. So an `id` that stays the same while the
/// thing underneath changes is a menu that survives the change with its old
/// rows and its old captures, now aimed at something else -- which for a row
/// that deletes is the wrong thing deleted. Nothing here can detect that, and
/// closing on any change is not the library's behaviour to give: what an `id`
/// carrying the session's or the project's identity buys instead is that the
/// key stops being accessed, so the window collects the state and the menu is
/// simply gone.
///
/// It must also differ from the trigger's own id, since the popover wraps the
/// trigger and two nested elements under one id collide.
///
/// The trigger is a button, or another of the library's pressable elements (a
/// sidebar header); a trigger that has to fill its slot gets `flex_1` or
/// `w_full` through the popover's `trigger_style`, which styles the wrapper
/// its parent lays out.
pub fn menu_below(
    id: impl Into<ElementId>,
    trigger: crate::Action,
    build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
) -> MenuBelow {
    let build: Build = Rc::new(build);
    let id = id.into();
    let slot_key = id.clone();
    MenuBelow(
        Popover::new(id)
            .appearance(false)
            .overlay_closable(false)
            .trigger(trigger.into_inner())
            .content(move |_, window, cx| {
                let slot = window.use_keyed_state((slot_key.clone(), "menu-below"), cx, |_, _| {
                    None::<Entity<PopupMenu>>
                });
                match slot.read(cx).clone() {
                    Some(menu) => menu,
                    None => {
                        let build = built(build.clone());
                        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
                            build(menu, window, cx)
                        });
                        slot.update(cx, |state, _| *state = Some(menu.clone()));
                        menu.focus_handle(cx).focus(window, cx);
                        // Weak, both: the listener lives as long as the menu,
                        // which the slot holds, so a strong capture of the slot
                        // is a cycle that keeps a menu open on a trigger that
                        // has gone from the frame alive for good.
                        let popover = cx.entity().downgrade();
                        window
                            .subscribe(&menu, cx, {
                                let slot = slot.downgrade();
                                move |_, _: &DismissEvent, window, cx| {
                                    _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
                                    _ = slot.update(cx, |state, _| *state = None);
                                }
                            })
                            .detach();
                        menu
                    }
                }
            }),
    )
}

/// An action and the menu of its alternatives as one control: `main` and a
/// caret half that opens `build`, joined edge to edge like the library's
/// `ButtonGroup`, the inner corners square.
///
/// **Not the library's `ButtonGroup` or `DropdownButton`.** A group takes
/// only buttons, so neither half can carry a menu; the split button builds
/// its caret half itself, past [`crate::action`], with the arrow cursor and
/// the library's size rather than the role's. So both halves come from the
/// caller, through `action`, at their role's size and one variant, and only
/// the joining and the menu are done here.
///
/// A caret standing apart beside its action reads as a second, unrelated
/// button; this is the one way to offer one.
///
/// **A seam in `surface`, the fill the control sits on, parts the halves.**
/// Each half answers the pointer on its own, and without it the two read as
/// one button that does two things depending on where it is pressed. Drawn in
/// the surface's own colour it reads as a cut through the control rather
/// than an edge on it, so no button gains an edge.
///
/// The seam is drawn by a box around the caret half, not by the caret's own
/// border: the library sets a button's border colour again on hover and on
/// press, which would fill the seam in exactly when the pointer is on it.
/// Outside the caret it also leaves the caret its whole square.
///
/// The caret half brings its own chevron as its icon. The library's dropdown
/// caret is turned off here, whatever the caller asked: a second chevron
/// crowds the square and pushes the first off centre.
///
/// It keeps its own width; a caller that wants it to fill a row widens the
/// joined pair and grows `main`, so the caret stays square.
pub fn split_action(
    id: impl Into<ElementId>,
    main: crate::Action,
    caret: crate::Action,
    surface: gpui::Hsla,
    anchor: Anchor,
    build: impl Fn(Menu, &mut Window, &mut MenuCx) -> Menu + 'static,
) -> gpui::Div {
    div()
        .h_flex()
        .items_center()
        .flex_none()
        .child(main.rounded_tr_none().rounded_br_none())
        .child(
            div().h_flex().border_l_1().border_color(surface).child(
                menu_below(
                    id,
                    caret
                        .dropdown_caret(false)
                        .rounded_tl_none()
                        .rounded_bl_none(),
                    build,
                )
                .anchor(anchor),
            ),
        )
}

#[cfg(test)]
mod tests;
