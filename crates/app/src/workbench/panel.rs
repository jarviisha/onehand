//! The Workbench panel: Editor, Changes, Markdown, Issues, Plugins and Neovim, one at a time.
//!
//! **The panel owns no mode's state and draws no mode's body.** It keeps the
//! list, remembers which one is showing, draws the strip that switches between
//! them, and passes on the handful of things the shell asks of "the Workbench"
//! without knowing which mode answers. Everything a mode works on — open
//! buffers, the file tree, a document index, a live PTY — is inside that mode,
//! and every mode is per project root, so switching roots swaps the whole panel
//! rather than mixing one project's tabs with another's tree. A project on a
//! host is offered only the modes that read and write through the disk the
//! panel hands them.
//!
//! Two facts about the showing mode reach the frame from here, and both are
//! read off that mode's own declaration rather than worked out from its ID. Its
//! **key context** is what makes `Ctrl+S` reach `:w` inside a PTY: that binding
//! is `Shell && !Terminal` precisely so a program in a terminal keeps it, and a
//! grid mounted with no such context would have the quick editor's save fire
//! over the top of it. And whether its body is **scaled by the rem base**: a
//! measured glyph grid is sized from a shaped glyph, so scaling the box around
//! it stretches the container while the cell stays put and every column lands
//! past its own character.

use crate::controls::Short as _;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, SharedString, Styled, Window, div,
};
use onehand_core::git::status::GitStatus;
use onehand_core::workbench::{Again, Showing};
use onehand_ui::Layout;
use onehand_workbench::{Ask, Asker, Disk, ModeId, Request, WorkbenchMode, WorkbenchModeSpec};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod strip;
#[cfg(test)]
mod tests;

pub const EDITOR_MODE: ModeId = onehand_editor::SPEC.id;
pub const MARKDOWN_MODE: ModeId = onehand_markdown::SPEC.id;
pub const NEOVIM_MODE: ModeId = onehand_neovim::SPEC.id;
pub const ISSUES_MODE: ModeId = onehand_issues::SPEC.id;

pub struct Workbench {
    focus_handle: FocusHandle,
    /// The modes, in the order they sit on the strip.
    ///
    /// Each is asked in this order, and a mode that has an answer to a request
    /// says so.
    modes: Vec<Box<dyn WorkbenchMode>>,
    /// Which mode is showing, as a place in `modes` rather than an ID, and
    /// which is offered: core's, told every switch, file and pick.
    ///
    /// A place and not a name because a name can fail to resolve, and this one
    /// cannot: the list is built once and never added to, so every ID that ever
    /// reaches the place showing was found in it first.
    showing: Showing,
    /// The root every mode is pointed at. `None` before any root is active.
    root: Option<PathBuf>,
    /// The disk that root's files are on. On a host's, only a mode that
    /// reads and writes through the disk it is handed is offered; the rest
    /// would show or change this machine's files at the same path.
    disk: Disk,
    /// Why the project on screen has nothing here, drawn in place of the
    /// modes: its host is still being attached, or could not be.
    refused: Option<Refusal>,
    /// Reading size for the body. Per panel, not per root: the dock's own
    /// sizes are per window here, and a zoom that reset itself on every root
    /// switch would be the odd one out.
    zoom: crate::zoom::Zoom,
    /// Whether this panel is currently blown up to the whole frame.
    ///
    /// Pushed down from the shell, which owns the fact. The strip draws the
    /// state and not the action, because one glyph for both says the same thing
    /// about two opposite situations -- and the situation that matters is the
    /// one where the panel fills the window and the user is looking for the way
    /// back.
    maximized: bool,
    /// Whether this panel has taken the whole area beside the rail, because
    /// the window cannot hold it beside the conversation. Pushed down from the
    /// shell, which decides it; the strip leads with the way back while it
    /// holds.
    fills_area: bool,
    /// Whether the panel is on screen. Its slot in the centre stays in the
    /// dock's tree either way; this is what takes it out of the frame.
    shown: bool,
    /// The panel's width in rems as last laid out, which the strip reads to
    /// decide whether its modes fit side by side. Infinite until measured, so
    /// the first frame draws them side by side.
    width: onehand_ui::Measured,
    /// The strip's room for its modes, and what they take side by side,
    /// each as last laid out: the modes fold into one control while they
    /// would take more than the room. What they take is kept while folded,
    /// when they are not drawn.
    modes_room: onehand_ui::Measured,
    modes_need: onehand_ui::Measured,
}

