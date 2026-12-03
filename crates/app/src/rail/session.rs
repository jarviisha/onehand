//! A session's row, its state's mark and words, and its menu.

use super::model::Item;
use super::row::{
    SessionDrag, covered_tip, covering, ellipsize, faded, hover_fill, key_ring, labelled,
    menu_button, meta_control, on_hover, row_control, row_inks, row_surfaces,
};
use crate::chat::pane::SessionSignal;
use crate::controls::Named as _;
use crate::drag::DragGhost;
use crate::shell::Shell;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, HighlightStyle, Hsla,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, StyledText, WeakEntity, Window, div, rems,
};
use onehand_core::chat::drive::Closing;
use onehand_core::control::drive::CloseAsks;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::kit::tooltip::Tooltip;
use onehand_ui::kit::{menu::ContextMenuExt as _, menu::PopupMenu};
use onehand_ui::mark_slot;

/// What a state says on hover: what it means, and what to do about it.
///
/// The words are the half of a mark that needs no learning, and the only half
/// that works for a reader who does not separate red from green.
pub(super) fn signal_hint(signal: Option<SessionSignal>) -> &'static str {
    match signal {
        Some(SessionSignal::Lost) => "The agent went away; restart it from the session menu",
        Some(SessionSignal::Failed) => "The last turn ended on an error",
        Some(SessionSignal::AwaitingUser) => "Waiting for your answer",
        Some(SessionSignal::Busy) => "Working",
        Some(SessionSignal::UnseenTurn) => "Finished while you were away",
        Some(SessionSignal::HostWait) => {
            "Waiting for the host's busy sessions; restarts by itself once they finish"
        }
        Some(SessionSignal::HostLost) => "Not connected to its host",
        None => "Nothing waiting on you",
    }
}

/// A state's mark: a shape of its own for each, as well as an ink, so none is
/// told by colour alone. None of them moves: a list of turning glyphs pulls
/// the eye from what waits on the person, so running is a filled dot, the one
/// solid shape among outlines. A lost agent is the failure shape, and its word
/// says which failure. A step under the row's text, so the mark reads as a
/// mark and the title as the thing.
pub(crate) fn status_icon(signal: Option<SessionSignal>, cx: &App) -> gpui::AnyElement {
    let ink = crate::theme::status_ink(cx);
    let (icon, color) = match signal {
        Some(SessionSignal::Busy) => {
            return div()
                .size_2()
                .rounded_full()
                .bg(cx.palette().info)
                .into_any_element();
        }
        Some(SessionSignal::Lost | SessionSignal::Failed) => {
            (onehand_ui::glyph(Icon::TriangleAlert), ink.danger)
        }
        Some(SessionSignal::AwaitingUser) => {
            (onehand_ui::glyph(onehand_ui::Icon::Hand), ink.warning)
        }
        Some(SessionSignal::UnseenTurn) => (onehand_ui::glyph(Icon::CircleCheck), ink.success),
        Some(SessionSignal::HostWait) => (
            onehand_ui::glyph(onehand_ui::Icon::Hourglass),
            cx.palette().muted_foreground,
        ),
        Some(SessionSignal::HostLost) => (
            onehand_ui::glyph(onehand_ui::Icon::Unplug),
            cx.palette().muted_foreground,
        ),
        None => (
            onehand_ui::glyph(onehand_ui::Icon::Circle),
            cx.palette().muted_foreground,
        ),
    };
    icon.beside_meta().text_color(color).into_any_element()
}

/// The ink a state's word takes on the meta line: its own, for a state that
/// waits on the person; the line's, for every other.
pub(crate) fn word_ink(signal: Option<SessionSignal>, cx: &App) -> Option<Hsla> {
    let ink = crate::theme::status_ink(cx);
    match signal {
        Some(SessionSignal::Lost | SessionSignal::Failed) => Some(ink.danger),
        Some(SessionSignal::AwaitingUser) => Some(ink.warning),
        Some(
            SessionSignal::Busy
            | SessionSignal::UnseenTurn
            | SessionSignal::HostWait
            | SessionSignal::HostLost,
        )
        | None => None,
    }
}

