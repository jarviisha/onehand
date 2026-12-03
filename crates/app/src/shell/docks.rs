use super::{FocusedPanel, Shell, ZoomStep, dock_rules, workbench_slot};
use crate::workbench::NEOVIM_MODE;
use gpui::{App, Context, Focusable as _, Window, px};
use gpui::{Entity, EntityId};
use onehand_core::config::PanelLayout;
use onehand_ui::kit::{dock::DockArea, dock::DockLayout, dock::DockPlacement, dock::PanelId};
use std::path::Path;

impl Shell {
    /// Whether the Workbench is on screen: its slot shown.
    pub(super) fn workbench_open(&self, cx: &App) -> bool {
        self.workbench.read(cx).shown()
    }

    /// The panel a panel-scoped command addresses: whichever holds focus, else
    /// the last one a panel command was aimed at, while it is on screen.
    pub fn focused_panel(&self, window: &Window, cx: &App) -> FocusedPanel {
        if self.terminal.focus_handle(cx).contains_focused(window, cx) {
            FocusedPanel::Terminal
        } else if self.workbench.focus_handle(cx).contains_focused(window, cx) {
            FocusedPanel::Workbench
        } else if self.chat.focus_handle(cx).contains_focused(window, cx) {
            FocusedPanel::Chat
        } else {
            dock_rules::addressed(
                self.last_panel,
                self.dock.read(cx).is_dock_open(DockPlacement::Bottom),
                self.workbench_open(cx),
            )
        }
    }

    /// Note whether a shell of the active root is running a command.
    ///
    /// One fact and one reader: the title bar's terminal dot, which is the
    /// only thing on screen that can say a command is still going behind a
    /// closed dock. Runs whenever the terminal panel notifies: on its own
    /// changes (tabs, project, zoom) and when its watch sees a command start or
    /// end, since a grid's output reaches the grid and not the panel. Guarded,
    /// because most of those notifies change nothing here.
    pub(super) fn sync_terminal_live(&mut self, cx: &mut Context<Self>) {
        let live = self.terminal.read(cx).running();
        if self.terminal_live != live {
            self.terminal_live = live;
            cx.notify();
        }
    }

    /// Save the docks' layout when it moved. Run on every frame the window
    /// draws, after the frame's sizes are settled, because a dock opens and a
    /// size is dragged from more places than any one hook sees -- and a
    /// window resized, which re-sizes the split without changing what the
    /// person wants, saves nothing.
    pub(super) fn sync_layout_saved(&mut self, cx: &mut Context<Self>) {
        let layout = self.dock_layout(cx);
        // The first frame only learns the layout it opened with.
        if self
            .layout_saved
            .replace(layout)
            .is_some_and(|was| was != layout)
        {
            self.save_workspace_soon(cx);
        }
    }

    /// Read the dock's current geometry back out.
    ///
    /// Four facts, not `DockArea::dump`. `dump` produces a whole
    /// `DockAreaState`, but *restoring* one rebuilds every panel through
    /// gpui-component's process-global `PanelRegistry` — and onehand's panels
    /// are per window and held by the shell, so the shell would be left holding
    /// handles to orphans, and one global registry could not tell two windows'
    /// panels apart anyway. The arrangement here is fixed by design, so what a
    /// user actually changes is these values (see
    /// `onehand_core::config::PanelLayout`).
    ///
    /// The rail's width comes from the split it lives in rather than from the
    /// dock, because the rail is not in the dock -- but it is the same fact and
    /// belongs in the same snapshot.
    pub(super) fn dock_layout(&self, cx: &App) -> PanelLayout {
        let dock = self.dock.read(cx);
        let fallback = self.window.workspace.layout;
        PanelLayout {
            // The width the person wants, never one a narrow window drew.
            workbench_w: fallback.workbench_w,
            workbench_open: self.workbench_open(cx) || self.stepped_aside,
            // The height the person wants, never one a short window drew.
            terminal_h: fallback.terminal_h,
            terminal_open: dock.is_dock_open(DockPlacement::Bottom),
            // The width the person dragged to, never one a resized window
            // scaled it to.
            rail_w: fallback.rail_w,
        }
    }

