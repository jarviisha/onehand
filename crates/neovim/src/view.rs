//! Neovim mode: the real editor, in a PTY, on the project root.
//!
//! Here and not in the terminal dock because this is the panel about files: a
//! tab called `nvim` sitting between two called `zsh` says the editor is a kind
//! of shell. One per root and never a second — several shells is what somebody
//! opens on purpose, while two editors on the same files are two views of one
//! buffer with no way to tell which holds the unsaved copy.

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, IntoElement, ParentElement, Pixels, Render,
    Styled, Window, div,
};
use onehand_terminal_ui::{Program, PtyTab, TerminalThemeKey, spawn_pty, terminal_palette};
use onehand_ui::Layout;
use onehand_ui::Paint as _;
use onehand_ui::Short as _;
use onehand_ui::{action, hint, status_ink, status_line};
use onehand_workbench::{Ask, Asker, Neovim};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A Neovim in its grid, and how it is asked what it holds.
struct Running {
    tab: PtyTab,
    neovim: Neovim,
}

impl Drop for Running {
    /// One that is killed leaves its socket behind.
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.neovim.server);
    }
}

pub(crate) struct NeovimView {
    root: Option<PathBuf>,
    /// The Neovim running on each root, at most one apiece.
    ///
    /// Kept across a mode change and across the dock closing, the same way the
    /// quick editor's buffers are — closing the panel is putting work aside,
    /// not discarding it. It ends when the project root leaves the workspace,
    /// or when the window does.
    tabs: HashMap<PathBuf, Running>,
    /// The reading size for the grid.
    ///
    /// A font size and not the panel's rem scale: the grid is *measured* from a
    /// shaped glyph, so scaling the box around it stretches the container while
    /// the cell stays put and every column lands past its own character.
    font_size: Pixels,
    /// What the palette was last built from, so a live grid is recoloured once
    /// per appearance change instead of on every frame.
    theme: TerminalThemeKey,
    /// A Neovim that would not start, shown under the button that tried.
    ///
    /// The empty state is where a failure has to be readable: the button that
    /// tried is right above it, and there is no other surface saying why
    /// nothing appeared.
    status: Option<String>,
    /// How a child that has exited reaches the panel.
    ///
    /// It goes up rather than being collected here, because dropping a grid
    /// that holds the caret is the panel's problem: the window would be left
    /// pointing at an element no frame contains, and GPUI resolves a key along
    /// the path down to the focused node — so every shortcut stops working,
    /// including the one that would reopen this panel. Only the panel knows
    /// whether the caret was inside it.
    ask: Asker,
    /// The folders nothing may be typed into now, with why: a grid on one
    /// drops what is typed, and says so under it.
    locked: HashMap<PathBuf, String>,
}