/// A state's mark in its stable column, so titles never shift beside it,
/// naming itself on hover and to assistive technology. `covered_by` is the
/// row whose hover actions lie over it, if they do.
pub(super) fn status_mark(
    id: gpui::ElementId,
    signal: Option<SessionSignal>,
    label: SharedString,
    covered_by: Option<&SharedString>,
    cx: &App,
) -> impl IntoElement + use<> {
    let mark = mark_slot(status_icon(signal, cx))
        .id(id)
        .role(gpui::accesskit::Role::Image)
        .aria_label(label.clone());
    let tip =
        move |window: &mut Window, cx: &mut App| Tooltip::new(label.clone()).build(window, cx);
    match covered_by {
        Some(row) => mark.tooltip(covered_tip(row, tip)),
        None => mark.tooltip(onehand_ui::tip(tip)),
    }
}

/// A signal's mark where a page names a session, outside the rail.
pub(crate) fn signal_mark(signal: SessionSignal, cx: &App) -> impl IntoElement + use<> {
    status_mark(
        "signal".into(),
        Some(signal),
        signal_hint(Some(signal)).into(),
        None,
        cx,
    )
}

/// More characters than the widest rail can draw, fewer than a paste.
///
/// A cost bound and not a fit rule: what fits is decided in pixels by the
/// fade, but the label is shaped on every frame and a conversation's derived
/// title is free text somebody can open with a paragraph.
pub(super) const LABEL_SHAPE_CAP: usize = 120;

/// What a session row is called: the conversation's own name once it has
/// one, otherwise the agent that runs it.
pub(crate) fn session_label(title: Option<&str>, agent: &str) -> SharedString {
    ellipsize(title.unwrap_or(agent), LABEL_SHAPE_CAP)
}

/// Everything a session row offers, as its `⋯` and on right-click.
///
/// Restart and Export select the session first: both act on the conversation
/// on screen, and an entry that restarts an agent nobody can see is worse than
/// one that takes them there on the way.
fn session_menu(
    root_idx: usize,
    session_idx: usize,
    uid: u64,
    resend: bool,
    host_wait: bool,
    host: Option<SharedString>,
    shell: WeakEntity<Shell>,
) -> impl Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + use<> {
    move |menu, _, cx: &mut App| {
        // A run works in the session: restarting its agent would end the run.
        let run = crate::task::works_in(uid, cx);
        let (again, rename, restart, export, close, end) = (
            shell.clone(),
            shell.clone(),
            shell.clone(),
            shell.clone(),
            shell.clone(),
            shell.clone(),
        );
        let danger = crate::theme::status_ink(cx).danger;
        menu.when(resend, |menu| {
            menu.item(
                crate::controls::menu_item(RESEND).on_click(move |_, _, cx: &mut App| {
                    again
                        .update(cx, |shell: &mut Shell, cx| {
                            shell.resend_last_prompt(uid, cx)
                        })
                        .ok();
                }),
            )
        })
        .item(
            crate::controls::menu_item("Rename…").on_click(move |_, window, cx: &mut App| {
                rename
                    .update(cx, |shell: &mut Shell, cx| {
                        shell.begin_rename(uid, window, cx);
                    })
                    .ok();
            }),
        )
        .item(crate::controls::menu_item("Export as Markdown…").on_click(
            move |_, window, cx: &mut App| {
                export
                    .update(cx, |shell: &mut Shell, cx| {
                        shell.export_session_at(root_idx, session_idx, window, cx);
                    })
                    .ok();
            },
        ))
        .separator()
        .item(
            // Waiting for its host, the same command asks to restart the
            // host's service, and says so.
            match (run, host_wait) {
                // Still, so the pointer promises no press.
                (true, _) => crate::controls::menu_still(|_, _| div().child("Restart the agent")),
                (false, true) => crate::controls::menu_command(
                    "Restart the host service…",
                    Box::new(crate::shell::RestartSession),
                    "Shell",
                ),
                (false, false) => crate::controls::menu_command(
                    "Restart the agent",
                    Box::new(crate::shell::RestartSession),
                    "Shell",
                ),
            }
            .on_click(move |_, window, cx: &mut App| {
                restart
                    .update(cx, |shell: &mut Shell, cx| {
                        shell.restart_session_at(root_idx, session_idx, window, cx);
                    })
                    .ok();
            }),
        )
        .separator()
        // A plain word: the conversation is kept and can be resumed, so
        // closing takes nothing that cannot come back. A lead's always asks
        // whether its workers close with it, and says so.
        .item(
            crate::controls::menu_item(match crate::control::close_asks(uid, Closing::Now) {
                CloseAsks::Workers(_) => "Close session…",
                CloseAsks::Now | CloseAsks::Turn => "Close session",
            })
            .on_click(move |_, window, cx: &mut App| {
                close
                    .update(cx, |shell: &mut Shell, cx| {
                        shell.close_session(root_idx, session_idx, window, cx);
                    })
                    .ok();
            }),
        )
        // On a host, closing only stops watching; this stops its agent there.
        .when_some(host.clone(), |menu, host| {
            let words = SharedString::from(format!("End on {host}…"));
            menu.item(
                crate::controls::menu_row(move |_, _| {
                    div().text_color(danger).child(words.clone())
                })
                .on_click(move |_, window, cx: &mut App| {
                    end.update(cx, |shell: &mut Shell, cx| {
                        shell.ask_end_session(uid, window, cx);
                    })
                    .ok();
                }),
            )
        })
    }
}

