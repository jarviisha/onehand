//! A box on a page: its title row, and the box that lists things, whose
//! empty line, rows parted by hairlines and cut line it lays out itself.

use crate::{Cut, cut_line, meta_line};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Rems, RenderOnce, SharedString, Styled as _, Window, div, rems,
};
use gpui_component::{ActiveTheme as _, StyledExt as _};

/// The height of a box's title row.
const PAGE_TITLE_H: Rems = rems(1.75);

/// A box on a page: its title in semibold with a muted count beside it, an
/// optional control at the far end, and whatever it holds below.
pub fn page_card(
    title: impl Into<CardTitle>,
    count: Option<usize>,
    control: Option<AnyElement>,
    cx: &App,
) -> Div {
    crate::card_box(cx).child(card_title(title, count, control, cx))
}

/// What a box's heading says: words, which it cuts where the box is narrow
/// and says whole in a tooltip, or a heading drawn by its caller (a mark
/// before its words, an ink of its own), which it clips.
pub enum CardTitle {
    Words(SharedString),
    Drawn(AnyElement),
}

impl From<&'static str> for CardTitle {
    fn from(words: &'static str) -> Self {
        Self::Words(words.into())
    }
}

impl From<String> for CardTitle {
    fn from(words: String) -> Self {
        Self::Words(words.into())
    }
}

impl From<SharedString> for CardTitle {
    fn from(words: SharedString) -> Self {
        Self::Words(words)
    }
}

impl From<Div> for CardTitle {
    fn from(drawn: Div) -> Self {
        Self::Drawn(drawn.into_any_element())
    }
}

/// A box's heading: the title in semibold, a muted count beside it and an
/// optional control at the far end. The title gives way first, so a long one
/// never pushes the count or the control out of the box. Worded titles key
/// their tooltip by their words, so no two boxes in one view share a title.
pub fn card_title(
    title: impl Into<CardTitle>,
    count: Option<usize>,
    control: Option<AnyElement>,
    cx: &App,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let title = match title.into() {
        CardTitle::Words(words) => {
            crate::cut_name(ElementId::Name(format!("card-title-{words}").into()), words)
                .into_any_element()
        }
        CardTitle::Drawn(drawn) => div()
            .min_w_0()
            .overflow_hidden()
            .child(drawn)
            .into_any_element(),
    };
    let title = div()
        .debug_selector(|| "card-title".into())
        .min_w_0()
        .font_semibold()
        .child(title);
    div()
        .h_flex()
        .items_center()
        .gap_2()
        // The control's own height must not change the title row's, or a box
        // with a filter sits taller than the one beside it.
        .h(PAGE_TITLE_H)
        .child(title)
        .children(count.map(|n| {
            div()
                .debug_selector(|| "card-count".into())
                .text_xs()
                .text_color(muted)
                .child(n.to_string())
        }))
        .child(div().flex_1())
        .children(control.map(|control| div().flex_none().child(control)))
}

/// Rows in a box, a hairline between each two: the line on a wrapper of the
/// row's own, so a row's focus ring moves nothing.
pub fn ruled(rows: impl IntoIterator<Item = AnyElement>, cx: &App) -> Div {
    let rule = cx.theme().border;
    div()
        .v_flex()
        .children(rows.into_iter().enumerate().map(|(i, row)| {
            div()
                .when(i > 0, |line| line.border_t_1().border_color(rule))
                .child(row)
                .into_any_element()
        }))
}

/// A box on a page listing things, titled `title`. Its parts mark
/// themselves for a test as `{title}-empty` and `{title}-cut`.
pub fn list_box(title: impl Into<SharedString>) -> ListBox {
    ListBox {
        title: title.into(),
        count: None,
        control: None,
        rows: Vec::new(),
        empty: None,
        cut: None,
        waiting: None,
        note: None,
        failed: Vec::new(),
    }
}

/// What [`list_box`] draws.
#[derive(IntoElement)]
pub struct ListBox {
    title: SharedString,
    count: Option<usize>,
    control: Option<AnyElement>,
    rows: Vec<AnyElement>,
    empty: Option<SharedString>,
    cut: Option<Cut>,
    waiting: Option<AnyElement>,
    note: Option<SharedString>,
    failed: Vec<SharedString>,
}

