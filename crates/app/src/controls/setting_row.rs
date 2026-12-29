//! A setting's row of choices: what an agent offers for one of its
//! settings (a model, an effort), the one taken filled, with a first choice
//! for leaving it to whatever runs; and the rows of onehand's own permission
//! levels and plan switch. A workflow's agent step and a schedule pick from
//! them alike.

use crate::controls::Refuses as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement, ParentElement, SharedString, Styled, Window, div};
use onehand_ui::Layout as _;
use std::rc::Rc;

/// The most of an agent's values a setting's row draws before it counts
/// the rest.
const CHOICES_SHOWN: usize = 12;

/// What picking a choice does: `None` for the first choice, leaving the
/// setting to what runs.
pub(crate) type SettingPick = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;

/// A setting's row of choices: `run` (the step names none) first, then the
/// values offered, the one taken filled; a value taken that the agent does
/// not offer is marked: in the warning ink when `strict` (what was learned
/// decides it), muted otherwise (the run's check at the step does).
/// `offered` is `None` while what the agent offers is not known, and nothing
/// is marked.
/// In one filled track that wraps on a narrow panel; past [`CHOICES_SHOWN`]
/// a line says how many more.
#[allow(clippy::too_many_arguments)]
pub(crate) fn setting_row(
    id: String,
    run: &'static str,
    offered: Option<&[String]>,
    current: Option<&str>,
    strict: bool,
    refused: Option<&'static str>,
    pick: SettingPick,
    cx: &App,
) -> AnyElement {
    let known = offered.is_some();
    let (shown, more) = chips(offered.unwrap_or_default(), current);
    let chip = |n: usize, label: SharedString, to: Option<String>, on: bool, warned: bool| {
        let pick = pick.clone();
        let segment = match warned {
            true => onehand_ui::warned_segment,
            false => onehand_ui::segment,
        };
        segment(
            SharedString::from(format!("{id}-{n}")),
            label,
            on,
            // A page form's pickers stand at its inputs' height.
            onehand_ui::ControlSize::Tall,
            cx,
        )
        .refuses(refused)
        .on_click(move |_, window: &mut Window, cx: &mut App| pick(to.clone(), window, cx))
    };
    let chips = shown.into_iter().enumerate().map(|(n, (value, offered))| {
        let on = current == Some(value.as_str());
        match offered || !known {
            true => chip(n + 1, value.clone().into(), Some(value), on, false),
            false if strict => chip(
                n + 1,
                format!("{value} · not offered").into(),
                Some(value),
                on,
                true,
            )
            // A refusal keeps its own tooltip.
            .when(refused.is_none(), |chip| {
                chip.tooltip("The agent does not offer it: a run with it fails")
            }),
            // An option's values were learned under whatever model ran
            // then: one missing may be offered under the step's.
            false => chip(
                n + 1,
                format!("{value} · not seen").into(),
                Some(value),
                on,
                false,
            )
            .when(refused.is_none(), |chip| {
                chip.tooltip(
                    "Not among what the agent offered under the model it last ran; \
                     the run checks it when the step starts",
                )
            }),
        }
    });
    div()
        .v_flex()
        .gap_1()
        .child(onehand_ui::choice_track(
            std::iter::once(chip(0, run.into(), None, current.is_none(), false)).chain(chips),
            cx,
        ))
        .children(onehand_ui::cut_line(&onehand_ui::Cut::more(more), cx))
        .into_any_element()
}

/// What picking a level or a plan choice does: `None` for the first choice.
pub(crate) type Picked<T> = Rc<dyn Fn(Option<T>, &mut Window, &mut App)>;

/// The permission level a step or a schedule names: `run` first where it
/// may name none, then the four levels, the one taken filled.
pub(crate) fn level_row(
    id: String,
    run: Option<&'static str>,
    current: Option<onehand_core::chat::Permissions>,
    refused: Option<&'static str>,
    pick: Picked<onehand_core::chat::Permissions>,
    cx: &App,
) -> AnyElement {
    let levels = onehand_core::chat::Permissions::ALL
        .into_iter()
        .map(|level| (SharedString::from(level.label()), level));
    labelled_row(id, run, levels.collect(), current, refused, pick, cx)
}