/// The words of the action that sends a failed turn's prompt again.
pub(super) const RESEND: &str = "Send the last prompt again";

/// How a session row stands: the one on screen, the one the keyboard is on.
pub(super) struct Mark {
    /// The session the conversation shows: the chosen fill.
    pub(super) shown: bool,
    /// The keyboard's row, while the list holds the keys and the keys put it
    /// there: the ring, and its actions as if it were hovered.
    pub(super) at: bool,
    /// Its turn failed and its last prompt can go again.
    pub(super) resend: bool,
}

/// How far left of a worker's row the rule tying it to its lead runs: under
/// the middle of the lead's mark, which the row's inset and half the mark's
/// slot put that far back from the worker's own edge.
const LEAD_RULE: gpui::Rems = rems(0.5);

/// A session: its mark, its title and `⋯`, and under the title
/// `state · who · age`, who being the agent, or the project in a flat list,
/// the state's word in its own ink while it waits on the person. Over the end
/// of that line while the pointer or the keyboard is on the row: Stop while it
/// runs, Send again once it failed, and Close.
///
/// Only the tree's rows are dragged: a flat list is in an order this app
/// keeps nowhere, so there would be nothing for a drop to write into.
pub(super) fn session_row(
    item: &Item,
    who: &str,
    place: super::model::Place,
    mark: Mark,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let (root, session, uid, signal) = (item.root, item.session, item.uid, item.signal);
    let host_wait = signal == Some(SessionSignal::HostWait);
    let chosen = mark.shown;
    let (rest, hovered) = row_surfaces(chosen, cx);
    let (name_ink, meta_ink) = row_inks(chosen, cx);
    let group = SharedString::from(format!("rail-session-{uid}"));
    let title = SharedString::from(item.title.clone());
    let host = item.host.as_deref();
    let host_name = host.map(SharedString::from);
    let state =
        super::model::meta_state(signal, host, item.background, item.subagents, item.waiting);
    let tail = super::model::meta_tail(signal, who, item.age);
    // The whole line, as the hover reads it: the branch after the state.
    let facts = SharedString::from(match &item.branch {
        Some(branch) => format!("{state} · {branch}{tail}"),
        None => format!("{state}{tail}"),
    });
    let ink = |color| HighlightStyle {
        color: Some(color),
        ..HighlightStyle::default()
    };
    // The state's word leads the line, so its ink runs over its own bytes; a
    // lead's waiting workers follow it, in the ink of waiting on the person.
    let word_end = super::model::state_word(signal, host).len();
    let waiting = super::model::waiting_span(signal, host, item.waiting)
        .map(|span| (span, ink(crate::theme::status_ink(cx).warning)));
    let words = StyledText::new(SharedString::from(state)).with_highlights(
        word_ink(signal, cx)
            .map(|color| (0..word_end, ink(color)))
            .into_iter()
            .chain(waiting),
    );
    let (shell, hover) = (cx.entity().downgrade(), hover_fill(cx));
    let label = SharedString::from(match (signal, host) {
        (Some(SessionSignal::HostLost), Some(host)) => {
            let host = onehand_core::workspace::HostName(host.to_string());
            crate::hosts::not_connected(&host, crate::hosts::retrying(cx, &host))
        }
        _ => format!("{}: {}", super::model::word(signal), signal_hint(signal)),
    });
    let tip = title.clone();
    let meta_tip = facts.clone();
    #[expect(
        clippy::disallowed_methods,
        reason = "a rail row made by hand, which no shared builder draws"
    )]
    let row = div()
        .id(gpui::ElementId::Name(group.clone()))
        .group(group.clone())
        .v_flex()
        .relative()
        .py_1()
        // A session's mark stands under its project's folder and its title
        // under the name. The row's fill starts past the fold control's
        // column, so a chosen row carries no empty band on its left. A worker
        // is set in once more, under its lead's title.
        .ml(rems(super::INDENT.0 * f32::from(place.depth())))
        // A rule down from the lead's mark ties a worker to it.
        .when(place.nested, |row| {
            row.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(rems(-LEAD_RULE.0))
                    .w_px()
                    .bg(cx.palette().border),
            )
        })
        .px_2()
        .rounded(cx.palette().radius)
        .cursor_pointer();
    row.when(chosen, |d| d.bg(super::row::chosen_fill(cx)))
        .when(!chosen, |d| d.hover(move |d| d.bg(hover)))
        .on_click(
            cx.listener(move |shell: &mut Shell, _: &ClickEvent, window, cx| {
                shell.rail_open_session(root, session, false, window, cx);
            }),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(status_mark(("status", uid).into(), signal, label, None, cx))
                .child(
                    faded(("title", uid), title, group.clone(), rest, hovered)
                        .tooltip(onehand_ui::tip(move |window, cx| {
                            Tooltip::new(tip.clone()).build(window, cx)
                        }))
                        .text_color(name_ink),
                )
                .child(on_hover(
                    &group,
                    mark.shown || mark.at,
                    labelled(
                        ("session-menu-name", uid),
                        "Session actions",
                        menu_button(
                            row_control(("session-menu", uid), Icon::Ellipsis, cx),
                            "What can be done with this session",
                            session_menu(
                                root,
                                session,
                                uid,
                                mark.resend,
                                host_wait,
                                host_name.clone(),
                                shell.clone(),
                            ),
                        ),
                    ),
                )),
        )
        .child(
            div()
                .h_flex()
                .relative()
                // Past the mark's column and the gap after it, so the facts
                // start under the title.
                .pl_6()
                .text_xs()
                .child(
                    faded(
                        ("meta", uid),
                        meta_line(words, item.branch.clone(), tail),
                        group.clone(),
                        rest,
                        hovered,
                    )
                    .text_color(meta_ink)
                    .tooltip(covered_tip(&group, move |window, cx| {
                        Tooltip::new(meta_tip.clone()).build(window, cx)
                    })),
                )
                .child(actions(
                    item,
                    mark.resend,
                    &group,
                    (rest, hovered),
                    mark.at && !mark.shown,
                    cx,
                )),
        )
        .when(mark.at, |row| row.child(key_ring(cx)))
        // A worker's place follows its lead, so it is not dragged.
        .when(place.drags(), |row| {
            let (target, ghost) = (shell.clone(), SharedString::from(item.title.clone()));
            row.on_drag(
                SessionDrag {
                    root,
                    from: session,
                },
                move |_, _, _, cx| {
                    let ghost = ghost.clone();
                    cx.new(|_| DragGhost(ghost))
                },
            )
            // The same refusal as the drop below: this one stops the row
            // promising a drop it will not take, that one stops it taking one.
            .drag_over::<SessionDrag>(move |style, drag, _, cx| match drag.root == root {
                true => style.bg(hover_fill(cx)),
                false => style,
            })
            .on_drop(move |drag: &SessionDrag, _, cx| {
                if drag.root != root {
                    return;
                }
                let from = drag.from;
                let _ = target.update(cx, |shell: &mut Shell, cx| {
                    shell.move_session(root, from, session, cx);
                });
            })
        })
        .context_menu(move |menu, window, cx| {
            session_menu(
                root,
                session,
                uid,
                mark.resend,
                host_wait,
                host_name.clone(),
                shell.clone(),
            )(menu, window, cx)
        })
        .into_any_element()
}

