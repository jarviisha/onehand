//! The bar along the top of a region, and the control it carries.
//!
//! Every strip is one shape, so the conversation's header and the docks'
//! strips line up across a seam and read as one kind of thing: as tall as the
//! header, its words at the chrome size, what it names at the start and its
//! controls at the end. A mode's own bar, under the Workbench's strip, is the
//! one a step lower, so the two stacked do not read as the panel's twice.

use crate::tokens::{BAR_H, CHROME_TEXT, MODE_BAR_H, ROW_INSET};
use crate::{Layout as _, Paint as _, Quiet as _, ShortIcon as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, Rems, RenderOnce, SharedString,
    Styled as _, Window, div, rems,
};

/// The plain strip's room at each side.
const INSET: Rems = rems(0.75);
/// The room at each side of a bar whose parts bring a small control's inset
/// of their own, so its words still start at [`ROW_INSET`].
const TABS_INSET: Rems = rems(0.5);

/// A page's room at each side.
const PAGE_SIDE: Rems = rems(2.);

/// A strip, made by [`strip`], [`workbench_strip`] or [`mode_strip`]: a bar as
/// wide as its region, its parts apart, lettered at the chrome size in the
/// muted ink. What it names is written in full ink by the caller, first.
#[derive(IntoElement)]
pub struct Strip {
    height: Rems,
    inset: Rems,
    lined: bool,
    tabs: bool,
    selector: Option<SharedString>,
    children: Vec<AnyElement>,
}

/// The bar along the top of a region, [`crate::tokens::BAR_H`] tall, with no
/// line under it. A bar inside the Workbench is a [`workbench_strip`].
pub fn strip() -> Strip {
    Strip {
        height: BAR_H,
        inset: INSET,
        lined: false,
        tabs: false,
        selector: None,
        children: Vec::new(),
    }
}

/// A bar of a dock: a [`strip`] inset as the tree rows under it
/// ([`crate::tokens::ROW_INSET`]), so the bar's words and the rows' names
/// read down one edge, a line under it parting it from what it heads.
pub fn workbench_strip() -> Strip {
    Strip {
        inset: ROW_INSET,
        lined: true,
        ..strip()
    }
}

/// A mode's own bar under the Workbench's strip: a [`workbench_strip`]
/// [`crate::tokens::MODE_BAR_H`] tall.
pub fn mode_strip() -> Strip {
    Strip {
        height: MODE_BAR_H,
        ..workbench_strip()
    }
}

impl Strip {
    /// Holding tabs, or a select or a way back in their place, whose words
    /// start where a dock's rows do.
    pub fn tabs(mut self) -> Self {
        self.inset = TABS_INSET;
        self.tabs = true;
        self
    }

    /// Over a page, its name starting on the page's own edge.
    pub fn on_page(mut self) -> Self {
        self.inset = PAGE_SIDE;
        self
    }

    /// Inside a column that is inset already.
    pub fn flush(mut self) -> Self {
        self.inset = rems(0.);
        self
    }

    /// With no line under it, over content that fades out beneath it.
    pub fn fades(mut self) -> Self {
        self.lined = false;
        self
    }

    /// Findable by `selector` in a test's window.
    pub fn debug_selector(mut self, selector: impl FnOnce() -> String) -> Self {
        self.selector = Some(selector().into());
        self
    }
}

impl ParentElement for Strip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl RenderOnce for Strip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.palette();
        div()
            .when_some(self.selector, |strip, selector| {
                gpui::InteractiveElement::debug_selector(strip, move || selector.to_string())
            })
            .h_flex()
            .items_center()
            .flex_none()
            .w_full()
            .h(self.height)
            .px(self.inset)
            .map(|strip| match self.tabs {
                true => strip.gap_1(),
                false => strip.gap_2(),
            })
            .when(self.lined, |strip| {
                strip.border_b_1().border_color(p.border)
            })
            .text_size(CHROME_TEXT)
            .text_color(p.muted_foreground)
            .children(self.children)
    }
}

/// A strip's control: an icon with no words, a quiet ghost at a strip's size,
/// muted at rest and inked when hovered or `on`. The caller names it in a
/// tooltip, which an icon alone needs.
pub fn strip_control(
    id: impl Into<ElementId>,
    icon: impl Into<crate::Glyph>,
    on: bool,
    cx: &App,
) -> crate::Action {
    crate::action(id).quiet_icon(on, cx).short_icon().icon(icon)
}
