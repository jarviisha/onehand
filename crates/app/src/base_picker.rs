//! The picker of the branch new work starts from, as the forms, a project's
//! page and Settings draw it.
//!
//! What is offered comes from the repository alone, so opening the menu waits
//! on no remote; the branch picked is fetched when the work starts.

use crate::controls::Refuses as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _, SharedString,
    Styled as _, Window,
};
use onehand_core::base::{Choices, StartFrom};
use std::rc::Rc;

/// How many branches the menu lists, latest first, before it says how many
/// it left out.
const BRANCHES_SHOWN: usize = 20;

/// The trigger's words with nothing to start from.
const CHOOSE: &str = "Choose a branch";

/// What the branch nobody chose is called: the remote's own default, named
/// where the repository knows it.
pub(crate) fn default_name(choices: &Choices) -> String {
    match &choices.default {
        Some(base) => format!("The remote's default ({base})"),
        None => "The remote's default".to_string(),
    }
}

/// What work asked to start `from` starts from, in words.
pub(crate) fn name(from: &StartFrom, choices: &Choices) -> String {
    match from {
        StartFrom::Default if choices.lacks_default() => CHOOSE.to_string(),
        StartFrom::Default => default_name(choices),
        StartFrom::Branch(base) => base.to_string(),
        StartFrom::Current => match &choices.current {
            Some(branch) => format!("Current branch ({branch})"),
            None => "Current commit".to_string(),
        },
        StartFrom::Kept(kept) => format!("{} as last fetched ({})", kept.name(), kept.said),
    }
}

/// The same as a chip of a page's strip says it, which stands under no title:
/// the branch by name, one nobody chose included.
fn chip_name(from: &StartFrom, choices: &Choices) -> String {
    let named = match from {
        StartFrom::Default if choices.lacks_default() => return CHOOSE.to_string(),
        StartFrom::Default => (choices.default.as_ref())
            .map_or_else(|| "the remote's default".to_string(), ToString::to_string),
        StartFrom::Current => (choices.current.clone()).unwrap_or_else(|| "this commit".into()),
        StartFrom::Branch(_) | StartFrom::Kept(_) => name(from, choices),
    };
    format!("From {named}")
}

/// Where a picker stands, which decides how it is drawn.
#[derive(Clone, Copy)]
pub(crate) enum Stands {
    /// Under its title in a form, at the size of the form's fields.
    InForm(onehand_ui::ControlSize),
    /// Beside the chips of a page's strip, as they are drawn.
    InStrip,
}

/// The menu's rows, and how many branches it leaves out: what stands for
/// nobody's choice first (`rule`), the checkout's own where `current` offers
/// it, then the branches, `picked` among them wherever it comes.
fn rows(
    choices: &Choices,
    rule: &StartFrom,
    picked: &StartFrom,
    current: bool,
) -> (Vec<StartFrom>, usize) {
    let nowhere = *rule == StartFrom::Default && choices.lacks_default();
    let mut rows: Vec<StartFrom> = (!nowhere).then(|| rule.clone()).into_iter().collect();
    rows.extend(current.then_some(StartFrom::Current));
    let mut branches: Vec<StartFrom> = choices
        .branches
        .iter()
        .cloned()
        .map(StartFrom::Branch)
        .filter(|branch| branch != rule)
        .collect();
    let past = branches.split_off(BRANCHES_SHOWN.min(branches.len()));
    let cut = past.iter().filter(|branch| *branch != picked).count();
    rows.extend(branches);
    // One past the cap, gone from the repository, or the copy a failed fetch
    // offered is still what is picked.
    if !rows.contains(picked) && !(nowhere && picked == rule) {
        rows.push(picked.clone());
    }
    (rows, cut)
}