/// A session's quick actions, over the end of its meta line while the pointer
/// is on the row, and while the keyboard is (`keyed`) unless it is the
/// session on screen, whose line they would hide for as long as it shows. On
/// the row's own fill, at rest or hovered, so what is under them does not show
/// through.
fn actions(
    item: &Item,
    resend: bool,
    group: &SharedString,
    (rest, hovered): (Hsla, Hsla),
    keyed: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + use<> {
    let (root, session, uid, signal) = (item.root, item.session, item.uid, item.signal);
    let button = |id: &'static str, icon: onehand_ui::Glyph, tip: &'static str, cx: &App| {
        meta_control((id, uid), icon, cx).named(tip)
    };
    covering(div().id(("session-actions", uid)), group)
        .h_flex()
        .absolute()
        .right_0()
        .top_0()
        .bottom_0()
        .bg(rest)
        .when(!keyed, |d| d.invisible())
        .group_hover(group.clone(), move |s| s.visible().bg(hovered))
        .when(signal == Some(SessionSignal::Busy) && item.in_turn, |d| {
            d.child(labelled(
                ("session-stop-name", uid),
                "Stop the turn",
                button(
                    "session-stop",
                    onehand_ui::glyph(onehand_ui::Icon::Square),
                    "Stop the turn",
                    cx,
                )
                .on_click(cx.listener(move |shell: &mut Shell, _, _, cx| {
                    shell.stop_turn(uid, cx);
                })),
            ))
        })
        .when(resend, |d| {
            d.child(labelled(
                ("session-again-name", uid),
                RESEND,
                button("session-again", onehand_ui::glyph(Icon::Redo), RESEND, cx).on_click(
                    cx.listener(move |shell: &mut Shell, _, _, cx| {
                        shell.resend_last_prompt(uid, cx);
                    }),
                ),
            ))
        })
        .child(labelled(
            ("session-close-name", uid),
            "Close the session",
            button(
                "session-close",
                onehand_ui::glyph(onehand_ui::Icon::Archive),
                "Close the session; its conversation is kept",
                cx,
            )
            .on_click(cx.listener(move |shell: &mut Shell, _, window, cx| {
                shell.close_session(root, session, window, cx);
            })),
        ))
}

/// A session's second line: the state and its counts, then, in a worktree,
/// the branch mark and the branch, then ` · who · age`. Narrowed, the branch
/// gives way first; what is left past it is cut at the row's end.
fn meta_line(state: StyledText, branch: Option<SharedString>, tail: String) -> impl IntoElement {
    div()
        .h_flex()
        .items_center()
        .min_w_0()
        .child(div().flex_none().child(state))
        .when_some(branch, |line, branch| {
            line.child(div().flex_none().child(" · ")).child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .flex_shrink_1()
                    .child(onehand_ui::glyph(onehand_ui::Icon::GitBranch).beside_meta())
                    .child(div().min_w_0().truncate().child(branch)),
            )
        })
        .child(div().flex_none().child(tail))
}
