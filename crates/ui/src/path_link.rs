//! A path that opens its file, as a link.

use crate::{Action, Paint as _, action, tokens};
use gpui::{
    App, ElementId, InteractiveElement as _, ParentElement as _, SharedString, Styled as _, div,
};

/// `path` as a link that opens its file: in the code face at the code size,
/// as wide as its words, cut at its container's width and said whole on a
/// hover. It stands in a row, so only its words answer a press; the caller
/// says what that opens (`on_click`). For a test it marks itself as its `id`
/// and its words as `{id}-words`.
pub fn path_link(id: impl Into<ElementId>, path: impl Into<SharedString>, cx: &App) -> Action {
    let (id, path) = (id.into(), path.into());
    let marked = id.to_string();
    let words = format!("{marked}-words");
    action(id)
        .link()
        .debug_selector(move || marked)
        .gives_way()
        .accessibility_label(path.clone())
        .tooltip(path.clone())
        .child(
            div()
                .debug_selector(move || words)
                .min_w_0()
                .truncate()
                .font_family(cx.palette().mono_font_family)
                .text_size(tokens::CODE_TEXT)
                .child(path),
        )
}

#[cfg(test)]
mod tests;