impl Workbench {
    /// The panel, its modes built by `build` from the way they ask the panel
    /// for things and the font size a glyph grid starts at. The shell hands
    /// the builder in, so what a mode needs beyond the panel — the shell's
    /// own ear for an issue's events — is the shell's to close over.
    pub fn new(
        build: impl FnOnce(Asker, Pixels, &mut App) -> Vec<Box<dyn WorkbenchMode>>,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            // Handed to the modes as they are built rather than set afterwards,
            // so none of them is ever on screen holding nothing to ask through.
            let panel = cx.weak_entity();
            let ask: Asker = Rc::new(move |request, window, cx| {
                let _ = panel.update(cx, |panel: &mut Self, cx| {
                    panel.answer(request, window, cx);
                });
            });
            let zoom = crate::zoom::Zoom::default();
            let modes = build(ask, crate::zoom::term_font_size(zoom), cx);
            assert!(!modes.is_empty(), "the Workbench has no built-in modes");
            Self {
                showing: Showing::new(modes.iter().map(|mode| mode.spec()).collect()),
                modes,
                focus_handle: cx.focus_handle(),
                root: None,
                disk: Disk::Local,
                refused: None,
                zoom,
                maximized: false,
                fills_area: false,
                shown: false,
                width: onehand_ui::unmeasured(),
                modes_room: onehand_ui::unmeasured(),
                modes_need: onehand_ui::unmeasured(),
            }
        })
    }

    /// Answer what a mode asked, which is the panel's half of
    /// [`onehand_workbench::Asker`]: something one mode asks of another —
    /// opening a file is the quick editor's business and the file tree cannot
    /// reach it — or something only the panel or the shell can decide.
    fn answer(&mut self, asked: &Ask<'_>, window: &mut Window, cx: &mut Context<Self>) {
        match asked {
            Ask::OpenFile(path) => self.open_file(path, window, cx),
            Ask::RestartAgent => cx.emit(WorkbenchEvent::RestartAgent),
            Ask::SendToHost(path) => cx.emit(WorkbenchEvent::SendToHost(path.to_path_buf())),
            // The caret is the panel's half of reaping: a view dropped while it
            // holds focus leaves the window pointing at an element no frame
            // contains, and GPUI resolves a key along the path down to the
            // focused node — so every shortcut stops working, including the one
            // that would reopen this panel. Asked *before* the drop, since a
            // handle no longer drawn cannot answer. Only moved when focus was
            // inside this panel already: a child exiting in the background must
            // not take the caret from what the user is doing.
            Ask::Reap => {
                let held = self.focus_handle.contains_focused(window, cx);
                if self.broadcast(&Request::Reap, cx) && held {
                    self.focus_active(window, cx);
                }
            }
        }
    }

    /// Put a request to every mode in the panel's order, and say whether one of
    /// them took it.
    fn broadcast(&mut self, request: &Request<'_>, cx: &mut Context<Self>) -> bool {
        let mut taken = false;
        for mode in &mut self.modes {
            taken |= mode.handle(request, cx);
        }
        taken
    }

    /// The showing mode's own declaration, which is where the two facts the
    /// frame needs are read from.
    fn showing(&self) -> WorkbenchModeSpec {
        self.modes[self.showing.active()].spec()
    }

    /// Whether a mode is offered on the root on screen.
    fn offers(&self, spec: WorkbenchModeSpec) -> bool {
        self.showing.offers(spec)
    }

    /// Whether the root on screen is a host's folder.
    fn on_host(&self) -> bool {
        self.showing.on_host()
    }

    /// Whether the root on screen is a host's folder shown over an attach
    /// that has since ended, which is what is worth attaching again for. One
    /// still attaching, or that failed, says so instead and is left alone;
    /// one another machine took stands as a failure, with *Try again*
    /// (`workbench::again` says which).
    pub fn attach_again(&mut self, cx: &mut Context<Self>) -> bool {
        if self.refused.is_some() {
            return false;
        }
        match onehand_core::workbench::again(&self.disk) {
            Again::No => false,
            Again::Attach => true,
            Again::Taken(why) => {
                self.refuse(Some(Refusal::Failed(why.into())), cx);
                false
            }
        }
    }

    pub fn mode(&self) -> ModeId {
        self.showing().id
    }

    /// How many of `root`'s open files have edits a removal would discard,
    /// `on_host` when it is a host's folder.
    ///
    /// Asked by the shell *before* it removes a root, because that is the one
    /// place with a control to guard. A host's folder is asked of the modes
    /// offered there alone: what the rest hold at its path is a folder here.
    pub fn unsaved_in(&self, root: &Path, on_host: bool, cx: &App) -> usize {
        self.modes
            .iter()
            .filter(|mode| mode.spec().offered(on_host))
            .map(|mode| mode.unsaved(root, cx))
            .sum()
    }

    /// Every Neovim the modes keep running.
    pub fn neovims(&self, cx: &App) -> Vec<onehand_workbench::Neovim> {
        (self.modes.iter())
            .flat_map(|mode| mode.neovims(cx))
            .collect()
    }

    /// Every process the modes keep running, each with what it is called.
    pub fn processes(&self, cx: &App) -> Vec<onehand_core::git::worktree::removal::Process> {
        self.modes
            .iter()
            .flat_map(|mode| mode.processes(cx))
            .collect()
    }

    /// Drop everything the modes hold for `root`, `on_host` when it is a
    /// host's folder.
    ///
    /// Called when a project root leaves the workspace. A host's folder is
    /// forgotten only by the modes offered there: what the rest hold at its
    /// path, a running editor among it, is a folder here.
    pub fn forget_root(&mut self, root: &Path, on_host: bool, cx: &mut Context<Self>) {
        for mode in &mut self.modes {
            if mode.spec().offered(on_host) {
                mode.forget_root(root, cx);
            }
        }
        if self.root.as_deref() == Some(root) {
            self.root = None;
        }
        cx.notify();
    }

    /// Start whatever child process a mode is a front end for.
    ///
    /// Separate from switching to that mode on purpose: a mode change is a view
    /// change and must not launch a process, or the strip becomes a row of
    /// buttons one of which spawns something. The key does this first and then
    /// switches; the mode's own empty state is the other way in.
    pub fn start_child(&mut self, cx: &mut Context<Self>) {
        // The modes still hold the last local project, which is not the one
        // on screen while this panel refuses.
        if self.refused.is_some() {
            return;
        }
        // Only to the modes offered: one that is not would start its program
        // in the last folder here it was pointed at.
        let on_host = self.on_host();
        for mode in &mut self.modes {
            if mode.spec().offered(on_host) {
                mode.handle(&Request::Start, cx);
            }
        }
    }

    /// Write whatever is open, which is `Ctrl+S`.
    pub fn save_active(&mut self, cx: &mut Context<Self>) {
        self.broadcast(&Request::Save, cx);
    }

    /// Step this panel's zoom.
    ///
    /// Handed the whole value rather than a `&mut` to the field, because a step
    /// here is not only a number: a measured glyph grid has to be re-measured
    /// at the new font size, and a caller holding the field directly would set
    /// it and leave that grid drawn at the old one.
    pub fn set_zoom(&mut self, zoom: crate::zoom::Zoom, cx: &mut Context<Self>) {
        self.zoom = zoom;
        self.broadcast(
            &Request::SetFontSize(crate::zoom::term_font_size(zoom).into()),
            cx,
        );
        cx.notify();
    }

    /// This panel's zoom, which the shell reads to step it.
    pub fn zoom(&self) -> crate::zoom::Zoom {
        self.zoom
    }

    /// Tell the strip which way round the maximize is.
    ///
    /// Guarded, because the shell pushes this on paths that run whether or not
    /// anything changed and a notify here redraws the window.
    pub fn set_maximized(&mut self, maximized: bool, cx: &mut Context<Self>) {
        if self.maximized == maximized {
            return;
        }
        self.maximized = maximized;
        cx.notify();
    }

    /// Tell the strip whether this panel has taken the area beside the rail.
    ///
    /// Guarded for the reason [`Self::set_maximized`] is: the shell pushes it
    /// on every frame.
    pub fn set_fills_area(&mut self, fills: bool, cx: &mut Context<Self>) {
        if self.fills_area == fills {
            return;
        }
        self.fills_area = fills;
        cx.notify();
    }

    /// The panel's width as last laid out, for a test.
    #[cfg(test)]
    pub(crate) fn drawn_width(&self) -> gpui::Rems {
        self.width.get()
    }

    /// Whether the panel is on screen.
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Put the panel on screen or take it off. Guarded, for the reason
    /// [`Self::set_maximized`] is.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        cx.notify();
    }

    /// Put focus where the showing mode's work happens.
    ///
    /// A panel shortcut that opens a dock without moving focus makes the user
    /// reach for the mouse to use what they just opened. A mode that is clicked
    /// rather than typed into refuses, and the caret lands on the panel itself.
    pub fn focus_active(&self, window: &mut Window, cx: &mut App) {
        if self.modes[self.showing.active()].focus(window, cx) {
            return;
        }
        self.focus_handle.focus(window, cx);
    }

    /// Show `mode`, if it names one this panel holds.
    ///
    /// A mode nobody contributed is refused rather than left as the active
    /// place, which is what keeps that place always in range.
    ///
    /// **Showing the mode already showing is not a no-op**, deliberately: the
    /// keys are three-state and pressing one on the mode in front of you is how
    /// a listing gets asked for again. Returning early here is what silently
    /// took the document walk away from a second `Ctrl+Shift+M`.
    pub fn set_mode(&mut self, mode: ModeId, cx: &mut Context<Self>) {
        // Showing a mode can start its work, against the last local project
        // the modes still hold rather than the one on screen: refused while
        // the panel refuses.
        let Some(place) = self.showing.pick(mode) else {
            return;
        };
        // To the arriving mode alone, and not broadcast: it is the one request
        // whose answer depends on being the mode about to be seen. A listing
        // that costs a walk of the whole project is refreshed here rather than
        // at boot or on a project switch behind another mode's back.
        self.modes[place].handle(&Request::Shown, cx);
        cx.notify();
    }

    /// The folder the modes are pointed at.
    #[cfg(test)]
    pub(crate) fn root(&self) -> Option<&std::path::Path> {
        self.root.as_deref()
    }

    /// Point every mode offered there at a project root, and the disk its
    /// files are on.
    ///
    /// Only the same folder here again is nothing new. A host's attach can
    /// be replaced while its project stays on screen, and a folder here and
    /// one on a host can share a path, so either way the modes are handed the
    /// disk again, and read the root again through it: what they listed came
    /// through the other side, or over an attach that may have ended.
    pub fn set_root(&mut self, root: PathBuf, disk: Disk, cx: &mut Context<Self>) {
        self.refuse(None, cx);
        let on_host = disk.host().is_some();
        let same = self.root.as_ref() == Some(&root);
        if same && !on_host && !self.on_host() {
            return;
        }
        self.root = Some(root.clone());
        self.disk = disk.clone();
        for mode in &mut self.modes {
            if mode.spec().offered(on_host) {
                mode.set_root(&root, &disk, cx);
            }
        }
        if same {
            self.broadcast(&Request::Rescan, cx);
        }
        if let Some(place) = self.showing.set_root(on_host) {
            self.modes[place].handle(&Request::Shown, cx);
        }
        cx.notify();
    }

    /// Say `why` in place of the modes, or stop saying it. The modes keep the
    /// root they had, so coming back to it finds it as it was.
    pub fn refuse(&mut self, why: Option<Refusal>, cx: &mut Context<Self>) {
        if self.refused != why {
            self.showing.refuse(why.is_some());
            self.refused = why;
            cx.notify();
        }
    }

    /// Tell every mode the issues file of each project folder of the window.
    pub fn set_issue_files(
        &mut self,
        files: &std::collections::HashMap<std::path::PathBuf, onehand_core::workbench::KeptIssues>,
        cx: &mut Context<Self>,
    ) {
        self.broadcast(&Request::IssueFiles(files), cx);
        cx.notify();
    }

    /// Tell every mode which folders it may not write, and why.
    pub fn set_locked(&mut self, locks: &HashMap<PathBuf, String>, cx: &mut Context<Self>) {
        self.broadcast(&Request::Locked(locks), cx);
        cx.notify();
    }

    /// Tell every mode which folders are offloaded, and to which host.
    pub fn set_offloaded(&mut self, roots: &HashMap<PathBuf, String>, cx: &mut Context<Self>) {
        self.broadcast(&Request::Offloaded(roots), cx);
    }

    pub fn set_git(&mut self, git: HashMap<PathBuf, GitStatus>, cx: &mut Context<Self>) {
        self.broadcast(&Request::SetGit(&git), cx);
        cx.notify();
    }

    /// Tell the modes where the session on each open conversation stands.
    pub fn live_sessions(
        &mut self,
        live: &onehand_core::issues::standing::Live,
        cx: &mut Context<Self>,
    ) {
        self.broadcast(&Request::LiveSessions(live), cx);
    }

    /// Tell the modes when the agent on screen started, or that none is.
    pub fn agent_started(&mut self, since: Option<std::time::Instant>, cx: &mut Context<Self>) {
        self.broadcast(&Request::AgentStarted(since), cx);
    }

    /// Re-read whatever the modes listed off the disk.
    ///
    /// Called when a turn ends and when the window is activated — the two
    /// moments a project is most likely to have moved under it.
    pub fn rescan(&mut self, cx: &mut Context<Self>) {
        self.broadcast(&Request::Rescan, cx);
    }

    /// Select issue `number` of the project on screen, in whichever mode lists
    /// issues.
    pub fn show_issue(&mut self, number: u64, cx: &mut Context<Self>) {
        self.broadcast(&Request::ShowIssue(number), cx);
    }

    /// Open `path` in whichever mode edits files, and switch to it.
    ///
    /// Switching is what the answer buys: the mode that took the file is the
    /// one worth looking at, and the panel does not have to know which that is.
    pub fn open_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let modes = &mut self.modes;
        let opened = self
            .showing
            .opened(|place| modes[place].open_file(path, window, cx));
        if let Some(place) = opened {
            self.modes[place].handle(&Request::Shown, cx);
        }
        cx.notify();
    }
}