impl NeovimView {
    pub(crate) fn new(ask: Asker, font_size: Pixels, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            root: None,
            tabs: HashMap::new(),
            font_size,
            theme: TerminalThemeKey::current(cx),
            status: None,
            ask,
            locked: HashMap::new(),
        })
    }

    /// Each Neovim running, to be asked what it holds.
    pub(crate) fn neovims(&self) -> Vec<Neovim> {
        (self.tabs.values())
            .map(|running| running.neovim.clone())
            .collect()
    }

    /// Each Neovim running, by its process id.
    pub(crate) fn processes(&self) -> Vec<onehand_ui::Process> {
        self.tabs
            .values()
            .filter_map(|Running { tab, .. }| {
                Some(onehand_ui::Process {
                    what: "A Neovim".to_string(),
                    pid: tab.process_id()?,
                })
            })
            .collect()
    }

    /// Which folders nothing may be typed into now, whole.
    pub(crate) fn set_locked(&mut self, locks: &HashMap<PathBuf, String>) {
        self.locked = locks.clone();
        for (root, Running { tab, .. }) in &self.tabs {
            tab.set_locked(self.locked.contains_key(root));
        }
    }

    pub(crate) fn set_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.root.as_deref() == Some(root) {
            return;
        }
        self.root = Some(root.to_path_buf());
        cx.notify();
    }

    pub(crate) fn forget_root(&mut self, root: &Path, cx: &mut Context<Self>) {
        // Dropping the entry ends the child, the way dropping a terminal tab
        // does: a project removed from the workspace must not leave an editor
        // running on it with nothing on screen pointing at it.
        self.tabs.remove(root);
        if self.root.as_deref() == Some(root) {
            self.root = None;
        }
        cx.notify();
    }

    /// Start Neovim on the active root, if it is not already running.
    ///
    /// Separate from becoming the active mode on purpose: switching to this
    /// mode is a view change and must not launch a process, or the mode strip
    /// becomes three buttons of which one spawns something. The key does this
    /// first and then switches; the empty state's own button is the other way
    /// in.
    pub(crate) fn start(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if self.tabs.contains_key(&root) {
            return;
        }
        let ask = self.ask.clone();
        let neovim = Neovim::on(&root);
        let spawned = spawn_pty(
            &root,
            Program::Neovim(&neovim.server),
            self.font_size,
            onehand_ui::dock_surface(cx),
            cx,
            move |window, cx| ask(&Ask::Reap, window, cx),
        );
        match spawned {
            Ok(tab) => {
                tab.set_locked(self.locked.contains_key(&root));
                self.tabs.insert(root, Running { tab, neovim });
                self.status = None;
            }
            Err(e) => self.status = Some(e),
        }
        cx.notify();
    }

    /// Drop a Neovim that has exited, and say whether one went.
    ///
    /// Without this, `:q` leaves the grid drawing the last screen Neovim
    /// painted — which after quitting is an empty one with a cursor on it — and
    /// the mode becomes a panel that takes keystrokes nothing will ever read.
    /// The mode is *not* switched away from: the empty state offers to start
    /// another, and moving the user somewhere they did not ask to go is a worse
    /// answer than showing them what happened.
    ///
    /// A sweep over every tab rather than a removal of the one that spoke,
    /// because the question is asked of the process (`try_wait`) — so a child
    /// killed from somewhere else, or gone while its root was off screen, is
    /// collected too, and reaped rather than left a zombie.
    pub(crate) fn reap(&mut self, cx: &mut Context<Self>) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(|_, running| !running.tab.finished());
        let reaped = self.tabs.len() != before;
        if reaped {
            cx.notify();
        }
        reaped
    }

    /// Re-measure a live grid at a new reading size.
    pub(crate) fn set_font_size(&mut self, size: Pixels, cx: &mut Context<Self>) {
        self.font_size = size;
        for Running { tab, .. } in self.tabs.values() {
            tab.set_font_size(size, cx);
        }
        cx.notify();
    }

    /// Where the caret goes, if there is a grid to put it in.
    ///
    /// Nothing else in this panel needs the caret as badly: a grid that is
    /// drawn but unfocused looks exactly like one that is running, and every
    /// keystroke aimed at it goes somewhere else. Handed back rather than
    /// focused here, since focusing needs the window and reading the handle
    /// needs this view — and holding both at once is one borrow too many.
    pub(crate) fn caret(&self, cx: &App) -> Option<FocusHandle> {
        let running = self.root.as_ref().and_then(|root| self.tabs.get(root))?;
        Some(running.tab.view().read(cx).focus_handle().clone())
    }

    /// Recolour a live grid after an app appearance change.
    ///
    /// Guarded by comparison rather than run every frame: rebuilding the
    /// palette and pushing a whole config into the view is work, and this is
    /// called from render.
    fn sync_theme(&mut self, cx: &mut Context<Self>) {
        let current = TerminalThemeKey::current(cx);
        if self.theme == current {
            return;
        }
        self.theme = current;
        let colors = terminal_palette(onehand_ui::dock_surface(cx), cx);
        for Running { tab, .. } in self.tabs.values() {
            tab.set_palette(colors.clone(), cx);
        }
    }
}

impl Render for NeovimView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_theme(cx);
        let body = self.body(cx);
        // A start that failed stands under the body, as every condition a
        // mode reports does, in the danger ink: nothing appeared, and this is
        // why.
        let failed = self.status.clone().filter(|_| {
            self.root
                .as_ref()
                .is_some_and(|root| !self.tabs.contains_key(root))
        });
        let locked = self
            .root
            .as_ref()
            .and_then(|root| self.locked.get(root))
            .cloned();
        div()
            .flex_1()
            .min_h_0()
            .v_flex()
            .child(body)
            .children(failed.map(|status| status_line(status, status_ink(cx).danger)))
            .children(locked.map(|why| status_line(why, cx.palette().muted_foreground)))
    }
}

impl NeovimView {
    fn body(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(root) = self.root.clone() else {
            return hint("No project selected", cx);
        };

        let Some(Running { tab, .. }) = self.tabs.get(&root) else {
            // The button and not an automatic spawn, for the same reason
            // switching to this mode does not spawn: arriving at a tab should
            // not start a process. It also gives the failure somewhere to be
            // read — a Neovim that would not start leaves its reason in the
            // status line under the panel, as the terminal's shell does.
            return div()
                .flex_1()
                .v_flex()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    action("start-neovim")
                        .short()
                        .primary()
                        .label("Start Neovim")
                        .on_click(cx.listener(|view: &mut Self, _, window, cx| {
                            view.start(cx);
                            if let Some(caret) = view.caret(cx) {
                                caret.focus(window, cx);
                            }
                        })),
                )
                .into_any_element();
        };

        div()
            .flex_1()
            .min_h_0()
            // The grid draws from its own top-left corner outward, so without
            // this the first column sits against the panel edge. Costs a column
            // rather than being painted over: the view measures its own bounds
            // and reports the cell count back through the PTY resize, so what it
            // lays out and what the child believes stay in step. The terminal's
            // own inset, so the two grids sit alike.
            .px_3()
            .py_2()
            .child(tab.view().clone())
            .into_any_element()
    }
}
