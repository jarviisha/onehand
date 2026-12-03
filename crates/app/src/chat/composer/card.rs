use super::attachments::chip;
use super::presentation::{effort_action, fast_action, fast_toggle, mode_action, options_action};
use super::rows::OPTION_MAX_W;
use super::{Composer, ComposerEvent, Lists, Overlay};
use crate::chat::session::ChatSession;
use crate::controls::Named as _;
use crate::controls::Quiet as _;
use crate::controls::Refuses as _;
use crate::controls::Short as _;
use crate::controls::text_area;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, InteractiveElement, IntoElement, ParentElement, Rems, SharedString,
    StatefulInteractiveElement, Styled, Window, div, relative, rems,
};
use onehand_core::attachment::AttachmentSource;
use onehand_core::chat::{Level, Meter};
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::ShortIcon as _;
use onehand_ui::kit::Sizable as _;
use onehand_ui::kit::button::{Button, ButtonVariants as _};
use onehand_ui::kit::progress::ProgressCircle;
use onehand_ui::kit::tooltip::Tooltip;

/// The ring a file dragged over the card draws, in pixels as a hairline is. A
/// shadow rather than a border, so the card does not shift by its width while
/// the file is held over it.
pub(super) const DROP_RING_PX: f32 = 1.;
/// Below this the strip under the card takes two lines, the branch over the
/// mode, rather than one squeezing the other. Measured on the stack, not the
/// window.
pub(in crate::chat) const COMPOSER_SPLIT: Rems = rems(36.);

