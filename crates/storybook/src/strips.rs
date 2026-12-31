//! The heads and strips stacked at one width, so their heights, their text
//! axes and the acts at their ends can be compared.

use crate::frame::Part;
use crate::layout::{frame, page, section};
use crate::rows::Case;
use crate::sample::SHORT;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div, relative,
};
use onehand_ui::tokens::PAGE_NARROW;
use onehand_ui::{
    ControlSize, Icon, Layout as _, Named as _, Quiet as _, Refuses as _, Short as _,
    ShortIcon as _, Strip, action, fit_row, meta_line, mode_strip, page_head, page_top, picker,
    strip, strip_control, tab, tab_list, workbench_strip,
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
        Case::Picked | Case::Acts | Case::Closes | Case::Refused => return None,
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
/// between two short ones, and a tab that does not fit wrapped under the
/// others rather than cut off.
pub(crate) fn issue_tabs(key: &str, title: &str) -> AnyElement {
    let chip = |i: usize, label: &str, chosen: bool| {
        tab(
            (SharedString::from(key.to_string()), i),
            label.to_string(),
            chosen,
        )
        .debug_selector({
            let marked = format!("{key}-tab-{i}");
            move || marked
        })
    };
    tab_list(format!("{key}-tabs"))
        .flex_wrap()
        .child(chip(0, "Description", false))
        .child(chip(1, title, true))
        .child(chip(2, "Work", false).count(3))
        .into_any_element()
}

/// A dock's bar of tabs as the Workbench draws its modes.
fn dock_tabs() -> AnyElement {
    let mode =
        |i: usize, name: &'static str, chosen: bool| tab(("strips-dock-tab", i), name, chosen);
    workbench_strip()
        .tabs()
        .child(
            tab_list("strips-dock-tabs")
                .child(mode(0, "Files", false))
                .child(mode(1, SHORT, true))
                .child(mode(2, "Issues", false)),
        )
        .into_any_element()
}

/// A strip with `SHORT` at its start and one control at its end.
fn filled(bar: Strip, key: &'static str, cx: &App) -> AnyElement {
    bar.child(div().flex_1().child(SHORT))
        .child(strip_control(key, Icon::Ellipsis, false, cx))
        .into_any_element()
}

/// One row of controls in ever less room, each part needed less than the one
/// before it.
fn fitted(cx: &App) -> AnyElement {
    let row = |i: usize, share: f32| {
        let chip = |id: &'static str, words: &'static str| {
            picker((id, i), words, false, ControlSize::Short, cx)
        };
        let mark = action(("strips-fit-mark", i))
            .quiet_icon(false, cx)
            .short_icon()
            .icon(Icon::Settings2)
            .named("Model: Opus 4.8");
        let field = cx.focus_handle();
        div()
            .w(relative(share))
            .h_flex()
            .gap_2()
            .child(chip("strips-fit-agent", "Claude Code").gives_way())
            .child(
                fit_row(format!("strips-fit-{i}"), field)
                    .part_or(chip("strips-fit-model", "Opus 4.8"), mark)
                    .part(chip("strips-fit-effort", "Default")),
            )
    };
    let shares = [1., 0.4, 0.3, 0.2];
    div()
        .v_flex()
        .w_full()
        .gap_2()
        .children((shares.into_iter().enumerate()).map(|(i, share)| row(i, share)))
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
            Some(filled(strip(), "strip-more", cx)),
        ),
        shown(
            "workbench_strip",
            "A bar inside the Workbench, inset as the tree rows under it, a line under it",
            Some(filled(workbench_strip(), "workbench-more", cx)),
        ),
        shown(
            "mode_strip",
            "A mode's own bar under the Workbench's strip, a step lower",
            Some(filled(mode_strip(), "mode-more", cx)),
        ),
        shown(
            "tabs",
            "A dock's bar of tabs, a line under it; a long name cut at the most a tab grows to",
            Some(dock_tabs()),
        ),
        shown(
            "fit_row",
            "Controls that give way in an order: the last goes first, each whole or as its mark",
            Some(fitted(cx)),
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
