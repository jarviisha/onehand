//! The heads and strips stacked at one width, so their heights, their text
//! axes and the acts at their ends can be compared.

use crate::frame::Part;
use crate::layout::{frame, page, section};
use crate::rows::Case;
use crate::sample::SHORT;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};
use onehand_ui::tokens::CHROME_TEXT;
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    Icon, Layout as _, Paint as _, Refuses as _, Short as _, TAB_MAX_W, action, chosen_ink,
    meta_line, mode_strip, page_head, page_top, panel_tab_frame, strip, strip_control, tab_bar,
    tab_chip, workbench_strip,
};

/// A page's head named `title`, its one act in `case`, or `None` where the
/// case is not about an act a head can carry.
pub(crate) fn head(key: &str, title: &str, case: Case, cx: &App) -> Option<AnyElement> {
    let act = action(SharedString::from(format!("{key}-run")))
        .short()
        .label("Run");
    let act = match case {
        Case::Plain => act,
        Case::Refusing => act.refuses(Some("Not while it runs")),
        Case::AtWork => act.loading(true),
        Case::Picked | Case::Acts | Case::Closes => return None,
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

/// A row of tabs as an issue draws its own, the tab named `title` chosen
/// between two short ones: no cap, as the issue sets none, and a tab that
/// does not fit wrapped under the others rather than cut off.
pub(crate) fn issue_tabs(key: &str, title: &str, cx: &App) -> AnyElement {
    let chip = |i: usize, label: &str, chosen: bool| {
        let label = SharedString::from(label.to_string());
        tab_chip(
            (SharedString::from(key.to_string()), i),
            label.clone(),
            label,
            chosen,
            cx,
        )
        .debug_selector({
            let marked = format!("{key}-tab-{i}");
            move || marked
        })
        .pr_2()
    };
    div()
        .h_flex()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(chip(0, "Description", false))
        .child(chip(1, title, true))
        .child(chip(2, "Work", false))
        .into_any_element()
}

/// A dock's bar of tabs as the Workbench draws its modes: each tab a
/// `panel_tab_frame` capped at the most a tab may grow to, its name at the
/// chrome size in the tab's ink, cut where the cap ends.
fn dock_tabs(cx: &App) -> AnyElement {
    let tab = |i: usize, name: &'static str, chosen: bool| {
        let ink = match chosen {
            true => chosen_ink(cx),
            false => cx.palette().tab_foreground,
        };
        panel_tab_frame(("strips-dock-tab", i), chosen, cx)
            .max_w(TAB_MAX_W)
            .px_1()
            .child(
                action(("strips-dock-tab-words", i))
                    .words_only()
                    .short()
                    .min_w_0()
                    .text_size(CHROME_TEXT)
                    .text_color(ink)
                    .child(div().min_w_0().truncate().child(name)),
            )
    };
    tab_bar(cx)
        .child(tab(0, "Files", false))
        .child(tab(1, SHORT, true))
        .child(tab(2, "Issues", false))
        .into_any_element()
}

/// A strip with `SHORT` at its start and one control at its end.
fn filled(bar: gpui::Div, key: &'static str, cx: &App) -> AnyElement {
    bar.justify_between()
        .child(SHORT)
        .child(strip_control(key, Icon::Ellipsis, false, cx))
        .into_any_element()
}

/// Every head and strip in a section of its own, each framed at the page's
/// width so their heights and their ends can be compared.
pub(crate) fn strips(cx: &App) -> AnyElement {
    let shown = |name: &str, role: &str, sample: Option<AnyElement>| {
        let marked = format!("strips-{name}-sample");
        let sample = div()
            .debug_selector(move || marked.clone())
            .w_full()
            .children(sample);
        section(name, role, frame(sample, cx).w_full(), cx)
    };
    let topped = head("strips-top", SHORT, Case::Plain, cx)
        .map(|head| page_top(None, [head]).into_any_element());
    let sections = [
        shown(
            "page_head",
            Part::PageHead.role(),
            head("strips", SHORT, Case::Plain, cx),
        ),
        shown(
            "page_top",
            "What stays put at a page's top: its head, then its search, inset as the page's body",
            topped,
        ),
        shown(
            "strip",
            "The bar along the top of a region: what it names at its start, what it does at its end",
            Some(filled(strip(cx), "strip-more", cx)),
        ),
        shown(
            "workbench_strip",
            "A bar inside the Workbench, inset as the tree rows under it, a line under it",
            Some(filled(workbench_strip(cx), "workbench-more", cx)),
        ),
        shown(
            "mode_strip",
            "A mode's own bar under the Workbench's strip, a step lower",
            Some(filled(mode_strip(cx), "mode-more", cx)),
        ),
        shown(
            "tab_bar",
            "A dock's bar of tabs, a line under it; its tabs are panel_tab_frame, capped",
            Some(dock_tabs(cx)),
        ),
    ];
    page(
        "Heads and strips",
        "Each head and bar at one width, framed, so their heights, text axes and ends compare",
        PAGE_NARROW,
        div().v_flex().gap_6().children(sections),
        cx,
    )
}
