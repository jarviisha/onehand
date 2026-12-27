//! The marks down the conversation's left margin, one per prompt: where the
//! reader is among them, and one press to any.

use super::{ChatPane, SIDE_MARGIN, SIDE_MARGIN_NARROW};
use crate::chat::session::ChatSession;
use crate::chat::transcript;
use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Rems,
    Styled as _, div, rems,
};
use onehand_core::chat::{ChatItem, PromptPlace, TurnEnding};
use onehand_ui::{Layout as _, Paint as _};

/// From one mark to the next, and the least that closes to where the panel is
/// too short for them all: still tall enough to press.
const MARK_PITCH: Rems = rems(1.);
const MARK_PITCH_LEAST: Rems = rems(0.75);
/// How wide a mark is pressed, where the margin has it: past the margin it
/// would take presses from the text.
const MARK_HIT_W: Rems = rems(1.625);
/// A mark's line, off the panel's edge; the one being read is longer, so it
/// is told by more than its ink.
const MARK_INSET: Rems = rems(0.25);
/// Nearer that edge in a narrow panel, whose margin the longer line fills.
const MARK_INSET_NARROW: Rems = rems(0.125);
const MARK_W: Rems = rems(0.375);
const MARK_READ_W: Rems = rems(0.625);
const MARK_LINE: Rems = rems(0.125);
/// How much of a prompt a mark's tooltip says.
const PROMPT_SAID: usize = 160;

impl ChatPane {
    /// The marks between the panel's top and what stands `foot` over its
    /// bottom; `rem` is the pane's own, zoomed.
    ///
    /// Placed by the box they stood in last frame, and drawn once more
    /// whenever that has changed.
    pub(super) fn prompt_marks(
        &self,
        session: &Entity<ChatSession>,
        foot: Pixels,
        narrow: bool,
        rem: Pixels,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let (pane, seen) = (self.handle.clone(), self.marks_box.clone());
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom(foot)
            .overflow_hidden()
            .v_flex()
            .justify_center()
            .children(self.marks(session, narrow, rem, cx).into_iter().flatten())
            .child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        if seen.replace(bounds.size) != bounds.size {
                            cx.defer(move |cx| {
                                let _ = pane.update(cx, |_: &mut Self, cx| cx.notify());
                            });
                        }
                    },
                    |_, _: (), _, _| {},
                )
                .absolute()
                .size_full(),
            )
    }

    fn marks(
        &self,
        session: &Entity<ChatSession>,
        narrow: bool,
        rem: Pixels,
        cx: &Context<Self>,
    ) -> Option<Vec<gpui::AnyElement>> {
        let viewport = &self.active_conversation()?.viewport;
        let prompts = viewport.prompts();
        let read = viewport.prompt_read()?;
        let count = prompts.len();
        let gpui::Size {
            width: list_w,
            height: tall,
        } = self.marks_box.get();
        // Whole pixels: a part of one is rounded up mark by mark, and many
        // marks then run past the room they were given.
        let least = MARK_PITCH_LEAST.to_pixels(rem).ceil();
        // ponytail: past what fits, only the marks round the one read are
        // drawn, and nothing says so yet: the list behind the cut ends does.
        let fits = ((tall / least).max(0.) as usize).min(count);
        if fits == 0 {
            return None;
        }
        let pitch = (tall / fits as f32)
            .floor()
            .clamp(least, MARK_PITCH.to_pixels(rem).ceil());
        let from = read.saturating_sub(fits / 2).min(count - fits);
        let (margin, inset) = match narrow {
            true => (SIDE_MARGIN_NARROW, MARK_INSET_NARROW),
            false => (SIDE_MARGIN, MARK_INSET),
        };
        let beside = (list_w - transcript::CONTENT_COLUMN.to_pixels(rem)).max(gpui::px(0.)) / 2.;
        let hit_w = MARK_HIT_W
            .to_pixels(rem)
            .min(beside + margin.to_pixels(rem));

        let ink = cx.palette();
        let danger = onehand_ui::status_ink(cx).danger;
        let chat = session.read(cx).chat();
        let marks = (from..from + fits).map(|ix| {
            let prompt = prompts[ix];
            let here = ix == read;
            let failed = prompt.ending == TurnEnding::Failed;
            let line = match (failed, here) {
                (true, _) => danger,
                (false, true) => ink.foreground,
                (false, false) => ink.muted_foreground.opacity(0.55),
            };
            let pointed = if failed { danger } else { ink.foreground };
            let group = gpui::SharedString::from(format!("prompt-mark-{ix}"));
            crate::controls::action(("prompt-mark", ix))
                .words_only()
                .pointer_only()
                .debug_selector(move || format!("prompt-mark-{ix}"))
                .group(group.clone())
                .w(hit_w)
                .h(pitch)
                .accessibility_label(format!(
                    "Prompt {} of {count}{}",
                    ix + 1,
                    ended(prompt.ending)
                ))
                .tooltip(said(chat, prompt))
                .on_click(cx.listener(move |pane: &mut Self, _, _, cx| {
                    if let Some(conv) = pane.active_conversation_mut() {
                        conv.viewport.jump_to(prompt.at);
                    }
                    cx.notify();
                }))
                .child(
                    div().w_full().pl(inset).child(
                        div()
                            .debug_selector(move || format!("prompt-line-{ix}"))
                            .w(if here { MARK_READ_W } else { MARK_W })
                            .h(MARK_LINE)
                            .rounded_full()
                            .bg(line)
                            .group_hover(group, move |s| s.bg(pointed)),
                    ),
                )
                .into_any_element()
        });
        Some(marks.collect())
    }

    #[cfg(test)]
    pub(in crate::chat) fn prompt_read_for_test(&self) -> (Option<usize>, bool) {
        let viewport = &self.active_conversation().expect("shown").viewport;
        let read = viewport.prompt_read();
        let rests = read.is_some_and(|ix| viewport.rests_on(viewport.prompts()[ix].at));
        (read, rests)
    }

    /// Go to the prompt before, or after, where the conversation is read.
    pub fn step_prompt(&mut self, back: bool, cx: &mut Context<Self>) {
        if !self.composer_drawn {
            return;
        }
        if let Some(conv) = self.active_conversation_mut() {
            conv.viewport.step_prompt(back);
        }
        cx.notify();
    }
}

fn ended(ending: TurnEnding) -> &'static str {
    match ending {
        TurnEnding::Finished => "",
        TurnEnding::Failed => ", failed",
        TurnEnding::Stopped => ", stopped",
    }
}

/// What a mark's tooltip says: the prompt's first line, then when it was sent,
/// how long its turn took and how that ended.
fn said(chat: &onehand_core::chat::Chat, prompt: PromptPlace) -> String {
    let Some(ChatItem::User(user)) = crate::chat::viewport::item(chat, prompt.at) else {
        return String::new();
    };
    let line = user.text.trim().lines().next().unwrap_or_default();
    let mut words: String = line.chars().take(PROMPT_SAID).collect();
    if words.len() < user.text.trim().len() {
        words.push('…');
    }
    if words.is_empty() {
        words = "Attachments only".into();
    }
    let facts: Vec<String> = user
        .sent_said(onehand_core::Now::read().secs, &chrono::Local)
        .into_iter()
        .chain(user.took().map(onehand_core::duration))
        .chain(match prompt.ending {
            TurnEnding::Finished => None,
            TurnEnding::Failed => Some("failed".to_string()),
            TurnEnding::Stopped => Some("stopped".to_string()),
        })
        .collect();
    match facts.is_empty() {
        true => words,
        false => format!("{words}\n{}", facts.join(" · ")),
    }
}