/// Why the Workbench has nothing for the project on screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// Something on its way, said as the line waiting for it.
    Waiting(SharedString),
    /// What failed, standing until *Try again* or the project is shown again.
    Failed(SharedString),
}

/// A failure standing in place of the modes, in the danger ink, with what
/// answers it beside it.
fn failed(why: SharedString, cx: &mut Context<Workbench>) -> gpui::AnyElement {
    div()
        .h_flex()
        .items_center()
        .gap_2()
        .pr_2()
        .child(div().flex_1().min_w_0().child(onehand_ui::status_line(
            why,
            onehand_ui::status_ink(cx).danger,
        )))
        .child(
            crate::controls::action("workbench-try-again")
                .secondary()
                .short()
                .label("Try again")
                .on_click(cx.listener(|_: &mut Workbench, _, _, cx| {
                    cx.emit(WorkbenchEvent::TryAgain);
                })),
        )
        .into_any_element()
}

/// The behaviour half of the dock's panel trait alone, as the conversation's
/// is: the mode strip is this panel's chrome, and the dock draws none.
impl onehand_ui::DockPanel for Workbench {
    fn panel_name(&self) -> &'static str {
        "Workbench"
    }

    fn panel_visible(&self, _: &App) -> bool {
        self.shown
    }
}