    /// How wide the rail is right now, as the split has it.
    ///
    /// The saved width is only ever the answer when the live one cannot be:
    /// the split seeds every panel at its own floor before the first prepaint
    /// measures anything, so a size outside the range the rail could have been
    /// dragged to is that gap rather than a width the user chose.
    ///
    /// Read when a drag ends, as the width the person now wants; a drag never
    /// leaves it outside that range.
    pub fn rail_width(&self, cx: &App) -> f32 {
        self.rail_split
            .read(cx)
            .sizes()
            .first()
            .map(|w| f32::from(*w))
            .filter(|w| (PanelLayout::RAIL_MIN..=PanelLayout::RAIL_MAX).contains(w))
            .unwrap_or(self.window.workspace.layout.rail_w)
    }

    /// Open the bottom terminal on a named root.
    ///
    /// Selection first for the same reason `new_session_in` does it: the
    /// terminal is a tab per root, so opening it without switching would put
    /// the user in a shell in one project while every other panel says another.
    pub fn open_terminal_in(
        &mut self,
        root_idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_root(root_idx, window, cx);
        // Never the closing direction: this was asked for by name, and a menu
        // entry called *Open terminal* that closes the terminal is a bug that
        // reads as one.
        if !self.dock.read(cx).is_dock_open(DockPlacement::Bottom) {
            self.show_terminal(window, cx);
        }
    }

    /// Open and focus a mode. Repeating its shortcut never hides the panel.
    pub fn show_workbench(
        &mut self,
        mode: onehand_workbench::ModeId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The Workbench and the terminal are one project's, and the workspace
        // page stands on none.
        if self.page_shown(cx) {
            return;
        }
        self.last_panel = FocusedPanel::Workbench;
        self.stepped_aside = false;
        self.workbench
            .update(cx, |panel, cx| panel.set_mode(mode, cx));
        workbench_slot::set_open(self, true, window, cx);
        self.workbench
            .update(cx, |panel, cx| panel.focus_active(window, cx));
        cx.notify();
    }

