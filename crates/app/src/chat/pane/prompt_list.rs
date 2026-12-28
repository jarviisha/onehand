//! The prompts of the conversation as a list to type into: the way to one
//! whose mark the margin has no room for, and the marks' way in from the
//! keyboard.
//!
//! It floats over the conversation while its field holds the keyboard, and
//! goes when the keyboard leaves.

use super::{ChatPane, SIDE_MARGIN_NARROW};
use crate::chat::session::ChatSession;
use crate::controls::Short as _;
use crate::tokens::ROW_H;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Rems, ScrollStrategy, Styled as _, Subscription, UniformListScrollHandle, Window, div, rems,
};
use onehand_core::chat::{Chat, PromptPlace, TurnEnding};
use onehand_ui::{BoxEvent, Layout as _, OnFieldEscape as _};

/// How wide the list stands, where the pane has it.
const LIST_W: Rems = rems(28.);
/// How many rows show at once; the rest scroll. Every prompt is in the list,
/// and only the rows in sight are drawn.
const ROWS_SHOWN: usize = 12;

/// The field, the row the keyboard is on, and whose prompts are listed.
pub(super) struct PromptList {
    /// The session it is open on; `None` while it is put away.
    open: Option<u64>,
    /// Opened from the subagent's float, which has the keyboard back.
    from_float: bool,
    /// Whether it was open as a cut end was pressed: that press closes it
    /// before the click is told, which must then not open it again.
    pressed_open: bool,
    input: onehand_ui::TextBox,
    focus: FocusHandle,
    cursor: usize,
    scroll: UniformListScrollHandle,
    _heard: [Subscription; 3],
}

impl PromptList {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ChatPane>) -> Self {
        let input = onehand_ui::TextBox::new(window, cx, |b| b.placeholder("Search your prompts"));
        let focus = cx.focus_handle();
        let taken =
            input.subscribe_in(
                window,
                cx,
                |pane: &mut ChatPane, event, window, cx| match event {
                    BoxEvent::Enter { .. } => pane.take_prompt(window, cx),
                    // Read as it is typed, below.
                    BoxEvent::Change => {}
                    BoxEvent::Focus | BoxEvent::Blur => {}
                },
            );
        let typed = onehand_ui::on_typed(&input, cx, |pane: &mut ChatPane, _, cx| {
            // Emptied, as opening it does too: back to the one being read.
            let read = (pane.active_conversation())
                .and_then(|conv| conv.viewport.prompt_read())
                .filter(|_| pane.prompt_list.input.value(cx).trim().is_empty());
            // Else the newest that matches, where a search mostly ends.
            let row = read.unwrap_or_else(|| pane.prompts_found(cx).len().saturating_sub(1));
            pane.rest_on_prompt(row, ScrollStrategy::Center, cx);
        });
        let left = cx.on_focus_out(&focus, window, |pane: &mut ChatPane, _, window, cx| {
            // Another window in front takes nothing from this one: the field
            // has the keyboard again as this one comes back.
            if window.is_window_active() {
                pane.prompt_list.put_away();
                // Told as a frame ends, where asking for the next is not heard.
                cx.defer_in(window, |_, _, cx| cx.notify());
            }
        });
        Self {
            open: None,
            from_float: false,
            pressed_open: false,
            input,
            focus,
            cursor: 0,
            scroll: UniformListScrollHandle::new(),
            _heard: [taken, typed, left],
        }
    }
}

impl PromptList {
    /// Closed without giving the keyboard back: whoever calls has moved it, or
    /// is about to.
    pub(super) fn put_away(&mut self) {
        self.open = None;
    }
}

