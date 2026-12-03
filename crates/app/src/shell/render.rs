use super::{
    CloseSession, FocusComposer, NewSession, NextSession, OpenNeovim, OpenSettings, PrevSession,
    RestartSession, RunWorkflow, SaveFile, ShowBoard, ShowSchedules, ShowTasks, ToggleMarkdown,
    ToggleMaximize, ToggleRail, ToggleTerminal, ToggleWorkbench, ToggleWorkbenchVisibility, ZoomIn,
    ZoomOut, ZoomReset,
};
use super::{FocusedPanel, SelectSession, Shell, ZoomStep};
use crate::state::Shared;
use crate::workbench::{EDITOR_MODE, MARKDOWN_MODE};
use gpui::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window, div,
    px,
};
use onehand_core::config::PanelLayout;
use onehand_ui::Layout;
use onehand_ui::Paint as _;
use onehand_ui::h_resizable;
use onehand_ui::kit::{ResizableState, WindowExt as _, resizable_panel};

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.apply_presentation(window, cx);
        self.apply_terminal_height(window, cx);
        self.sync_layout_saved(cx);
        // A panel maximized in the app direction is the whole window: the rail
        // is not rendered at all rather than rendered at zero width, so
        // nothing of it can catch a click along the edge.
        let rail = (self.app_maximized.is_none() && !self.rail_hidden)
            .then(|| crate::rail::rail(self, window, cx));
        let dock = div().size_full().child(self.dock.clone());
        // With no rail there is no split to drag, so there is no split: an
        // `h_resizable` holding one panel would draw a handle against the
        // window's edge that resizes nothing.
        let body = match rail {
            None => dock.into_any_element(),
            Some(rail) => h_resizable("rail-split")
                .with_state(&self.rail_split)
                .child(
                    // `fixed`: the panel sets `flex_grow: 1` on itself, and a
                    // rail that grows is a rail that takes whatever the dock is
                    // not using -- which is most of the window. Fixed also keeps
                    // it at the width dragged to when the window resizes, where
                    // the split would scale it by the same share as the dock.
                    resizable_panel()
                        .size(px(self.window.workspace.layout.rail_w))
                        .size_range(px(PanelLayout::RAIL_MIN)..px(PanelLayout::RAIL_MAX))
                        .fixed()
                        // No line down its edge: the boxes beside it stand off
                        // the window's fill it shares.
                        .child(
                            div()
                                .debug_selector(|| "rail".into())
                                .size_full()
                                .child(rail),
                        ),
                )
                .child(resizable_panel().child(dock))
                // Called once, when a drag ends: the one thing that changes the
                // width the person wants. Saved through the same debounce the
                // dock's own resizing goes through.
                .on_resize(
                    cx.listener(|shell: &mut Self, _: &Entity<ResizableState>, _, cx| {
                        shell.window.workspace.layout_mut().rail_w = shell.rail_width(cx);
                        shell.save_workspace_soon(cx);
                    }),
                )
                .into_any_element(),
        };
        // The rail and the dock are the whole frame now. `flex_1` + `min_h_0`
        // is left as it is because the body still has to be allowed to shrink
        // below its content rather than growing the window: both forms of it
        // are `size_full`, so this wrapper sets no direction of its own.
        // On the window's fill, which shows in the gaps between the boxes.
        // Each box carries the gap along its own left and top, so the body
        // pads only the window's right and foot to match.
        let body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .pr(onehand_ui::tokens::REGION_GAP)
            .pb(onehand_ui::tokens::REGION_GAP)
            .bg(cx.palette().sidebar)
            .child(body);
        let frame = div()
            .size_full()
            .v_flex()
            .key_context("Shell")
            .on_action(
                cx.listener(|shell: &mut Self, _: &OpenSettings, window, cx| {
                    shell.toggle_settings(window, cx);
                }),
            )
            .on_action(cx.listener(
                |shell: &mut Self, _: &ToggleWorkbenchVisibility, window, cx| {
                    shell.toggle_workbench(window, cx);
                },
            ))
            .on_action(cx.listener(|shell: &mut Self, _: &ToggleRail, window, cx| {
                shell.toggle_rail(window, cx);
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &ToggleMarkdown, window, cx| {
                    shell.show_workbench(MARKDOWN_MODE, window, cx);
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, _: &ToggleWorkbench, window, cx| {
                    shell.show_workbench(EDITOR_MODE, window, cx);
                }),
            )
            .on_action(cx.listener(|shell: &mut Self, _: &SaveFile, _, cx| {
                shell
                    .workbench
                    .update(cx, |panel, cx| panel.save_active(cx));
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &ToggleTerminal, window, cx| {
                    shell.show_terminal(window, cx);
                }),
            )
            .on_action(cx.listener(|shell: &mut Self, _: &OpenNeovim, window, cx| {
                shell.show_neovim(window, cx);
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &FocusComposer, window, cx| {
                    shell.last_panel = FocusedPanel::Chat;
                    shell
                        .chat
                        .update(cx, |pane, cx| pane.focus_composer(window, cx));
                }),
            )
            .on_action(cx.listener(|shell: &mut Self, _: &NewSession, window, cx| {
                // Once per press: key repeat on a held chord would otherwise
                // start an agent per repeat.
                // The caret goes to the new composer: a key pressed from the
                // terminal is asking to type to the agent it just started.
                if shell.held_commands.insert(crate::keymap::NEW_SESSION) {
                    shell.new_session(window, cx);
                    shell.last_panel = FocusedPanel::Chat;
                }
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &RestartSession, window, cx| {
                    if shell.held_commands.insert(crate::keymap::RESTART) {
                        shell.restart_session(window, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, _: &CloseSession, window, cx| {
                    if shell.held_commands.insert(crate::keymap::CLOSE_SESSION) {
                        shell.close_active_session(window, cx);
                    }
                }),
            )
            .on_action(cx.listener(|shell: &mut Self, _: &ZoomIn, window, cx| {
                shell.zoom(ZoomStep::In, window, cx);
            }))
            .on_action(cx.listener(|shell: &mut Self, _: &ZoomOut, window, cx| {
                shell.zoom(ZoomStep::Out, window, cx);
            }))
            .on_action(cx.listener(|shell: &mut Self, _: &ZoomReset, window, cx| {
                shell.zoom(ZoomStep::Reset, window, cx);
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &NextSession, window, cx| {
                    shell.cycle_session(true, window, cx);
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, _: &PrevSession, window, cx| {
                    shell.cycle_session(false, window, cx);
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, action: &SelectSession, window, cx| {
                    shell.select_session(action.index, window, cx);
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, _: &RunWorkflow, window, cx| {
                    shell.begin_workflow(window, cx);
                }),
            )
            .on_action(cx.listener(
                |shell: &mut Self, _: &crate::rail::FocusRailSearch, window, cx| {
                    shell.open_palette(window, cx);
                },
            ))
            .on_action(
                cx.listener(|shell: &mut Self, _: &crate::rail::RailNext, window, cx| {
                    shell.rail_step(true, window, cx);
                }),
            )
            .on_action(
                cx.listener(|shell: &mut Self, _: &crate::rail::RailPrev, window, cx| {
                    shell.rail_step(false, window, cx);
                }),
            )
            .on_action(cx.listener(|shell: &mut Self, _: &ShowTasks, window, cx| {
                shell.show_tasks(None, window, cx);
            }))
            .on_action(cx.listener(|shell: &mut Self, _: &ShowBoard, window, cx| {
                shell.show_active_board(window, cx);
            }))
            .on_action(
                cx.listener(|shell: &mut Self, _: &ShowSchedules, window, cx| {
                    shell.show_schedules(None, window, cx);
                }),
            )
            .on_action(|_: &crate::shell::ToggleHostBuilds, window, cx| {
                crate::chat::pane::toggle_host_builds(window, cx);
            })
            .on_action(
                cx.listener(|shell: &mut Self, _: &ToggleMaximize, window, cx| {
                    shell.toggle_maximize(window, cx);
                }),
            )
            // Commit on release of the actual shortcut modifiers, including remaps.
            .on_modifiers_changed(cx.listener(
                |shell: &mut Self, event: &gpui::ModifiersChangedEvent, _, cx| {
                    if shell
                        .tab_cycle
                        .as_ref()
                        .is_some_and(|cycle| !cycle.held(event.modifiers))
                    {
                        shell.end_cycle(cx);
                    }
                },
            ))
            .child(self.title_bar(window, cx))
            .child(body);

        // The library's own sheet, dialog and toast layers are mounted by
        // `Root` itself, beside this view rather than inside it; all the shell
        // needs is whether one of them is up.
        let layered =
            self.dialog_up() || window.has_active_sheet(cx) || window.has_active_dialog(cx);
        let tooltip_guard = crate::controls::tooltip_guard(layered, window, cx);

        div()
            .size_full()
            .relative()
            .child(frame)
            .child(tooltip_guard)
            // The backdrop under the shell's own dialogs. The library dims
            // the window only under a dialog it opened itself, and these are
            // mounted here instead, so without this they stand on the app's
            // own surface and read as part of the page behind them.
            .children(self.dialog_up().then(|| {
                let dim = cx.palette().overlay;
                div().absolute().inset_0().bg(dim)
            }))
            // Above the frame, below the library's own layers: this one is
            // rendered by the shell rather than stored in `Root`, because it is
            // opened by a menu entry rather than by a control that can carry a
            // `Dialog::trigger`.
            .children(
                self.renaming
                    .map(|_| crate::dialogs::rename_session(self, cx)),
            )
            .children(
                self.project_rename
                    .is_some()
                    .then(|| crate::dialogs::rename_project(self, cx)),
            )
            // Opened from the same kind of menu entry, and mounted here for the
            // same reason: there is no control left on screen to hang a
            // `Dialog::trigger` on by the time it is wanted.
            .children(
                self.worktree_draft
                    .is_some()
                    .then(|| crate::dialogs::new_worktree(self, cx)),
            )
            // And again for the same reason: the branch chip's menu is gone by
            // the time this is on screen.
            .children(
                self.branch_draft
                    .is_some()
                    .then(|| crate::dialogs::rename_branch(self, cx)),
            )
            // And the workflow launcher, opened from a menu entry or a key.
            .children(
                self.workflow_launcher
                    .is_some()
                    .then(|| crate::dialogs::run_workflow(self, window, cx)),
            )
            // And the add-a-project-on-a-host form, opened from the rail.
            .children(
                self.host_project
                    .is_some()
                    .then(|| crate::dialogs::add_host_project(self, window, cx)),
            )
            // And the offload form, opened from a project's menu.
            .children(
                self.offload_draft
                    .is_some()
                    .then(|| crate::dialogs::offload(self, window, cx)),
            )
            // And the build host form, opened from Settings' Projects page.
            .children(
                self.build_host_draft
                    .is_some()
                    .then(|| crate::dialogs::build_host(self, window, cx)),
            )
            // And the routed command form, opened from the same page.
            .children(
                self.route_draft
                    .is_some()
                    .then(|| crate::dialogs::route(self, window, cx)),
            )
            // And the board column form, opened from the same page.
            .children(
                self.column_draft
                    .is_some()
                    .then(|| crate::dialogs::column(self, window, cx)),
            )
            // And *Start task…*, opened from an issue.
            .children(
                self.start_task_draft
                    .is_some()
                    .then(|| crate::dialogs::start_task(self, window, cx)),
            )
            // And the agent form, opened from Settings' rows, rebuilt every
            // frame.
            .children(
                self.agent_form
                    .then(|| crate::dialogs::agent_form(self, window, cx)),
            )
    }
}

/// Hears every key release in the window and hands it to the window's shell.
///
/// A key held on a command latches it until released (`held_commands`), and
/// the release has to reach the shell wherever focus went in between: a
/// confirm the command opened takes focus into the library's dialog layer,
/// which `Root` mounts beside the shell rather than inside it, so a listener
/// anywhere in the shell's own tree never hears the release and the same key
/// does nothing until pressed again. Wrapped around the whole root surface,
/// the listener is on every path a key event takes.
pub(super) struct KeyRelease;

impl KeyRelease {
    /// Register for every window opened from here on. A root copies the
    /// registered plugins when it is built, so this runs before the first.
    pub(super) fn register(cx: &mut gpui::App) {
        onehand_ui::kit::base::Root::register_plugin::<Self>(cx, |_, _| Self);
    }
}

impl Render for KeyRelease {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}

impl onehand_ui::kit::base::RootPlugin for KeyRelease {
    fn decorate(
        &self,
        surface: gpui::AnyElement,
        root: &onehand_ui::kit::base::Root,
        _: &mut Window,
        _: &mut gpui::App,
    ) -> impl IntoElement {
        let Ok(shell) = root.view().clone().downcast::<Shell>() else {
            return surface;
        };
        // `size_full`: this sits outside the library's window border too,
        // and a wrapper sized by its content shrinks the window's to it.
        div()
            .size_full()
            .capture_key_up(move |event: &gpui::KeyUpEvent, _, cx| {
                shell.update(cx, |shell, cx| {
                    let overrides = &Shared::global(cx).keymap;
                    shell
                        .held_commands
                        .retain(|id| !crate::keymap::released(id, &event.keystroke.key, overrides));
                });
            })
            .child(surface)
            .into_any_element()
    }
}

impl Shell {
    /// Whether one of the shell's own dialogs is up.
    fn dialog_up(&self) -> bool {
        self.renaming.is_some()
            || self.project_rename.is_some()
            || self.worktree_draft.is_some()
            || self.branch_draft.is_some()
            || self.host_project.is_some()
            || self.offload_draft.is_some()
            || self.build_host_draft.is_some()
            || self.route_draft.is_some()
            || self.column_draft.is_some()
            || self.start_task_draft.is_some()
            || self.workflow_launcher.is_some()
            || self.agent_form
    }

    /// Note what holds the keyboard as one of the shell's own dialogs opens.
    /// A dialog opened over another keeps the first one's, so closing both
    /// lands where the first was opened from.
    pub(super) fn remember_focus(&mut self, window: &Window, cx: &gpui::App) {
        if !self.dialog_up() {
            self.dialog_return = window.focused(cx).map(|focus| focus.downgrade());
        }
    }

    /// The keyboard left the frame. Once the shell's dialogs are all gone it
    /// goes back to what held it when the first one opened; and when that is
    /// gone too, or not drawn (which loses the keyboard once more and lands
    /// here again with nothing remembered), to the conversation, which every
    /// page and session keeps on screen.
    pub(super) fn focus_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_up() {
            return;
        }
        match self.dialog_return.take().and_then(|back| back.upgrade()) {
            Some(focus) => focus.focus(window, cx),
            None => self
                .chat
                .update(cx, |pane, cx| pane.reclaim_focus(window, cx)),
        }
    }
}