    /// Toggle visibility independently of focus, preserving the selected mode.
    pub(super) fn toggle_workbench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.workbench_open(cx) {
            self.hide_workbench(window, cx);
        } else {
            let mode = self.workbench.read(cx).mode();
            self.show_workbench(mode, window, cx);
        }
    }

    /// Put the Workbench away, the caret given back to the conversation if
    /// it was in there (see [`workbench_slot::set_open`]).
    pub(super) fn hide_workbench(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stepped_aside = false;
        self.leave_workbench_focus(cx);
        // A maximized panel cannot be left filling the window once it is put
        // away, and the way back out of that is the button that just went
        // away with it.
        if self.app_maximized == Some(FocusedPanel::Workbench) {
            self.set_app_maximized(None, cx);
            workbench_slot::set_chat_shown(self, true, cx);
        }
        workbench_slot::set_open(self, false, window, cx);
        cx.notify();
    }

    /// Toggle the bottom terminal regardless of focus. A shell is spawned on
    /// first open and never at boot (see [`crate::terminal`]).
    pub fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let press = dock_rules::terminal_press(
            self.page_shown(cx),
            self.dock.read(cx).is_dock_open(DockPlacement::Bottom),
            self.terminal.read(cx).has_shell(),
        );
        let spawn = match press {
            dock_rules::TerminalPress::Nothing => return,
            dock_rules::TerminalPress::Close => {
                self.last_panel = FocusedPanel::Terminal;
                self.set_terminal_visible(false, window, cx);
                return;
            }
            dock_rules::TerminalPress::Open { spawn } => spawn,
        };
        self.last_panel = FocusedPanel::Terminal;
        self.set_terminal_visible(true, window, cx);
        self.terminal.update(cx, |panel, cx| {
            if spawn {
                panel.open_shell(window, cx);
            }
            panel.focus_active(window, cx);
        });
        cx.notify();
    }

    /// Open Neovim on the active project, as the Workbench's third mode.
    ///
    /// Spawned here rather than by the mode switch, so that clicking the mode
    /// strip stays a view change: the key is the request to *start* an editor,
    /// and a tab that launched a process when clicked would be the one control
    /// in the panel that does something irreversible-looking.
    ///
    /// Three-state after that, like the other two Workbench keys and for the
    /// same reason: closing the dock puts the editor aside rather than ending
    /// it — the panel entity outlives the dock, so the PTY, its scrollback and
    /// whatever is unsaved in the buffer are all still there on the next press.
    pub fn show_neovim(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Refused before the editor is started, not only before the dock
        // opens: on the workspace page there is no project to start it in.
        if self.page_shown(cx) {
            return;
        }
        self.workbench.update(cx, |panel, cx| panel.start_child(cx));
        self.show_workbench(NEOVIM_MODE, window, cx);
    }

    /// Put the terminal on screen, or take it off.
    ///
    /// **Mounted and unmounted, not opened and closed.** A *closed* bottom dock
    /// still draws a strip of title bar, on the library's own reasoning that the
    /// button to reopen it lives there — and this terminal has no such button to
    /// put on it. What was left was a bare band of chrome across the bottom of
    /// every window, in every project, naming nothing and reopening nothing.
    /// With no bottom dock at all there is nothing to draw, and the way back is
    /// the key and the terminal button in the conversation's header.
    pub(super) fn set_terminal_visible(
        &mut self,
        visible: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if visible == self.dock.read(cx).is_dock_open(DockPlacement::Bottom) {
            return;
        }
        // Asked while the panel is still in the frame, because a handle that is
        // no longer drawn cannot answer it. Every route that takes the terminal
        // off screen arrives here -- the key, the header button, the project
        // menu, a project handing its dock over -- so the caret is given back
        // once rather than at each of them.
        if !visible && self.terminal.focus_handle(cx).contains_focused(window, cx) {
            self.chat
                .update(cx, |pane, cx| pane.reclaim_focus(window, cx));
        }
        if visible {
            // The panel entity is the same one every time, so the shells, their
            // PTYs and their scrollback all survive being taken off screen --
            // only the dock around them is rebuilt.
            let height = px(self.window.workspace.layout.terminal_h);
            let terminal = self.terminal.clone();
            self.dock.update(cx, |area, cx| {
                mount_terminal(area, &terminal, height, window, cx);
                cx.notify();
            });
            // A host keeps its project's shells while the dock is away, and
            // may have started more since: they are asked for again.
            self.terminal.update(cx, |panel, cx| panel.show_host(cx));
            cx.notify();
            return;
        }
        // A maximized panel cannot be unmounted out from under the zoom: the
        // dock area would be left blown up over something that is no longer
        // mounted, and the key that undoes it is the same key that got here.
        if self.app_maximized == Some(FocusedPanel::Terminal) {
            self.set_app_maximized(None, cx);
            self.dock
                .update(cx, |dock, cx| dock.set_zoomed_out(window, cx));
        }
        self.dock.update(cx, |area, cx| {
            area.remove_dock(DockPlacement::Bottom, window, cx);
            cx.notify();
        });
        cx.notify();
    }

    /// Hand the terminal dock over from the project being left to the one
    /// arriving.
    ///
    /// Called from the one place the selection actually moves, and it does both
    /// halves there: it files the live state under the root that owns it, then
    /// puts the dock into whatever the incoming root left it in. Doing it at the
    /// handover rather than at each of the four controls that can toggle the
    /// dock is what keeps this from being four places to forget — the dock is
    /// read, never assumed.
    ///
    /// A session switch inside one project is not a handover: the dock on screen
    /// is already this root's, so the live state is filed and nothing moves.
    /// Restoring there would fight a user who had just opened it.
    pub(super) fn follow_terminal_dock(
        &mut self,
        root: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let live = self.dock.read(cx).is_dock_open(DockPlacement::Bottom);
        if let Some(wanted) = self.terminal_homes.arrive(root, live) {
            self.set_terminal_visible(wanted, window, cx);
        }
        // Handover or not, and this is the whole rule: a dock that is on
        // screen has a shell in it. A session switch inside one folder falls
        // through to here too -- there the dock was already showing and was
        // already this folder's, so the one way to reach it with nothing inside
        // is to have closed the last shell, and a panel drawn over nothing is
        // what this exists to prevent.
        self.fill_open_terminal(window, cx);
    }

    /// Start a shell where the dock is open on a root that has none.
    ///
    /// **An open dock is a request for a terminal, and the only thing that ever
    /// answered it was the key.** A launch restoring a saved layout mounts the
    /// panel and stops there, so the first thing a user who left the terminal
    /// open saw on the next launch was an empty panel asking them to press
    /// *New terminal* — a question whose answer they had already given by
    /// leaving it open.
    ///
    /// The rule it holds is one sentence — **a terminal dock on screen has a
    /// shell in it** — and it is the panel being *drawn* that earns the shell,
    /// not any particular way of getting there. Arriving at a project, coming
    /// back to one, a launch restoring a layout, or moving between sessions in
    /// a project whose last shell was closed: all of them are the panel about
    /// to be drawn, so all of them go through here.
    ///
    /// This is not the rule that keeps shells lazy, which is about roots nobody
    /// is looking at: this runs for the arriving root alone and only where that
    /// root's dock is open, so a workspace of a dozen projects still starts at
    /// most one shell, in the project on screen, because its dock is showing.
    ///
    /// Called from the handover and nowhere else, for the reason the handover
    /// itself is: the dock is *read* rather than assumed, so this cannot drift
    /// from the four controls that toggle it.
    fn fill_open_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.dock.read(cx).is_dock_open(DockPlacement::Bottom) {
            return;
        }
        self.terminal.update(cx, |panel, cx| {
            if !panel.has_shell() {
                panel.open_shell(window, cx);
            }
        });
    }

    /// Blow the focused panel up to the whole frame, or put it back.
    ///
    /// The rail goes with it -- that is what makes this the *app* direction
    /// rather than the content one, which each panel's tab bar offers as a
    /// button and which leaves the rail in place. Restoring is the same key,
    /// whichever panel is focused: a maximized panel is the only thing on
    /// screen, so there is nothing else the key could mean.
    pub(super) fn toggle_maximize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.focused_panel(window, cx);
        self.toggle_maximize_panel(panel, window, cx);
    }

    /// The same thing for a named panel rather than the focused one.
    ///
    /// Split out because a *control* cannot use the focused-panel rule the key
    /// uses: the button lives in the terminal's own strip and says so, while
    /// the caret at the moment it is pressed may be anywhere -- so routing it
    /// through the key's path would blow up the conversation because that is
    /// where the user happened to be typing.
    ///
    /// Restoring is still whatever is maximized, whoever asks: a maximized
    /// panel is the only thing on screen, so there is nothing else the request
    /// could mean.
    pub(super) fn toggle_maximize_panel(
        &mut self,
        panel: FocusedPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(was) = self.app_maximized {
            self.set_app_maximized(None, cx);
            match was {
                FocusedPanel::Workbench => workbench_slot::set_chat_shown(self, true, cx),
                FocusedPanel::Chat | FocusedPanel::Terminal => self
                    .dock
                    .update(cx, |dock, cx| dock.set_zoomed_out(window, cx)),
            }
            cx.notify();
            return;
        }
        // The rail goes with everything else but the panel, so a caret in it
        // moves into the panel that stays.
        let rail_had_focus = self.rail.holds_focus(window, cx);
        match panel {
            FocusedPanel::Chat => {
                let id = self.chat.entity_id();
                self.dock.update(cx, |dock, cx| {
                    zoom_in(dock, DockPlacement::Center, id, window, cx)
                });
            }
            // The Workbench fills the window by the conversation stepping out
            // of the centre, not by a zoom, so the terminal under both stays
            // where it was. A caret in the conversation goes with it into the
            // Workbench's mode, or it would point at nothing: the panel's own
            // handle takes no typing and lacks a grid's key context. Deferred,
            // so the panel and its mode are reached once the shell's update
            // is done.
            FocusedPanel::Workbench => {
                if self.chat.focus_handle(cx).contains_focused(window, cx) {
                    let workbench = self.workbench.clone();
                    window.defer(cx, move |window, cx| {
                        workbench.update(cx, |panel, cx| panel.focus_active(window, cx));
                    });
                }
                workbench_slot::set_chat_shown(self, false, cx);
            }
            FocusedPanel::Terminal => {
                let id = self.terminal.entity_id();
                self.dock.update(cx, |dock, cx| {
                    zoom_in(dock, DockPlacement::Bottom, id, window, cx)
                });
            }
        }
        if rail_had_focus {
            match panel {
                FocusedPanel::Chat => self
                    .chat
                    .update(cx, |pane, cx| pane.reclaim_focus(window, cx)),
                FocusedPanel::Workbench => self.workbench.focus_handle(cx).focus(window, cx),
                FocusedPanel::Terminal => self.terminal.focus_handle(cx).focus(window, cx),
            }
        }
        self.set_app_maximized(Some(panel), cx);
        cx.notify();
    }

    /// Write the field, and tell the two panels that draw a control toggling it
    /// and so have to know which way round it currently is.
    ///
    /// One setter because the field moves from several places -- the key, each
    /// strip's button, unmounting a maximized terminal, hiding a maximized
    /// Workbench -- and a push left off one of them is a button whose icon says
    /// the opposite of what it does. Guarded inside each panel, because this is
    /// called on paths that run whether or not anything changed and a panel
    /// notifying redraws the window.
    fn set_app_maximized(&mut self, panel: Option<FocusedPanel>, cx: &mut Context<Self>) {
        self.app_maximized = panel;
        let terminal = panel == Some(FocusedPanel::Terminal);
        self.terminal.update(cx, |terminal_panel, cx| {
            terminal_panel.set_maximized(terminal, cx);
        });
        let workbench = panel == Some(FocusedPanel::Workbench);
        self.workbench.update(cx, |workbench_panel, cx| {
            workbench_panel.set_maximized(workbench, cx);
        });
    }

    /// Step the focused panel's zoom.
    ///
    /// The target is the panel that holds focus, falling back to the last one
    /// a panel command addressed -- so zooming right after a shortcut opened a
    /// panel hits that panel, not whatever was under the mouse.
    pub(super) fn zoom(&mut self, step: ZoomStep, window: &mut Window, cx: &mut Context<Self>) {
        let panel = self.focused_panel(window, cx);
        self.zoom_panel(panel, step, cx);
    }

    /// Step one named panel's zoom.
    fn zoom_panel(&mut self, panel: FocusedPanel, step: ZoomStep, cx: &mut Context<Self>) {
        match panel {
            FocusedPanel::Chat => self.chat.update(cx, |pane, cx| {
                step.apply(pane.zoom_mut());
                cx.notify();
            }),
            // Handed the whole value, not a `&mut` to the field: the Workbench's
            // Neovim mode is a measured grid, so a step there has to be pushed
            // into the view as a font size as well as recorded.
            FocusedPanel::Workbench => self.workbench.update(cx, |panel, cx| {
                let mut zoom = panel.zoom();
                step.apply(&mut zoom);
                panel.set_zoom(zoom, cx);
            }),
            FocusedPanel::Terminal => self.terminal.update(cx, |panel, cx| {
                let mut zoom = panel.zoom();
                step.apply(&mut zoom);
                panel.set_zoom(zoom, cx);
            }),
        }
        cx.notify();
    }

    /// Whether the rail is on screen.
    pub(crate) fn rail_shown(&self) -> bool {
        !self.rail_hidden && self.app_maximized.is_none()
    }

    pub(crate) fn rail_state(&self) -> &crate::rail::RailState {
        &self.rail
    }

    pub(crate) fn rail_state_mut(&mut self) -> &mut crate::rail::RailState {
        &mut self.rail
    }

    pub(crate) fn palette(&self) -> &crate::palette::Palette {
        &self.palette
    }

    pub(crate) fn palette_mut(&mut self) -> &mut crate::palette::Palette {
        &mut self.palette
    }

    /// The window's workspace and what is known about its projects, for the
    /// rail to draw.
    pub(crate) fn workspace_window(&self) -> &crate::state::WorkspaceWindow {
        &self.window
    }

    /// Show or hide the rail. The title bar's toggle is the way back to a
    /// hidden one, beside its key. A rail off screen under a panel filling
    /// the window is shown, not hidden further, so a press always shows what
    /// the toggle's ink said was missing.
    pub fn toggle_rail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match rail_toggle(self.rail_hidden, self.app_maximized.is_some()) {
            RailToggle::Show => self.show_rail(window, cx),
            RailToggle::Hide => {
                if self.rail.holds_focus(window, cx) {
                    self.chat
                        .update(cx, |pane, cx| pane.reclaim_focus(window, cx));
                }
                self.rail_hidden = true;
                cx.notify();
            }
        }
    }

    /// Bring the rail back, whatever asked for it: a panel filling the window
    /// hides it as surely as hiding it does.
    pub(crate) fn show_rail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.app_maximized.is_some() {
            self.toggle_maximize(window, cx);
        }
        if self.rail_hidden {
            self.rail_hidden = false;
            cx.notify();
        }
    }

    /// Open issue `number` of the project at `root`: that project selected,
    /// and the Workbench on its Issues mode with the issue showing.
    pub(super) fn open_issue(
        &mut self,
        root: &Path,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.root_index(root) else {
            return;
        };
        self.select_root(idx, window, cx);
        self.show_workbench(crate::workbench::ISSUES_MODE, window, cx);
        self.workbench
            .update(cx, |panel, cx| panel.show_issue(number, cx));
    }

    /// Show `issue` as [`Shell::open_issue`] does, on its project's folder
    /// here. Said in a notification instead, naming the issue as `named`, the
    /// way the press that asked named it, when its project is not in this
    /// window, or, once its file is read off the UI thread, when the file no
    /// longer keeps its number: an empty view would say nothing of why.
    pub(super) fn open_issue_ref(
        &mut self,
        issue: &onehand_core::task::IssueRef,
        named: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = (self.window.workspace.roots.iter())
            .filter(|root| root.project.as_ref() == Some(&issue.project))
            .find_map(|root| root.local_path().map(Path::to_path_buf));
        let Some(root) = root else {
            self.say_refused("Its project is not in this window".into(), window, cx);
            return;
        };
        let file = onehand_core::project::file::issues_file(&issue.project);
        let (number, named) = (issue.number, named.to_string());
        cx.spawn_in(window, async move |shell, cx| {
            let kept = cx
                .background_executor()
                .spawn(async move { onehand_core::issues::load_blocking(&file) })
                .await;
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| match kept {
                Ok(issues) if issues.get(number).is_none() => shell.say_refused(
                    format!("Issue {named} is not kept here any more"),
                    window,
                    cx,
                ),
                // A file that cannot be read is the Issues view's to say.
                Ok(_) | Err(_) => shell.open_issue(&root, number, window, cx),
            });
        })
        .detach();
    }

    /// Say `why` something asked of the window was not done.
    pub(super) fn say_refused(&mut self, why: String, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(test)]
        self.refused.push(why.clone());
        onehand_ui::kit::WindowExt::push_notification(window, crate::toast::warning(why), cx);
    }
}