impl Composer {
    /// The card: the field and the row of controls under it. What is staged
    /// to go with the text waits above the card, in the tray.
    ///
    /// **An edged card with a lift**, as the library draws an input: the
    /// field's edge says where typing goes, and the lift sets it off the
    /// transcript it floats over. The caret alone shows focus.
    ///
    /// `waits`: the run driving this session waits at an approval, whose
    /// *Continue* is the view's primary while it does.
    /// `helpers`: the chips standing for the lead's workers and the turn's
    /// subagents, drawn before Send, where the row says what the turn is doing.
    pub fn card(
        &mut self,
        session: &Entity<ChatSession>,
        blocked: Option<onehand_core::chat::SubmitBlock>,
        waits: bool,
        helpers: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (step_down, step_up, take_row) = (session.clone(), session.clone(), session.clone());
        let fast = self
            .fast_control(session, cx)
            .map(|fast| self.opens_menu(Overlay::Fast, fast));
        let options_open = self.overlay == Some(Overlay::Options);
        let effort_open = self.overlay == Some(Overlay::Effort);
        let model = options_action(session, cx).map(|label| {
            let chip = option_action(label, options_open, session, cx);
            self.opens_menu(Overlay::Options, chip)
        });
        let effort = effort_action(session, cx).map(|label| {
            let chip = effort_chip(label, effort_open, session, cx);
            self.opens_menu(Overlay::Effort, chip)
        });
        // The model and what it runs at sit side by side, each opening its own
        // short menu: one popup holding both outgrew any width a menu can take.
        let options_control = (model.is_some() || effort.is_some()).then(|| {
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .flex_shrink_1()
                .children(model)
                .children(effort)
                .into_any_element()
        });
        let add_open = self.overlay == Some(Overlay::Add);
        let add = {
            let session = session.clone();
            chip("add", add_open, cx)
                .child(onehand_ui::glyph(onehand_ui::Icon::PlusLight).beside_chrome())
                // Named whether or not its menu is open; the tooltip only
                // stands down over the menu.
                .accessibility_label(
                    "Attach a file, mention one, run a slash command or a workflow",
                )
                .when(!add_open, |chip| {
                    chip.tooltip("Attach a file, mention one, run a slash command or a workflow")
                })
                .on_click(cx.listener(move |composer: &mut Self, _, window, cx| {
                    composer.toggle_picker(Overlay::Add, &session, window, cx);
                }))
        };
        let add = self.opens_menu(Overlay::Add, add);
        let lift = crate::theme::composer_lift(cx);
        let drop_ring = cx.palette().ring;

        div()
            .v_flex()
            .gap_1()
            .w_full()
            .p_1p5()
            .bg(crate::theme::raised(cx))
            .border_1()
            .border_color(cx.palette().input)
            .shadow(lift.clone())
            .rounded(cx.palette().radius_lg)
            // Held always, so the card's keys reach the input wherever the
            // caret is in the prompt. The list context below is the one that
            // comes and goes.
            .key_context("ChatComposerCard")
            .on_action({
                let session = session.clone();
                move |_: &crate::shell::CycleMode, _, cx| {
                    session.update(cx, |session, cx| {
                        session.drive(cx, |chat, _| chat.cycle_mode());
                    });
                }
            })
            // A file dragged onto the message being written is being offered to
            // the agent, and the whole card takes it.
            .on_drop(cx.listener(
                |composer: &mut Self, dropped: &gpui::ExternalPaths, _, cx| {
                    composer.stage(dropped.paths().to_vec(), AttachmentSource::Picker, cx);
                },
            ))
            // The one moment the card draws an outline: whether letting go now
            // puts the file here. Drawn as a shadow ring over its lift.
            .drag_over::<gpui::ExternalPaths>(move |card, _, _, _| {
                let mut shadows = lift.clone();
                shadows.push(gpui::BoxShadow {
                    color: drop_ring,
                    offset: gpui::point(gpui::px(0.), gpui::px(0.)),
                    blur_radius: gpui::px(0.),
                    spread_radius: gpui::px(DROP_RING_PX),
                    inset: false,
                });
                card.shadow(shadows)
            })
            .child(
                div()
                    .id("composer-field")
                    .min_h_10()
                    .cursor_text()
                    // The reading size and leading, as the transcript: what is typed
                    // reads as what it will be once sent.
                    .text_size(crate::chat::transcript::TEXT)
                    .line_height(relative(crate::tokens::LEADING))
                    // The whole field's area takes the caret, not only its
                    // first line.
                    .on_click(cx.listener(|composer: &mut Self, _, window, cx| {
                        composer
                            .state
                            .update(cx, |state, cx| state.focus(window, cx));
                    }))
                    // Claimed only while a list is open, because this is what
                    // takes the arrow keys away from the caret: with nothing to
                    // walk, the context is gone and the input's own bindings
                    // win again.
                    .when(self.overlay_open(), |field| {
                        field.key_context("ChatComposer")
                    })
                    .on_action(cx.listener(
                        move |composer: &mut Self, _: &crate::shell::CompletionNext, _, cx| {
                            composer.step(1, &Lists::Session(step_down.clone()), cx);
                        },
                    ))
                    .on_action(cx.listener(
                        move |composer: &mut Self, _: &crate::shell::CompletionPrev, _, cx| {
                            composer.step(-1, &Lists::Session(step_up.clone()), cx);
                        },
                    ))
                    // Tab takes the highlighted row, through the same call
                    // Enter makes, so the two keys cannot drift into two
                    // answers about what is highlighted.
                    .on_action(cx.listener(
                        move |composer: &mut Self,
                              _: &crate::shell::CompletionAccept,
                              window,
                              cx| {
                            composer.commit(&Lists::Session(take_row.clone()), window, cx);
                        },
                    ))
                    // On the card's own fill: the card is the field, so the
                    // text area draws no fill of its own.
                    .child(
                        text_area(&self.state, cx)
                            .bg(cx.palette().transparent)
                            .border_0()
                            .on_paste({
                                let composer = cx.entity().downgrade();
                                move |item, window, cx| {
                                    let handle = window.window_handle();
                                    composer
                                        .update(cx, |composer, cx| {
                                            composer.attach_pasted(item, handle, cx)
                                        })
                                        .unwrap_or(false)
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    // What goes *into* the prompt, at the start of the row; the
                    // right-hand end is the turn itself.
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .child(add)
                            // Ahead of the model, because the model chip is the
                            // one thing here that truncates, and anything after
                            // it would be what is pushed off the end.
                            .children(fast)
                            .children(options_control),
                    )
                    .children(helpers)
                    .child(
                        send_controls(
                            blocked.clone(),
                            !self.text(cx).trim().is_empty() || !self.attachments.is_empty(),
                            (session.read(cx).chat().cancelled, waits),
                            cx.listener(|_: &mut Self, _, _, cx| {
                                cx.emit(ComposerEvent::SendPressed);
                            }),
                            cx.listener(|_: &mut Self, _, _, cx| {
                                cx.emit(ComposerEvent::StopPressed);
                            }),
                        )
                        .flex_none(),
                    ),
            )
    }

    /// Fast mode on the card's row, drawn as its bolt alone: a switch where the
    /// agent's two values say which is on, a picker otherwise, nothing where
    /// the agent offers none. Lit in the warning ink while fast, the one state
    /// the mark carries; the tooltip names what the bolt does not.
    fn fast_control(
        &self,
        session: &Entity<ChatSession>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if let Some(toggle) = fast_toggle(session, cx) {
            let session = session.clone();
            return Some(
                // An icon alone, square at the row's height, and no caret,
                // since a click flips it and no menu opens.
                crate::controls::action("fast-toggle")
                    .quiet_icon(false, cx)
                    .short_icon()
                    .icon(bolt(toggle.on, cx))
                    .named(match toggle.on {
                        true => "Fast mode is on",
                        false => "Fast mode is off",
                    })
                    .on_click(cx.listener(move |composer: &mut Self, _, _, cx| {
                        composer.flip_fast(&session, cx);
                    }))
                    .into_any_element(),
            );
        }
        let open = self.overlay == Some(Overlay::Fast);
        let pick = fast_action(session, cx)?;
        let session = session.clone();
        Some(
            chip("fast-selector", open, cx)
                .child(bolt(pick.lit, cx))
                .dropdown_caret(true)
                .accessibility_label(pick.label.clone())
                .when(!open, |chip| chip.tooltip(pick.label))
                .on_click(cx.listener(move |composer: &mut Self, _, window, cx| {
                    composer.toggle_picker(Overlay::Fast, &session, window, cx);
                }))
                .into_any_element(),
        )
    }

    /// The bare strip under the card: the branch at the left, the permission
    /// mode at the right; below [`COMPOSER_SPLIT`] the branch over the mode.
    ///
    /// **Outside the card, and with no chrome of its own.** The card is the
    /// message being written; these two are standing state about the project
    /// and the session, which outlive the prompt in the field. Nothing at all
    /// where there is neither.
    ///
    /// `git` is the branch line the pane holds for the project on screen;
    /// `narrow` is whether the stack measured under the split last frame.
    pub fn status_row(
        &mut self,
        session: &Entity<ChatSession>,
        git: Option<SharedString>,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let mode_open = self.overlay == Some(Overlay::Mode);
        let mode = mode_action(session, cx).map(|label| {
            let chip = mode_action_chip(label, mode_open, session, cx);
            self.opens_menu(Overlay::Mode, chip)
        });
        let branch_open = self.overlay == Some(Overlay::Branch);
        let branch = git.map(|line| {
            let session = session.clone();
            chip("branch", branch_open, cx)
                .flex_shrink_1()
                .min_w_0()
                .accessibility_label(format!("Branch: {line}"))
                .child(onehand_ui::glyph(onehand_ui::Icon::GitBranch).beside_chrome())
                .child(chip_text(line))
                .dropdown_caret(true)
                .when(!branch_open, |chip| {
                    chip.tooltip("The branch checked out here")
                })
                .on_click(cx.listener(move |composer: &mut Self, _, window, cx| {
                    composer.toggle_picker(Overlay::Branch, &session, window, cx);
                }))
        });
        let branch = branch.map(|chip| self.opens_menu(Overlay::Branch, chip));
        let control = control_chip(session, cx);
        let cards = super::cards_chip::cards_chip(session, cx);
        let meters: Vec<_> = {
            let chat = &session.read(cx).chat();
            [chat.context_meter(), chat.limit_meter()]
        }
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, meter)| meter_view(i, meter, cx))
        .collect();
        if branch.is_none()
            && mode.is_none()
            && control.is_none()
            && cards.is_none()
            && meters.is_empty()
        {
            return None;
        }
        let strip = match narrow {
            true => div().v_flex().items_start().gap_2(),
            false => div().h_flex().items_center().justify_between().gap_2(),
        };
        let cost = super::cards_chip::cards_cost(session, cx).map(|cost| {
            div()
                .px_1p5()
                .text_xs()
                .text_color(crate::theme::status_ink(cx).warning)
                .child(cost)
        });
        let strip = Some(
            strip
                .w_full()
                // The card's own inset, so the branch lines up with the `+`
                // above it and the mode with Send.
                .px_1p5()
                .pt_1p5()
                .child(div().h_flex().min_w_0().max_w_full().children(branch))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .children(control)
                        // Left of the mode: standing state about the session
                        // beside the one setting it runs under.
                        .children(meters)
                        .children(mode)
                        // Last, at the strip's end, as on a project's page.
                        .children(cards),
                ),
        );
        // What the level costs, under the strip, while it answers cards.
        strip.map(|strip| div().v_flex().w_full().child(strip).children(cost))
    }
}