/// Whether a step or a schedule plans first: `run` first where it may say
/// nothing, then *On* and *Off*.
pub(crate) fn plan_row(
    id: String,
    run: Option<&'static str>,
    current: Option<bool>,
    refused: Option<&'static str>,
    pick: Picked<bool>,
    cx: &App,
) -> AnyElement {
    let choices = vec![("On".into(), true), ("Off".into(), false)];
    labelled_row(id, run, choices, current, refused, pick, cx)
}

/// `run` where there is one, then `choices` by their labels, in one filled
/// track.
fn labelled_row<T: Copy + PartialEq + 'static>(
    id: String,
    run: Option<&'static str>,
    choices: Vec<(SharedString, T)>,
    current: Option<T>,
    refused: Option<&'static str>,
    pick: Picked<T>,
    cx: &App,
) -> AnyElement {
    let chip = |n: usize, label: SharedString, to: Option<T>| {
        let pick = pick.clone();
        onehand_ui::segment(
            SharedString::from(format!("{id}-{n}")),
            label,
            current == to,
            onehand_ui::ControlSize::Tall,
            cx,
        )
        .refuses(refused)
        .on_click(move |_, window: &mut Window, cx: &mut App| pick(to, window, cx))
    };
    let all = run
        .map(|run| (SharedString::from(run), None))
        .into_iter()
        .chain(
            choices
                .into_iter()
                .map(|(label, value)| (label, Some(value))),
        );
    onehand_ui::choice_track(
        all.enumerate().map(|(n, (label, to))| chip(n, label, to)),
        cx,
    )
    .into_any_element()
}

/// The values a row draws after its first choice, each with whether the
/// agent offers it: the first [`CHOICES_SHOWN`] offered, the one taken
/// even past them, and a value taken that is not offered last; and how many
/// offered values are left out.
fn chips(offered: &[String], current: Option<&str>) -> (Vec<(String, bool)>, usize) {
    let mut shown: Vec<(String, bool)> = offered
        .iter()
        .take(CHOICES_SHOWN)
        .map(|value| (value.clone(), true))
        .collect();
    if let Some(current) = current.filter(|current| !shown.iter().any(|(v, _)| v == current)) {
        shown.push((current.to_string(), offered.iter().any(|v| v == current)));
    }
    let drawn = shown.iter().filter(|(_, known)| *known).count();
    (shown, offered.len() - drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(n: usize) -> Vec<String> {
        (0..n).map(|v| format!("v{v}")).collect()
    }

    #[test]
    fn chips_show_what_is_offered() {
        let (shown, more) = chips(&values(2), Some("v1"));
        assert_eq!(
            shown,
            vec![("v0".to_string(), true), ("v1".to_string(), true)]
        );
        assert_eq!(more, 0);
    }

    #[test]
    fn a_value_not_offered_stays_marked() {
        let (shown, more) = chips(&values(1), Some("opus"));
        assert_eq!(
            shown,
            vec![("v0".to_string(), true), ("opus".to_string(), false)]
        );
        assert_eq!(more, 0);
        assert_eq!(
            chips(&[], Some("plan")).0,
            vec![("plan".to_string(), false)]
        );
    }

    #[test]
    fn chips_are_capped_and_the_one_taken_kept() {
        let offered = values(CHOICES_SHOWN + 3);
        let (shown, more) = chips(&offered, None);
        assert_eq!((shown.len(), more), (CHOICES_SHOWN, 3));
        let last = offered.last().unwrap();
        let (shown, more) = chips(&offered, Some(last));
        assert_eq!(shown.last(), Some(&(last.clone(), true)));
        assert_eq!((shown.len(), more), (CHOICES_SHOWN + 1, 2));
    }
}