/// Put the terminal into the bottom dock at `height`: a fresh dock every time,
/// since unmounting takes the dock away (see [`Shell::set_terminal_visible`]).
pub(super) fn mount_terminal(
    area: &mut DockArea,
    terminal: &Entity<crate::terminal::TerminalPanel>,
    height: gpui::Pixels,
    window: &mut Window,
    cx: &mut Context<DockArea>,
) {
    area.set_dock(
        DockPlacement::Bottom,
        DockLayout::tabs().panel(terminal.clone()),
        window,
        cx,
    );
    area.set_dock_size(DockPlacement::Bottom, height, window, cx);
    // Taken off screen by the key and the header's button alone: a drag
    // past the floor would close it into a strip with nothing to reopen it.
    area.set_dock_collapsible(DockPlacement::Bottom, false, window, cx);
}

/// Fill the area with the group holding panel `id` in `placement`. A zoom
/// names the group, never the panel, so the group is looked up first.
fn zoom_in(
    area: &mut DockArea,
    placement: DockPlacement,
    id: EntityId,
    window: &mut Window,
    cx: &mut Context<DockArea>,
) {
    let node = area
        .layout(placement)
        .and_then(|tree| tree.find_panel_node(PanelId::from(id)));
    if let Some(node) = node {
        area.set_zoomed_in(node, window, cx);
    }
}

/// What the rail's toggle does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RailToggle {
    Show,
    Hide,
}

/// The rail's toggle, from whether the rail is `hidden` and whether a panel
/// fills the window (`maximized`): shown whenever it is off screen, either
/// way, and hidden only while it shows.
pub(super) fn rail_toggle(hidden: bool, maximized: bool) -> RailToggle {
    match hidden || maximized {
        true => RailToggle::Show,
        false => RailToggle::Hide,
    }
}
