//! What every page is built from: its head, a box with a title row, rows
//! parted by a line, and a pair of boxes set side by side while the column
//! holds two; and the projects a page about more than one of them lists.

use gpui::{App, Div, IntoElement, ParentElement, Rems, SharedString, Styled, div, rems};
use onehand_ui::Layout;
use std::path::PathBuf;
use std::rc::Rc;

/// What a project filter reads while it is not narrowing the list at all:
/// the workspace page's issues, or the Tasks page.
pub(crate) const ALL_PROJECTS: &str = "All projects";

/// One project as the workspace page lists it.
pub struct PageProject {
    pub label: SharedString,
    pub root: PathBuf,
    /// The host its folder is on; `None` for a folder on this machine.
    pub host: Option<onehand_core::workspace::HostName>,
    /// Its sessions, each with what to call it before its conversation has a
    /// name of its own.
    pub sessions: Vec<(u64, SharedString)>,
    /// Its branch and how much is changed, as the last `git status` sweep
    /// found them — `None` for a folder that is not a repository.
    pub git: Option<String>,
    /// The file its issues are kept in — `None` for a workspace bound to no
    /// storage, which keeps none.
    pub issues: Option<PathBuf>,
}

/// The width a page's box starts from before it grows into its row. Two fit
/// side by side within the page, and a narrower panel wraps them one under
/// the other.
const PAGE_CARD: Rems = rems(22.);

/// A box on a page, its title row, and rows parted by hairlines: the UI
/// crate's, so a feature crate's boxes are the same.
pub(crate) use onehand_ui::{page_card, ruled};

/// A page's head and the part that stays put over what scrolls, the UI
/// crate's so the Issues page starts as these pages do.
pub(crate) use onehand_ui::{page_head, page_search, page_top};

/// Two boxes or sections to a row where the column is wide enough, one under
/// the other where it is not, a page section's gap apart: the gap the column
/// leaves between pairs, so the boxes stand evenly whether they sit two to a
/// row or stack.
pub(crate) fn pair(left: impl IntoElement, right: impl IntoElement) -> Div {
    div()
        .h_flex()
        .flex_wrap()
        .items_start()
        .gap_6()
        .w_full()
        .child(div().flex_grow_1().flex_basis(PAGE_CARD).child(left))
        .child(div().flex_grow_1().flex_basis(PAGE_CARD).child(right))
}

/// A page's project filter: a picker named for the project the list is
/// narrowed to, opening on every project under "All projects", with the one
/// in force checked. `pick` hears the choice, `None` for all of them.
pub(crate) fn project_filter(
    id: &'static str,
    name: Option<SharedString>,
    projects: impl IntoIterator<Item = (SharedString, PathBuf)>,
    current: Option<PathBuf>,
    size: onehand_ui::ControlSize,
    pick: impl Fn(Option<PathBuf>, &mut App) + 'static,
    cx: &App,
) -> onehand_ui::MenuBelow {
    let choices: Vec<(SharedString, Option<PathBuf>)> =
        std::iter::once((ALL_PROJECTS.into(), None))
            .chain(
                projects
                    .into_iter()
                    .map(|(label, root)| (label, Some(root))),
            )
            .collect();
    let trigger = onehand_ui::picker(
        SharedString::from(format!("{id}-trigger")),
        name.unwrap_or_else(|| ALL_PROJECTS.into()),
        current.is_some(),
        size,
        cx,
    );
    let pick = Rc::new(pick);
    crate::controls::menu_below(id, trigger, move |mut menu, _, _| {
        for (label, only) in &choices {
            let (only, pick) = (only.clone(), pick.clone());
            menu = menu.item(
                crate::controls::menu_item(label.clone())
                    .checked(only == current)
                    .on_click(move |_, _, cx: &mut App| pick(only.clone(), cx)),
            );
        }
        menu
    })
}

/// `n` of `noun`, with the noun's plural where `n` is not one.
pub(crate) fn count_of(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        n => format!("{n} {noun}s"),
    }
}