onehand_ui::dock_panel!(Workbench);

/// What this panel asks the shell for, having no way to do either itself.
///
/// The `Dock` is the shell's, and so is which panel is blown up to the
/// frame. [`Self::Hide`] is not a toggle, because the control is drawn only
/// where the panel already shows; [`Self::ToggleMaximize`] is, and it names
/// *this* panel rather than the focused one -- the button sits in the
/// Workbench's own strip, so routing it through the key's focused-panel rule
/// would blow up the conversation whenever that was where the caret happened to
/// be.
pub enum WorkbenchEvent {
    Hide,
    ToggleMaximize,
    /// Give the area back to the conversation without putting the Workbench
    /// away, while the window is too narrow to show the two side by side.
    StepAside,
    /// A mode changed something the agent reads only when it starts, and the
    /// user asked for it to start again.
    RestartAgent,
    /// The project on screen could not be shown, and the person asked to
    /// try again.
    TryAgain,
    /// Send this path of an offloaded project to its host.
    SendToHost(PathBuf),
}

impl EventEmitter<WorkbenchEvent> for Workbench {}

impl Focusable for Workbench {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let showing = self.showing();
        let specs: Vec<WorkbenchModeSpec> = self
            .modes
            .iter()
            .map(|item| item.spec())
            .filter(|spec| self.offers(*spec))
            .collect();
        let strip = self.strip(specs, cx);

