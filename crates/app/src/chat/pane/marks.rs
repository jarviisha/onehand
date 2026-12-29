//! The marks down the conversation's left margin, one per prompt: where the
//! reader is among them, and one press to any.

use super::{ChatPane, SIDE_MARGIN, SIDE_MARGIN_NARROW};
use crate::chat::session::ChatSession;
use crate::chat::transcript;
use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Rems,
    Styled as _, div, rems,
};
use onehand_core::chat::{Chat, ChatItem, PromptPlace, TurnEnding, UserMsg};
use onehand_ui::{Icon, Layout as _, Paint as _};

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
        // Past what fits, the marks round the one read are drawn, and a cut
        // end leads to the list of them all.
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
        let to = from + fits;
        // It stands in a mark's place, so that mark's prompt is counted too.
        let cut = |ix: usize| match ix {
            // No room for both ends and the mark being read.
            _ if fits < 3 => None,
            _ if ix == from && from > 0 => Some((Icon::ChevronUp, from + 1, "earlier")),
            _ if ix + 1 == to && to < count => Some((Icon::ChevronDown, count - ix, "later")),
            _ => None,
        };
        let marks = (from..to).map(|ix| {
            // A mark is smaller than a control: its press area is the box it
            // stands in.
            let press_area = div().w(hit_w).h(pitch);
            if let Some((icon, beyond, which)) = cut(ix) {
                let words = onehand_core::cut::Noun::new("prompt", "prompts").count(beyond, which);
                let cut = crate::controls::action(("prompts-cut", ix))
                    .covers()
                    .words_only()
                    .pointer_only()
                    .debug_selector(move || format!("prompts-{which}"))
                    .accessibility_label(words.clone())
                    .tooltip_with_action(words, &crate::shell::ShowPrompts, Some("Shell"))
                    .capture_any_mouse_down(
                        cx.listener(|pane: &mut Self, _, _, _| pane.cut_pressed()),
                    )
                    .on_click(
                        cx.listener(|pane: &mut Self, _, window, cx| pane.cut_clicked(window, cx)),
                    )
                    .child(
                        div()
                            .text_color(ink.muted_foreground)
                            .child(onehand_ui::glyph(icon).beside_meta()),
                    );
                return press_area.child(cut).into_any_element();
            }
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
            let mark = crate::controls::action(("prompt-mark", ix))
                .covers()
                .words_only()
                .pointer_only()
                .debug_selector(move || format!("prompt-mark-{ix}"))
                .group(group.clone())
                .accessibility_label(format!(
                    "Prompt {} of {count}{}",
                    ix + 1,
                    ended(prompt.ending).map_or(String::new(), |ended| format!(", {ended}"))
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
                );
            press_area.child(mark).into_any_element()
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

/// How a turn ended, where that has to be said.
pub(super) fn ended(ending: TurnEnding) -> Option<&'static str> {
    match ending {
        TurnEnding::Finished => None,
        TurnEnding::Failed => Some("failed"),
        TurnEnding::Stopped => Some("stopped"),
    }
}

pub(super) fn prompt_of(chat: &Chat, prompt: PromptPlace) -> Option<&UserMsg> {
    match crate::chat::viewport::item(chat, prompt.at)? {
        ChatItem::User(user) => Some(user),
        _ => None,
    }
}

/// A prompt's first line, cut, with a mark where there is more of it.
pub(super) fn first_line(user: &UserMsg) -> String {
    let text = user.text.trim();
    let line = text.lines().next().unwrap_or_default();
    let mut words: String = line.chars().take(PROMPT_SAID).collect();
    if words.is_empty() {
        return "Attachments only".into();
    }
    if words.len() < text.len() {
        words.push('…');
    }
    words
}

/// What a mark's tooltip says: the prompt's first line, then when it was sent,
/// how long its turn took and how that ended.
pub(super) fn said(chat: &Chat, prompt: PromptPlace) -> String {
    let Some(user) = prompt_of(chat, prompt) else {
        return String::new();
    };
    let facts: Vec<String> = user
        .sent_said(onehand_core::Now::read().secs, &chrono::Local)
        .into_iter()
        .chain(user.took().map(onehand_core::duration))
        .chain(ended(prompt.ending).map(String::from))
        .collect();
    let words = first_line(user);
    match facts.is_empty() {
        true => words,
        false => format!("{words}\n{}", facts.join(" · ")),
    }
}