/// A picker of what work starts from, set to `picked`, its menu headed by
/// `rule`, what it starts from when nobody picks, with the checkout's own
/// where `current` offers it. `then` is told the pick; none is taken while it
/// is `refused`, for the reason given.
#[allow(clippy::too_many_arguments)]
pub(crate) fn base_picker(
    id: impl Into<ElementId>,
    stands: Stands,
    choices: &Choices,
    rule: &StartFrom,
    picked: &StartFrom,
    current: bool,
    refused: Option<&'static str>,
    cx: &App,
    then: impl Fn(&StartFrom, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let id = id.into();
    let (size, set, words) = match stands {
        Stands::InForm(size) => (
            size,
            !(*picked == StartFrom::Default && choices.lacks_default()),
            name(picked, choices),
        ),
        Stands::InStrip => (
            onehand_ui::ControlSize::Short,
            false,
            chip_name(picked, choices),
        ),
    };
    let trigger = onehand_ui::picker((id.clone(), "trigger"), words.clone(), set, size, cx)
        // Its words are cut where its place is narrower than they are.
        .flex_shrink(1.)
        .min_w_0()
        .debug_selector(|| "base-picker".into());
    if refused.is_some() {
        return trigger.refuses(refused).into_any_element();
    }
    let (rows, cut) = rows(choices, rule, picked, current);
    let rows: Vec<(StartFrom, SharedString, bool)> = rows
        .into_iter()
        .map(|row| {
            let label = name(&row, choices).into();
            let checked = row == *picked;
            (row, label, checked)
        })
        .collect();
    let then = Rc::new(then);
    let gives_way = gpui::StyleRefinement::default()
        .flex()
        .min_w_0()
        .flex_shrink(1.);
    crate::controls::menu_below((id, "menu"), trigger.tooltip(words), move |menu, _, _| {
        // Longer than a small window is tall.
        let mut menu = menu.scrollable(true);
        for (row, label, checked) in &rows {
            let (row, then) = (row.clone(), then.clone());
            menu = menu.item(
                crate::controls::menu_item(label.clone())
                    .checked(*checked)
                    .on_click(move |_, window: &mut Window, cx: &mut App| then(&row, window, cx)),
            );
        }
        menu.cut(&onehand_ui::Cut::more(cut).of(onehand_ui::Noun::new("branch", "branches")))
    })
    .trigger_style(gives_way)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use onehand_core::base::Base;

    fn origin(branch: impl Into<String>) -> Base {
        Base {
            remote: Some("origin".into()),
            branch: branch.into(),
        }
    }

    fn choices(branches: usize) -> Choices {
        Choices {
            default: Some(origin("main")),
            current: Some("feat/x".into()),
            branches: (0..branches).map(|n| origin(format!("b{n}"))).collect(),
            origin: true,
        }
    }

    fn named(picked: &StartFrom, choices: &Choices, current: bool) -> (Vec<String>, usize) {
        let (rows, cut) = rows(choices, &StartFrom::Default, picked, current);
        (rows.iter().map(|row| name(row, choices)).collect(), cut)
    }

    #[test]
    fn the_rule_comes_first_then_the_checkouts_own_then_the_branches() {
        let (names, cut) = named(&StartFrom::Default, &choices(1), true);
        assert_eq!(
            names,
            [
                "The remote's default (origin/main)",
                "Current branch (feat/x)",
                "origin/b0"
            ]
        );
        assert_eq!(cut, 0);
        // Settings offers no checkout's own: a project is not set to `HEAD`.
        assert_eq!(named(&StartFrom::Default, &choices(1), false).0.len(), 2);
    }

    #[test]
    fn a_pick_past_the_cap_is_still_shown() {
        let last = StartFrom::Branch(origin("b24"));
        let (names, cut) = named(&last, &choices(25), false);
        assert_eq!((names.len(), cut), (22, 4));
        assert_eq!(names.last().unwrap(), "origin/b24");
    }

    #[test]
    fn with_nothing_to_follow_the_picker_asks_for_a_choice() {
        let local = Choices {
            branches: vec![Base {
                remote: None,
                branch: "main".into(),
            }],
            ..Choices::default()
        };
        assert_eq!(name(&StartFrom::Default, &local), CHOOSE);
        let (names, _) = named(&StartFrom::Default, &local, false);
        assert_eq!(names, ["main"]);
    }
}