impl ListBox {
    /// How many things it holds, beside its title.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// The one control at its title row's end.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// Its rows, parted by hairlines.
    pub fn rows(mut self, rows: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// What it says while it holds no rows.
    pub fn empty(mut self, words: impl Into<SharedString>) -> Self {
        self.empty = Some(words.into());
        self
    }

    /// What its cap left out.
    pub fn cut(mut self, cut: Cut) -> Self {
        self.cut = Some(cut);
        self
    }

    /// Its content is on its way: `line` (a [`waiting_line`](crate::waiting_line))
    /// stands in place of its rows and of its empty line.
    pub fn waiting(mut self, line: impl IntoElement) -> Self {
        self.waiting = Some(line.into_any_element());
        self
    }

    /// What went wrong reading what it lists, in the warning ink, over
    /// whatever it still lists. Each call adds a line.
    pub fn failed(mut self, words: impl Into<SharedString>) -> Self {
        self.failed.push(words.into());
        self
    }

    /// A standing note under its rows, in meta text.
    pub fn note(mut self, words: impl Into<SharedString>) -> Self {
        self.note = Some(words.into());
        self
    }
}

impl RenderOnce for ListBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ListBox {
            title,
            count,
            control,
            rows,
            empty,
            cut,
            waiting,
            note,
            failed,
        } = self;
        // The lines stand on the rows' text axis, inside the row's inset.
        let line = |mark: String, line: AnyElement| {
            div()
                .px_2()
                .debug_selector(move || mark.clone())
                .child(line)
        };
        let note = note.map(|words| line(format!("{title}-note"), meta_line(words, cx)));
        let warning = crate::status_ink(cx).warning;
        let failed: Vec<_> = failed
            .into_iter()
            .map(|words| {
                line(
                    format!("{title}-failed"),
                    div()
                        .text_xs()
                        .text_color(warning)
                        .child(words)
                        .into_any_element(),
                )
            })
            .collect();
        if let Some(waiting) = waiting {
            return page_card(title.clone(), count, control, cx)
                .children(failed)
                .child(line(format!("{title}-waiting"), waiting))
                .children(note);
        }
        let empty = match rows.is_empty() {
            true => empty.map(|words| line(format!("{title}-empty"), meta_line(words, cx))),
            false => None,
        };
        let cut = cut.and_then(|cut| {
            let above = cut.stands_above();
            cut_line(&cut, cx).map(|drawn| (above, line(format!("{title}-cut"), drawn)))
        });
        let (above, below) = match cut {
            Some((true, cut)) => (Some(cut), None),
            Some((false, cut)) => (None, Some(cut)),
            None => (None, None),
        };
        page_card(title, count, control, cx)
            .children(failed)
            .children(empty)
            .children(above)
            .when(!rows.is_empty(), |card| card.child(ruled(rows, cx)))
            .children(below)
            .children(note)
    }
}

/// What stops a page's form being sent, in one box in its body: on the
/// danger tint, led by the warning mark, one sentence a line; nothing while
/// nothing does.
pub fn problems(
    lines: impl IntoIterator<Item = impl Into<SharedString>>,
    cx: &App,
) -> Option<AnyElement> {
    let lines: Vec<SharedString> = lines.into_iter().map(Into::into).collect();
    (!lines.is_empty()).then(|| {
        tinted_lines(
            crate::Icon::TriangleAlert,
            crate::status_ink(cx).danger,
            lines,
            cx,
        )
        .w_full()
        .px_3()
        .py_2()
        .rounded(cx.theme().radius_lg)
        .into_any_element()
    })
}

/// What stops a page's form being sent, where its submit stands in the
/// page's head: in a bar along the page's foot, its whole width, on the
/// danger tint led by the warning mark; nothing while nothing does.
pub fn problems_bar(
    lines: impl IntoIterator<Item = impl Into<SharedString>>,
    cx: &App,
) -> Option<AnyElement> {
    let lines: Vec<SharedString> = lines.into_iter().map(Into::into).collect();
    (!lines.is_empty()).then(|| {
        foot_bar(
            crate::Icon::TriangleAlert,
            crate::status_ink(cx).danger,
            lines,
            cx,
        )
    })
}

/// A note that stands while a page's form does (that it is only read), in
/// a bar along the page's foot on the accent's tint, led by the info mark.
pub fn note_bar(lines: impl IntoIterator<Item = impl Into<SharedString>>, cx: &App) -> AnyElement {
    let lines = lines.into_iter().map(Into::into).collect();
    foot_bar(crate::Icon::Info, cx.theme().foreground, lines, cx)
}

/// Across the page's foot, on its kind's tint, so it reads as one standing
/// condition of the whole form rather than of the column it sits in.
fn foot_bar(icon: crate::Icon, base: gpui::Hsla, lines: Vec<SharedString>, cx: &App) -> AnyElement {
    tinted_lines(icon, base, lines, cx)
        .flex_none()
        .w_full()
        .px_8()
        .py_3()
        .into_any_element()
}

/// Lines on the tint of `base`, `icon` slotted on the first.
fn tinted_lines(icon: crate::Icon, base: gpui::Hsla, lines: Vec<SharedString>, cx: &App) -> Div {
    let tint = crate::tint(base, cx);
    // One line's height, set on the box and on the mark's slot, so the mark
    // stands centred on the first line however many follow it.
    let line = rems(crate::tokens::CHROME_TEXT.0 * crate::tokens::LEADING);
    div()
        .h_flex()
        .items_start()
        .gap_2()
        .text_size(crate::tokens::CHROME_TEXT)
        .line_height(line)
        .bg(tint.fill)
        .text_color(tint.ink)
        .child(crate::mark_slot(crate::glyph(icon).beside_chrome()).h(line))
        .child(
            div()
                .v_flex()
                .gap_1()
                .min_w_0()
                .children(lines.into_iter().map(|line| div().child(line))),
        )
}

#[cfg(test)]
mod tests;
