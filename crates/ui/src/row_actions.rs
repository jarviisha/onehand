//! A row's actions, shown only while they are wanted, in a slot that holds
//! its width so nothing beside it moves when they appear; and the ⋯ menu and
//! right-click menu that offer them, one list for both.

use crate::Named as _;
use crate::Quiet as _;
use crate::ShortIcon as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div,
};
use std::rc::Rc;

/// What a press on a row's act runs.
pub type Press = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One thing a row offers from its ⋯ and from a right-click on it, and, where
/// the row waits on the person for it, as a button beside them.
#[derive(Clone)]
pub struct RowAct {
    pub(crate) label: SharedString,
    pub(crate) danger: bool,
    pub(crate) press: Press,
    /// Why it cannot act now: kept in the menu and as a button, refusing,
    /// so neither changes its shape.
    pub(crate) refused: Option<SharedString>,
    /// What its button says it does, on a hover.
    pub(crate) tip: Option<SharedString>,
    /// Its work is still running, said on its button.
    pub(crate) loading: bool,
    /// Drawn as a button too, the row waiting on the person for it.
    pub(crate) answer: bool,
}

impl RowAct {
    pub fn new(label: impl Into<SharedString>, press: Press) -> Self {
        Self {
            label: label.into(),
            danger: false,
            press,
            refused: None,
            tip: None,
            loading: false,
            answer: false,
        }
    }

    /// One that cannot act now, for the reason given: listed, refusing.
    pub fn refuses(mut self, why: Option<impl Into<SharedString>>) -> Self {
        self.refused = why.map(Into::into);
        self
    }

    /// A removal, in the danger ink and after a separator.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// What its button says it does, on a hover.
    pub fn tip(mut self, words: Option<impl Into<SharedString>>) -> Self {
        self.tip = words.map(Into::into);
        self
    }

    /// Its work is still running.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// What the row waits on the person for: drawn as a button beside the
    /// row's `⋯` as well as in it, while `waits`. A removal never is: it is
    /// asked for in the menu alone.
    pub fn answer(mut self, waits: bool) -> Self {
        self.answer = waits;
        self
    }
}

/// `acts` as rows of `menu`, a removal parted from the rest by a separator.
pub fn row_menu_items(mut menu: crate::Menu, acts: &[RowAct]) -> crate::Menu {
    for (i, act) in acts.iter().enumerate() {
        let press = act.press.clone();
        let label = act.label.clone();
        if act.danger && i > 0 {
            menu = menu.separator();
        }
        // A refused one, a removal too, draws as any refused row does, saying
        // why on a hover, not in the danger ink that says it would remove.
        if let Some(why) = &act.refused {
            menu = menu.item(crate::menu_refused(label, why.clone()));
            continue;
        }
        let item = match act.danger {
            true => crate::menu_row(move |_, cx| crate::menu::removal_words(label.clone(), cx)),
            false => crate::menu_item(label),
        };
        menu = menu.item(item.on_click(move |event, window, cx| press(event, window, cx)));
    }
    menu
}

/// A row's ⋯: a quiet ellipsis at a row control's size, named `name`,
/// opening `acts` below it; `key` is unique to the row. The same acts go on
/// the row's right-click ([`row_menu_items`]), so the two never offer
/// different things.
pub fn row_more(
    key: impl Into<SharedString>,
    name: &'static str,
    acts: Rc<[RowAct]>,
    cx: &App,
) -> crate::MenuBelow {
    let key: SharedString = key.into();
    crate::menu_below(
        ElementId::Name(format!("{key}-menu").into()),
        crate::action(ElementId::Name(key))
            .quiet_icon(false, cx)
            .short_icon()
            .icon(crate::Icon::Ellipsis)
            .named(name),
        move |menu, _, _| row_menu_items(menu, &acts),
    )
}

/// A row's `⋯` offering `acts` (named `what`), in the slot at the row's end
/// that keeps its width, marked for a test as `{name}-slot`: shown while the
/// row in group `group` is hovered or the keyboard holds it on `focus`, or
/// always while `shown`. A press on it stays its own, never the row's.
pub(crate) fn more_slot(
    name: &SharedString,
    group: SharedString,
    shown: bool,
    focus: &FocusHandle,
    (what, acts): (&'static str, Rc<[RowAct]>),
    cx: &App,
) -> gpui::Div {
    let marked = format!("{name}-slot");
    div()
        .debug_selector(move || marked)
        .flex_none()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            hover_slot(
                group,
                shown,
                row_more(format!("{name}-more"), what, acts, cx),
            )
            .focus(focus),
        )
}

/// `surface` with `acts` on its right-click, the list its `⋯` opens; with
/// none, no menu at all, rather than one opening empty.
pub(crate) fn with_menu(
    surface: impl crate::ContextMenu,
    acts: Option<Rc<[RowAct]>>,
) -> AnyElement {
    match acts {
        Some(acts) => surface.context_menu(move |menu, _, _| row_menu_items(menu, &acts)),
        None => surface.into_any_element(),
    }
}

/// A row's actions, in a trailing slot that keeps its width: hidden until
/// the pointer is on the row named `group`, unless `shown` (the selected row,
/// one whose next action is earned, or one whose action is still running), so
/// nothing beside it moves when it appears.
///
/// A hidden slot is not painted, so its controls are no tab stops: a row the
/// keyboard should reach names its own focus handle with [`HoverSlot::focus`].
pub fn hover_slot(
    group: impl Into<SharedString>,
    shown: bool,
    child: impl IntoElement,
) -> HoverSlot {
    HoverSlot {
        group: group.into(),
        shown,
        focus: None,
        child: child.into_any_element(),
    }
}

/// What [`hover_slot`] draws. Resolved as it is drawn, because whether the
/// keyboard is on the row is known to the window, not to the caller.
#[derive(IntoElement)]
pub struct HoverSlot {
    group: SharedString,
    shown: bool,
    focus: Option<FocusHandle>,
    child: AnyElement,
}

impl HoverSlot {
    /// The row's own focus handle, a tab stop: the slot also shows while the
    /// keyboard holds the row or one of the slot's controls, so the row's
    /// actions are reached without the pointer. Only for the keyboard: a
    /// click that focused the row leaves the slot to the pointer.
    pub fn focus(mut self, row: &FocusHandle) -> Self {
        self.focus = Some(row.clone());
        self
    }
}

impl RenderOnce for HoverSlot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let keyed = self.focus.is_some_and(|row| {
            window.last_input_was_keyboard() && row.contains_focused(window, cx)
        });
        div()
            .flex_none()
            .when(!(self.shown || keyed), |slot| {
                slot.invisible().group_hover(self.group, |s| s.visible())
            })
            .child(self.child)
    }
}
