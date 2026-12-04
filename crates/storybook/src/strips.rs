//! The heads and strips stacked at one width, so their heights, their text
//! axes and the acts at their ends can be compared.

use crate::rows::Case;
use crate::sample::{SHORT, WIDE};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use onehand_ui::{
    Icon, Layout as _, Refuses as _, action, meta_line, mode_strip, page_head, page_top, strip,
    strip_control, tab_bar, tab_chip, workbench_strip,
};

/// A page's head named `title`, its one act in `case`, or `None` where the
/// case is not about an act a head can carry.
pub(crate) fn head(key: &str, title: &str, case: Case, cx: &App) -> Option<AnyElement> {
    let act = action(SharedString::from(format!("{key}-run"))).label("Run");
    let act = match case {
        Case::Plain => act,
        Case::Refusing => act.refuses(Some("Not while it runs")),
        Case::AtWork => act.loading(true),
        Case::Picked | Case::Acts => return None,
    };
    let line = meta_line("2 hours ago", cx);
    Some(
        page_head(
            title.to_string(),
            Some(line),
            vec![act.into_any_element()],
            cx,
        )
        .into_any_element(),
    )
}

/// A tab bar holding a tab named `title`, chosen, between two short ones.
pub(crate) fn tabs(key: &str, title: &str, cx: &App) -> AnyElement {
    let chip = |i: usize, label: &str, chosen: bool| {
        let label = SharedString::from(label.to_string());
        tab_chip(
            (SharedString::from(key.to_string()), i),
            label.clone(),
            label,
            chosen,
            cx,
        )
    };
    tab_bar(cx)
        .child(chip(0, "Files", false))
        .child(chip(1, title, true))
        .child(chip(2, "Issues", false))
        .into_any_element()
}

/// A strip with `SHORT` at its start and one control at its end.
fn filled(bar: gpui::Div, key: &'static str, cx: &App) -> AnyElement {
    bar.justify_between()
        .child(SHORT)
        .child(strip_control(key, Icon::Ellipsis, false, cx))
        .into_any_element()
}

/// Every head and strip, each under its builder's name.
pub(crate) fn strips(cx: &App) -> AnyElement {
    let named = |name: &'static str, drawn: AnyElement| {
        div()
            .v_flex()
            .gap_1()
            .child(meta_line(name, cx))
            .child(drawn)
    };
    let plain = head("strips", SHORT, Case::Plain, cx);
    let topped = head("strips-top", SHORT, Case::Plain, cx);
    div()
        .id("strips")
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .v_flex()
                .w(WIDE)
                .gap_6()
                .p_4()
                .children(plain.map(|plain| named("page_head", plain)))
                .children(
                    topped.map(|topped| {
                        named("page_top", page_top(None, [topped]).into_any_element())
                    }),
                )
                .child(named("strip", filled(strip(cx), "strip-more", cx)))
                .child(named(
                    "workbench_strip",
                    filled(workbench_strip(cx), "workbench-more", cx),
                ))
                .child(named("mode_strip", filled(mode_strip(cx), "mode-more", cx)))
                .child(named("tab_bar", tabs("strips-tabs", SHORT, cx))),
        )
        .into_any_element()
}
