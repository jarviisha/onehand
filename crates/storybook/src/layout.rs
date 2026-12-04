//! How the storybook presents what it shows: a page centred in the room
//! beside the list, a section per builder (its name as the API spells it, a
//! line on its role, then its samples), and a light frame around each sample.
//!
//! The storybook's own words always stand outside a frame, and what is shown
//! always inside one, so its own head is never taken for a page head on show.
//! One frame per sample and nothing boxed around it: the section is told by
//! the gap, the sample by its frame.

use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{Layout as _, Paint as _, meta_line, surface_title};

/// The head of a storybook page: what it shows and how to read it. No
/// hairline under it, unlike a page head, which it must not be taken for.
pub(crate) fn heading(title: &str, about: &str, cx: &App) -> AnyElement {
    div()
        .v_flex()
        .gap_1()
        .child(surface_title(title.to_string()))
        .child(meta_line(about.to_string(), cx))
        .into_any_element()
}

/// A page of the storybook, keyed `id`: its head, then `body`, in a column
/// [`PAGE_NARROW`] at most, centred in the room beside the list and inset at
/// its sides. It scrolls down; its samples fit the narrowest window.
pub(crate) fn page(
    id: &'static str,
    title: &str,
    about: &str,
    body: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let column = div()
        .debug_selector(|| "page-column".into())
        .v_flex()
        .w_full()
        .max_w(PAGE_NARROW)
        .gap_10()
        .child(heading(title, about, cx))
        .child(body);
    // A plain box scrolls; the column centred inside it.
    div()
        .id(id)
        .size_full()
        .overflow_y_scroll()
        .child(div().h_flex().justify_center().px_8().py_6().child(column))
        .into_any_element()
}

/// A builder's section: its name as the API spells it, a line on its role,
/// then `body`.
pub(crate) fn section(name: &str, role: &str, body: impl IntoElement, cx: &App) -> AnyElement {
    div()
        .v_flex()
        .gap_3()
        .child(
            div()
                .v_flex()
                .gap_0p5()
                .child(
                    div()
                        .font_family(cx.palette().mono_font_family)
                        .font_semibold()
                        .child(SharedString::from(name.to_string())),
                )
                .child(meta_line(role.to_string(), cx)),
        )
        .child(body)
        .into_any_element()
}

/// The light edge around one sample, in the ink a page's box takes (the
/// plain border is too near the page's fill in dark to show). Drawn outside
/// what it holds and a step off it, so a sample keeps the whole of its width
/// and a hairline the sample draws on its own edge is not lost in the frame's.
pub(crate) fn frame(sample: impl IntoElement, cx: &App) -> gpui::Div {
    edged(sample, cx.palette().input, cx)
}

/// What stands beside a frame and must line up with it (a column's name, a
/// note where there is no sample): the same edge and step, unseen.
pub(crate) fn unframed(words: impl IntoElement, cx: &App) -> gpui::Div {
    edged(words, cx.palette().transparent, cx)
}

fn edged(held: impl IntoElement, ink: gpui::Hsla, cx: &App) -> gpui::Div {
    div()
        .flex_none()
        .p_1()
        .border_1()
        .border_color(ink)
        .rounded(cx.palette().radius_lg)
        .overflow_hidden()
        .child(held)
}

/// One sample under the name of the state it is in.
pub(crate) fn state(label: &str, sample: impl IntoElement, cx: &App) -> AnyElement {
    div()
        .v_flex()
        .gap_1()
        .child(meta_line(label.to_string(), cx))
        .child(sample)
        .into_any_element()
}

/// Small samples side by side, each under the name of its state and
/// unframed: a control's own edge and fill are what is looked at, and a frame
/// around each only crowds them. A sample as wide as the page takes
/// [`framed`], where its edges are what tell.
pub(crate) fn states(samples: Vec<(&str, AnyElement)>, cx: &App) -> AnyElement {
    div()
        .h_flex()
        .flex_wrap()
        .items_start()
        .gap_4()
        .children(
            samples
                .into_iter()
                .map(|(label, sample)| state(label, sample, cx)),
        )
        .into_any_element()
}

/// One sample in its frame, as wide as the page.
pub(crate) fn framed(sample: impl IntoElement, cx: &App) -> AnyElement {
    frame(div().w_full().child(sample), cx)
        .w_full()
        .into_any_element()
}

#[cfg(test)]
mod tests;
