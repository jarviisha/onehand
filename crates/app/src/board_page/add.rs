//! *Add issue…* at the Backlog's head: a menu of the project's issues a
//! person may put on the board, which `onehand_core::board::addable` says;
//! picking one adds it to the Backlog through the boards' carrier.

use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::StyledExt as _;
use onehand_core::board::{Board, addable};
use onehand_core::connector::Connector;
use onehand_core::issues::Issues;
use onehand_core::project::ProjectId;
use onehand_ui::{Quiet as _, Refuses as _, Short as _};

/// How many issues the menu lists before it says how many more there are:
/// a menu is scanned, not searched, and an issue past these is added from
/// the issue itself.
pub(super) const ADD_SHOWN: usize = 50;

/// How much of an issue's title a row of the menu says: a line's worth, so
/// the menu stays within the width the library gives a menu.
const ADD_TITLE_CHARS: usize = 60;

/// One row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Pick {
    /// An issue to add, by its number and title.
    Issue(u64, SharedString),
    /// How many addable issues the menu leaves out.
    More(usize),
    /// No issue can be added.
    Nothing,
}

impl Pick {
    /// What a row that only says something says.
    pub(super) fn words(&self) -> Option<String> {
        match self {
            Self::Issue(..) => None,
            Self::More(n) => Some(format!("{n} more: add them from the issue")),
            Self::Nothing => Some("No open issue to add".to_string()),
        }
    }
}

/// The menu's rows for `board`, of `issues` kept in step with `forge`: the
/// first [`ADD_SHOWN`] addable issues, then how many more, or that there is
/// none.
pub(super) fn picks(
    issues: &Issues,
    forge: Option<&'static dyn Connector>,
    board: &Board,
) -> Vec<Pick> {
    let all = addable(issues, forge, board);
    if all.is_empty() {
        return vec![Pick::Nothing];
    }
    let hidden = all.len().saturating_sub(ADD_SHOWN);
    (all.iter().take(ADD_SHOWN))
        .map(|issue| Pick::Issue(issue.number(), issue.title().to_string().into()))
        .chain((hidden > 0).then_some(Pick::More(hidden)))
        .collect()
}

/// *Add issue…* for project `id`'s board, opening `picks` below it; refusing
/// with the reason while the issues are not read.
pub(super) fn add_issue(
    id: &ProjectId,
    picks: Result<Vec<Pick>, String>,
    cx: &App,
) -> gpui::AnyElement {
    let trigger = crate::controls::action("board-add-issue")
        .short()
        .quiet(cx)
        .label("Add issue…");
    let picks = match picks {
        Ok(picks) => picks,
        Err(why) => return trigger.refuses(Some(why)).into_any_element(),
    };
    let id = id.clone();
    // Keyed by the project, so a menu left open never adds to another board.
    let key = format!("board-add-issue-{}-menu", id.as_str());
    crate::controls::menu_below(key, trigger, move |menu, _, cx| {
        let meta = crate::theme::meta_ink(cx);
        // Longer than a menu's height: its rows past the bottom are reached
        // by scrolling.
        let menu = menu.scrollable(true);
        picks.iter().fold(menu, |menu, pick| match pick {
            Pick::Issue(number, title) => {
                let (number, id) = (*number, id.clone());
                let said = crate::rail::ellipsize(title, ADD_TITLE_CHARS);
                let cut = said != *title;
                let whole = title.clone();
                let row = crate::controls::menu_row(move |_: &mut Window, _: &mut App| {
                    let whole = whole.clone();
                    let row = div()
                        .id(SharedString::from(format!("board-add-{number}")))
                        .aria_label(format!("#{number} {whole}"))
                        .h_flex()
                        .gap_2()
                        .child(div().text_color(meta).child(format!("#{number}")))
                        .child(said.clone());
                    // Cut at a count of characters, so said whole on a hover.
                    match cut {
                        true => row.tooltip(onehand_ui::tip(move |window, cx| {
                            gpui_component::tooltip::Tooltip::new(whole.clone()).build(window, cx)
                        })),
                        false => row,
                    }
                });
                menu.item(row.on_click(move |_, window: &mut Window, cx: &mut App| {
                    crate::board::add(&id, number, window, cx)
                }))
            }
            Pick::More(_) => {
                let line = pick.words().unwrap_or_default();
                menu.separator().item(crate::controls::menu_label(line))
            }
            Pick::Nothing => menu.item(crate::controls::menu_label(
                pick.words().unwrap_or_default(),
            )),
        })
    })
    .into_any_element()
}

#[cfg(test)]
mod tests;