        // The mode strip is chrome and keeps its size; only the work below it
        // scales. A zoomed-in editor whose own tab bar grew with it wastes the
        // room the zoom was asking for.
        // A wait that ends at once never says so; one that said so stands
        // its least before the mode takes its place. A failure says itself
        // at once.
        let waiting = match &self.refused {
            Some(Refusal::Waiting(why)) => Some(why.clone()),
            _ => None,
        };
        let said = onehand_ui::wait::said(
            SharedString::from(format!("{}-workbench-wait", cx.entity_id())),
            waiting,
            cx,
        );
        let body = match (self.refused.clone(), said) {
            (Some(Refusal::Failed(why)), _) => failed(why, cx),
            (_, onehand_ui::wait::Said::Shows(why)) => onehand_ui::hint(why, cx),
            (Some(Refusal::Waiting(_)), _) | (None, onehand_ui::wait::Said::Due) => {
                onehand_ui::hint("", cx)
            }
            (None, onehand_ui::wait::Said::Done) => {
                self.modes[self.showing.active()].view().into_any_element()
            }
        };
        // A measured glyph grid is sized by the font it was configured with and
        // not by the rem base around it, so a mode that says so is left alone:
        // wrapping it in the scale would stretch the box while the cell stayed
        // put, leaving every column landing past its own character. Such a mode
        // takes its reading size as a font size instead, through `set_zoom`.
        let body = if showing.rem_zoom {
            self.zoom.scale(body).into_any_element()
        } else {
            body
        };
        let panel = div()
            .size_full()
            .v_flex()
            .relative()
            .child(onehand_ui::measure_width(
                self.width.clone(),
                cx.entity().downgrade(),
            ))
            // Tracked here as well as by the dock's frame around the panel:
            // without it the three-state panel keymap silently reads "the caret
            // is not in the Workbench" however deep inside it the caret is.
            .track_focus(&self.focus_handle)
            // A mode hosting a PTY takes the *terminal's* context while it is
            // showing, and it has to be that name and not one of its own:
            // `Ctrl+S` is bound `Shell && !Terminal` so that a program in a PTY
            // keeps it, and a predicate that had to learn a second name for the
            // same fact is one that gets updated in one place and not the other.
            // Under any other mode this is the Workbench, which is what the save
            // is *for*.
            .key_context(showing.key_context)
            .child(strip)
            .child(body);
        crate::text_drag::region(crate::text_drag::Region::Workbench, panel, window, cx)
    }
}
