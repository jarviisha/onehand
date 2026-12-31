//! The question asked before something that cannot be taken back.
//!
//! A modal rather than a press that arms itself and waits for a second one. An
//! armed control reads as one that did nothing: the press lands, a toast says
//! something and fades, and a user who has looked away comes back to a row that
//! is one stray click from gone with no warning left on screen. A modal names
//! what is about to go and has to be answered before anything else in the
//! window can be.
//!
//! Here rather than in the app for the reason [`crate::action`] is: a feature
//! crate removes things too, and has to ask the way the window does.

use crate::Layout as _;
use crate::Overlays as _;
use crate::Paint as _;
use crate::Quiet as _;
use crate::{Refuses as _, action, status_ink};
use gpui::Styled as _;
use gpui::{App, Context, Entity, ParentElement as _, SharedString, Window};
use std::rc::Rc;

/// What the modal says, and what its two buttons read.
#[derive(Default)]
pub struct Confirm {
    /// Prefix of the two buttons' element ids, unique per question.
    pub id: &'static str,
    pub title: SharedString,
    pub description: SharedString,
    /// The danger-tinted word that goes ahead. The plain one always reads
    /// *Keep*, first.
    pub act: &'static str,
    /// What was found, a line each, under the description: in the danger
    /// ink when it refuses.
    pub lines: Vec<String>,
    /// What was found refuses it: the danger-tinted word is spent.
    pub refused: bool,
    /// A second, lesser way to go ahead, between *Keep* and `act`: asked
    /// through [`confirm_either_on`], which says which was pressed. Enter
    /// then answers `act`.
    pub alt: Option<&'static str>,
}

/// Which way a question with two ways ahead was answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The danger-tinted word.
    Act,
    /// The lesser one, [`Confirm::alt`].
    Alt,
}

/// Ask `ask`, and run `then` on `on` only when it is answered yes.
pub fn confirm_on<T: 'static>(
    on: Entity<T>,
    ask: Confirm,
    window: &mut Window,
    cx: &mut App,
    then: impl Fn(&mut T, &mut Window, &mut Context<T>) + 'static,
) {
    confirm_either_on(on, ask, window, cx, move |on, _, window, cx| {
        then(on, window, cx)
    });
}

/// Ask `ask`, and run `then` on `on` with the way it was answered, unless
/// it was answered *Keep*.
pub fn confirm_either_on<T: 'static>(
    on: Entity<T>,
    ask: Confirm,
    window: &mut Window,
    cx: &mut App,
    then: impl Fn(&mut T, Answer, &mut Window, &mut Context<T>) + 'static,
) {
    self::ask(ask, window, cx, move |answer, window, cx| {
        on.update(cx, |on, cx| then(on, answer, window, cx));
    });
}

/// Ask `ask`, and run `then` with the way it was answered, unless it was
/// answered *Keep*.
pub(crate) fn ask(
    ask: Confirm,
    window: &mut Window,
    cx: &mut App,
    then: impl Fn(Answer, &mut Window, &mut App) + 'static,
) {
    let then = Rc::new(then);
    window.open_alert(cx, move |alert, _, cx| {
        // Cloned per build: a dialog's builder runs again on every frame it
        // is on screen, so nothing captured here can be consumed by one.
        let answers = |answer: Answer| {
            let then = then.clone();
            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                window.close_dialog(cx);
                then(answer, window, cx);
            }
        };
        let ink = match ask.refused {
            true => status_ink(cx).danger,
            false => cx.palette().muted_foreground,
        };
        let go = action(SharedString::from(format!("{}-confirm", ask.id)))
            .danger()
            .label(ask.act);
        let go = match ask.refused {
            true => go.refuses(Some("What was found above stops it")),
            false => go.on_click(answers(Answer::Act)),
        };
        let mut alert = alert
            .title(ask.title.clone())
            .description(ask.description.clone());
        // A question with a lesser way ahead takes Enter as its danger word,
        // the one it is asked for; one with only that word keeps Enter
        // closing it, so a key held too long removes nothing.
        if ask.alt.is_some() && !ask.refused {
            alert = alert.enter_answers();
        }
        if !ask.lines.is_empty() {
            alert = alert.child(
                gpui::div().v_flex().gap_1().w_full().children(
                    ask.lines
                        .iter()
                        .map(|line| gpui::div().text_xs().text_color(ink).child(line.clone())),
                ),
            );
        }
        let keep = action(SharedString::from(format!("{}-keep", ask.id)))
            .quiet(cx)
            .label("Keep")
            .on_click(|_, window: &mut Window, cx: &mut App| window.close_dialog(cx));
        let foot = crate::dialog_actions(keep).primary(go);
        alert.actions(match ask.alt {
            Some(word) => foot.or(action(SharedString::from(format!("{}-alt", ask.id)))
                .secondary()
                .label(word)
                .on_click(answers(Answer::Alt))),
            None => foot,
        })
    });
}