impl ChatPane {
    /// Open the list at the prompt being read, or put it away.
    pub fn toggle_prompts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.prompt_list.open.is_some() {
            self.close_prompts(window, cx);
            return;
        }
        let read = self
            .active_conversation()
            .and_then(|conv| conv.viewport.prompt_read());
        // With the conversation behind the Workbench nothing of it is drawn,
        // and the keyboard would go to a field nobody sees.
        let Some(read) = read.filter(|_| self.shown && self.composer_drawn) else {
            return;
        };
        let input = self.prompt_list.input.clone();
        input.set_value("", window, cx);
        self.prompt_list.open = self.active;
        self.prompt_list.from_float = self.float_focus.contains_focused(window, cx);
        self.rest_on_prompt(read, ScrollStrategy::Center, cx);
        input.focus_handle(cx).focus(window, cx);
    }

    /// The press on a cut end begins, told before the list hears of it.
    pub(super) fn cut_pressed(&mut self) {
        self.prompt_list.pressed_open = self.prompt_list.open.is_some();
    }

    /// And ends: it opens the list, or has put it away.
    pub(super) fn cut_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.prompt_list.pressed_open) {
            self.toggle_prompts(window, cx);
        }
    }

    fn close_prompts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt_list.put_away();
        match self.prompt_list.from_float && self.float.is_some() {
            true => self.float_focus.clone().focus(window, cx),
            false => self.reclaim_focus(window, cx),
        }
        cx.notify();
    }

    /// What has the keyboard, for something opening over it to give it back
    /// to: past the list, which closes as it loses it.
    pub(crate) fn lasting_focus(&self, window: &Window, cx: &gpui::App) -> Option<FocusHandle> {
        match self.prompt_list.focus.contains_focused(window, cx) {
            true => Some(self.composer.read(cx).state.focus_handle(cx)),
            false => window.focused(cx),
        }
    }

    /// The prompts holding every word typed, oldest first, by their place
    /// among all of them.
    fn prompts_found(&self, cx: &gpui::App) -> Vec<usize> {
        let (Some(chat), Some(conv)) = (self.active_chat(cx), self.active_conversation()) else {
            return Vec::new();
        };
        let query = self.prompt_list.input.value(cx);
        if query.trim().is_empty() {
            return (0..conv.viewport.prompts().len()).collect();
        }
        // ponytail: read whole on every frame while a search stands; keep the
        // answer by query if a conversation of long pastes ever lags here.
        let holds = |prompt: &PromptPlace| {
            super::marks::prompt_of(chat, *prompt)
                .is_some_and(|user| crate::palette::matches(&query, &user.text))
        };
        let prompts = conv.viewport.prompts().iter().enumerate();
        prompts
            .filter(|(_, prompt)| holds(prompt))
            .map(|(ix, _)| ix)
            .collect()
    }

    fn rest_on_prompt(&mut self, row: usize, at: ScrollStrategy, cx: &mut Context<Self>) {
        self.prompt_list.cursor = row;
        self.prompt_list.scroll.scroll_to_item(row, at);
        cx.notify();
    }

    fn step_prompt_row(&mut self, step: isize, cx: &mut Context<Self>) {
        let last = self.prompts_found(cx).len().saturating_sub(1);
        let row = self.prompt_list.cursor.saturating_add_signed(step);
        self.rest_on_prompt(row.min(last), ScrollStrategy::Nearest, cx);
    }

    /// Go to the prompt the keyboard is on.
    fn take_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(ix) = self.prompts_found(cx).get(self.prompt_list.cursor) {
            self.go_to_prompt(*ix, window, cx);
        }
    }

    fn go_to_prompt(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_prompts(window, cx);
        if let Some(conv) = self.active_conversation_mut()
            && let Some(prompt) = conv.viewport.prompts().get(ix).copied()
        {
            conv.viewport.jump_to(prompt.at);
        }
        cx.notify();
    }

    /// The list over the conversation, above what stands `foot` over the
    /// pane's bottom: the composer and the cards on it. `rem` is the pane's
    /// own, zoomed.
    pub(super) fn prompts_shown(
        &self,
        session: &Entity<ChatSession>,
        foot: Pixels,
        rem: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let list = &self.prompt_list;
        list.open.filter(|uid| Some(*uid) == self.active)?;
        let found = self.prompts_found(cx);
        let count = found.len();
        let all = self.active_conversation()?.viewport.prompts().len();
        // Whole pixels of the display, as each row is drawn on them: rows
        // that fit then never come to more than their box.
        let scale = window.scale_factor();
        let row_h = (ROW_H.to_pixels(rem) * scale).round() / scale;
        let field = onehand_ui::text_input(&list.input, cx).with_clear().short();
        let rows = (count > 0).then(|| {
            let session = session.clone();
            let draw = cx.processor(
                move |pane: &mut Self, range: std::ops::Range<usize>, _, cx| {
                    let session = session.clone();
                    range
                        .filter_map(|row| {
                            pane.prompt_row(row, *found.get(row)?, row_h, &session, cx)
                        })
                        .collect::<Vec<_>>()
                },
            );
            let measured = list.scroll.0.borrow().base_handle.clone();
            let scrolled = measured.max_offset().y > gpui::px(0.);
            let pane = self.handle.clone();
            crate::chat::composer::edge_scrolled(
                &measured.clone(),
                gpui::uniform_list("prompt-rows", count, draw)
                    .track_scroll(&list.scroll)
                    .size_full(),
            )
            // Whether they scroll is read off the last frame: once more where
            // this one has changed it.
            .child(
                gpui::canvas(
                    move |_, _, cx| {
                        if (measured.max_offset().y > gpui::px(0.)) != scrolled {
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
            .mt_1()
            .h(row_h * count.min(ROWS_SHOWN) as f32)
        });
        let words = match count {
            0 => Some("No prompts match".into()),
            _ => onehand_ui::shown_of(count, all),
        };
        let note = words.map(|words| {
            div()
                .debug_selector(|| "prompts-note".into())
                .flex_none()
                .h(ROW_H)
                .h_flex()
                .items_center()
                .px_2()
                .child(onehand_ui::meta_line(words, cx))
        });
        Some(
            div()
                .absolute()
                .top(SIDE_MARGIN_NARROW)
                .left(SIDE_MARGIN_NARROW)
                .right(SIDE_MARGIN_NARROW)
                .bottom(foot)
                .v_flex()
                .items_start()
                .child(
                    crate::chat::composer::popup_surface(cx)
                        .debug_selector(|| "prompt-list".into())
                        .max_w(LIST_W)
                        .max_h_full()
                        .overflow_hidden()
                        .occlude()
                        .key_context("Palette")
                        .track_focus(&list.focus)
                        // A press on what is no row leaves the field typed in,
                        // and one off the list puts it away.
                        .on_any_mouse_down(|_, window, _| window.prevent_default())
                        .on_mouse_down_out(cx.listener(|pane: &mut Self, _, window, cx| {
                            // The field's own menu may hang past the list, and
                            // has the keyboard while it does.
                            let input = pane.prompt_list.input.focus_handle(cx);
                            if input.is_focused(window) {
                                pane.close_prompts(window, cx)
                            }
                        }))
                        .on_action(cx.listener(
                            |pane: &mut Self, _: &crate::palette::PaletteUp, _, cx| {
                                pane.step_prompt_row(-1, cx)
                            },
                        ))
                        .on_action(cx.listener(
                            |pane: &mut Self, _: &crate::palette::PaletteDown, _, cx| {
                                pane.step_prompt_row(1, cx)
                            },
                        ))
                        .on_field_escape(cx.listener(
                            |pane: &mut Self, _: &onehand_ui::FieldEscape, window, cx| {
                                pane.close_prompts(window, cx)
                            },
                        ))
                        .child(div().flex_none().child(field))
                        .children(rows)
                        .children(note),
                ),
        )
    }

    /// One prompt: its first line, then when it was sent and how its turn
    /// ended, where that has to be said.
    fn prompt_row(
        &self,
        row: usize,
        ix: usize,
        row_h: Pixels,
        session: &Entity<ChatSession>,
        cx: &Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let chat: &Chat = session.read(cx).chat();
        let prompt = *self.active_conversation()?.viewport.prompts().get(ix)?;
        let user = super::marks::prompt_of(chat, prompt)?;
        let ended = super::marks::ended(prompt.ending);
        let ink = match prompt.ending {
            TurnEnding::Failed => onehand_ui::status_ink(cx).danger,
            TurnEnding::Finished | TurnEnding::Stopped => crate::theme::meta_ink(cx),
        };
        let sent = user.sent_said(onehand_core::Now::read().secs, &chrono::Local);
        let row = crate::chat::composer::popup_row(
            ("prompt-row", ix),
            row == self.prompt_list.cursor,
            cx,
        )
        .debug_selector(move || format!("prompt-row-{ix}"))
        .h(row_h)
        .tooltip(super::marks::said(chat, prompt))
        .child(
            div()
                .debug_selector(move || format!("prompt-words-{ix}"))
                .min_w_0()
                .truncate()
                .text_size(crate::tokens::CHROME_TEXT)
                .child(super::marks::first_line(user)),
        )
        .child(div().flex_1())
        .when_some(ended, |row, ended| {
            row.child(div().flex_none().text_xs().text_color(ink).child(ended))
        })
        .children(sent.map(|sent| {
            div()
                .debug_selector(move || format!("prompt-sent-{ix}"))
                .flex_none()
                .text_xs()
                .text_color(crate::theme::meta_ink(cx))
                .child(sent)
        }))
        .on_click(
            cx.listener(move |pane: &mut Self, _, window, cx| pane.go_to_prompt(ix, window, cx)),
        );
        Some(row.into_any_element())
    }
}