/// A chip in the card's row standing for the turn's helpers (its subagents, a
/// lead's workers): their mark, then a count per state that has any, most
/// urgent first, each in the mark and ink the rail gives a session in that
/// state. No words, so it stays small beside the model; `name` says them, as
/// its accessible name and, while no menu of its own is `open`, its tooltip.
pub(in crate::chat) fn status_chip(
    id: &'static str,
    mark: onehand_ui::Glyph,
    counts: Vec<(Option<crate::chat::pane::SessionSignal>, usize)>,
    name: String,
    open: bool,
    cx: &App,
) -> Button {
    let muted = cx.palette().muted_foreground;
    chip(id, false, cx)
        .gap_1p5()
        .child(mark.beside_chrome().text_color(muted))
        .children(counts.into_iter().map(|(signal, n)| {
            div()
                .h_flex()
                .items_center()
                .gap_0p5()
                .text_color(crate::rail::word_ink(signal, cx).unwrap_or(muted))
                .child(crate::rail::status_icon(signal, cx))
                .child(n.to_string())
        }))
        .accessibility_label(name.clone())
        .when(!open, |chip| chip.tooltip(name))
}

/// A chip's words, in the chip's own ink and size, giving way with an ellipsis
/// rather than pushing the chip's caret out of its box.
pub(super) fn chip_text(text: impl Into<SharedString>) -> gpui::Div {
    div().min_w_0().truncate().child(text.into())
}

/// The permission mode's picker: its mark and the value in force, then the
/// caret every picker here carries.
fn mode_action_chip(
    label: SharedString,
    open: bool,
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> impl IntoElement + use<> {
    let session = session.clone();
    chip("mode-selector", open, cx)
        .max_w(OPTION_MAX_W)
        .flex_shrink_1()
        .min_w_0()
        .accessibility_label(format!("Mode: {label}"))
        .child(onehand_ui::glyph(onehand_ui::Icon::Shield).beside_chrome())
        .child(chip_text(label))
        .dropdown_caret(true)
        // The mode has a key that steps through it, which its tooltip says.
        .when(!open, |chip| {
            chip.tooltip_with_action(
                "Choose what the agent may do without asking",
                &crate::shell::CycleMode,
                None,
            )
        })
        .on_click(cx.listener(move |composer: &mut Composer, _, window, cx| {
            composer.toggle_picker(Overlay::Mode, &session, window, cx);
        }))
}

/// That this session's agent can use onehand's tools, at a glance, while it
/// can: its mark lit as a mode switched on is, and a press switches it off.
/// Nothing while it cannot.
fn control_chip(
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> Option<impl IntoElement + use<>> {
    let uid = session.read(cx).chat().uid;
    if !crate::control::switched_on(uid) {
        return None;
    }
    Some(
        chip("control-onehand", false, cx)
            .flex_shrink_1()
            .min_w_0()
            .child(
                onehand_ui::glyph(onehand_ui::Icon::Bot)
                    .beside_chrome()
                    .text_color(crate::theme::status_ink(cx).warning),
            )
            .child(chip_text("Controls onehand"))
            .tooltip("This session's agent can use onehand's tools. Press to stop it")
            .on_click(cx.listener(move |_: &mut Composer, _, _, cx| {
                crate::control::switch(uid, false, cx);
                cx.notify();
            })),
    )
}

/// One meter of the strip: a ring filled to its percent, and the percent.
/// Calm in the meta ink, warning and danger in their status inks. Its name
/// and numbers are on the tooltip, so the strip carries no words for it; a
/// meter with no percent is a full ring in its level's ink.
fn meter_view(index: usize, meter: Meter, cx: &App) -> impl IntoElement + use<> {
    let ink = match meter.level {
        Level::Calm => crate::theme::meta_ink(cx),
        Level::Warning => crate::theme::status_ink(cx).warning,
        Level::Danger => crate::theme::status_ink(cx).danger,
    };
    let tip = SharedString::from(meter.tip);
    let ring = ProgressCircle::new(("meter-ring", index))
        .small()
        .color(ink)
        .value(meter.percent.map_or(100., f32::from))
        .accessibility_label(meter.label);
    div()
        .id(("meter", index))
        .h_flex()
        .items_center()
        .gap_1()
        .flex_none()
        .text_xs()
        .text_color(ink)
        .child(ring)
        .children(meter.percent.map(|percent| format!("{percent}%")))
        .tooltip(onehand_ui::tip(move |window, cx| {
            Tooltip::new(tip.clone()).build(window, cx)
        }))
}

/// Fast mode's mark: the muted ink at rest, the warning ink while fast.
pub(in crate::chat) fn bolt(lit: bool, cx: &App) -> onehand_ui::Glyph {
    onehand_ui::glyph(onehand_ui::Icon::Zap)
        .beside_chrome()
        .text_color(match lit {
            true => crate::theme::status_ink(cx).warning,
            false => cx.palette().muted_foreground,
        })
}

/// The card's own picker: the model in force, then the caret.
fn option_action(
    label: SharedString,
    open: bool,
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> impl IntoElement + use<> {
    let session = session.clone();
    chip("model-selector", open, cx)
        .max_w(OPTION_MAX_W)
        .flex_shrink_1()
        .min_w_0()
        // Children and not the button's `label`, which the library boxes
        // `flex_none`: against the cap it would push the caret past the clip,
        // so the words are named for a screen reader here.
        .accessibility_label(format!("Model: {label}"))
        .child(chip_text(label))
        .dropdown_caret(true)
        .when(!open, |chip| {
            chip.tooltip("Choose the model and other options")
        })
        .on_click(cx.listener(move |composer: &mut Composer, _, window, cx| {
            composer.toggle_picker(Overlay::Options, &session, window, cx);
        }))
}

/// The effort the model runs at, in the middle ink beside the model's chip so
/// the two read as a name and its qualifier, opening a menu of its own.
fn effort_chip(
    label: SharedString,
    open: bool,
    session: &Entity<ChatSession>,
    cx: &mut Context<Composer>,
) -> impl IntoElement + use<> {
    let session = session.clone();
    chip("effort-selector", open, cx)
        .flex_none()
        .accessibility_label(format!("Effort: {label}"))
        .child(div().text_color(crate::theme::meta_ink(cx)).child(label))
        .dropdown_caret(true)
        .when(!open, |chip| {
            chip.tooltip("Choose how hard the model thinks")
        })
        .on_click(cx.listener(move |composer: &mut Composer, _, window, cx| {
            composer.toggle_picker(Overlay::Effort, &session, window, cx);
        }))
}

/// Send, or Stop and Queue while a turn is in flight.
///
/// Every state is read off the conversation's own answer to "may this be sent",
/// the running turn included, and a refusal disables the control and puts the
/// reason on it.
///
/// **While a turn runs, Stop is always there and Queue joins it once there is a
/// draft.** Stop is the solid danger fill with its word, the one press here
/// that ends something; Queue is the neutral secondary fill beside it, so the
/// region keeps one primary and the two are told apart by more than colour.
///
/// `(stopping, waits)`: Stop was pressed and the turn has not ended yet, so it
/// waits on its button; a run waits at an approval, so Send steps down to the
/// secondary fill beside that approval's primary.
fn send_controls(
    blocked: Option<onehand_core::chat::SubmitBlock>,
    has_draft: bool,
    (stopping, waits): (bool, bool),
    on_send: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_stop: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    use onehand_core::chat::SubmitBlock;

    fn control(id: &'static str) -> Button {
        crate::controls::action(id)
    }

    if blocked == Some(SubmitBlock::Busy) {
        return div()
            .h_flex()
            .gap_2()
            .children(has_draft.then(|| {
                control("queue")
                    .short()
                    .secondary()
                    .label("Queue")
                    .tooltip("Send this prompt when the current turn finishes")
                    .on_click(on_send)
            }))
            .child(
                control("stop")
                    .short()
                    .danger()
                    .label("Stop")
                    .loading(stopping)
                    .tooltip("Stop the current turn")
                    .on_click(on_stop),
            );
    }
    // The arrow alone: the one control here whose meaning never changes, in a
    // row that runs out of width before anything else in the card does.
    let send = match waits {
        true => control("send").short_icon().secondary(),
        false => control("send").primary().short_icon(),
    }
    .icon(onehand_ui::glyph(onehand_ui::Icon::ArrowUpLight))
    // Named apart from its tooltip, which teaches the keys, and kept while it
    // refuses, which only says why.
    .accessibility_label("Send");
    match blocked {
        // No pointer over a button that refuses: the cursor is a promise a
        // press will do something, and this one is here to say it will not.
        Some(reason) => div().child(send.refuses(Some(reason.hint()))),
        None => div().child(
            send.tooltip("Enter sends · Shift+Enter for a newline")
                .on_click(on_send),
        ),
    }
}
