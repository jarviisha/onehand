//! The dock's centre panel.
//!
//! Holds one [`Conversation`] per session the user has opened and renders the
//! active one. The pane is a *coordinator*: it decides which conversation is
//! showing and draws it, and what belongs to a single session lives on that
//! session rather than here. Switching is a lookup, not a save/restore.
//!
//! What is left at this level is chrome — the composer widget, the zoom, the
//! window handle — plus the one question the pane alone can answer, which is
//! which conversation the user is looking at.

use super::composer::{BranchAct, Composer, ComposerEvent};
use super::conversation::Conversation;
use super::session::ChatSession;
use super::transcript;
use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Rems, Render, SharedString, Styled, Window, div, rems,
};
use onehand_core::chat::Link;
use onehand_core::issues::standing::{Doing, Live, Standing};
use onehand_ui::BoxEvent;
use onehand_ui::Layout as _;
use onehand_ui::OnFieldEscape as _;
use std::collections::HashMap;

mod body;
mod bridge;
mod build_chip;
pub(crate) use build_chip::{pin_picker, toggle_host_builds};
mod earlier;
mod events;
mod float;
pub(crate) use float::CloseSubagent;
mod fork;
mod greeting;
mod header;
mod issue_mark;
pub(crate) use header::LIVE_DOT;
pub(crate) use history::is_open;
mod history;
mod lead_strip;
mod marks;
mod offload_send;
mod overlay;
mod page_draft;
mod page_issue;
mod page_options;
mod pages;
mod project_facts;
mod prompt_list;
pub use project_facts::ProjectFacts;
mod project_page;
mod resume_picker;
mod runs;
mod sessions;
mod step_strip;
mod switch;
pub(crate) use switch::entry_named;
pub(in crate::chat) use switch::{agent_rows, can_switch};
mod titles;
mod turns;
mod unshown;
mod worker_band;
pub use events::{
    Carried, ChatPaneEvent, Continuing, FromIssue, PageSend, ProjectAction, Restart, SessionSignal,
    StartIn,
};
use header::Archives;
pub use pages::PageKind;
use project_page::EmptyProject;

/// A page drawn in place of a conversation, about more than one project:
/// every one a view of its own, held by the window, so what it holds
/// outlives this.
struct Page {
    kind: PageKind,
    view: gpui::AnyView,
}

/// The rest the transcript comes to above the composer.
///
/// **Inside the scroll, not around the card.** The overlay itself must stay
/// transparent outside its surfaces so the transcript can remain visible
/// around the floating composer. Held here, this is still real scrollable
/// space: the last row can rest clear of the card without an opaque footer.
///
/// **Wider than any gap inside the conversation, because it is not one.** Every
/// other space in the transcript separates two things of the same kind — two
/// blocks, two turns — and is drawn from one ladder for exactly that reason.
/// This one is where the column *ends*: below it is a surface of a different
/// sort, floating, with its own edge and its own fill. A boundary between two
/// kinds of thing that measures the same as a boundary inside one of them reads
/// as the composer being the next paragraph.
///
/// Half again the space between two turns, which is the widest step the
/// conversation itself uses. Written against that step rather than as its own
/// number: it was set to match it once, the turn gap moved, and this quietly
/// stopped being what its own comment said it was.
const COMPOSER_REST: Rems = rems(transcript::TURN_GAP.0 * 1.5);
/// Safe first-frame clearance before the overlay has reported its real height.
/// The resting composer is about this tall; using zero until prepaint is what
/// lets the initial transcript tail land behind it.
const COMPOSER_MIN_H: Rems = rems(6.5);
/// The reading column's own inset, inside its cap: the air between the text
/// and the column's edge, which is the panel's edge once the panel is narrower
/// than the cap.
///
/// The narrow figure is for a panel too short to spare the wide one: below that
/// width the margin is taking room from the line itself rather than framing it.
const SIDE_MARGIN: Rems = rems(1.);
const SIDE_MARGIN_NARROW: Rems = rems(0.75);
/// Where a panel stops being wide enough to hold the column off its edges.
const NARROW_PANEL: Rems = rems(30.);
/// The narrower cap the composer and the surfaces that belong to it take.
///
/// **A message being written is not a message being read.** The transcript's
/// column is set by how far a line of prose can run before the eye loses its
/// place returning to the next one; the composer holds a few lines at most, and
/// at the reading column its controls -- which sit at the two ends of one row --
/// ended up a hand's width apart with nothing between them. Narrower, the row
/// reads as one control strip and the card reads as a thing resting on the
/// conversation rather than as its last paragraph.
///
/// The popup above it takes this too, since it opens over the card and is the
/// same object. **So does anything pinned above it** — a parked permission, a
/// parked question, an adapter still connecting, a queued prompt: while a card
/// is pinned it rests directly on the composer, shares its surface and its
/// radius, and is read as one object with it, so a card an inch wider than the
/// box under it reads as two panels that failed to line up.
///
/// **Width follows where a card is, not what it is.** Answered, that same
/// permission is drawn in the transcript and takes the reading column like
/// every block around it. The rule it replaced said the two widths must match
/// so a card did not appear to change on being answered — but a transcript row
/// is inset inside the reading column while a pinned card never was, so the two
/// were already different objects and holding one width only made the pinned
/// one wrong.
const COMPOSER_COLUMN: Rems = rems(44.);
/// The two measurements the composer's overlay is sized against, both read off
/// the same frame and handed down together.
///
/// One value rather than two arguments, the way the transcript's own top room
/// already is: they are taken in the same place from the same layout, and a
/// caller that passed a fresh popup room beside a stale panel height would be
/// sizing one half of the overlay against a frame the other half never saw.
#[derive(Clone, Copy)]
struct OverlayRoom {
    /// How far a popup may open before it reaches the top of the panel.
    popup: gpui::Pixels,
    /// The panel's own height, for a card bounding itself against the space it
    /// has. `None` before the list has measured itself once.
    well: Option<gpui::Pixels>,
    /// Whether the composer stack is narrower than the strip under it can hold
    /// on one line, measured on the panel rather than the window.
    narrow_strip: bool,
    /// Whether the session is connected, and how many transcript items it
    /// holds: what the greeting is decided on, with what stands over the
    /// composer.
    connected: bool,
    items: usize,
    /// Where the composer rests above the well's foot while greeting.
    greet_offset: gpui::Pixels,
}

/// The space between two ordinary blocks of one turn, and the step every other
/// gap in the conversation is written against.
///
/// Read from the transcript's own scale: it is the outermost step of the same
/// ladder the blocks inside a turn are spaced on, and kept here as a separate
/// number it was free to stop being a ladder at all.
const BLOCK_GAP: Rems = transcript::BLOCK_GAP;
/// The space between two collapsed history rows, which are an index and are
/// read as one: close, yet apart enough that two boxes in a row read as two.
const COMPACT_GAP: Rems = transcript::PART_GAP;
/// How far above the clip the transcript dissolves into the surface under it.
///
/// **A gradient and not a second edge.** The clip at the composer's middle is
/// what stops the conversation being drawn, and on its own it is a line: text
/// at full strength for one row and gone the next, which reads as a rendering
/// fault everywhere the composer's own card is not directly behind it — the
/// strips at either side of the card, and the gap above it. Faded into it over
/// this distance there is no line to see at all, and the conversation reads as
/// running out under the box rather than as being cut off by it.
///
/// Set at a few lines of prose, which is what makes it a fade rather than a
/// shadow: over a shorter run the eye still finds the edge, it is just a
/// blurred one.
const SMOKE: Rems = rems(7.);
/// The transcript's own head start, inside the scroll rather than around it.
///
/// Named because it is read twice: it is the padding the list draws with, and
/// it is where the top of a question held at the top of the panel comes to rest
/// — so the rule that decides when to stop holding one has to be measured from
/// the same number the row is actually drawn at.
const LIST_HEAD: Rems = rems(1.5);

/// How wide the float stands beside the conversation.
pub(super) const FLOAT_W: Rems = rems(27.5);
/// The pane's width from which the float stands at its top right; under it,
/// it runs the pane's width.
pub(super) const FLOAT_BESIDE: Rems = rems(37.5);

/// What a key scrolled, whose frame is yet to end.
struct Travelled {
    /// The subagent's float, rather than the conversation.
    float: bool,
    /// The frame it caused is being drawn.
    drawn: bool,
}

pub struct ChatPane {
    focus_handle: FocusHandle,
    /// The subagent shown in the float over the conversation, if any.
    float: Option<float::Float>,
    /// The conversation's prompts, listed to be gone to.
    prompt_list: prompt_list::PromptList,
    /// What the float takes the keys with, so Escape reaches it.
    float_focus: FocusHandle,
    /// A tab stop for each row the resume picker can list.
    resume_rows: Vec<FocusHandle>,
    /// What a key has just scrolled, until the frame it caused is drawn: what
    /// held the keyboard may go off the screen in that one.
    travelled: Option<Travelled>,
    /// The float was just opened and takes the keys on its next frame.
    focus_float: bool,
    /// Every session the user has opened, in whatever phase it has reached.
    ///
    /// One map, not six. What each session's phase means, and why the parallel
    /// maps this replaced could disagree with one another, is on
    /// [`Conversation`].
    conversations: HashMap<u64, Conversation>,
    /// How many times a project page has asked a host for its sessions,
    /// which numbers each ask.
    host_asks: u64,
    active: Option<u64>,
    composer: Entity<Composer>,
    /// This pane's window, so a turn ending can ask whether *this* window is
    /// the active one.
    ///
    /// The pump that reports a finished turn has no `&Window` in hand, and
    /// `cx.active_window()` alone answers a different question -- "is any
    /// onehand window active" -- which in a two-window setup marks a background
    /// window's turn as seen.
    window: gpui::AnyWindowHandle,
    /// This pane's reading size. The whole pane scales, composer included:
    /// zooming the transcript and leaving the box you answer in at its old
    /// size is not a posture anyone wants.
    zoom: crate::zoom::Zoom,
    /// A handle to this pane, for the callbacks the list builds outside the
    /// `render` that owns `Context<Self>`.
    handle: gpui::WeakEntity<Self>,
    /// The project the pane offers to start something in, when there is one.
    ///
    /// Only ever read while no session is showing.
    empty: Option<EmptyProject>,
    /// What each project's page has written and picked, by its folder.
    page_drafts: HashMap<std::path::PathBuf, page_draft::PageDraft>,
    /// Each page's project files and folders for `@`, once scanned.
    page_files: HashMap<std::path::PathBuf, page_draft::PageFiles>,
    /// The branch a new worktree is cut on, written on a project's page.
    page_branch: onehand_ui::TextBox,
    /// The page the pane shows in place of a conversation, while it does.
    /// Set only with no session showing, and cleared by anything that shows a
    /// session or a project.
    page: Option<Page>,
    /// The past conversations of the project that *is* showing, for the
    /// header's menu. Separate from `empty` above, which is the same listing for
    /// the opposite state — that one is the body of the page shown when a
    /// project has nothing running, this one is offered while something is.
    archives: Option<Archives>,
    /// A fork read off disk, waiting for the session the shell mints for it.
    pending_fork: Option<fork::StagedFork>,
    /// The archive each session is reading to resume on, the last one asked
    /// for: a read that lands after another was asked for is not the choice.
    reading: HashMap<u64, std::path::PathBuf>,
    /// The folders each session added off screen and not connected yet may
    /// write besides its own, taken when it connects.
    held_dirs: HashMap<u64, Vec<std::path::PathBuf>>,
    /// The conversation each session added off screen resumes, by its id,
    /// open from the moment it is added, whether or not it connected yet.
    resuming: HashMap<u64, String>,
    /// The session whose background menu is open, so its button stays drawn
    /// while its menu holds focus even after the last item ended: a trigger
    /// that leaves the frame with its menu takes focus with it, and the keymap.
    background_menu: std::cell::Cell<Option<u64>>,
    /// The lead whose workers' menu is open, so its chip stays drawn while
    /// the menu holds focus even after its last worker went, for the reason
    /// `background_menu` is held.
    workers_menu: std::cell::Cell<Option<u64>>,
    /// Whether the pane is on screen: off while the Workbench takes the whole
    /// centre. Its slot stays in the dock's tree either way.
    shown: bool,
    /// The active project's branch and change count, as one line.
    ///
    /// Pushed by the shell like the two flags above, and for the same reason:
    /// the sweep is the window's and this panel has no handle on it. The
    /// sentence is `GitStatus::label`, core's own, because the rail prints the
    /// same fact a few inches away and two spellings of one line is the kind of
    /// difference a reader assumes means something.
    ///
    /// `None` on a project that is not a repository, which is not the same as a
    /// repository with nothing changed -- that one has a branch to name.
    git: Option<SharedString>,
    /// The issues of the project on screen, for the one the conversation
    /// holds.
    issues: Option<issue_mark::ProjectIssues>,
    /// How tall the composer overlay measured, last time it was drawn.
    ///
    /// The composer floats over the transcript, so the transcript has to end
    /// above it or its last line is permanently behind the box the user types
    /// in — and how much room that takes is not knowable in advance: the field
    /// grows with what is typed and the attachment tray appears and goes. So
    /// the overlay is measured where it is drawn and the list is padded by
    /// what it measured.
    ///
    /// **The pinned cards are deliberately not in it**, nor is the completion
    /// popup. Both are surfaces that come and go over the conversation, and
    /// measuring either means the transcript shifts under the reader's eye
    /// every time one appears. The composer is measured because it is there
    /// the whole time.
    ///
    /// A `Cell` rather than a plain field written through the entity: this is
    /// set during *prepaint*. A changed measurement schedules exactly one more
    /// frame so non-typing changes (initial mount, a permission arriving, an
    /// attachment disappearing) also update the list's bottom padding.
    composer_h: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    /// How tall the cards pinned over the composer stood last frame: the
    /// room the transcript's end is given past the composer while they show.
    cards_h: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    /// The box the prompts' marks stood in last frame, so a panel that
    /// changed is drawn once more with them placed by what it is now.
    marks_box: std::rc::Rc<std::cell::Cell<gpui::Size<gpui::Pixels>>>,
    /// Whether the last frame this pane drew had a composer in it.
    ///
    /// Recorded by the renderer rather than worked out again by whoever asks,
    /// because the composer is the last of six things the body can be and the
    /// five ahead of it are early returns. A second reading of those
    /// conditions would be a copy that drifts, and the cost of it being wrong
    /// is silent: focus handed to an input that is not on screen leaves the
    /// window with nothing focused at all.
    composer_drawn: bool,
    /// When the turn on screen started, and the ticker keeping its clock true.
    ///
    /// **Stamped here because the model does not carry it.** A turn's start is
    /// `pub(crate)` in core, and the status line is not a good enough reason to
    /// widen it -- so the pane notices `busy` going up and reads its own clock.
    /// What that costs is honest and small: a session switched away from and
    /// back, or an app restarted mid-turn, starts the count again. It is a
    /// liveness reading, not a measurement, and the measured figure a turn
    /// leaves behind is the answer's own footer.
    ///
    /// The task is the other half. A clock that only redrew when something else
    /// did would sit at `0s` through a minute of silence, which is the one
    /// stretch it exists for; this wakes once a second while a turn is live and
    /// does nothing at all when one is not.
    turn_began: Option<std::time::Instant>,
    ticker: Option<gpui::Task<()>>,
}

impl ChatPane {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let composer = cx.new(|cx| Composer::new(window, cx));
            let input = composer.read(cx).state.clone();
            let page_branch =
                onehand_ui::TextBox::new(window, cx, |b| b.placeholder("Branch name"));
            // Send on the page refuses by the branch, so each key draws it.
            onehand_ui::on_typed(&page_branch, cx, |pane: &mut Self, _, cx| {
                pane.page_branch_typed(cx)
            })
            .detach();

            input
                .subscribe_in(window, cx, |pane: &mut Self, event, window, cx| {
                    // Shift+Enter is a newline. A bare Enter takes the
                    // completion popup's selection when one is open, and only
                    // sends otherwise -- accepting a candidate and firing the
                    // prompt off the same key would send half-typed paths.
                    match event {
                        BoxEvent::Enter { shift: false, .. } => pane.enter(window, cx),
                        BoxEvent::Change => {}
                        BoxEvent::Enter { shift: true, .. } | BoxEvent::Focus | BoxEvent::Blur => {}
                    }
                })
                .detach();

            // Queue and Stop are distinct gestures while a turn is live. The
            // pane still validates the live state at activation time so a
            // delayed click cannot cancel the following turn.
            cx.subscribe_in(
                &composer,
                window,
                |pane: &mut Self, _, event: &ComposerEvent, window, cx| match event {
                    ComposerEvent::SendPressed => pane.submit(window, cx),
                    ComposerEvent::StopPressed => {
                        if pane.busy(cx) {
                            pane.stop(cx);
                        }
                    }
                    // Straight on to the shell, which is the half that knows
                    // the Workbench is a dock and whether it is open. The path
                    // is already absolute -- everything staged here arrives
                    // from the picker, the clipboard or a drop.
                    ComposerEvent::OpenFile(path) => cx.emit(ChatPaneEvent::OpenFile(path.clone())),
                    ComposerEvent::NewConversation => pane.new_conversation_on_screen(cx),
                    // The branch chip's menu, carried out by the shell as the
                    // rail's own entries are.
                    ComposerEvent::Branch(act) => cx.emit(ChatPaneEvent::Project(match act {
                        BranchAct::Rename => ProjectAction::RenameBranch,
                        BranchAct::Here => ProjectAction::NewBranch,
                        BranchAct::Push => ProjectAction::Push,
                        BranchAct::Pull => ProjectAction::Pull,
                        BranchAct::Worktree => ProjectAction::Worktree,
                        BranchAct::Refresh => ProjectAction::RefreshGit,
                    })),
                },
            )
            .detach();

            Self {
                focus_handle: cx.focus_handle(),
                float: None,
                prompt_list: prompt_list::PromptList::new(window, cx),
                float_focus: cx.focus_handle(),
                resume_rows: resume_picker::focus_rows(cx),
                travelled: None,
                focus_float: false,
                conversations: HashMap::new(),
                host_asks: 0,
                active: None,
                composer,
                zoom: crate::zoom::Zoom::default(),
                window: window.window_handle(),
                handle: cx.entity().downgrade(),
                empty: None,
                page_drafts: HashMap::new(),
                page_files: HashMap::new(),
                page_branch,
                page: None,
                archives: None,
                pending_fork: None,
                reading: HashMap::new(),
                held_dirs: HashMap::new(),
                resuming: HashMap::new(),
                background_menu: std::cell::Cell::new(None),
                workers_menu: std::cell::Cell::new(None),
                shown: true,
                git: None,
                issues: None,
                composer_h: Default::default(),
                cards_h: Default::default(),
                marks_box: std::rc::Rc::default(),
                composer_drawn: false,
                turn_began: None,
                ticker: None,
            }
        })
    }

    /// Whether the caret is in the composer or on the pane itself: where every
    /// route into the conversation puts it. Read off the handles rather than
    /// the frame, so it answers while the pane is not drawn.
    pub fn holds_caret(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.is_focused(window)
            || self
                .composer
                .read(cx)
                .state
                .focus_handle(cx)
                .is_focused(window)
    }

    /// This pane's zoom, which the shell reads to keep the conversation
    /// readable beside the Workbench.
    pub fn zoom(&self) -> crate::zoom::Zoom {
        self.zoom
    }

    /// This pane's zoom, for the shell to step.
    pub fn zoom_mut(&mut self) -> &mut crate::zoom::Zoom {
        &mut self.zoom
    }

    /// Answer the pinned permission with its option of `weight`.
    fn answer_pinned(&self, weight: onehand_core::acp::PermissionWeight, cx: &mut Context<Self>) {
        if let Some(session) = self.session() {
            transcript::answer_pinned(&session, weight, cx);
        }
    }

    /// Put the caret in the composer.
    pub fn focus_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .read(cx)
            .state
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// The row at the top of the conversation and how far past it the view
    /// stands, for a test: past the last row while it rests at its end.
    #[cfg(test)]
    pub(crate) fn conversation_top(&self) -> gpui::ListOffset {
        let conv = self.active_conversation().expect("a conversation");
        conv.viewport.top()
    }

    /// The item the view of the conversation starts in, for a test.
    #[cfg(test)]
    pub(crate) fn conversation_item(&self) -> Option<onehand_core::chat::TranscriptItemId> {
        self.active_conversation()?.viewport.item_at_top()
    }

    /// The room over the first row and the height the list knows that row by,
    /// for a test.
    #[cfg(test)]
    pub(crate) fn conversation_first_row(&self) -> (gpui::Pixels, gpui::Pixels) {
        let conv = self.active_conversation().expect("a conversation");
        conv.viewport.first_row()
    }

    /// Whether the caret is in the composer, for a test.
    #[cfg(test)]
    pub(crate) fn composer_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.composer
            .read(cx)
            .state
            .focus_handle(cx)
            .is_focused(window)
    }

    /// Take focus back from a panel that is being unmounted.
    ///
    /// **A window with nothing focused answers no shortcut at all.** GPUI
    /// resolves a key against the path from the root of the frame's dispatch
    /// tree down to the focused node; with no focused node the path is the root
    /// alone, and every handler the app hung on the window's own frame sits
    /// below it, unreachable. That is what a closing panel leaves behind if the
    /// caret was inside it -- the focused element is simply not in the next
    /// frame, so the key that closed the panel cannot reopen it, and neither
    /// can any other.
    ///
    /// The conversation is where focus belongs on the way out, since it is what
    /// the panel was covering. The composer takes it when there is one on
    /// screen, so typing resumes where the user left it; otherwise the pane's
    /// own handle does, which is drawn unconditionally and is all the keymap
    /// needs.
    pub fn reclaim_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.composer_drawn {
            self.focus_composer(window, cx);
            return;
        }
        self.focus_handle.clone().focus(window, cx);
        cx.notify();
    }

    /// The keyboard was on something that is no longer drawn. In the float,
    /// which draws only what is about to be seen of it, that leaves the float
    /// holding it. Scrolled away by a key, the next key goes on scrolling the
    /// same thing, the float or the conversation; anything else is
    /// [`Self::reclaim_focus`]'s.
    pub fn catch_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_float = self.float.as_ref().is_some_and(|float| float.held_keys);
        let next = match self.travelled.take() {
            None if in_float => &self.float_focus,
            None => {
                self.reclaim_focus(window, cx);
                return;
            }
            Some(Travelled { float: true, .. }) => &self.float_focus,
            Some(Travelled { float: false, .. }) => &self.focus_handle,
        };
        next.clone().focus(window, cx);
        cx.notify();
    }

    /// Told by the shell when a shell starts or dies on the active project.
    ///
    /// **Guarded**: a terminal notifies once per chunk
    /// of whatever is printing into it, and the shell's own guard upstream is
    /// about its own repaint. Repainting the whole conversation on every line a
    /// build prints, to redraw a dot that has not moved, is the one thing this
    /// must not cost.
    /// Told by the shell what the selected project is, beyond its name.
    ///
    /// Guarded for the same reason the flag below is: this is pushed from the
    /// same places a git sweep lands, and a sweep lands on every finished turn.
    /// The title of the project page on screen, for a test.
    #[cfg(test)]
    pub(crate) fn project_page_label(&self) -> Option<SharedString> {
        self.empty.as_ref().map(|project| project.label.clone())
    }

    /// Told by the shell what the project on its page is called now: a
    /// rename lands while the page is up.
    pub fn set_project_label(&mut self, label: SharedString, cx: &mut Context<Self>) {
        let Some(project) = self.empty.as_mut().filter(|project| project.label != label) else {
            return;
        };
        project.label = label;
        cx.notify();
    }

    pub fn set_project_facts(&mut self, facts: ProjectFacts, cx: &mut Context<Self>) {
        let Some(project) = self.empty.as_mut() else {
            return;
        };
        if project.facts == facts {
            return;
        }
        project.facts = facts;
        cx.notify();
    }

    pub fn set_git(&mut self, line: Option<SharedString>, cx: &mut Context<Self>) {
        if self.git == line {
            return;
        }
        self.git = line;
        cx.notify();
    }

    /// Put the pane on screen or take it off. Guarded: the shell pushes it
    /// on paths that run whether or not anything changed.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown == shown {
            return;
        }
        self.shown = shown;
        self.prompt_list.put_away();
        cx.notify();
    }

    /// When the agent of the session on screen started, if one is showing.
    pub fn active_started(&self, cx: &App) -> Option<std::time::Instant> {
        let session = self.session_of(self.active?)?;
        Some(session.read(cx).started)
    }

    /// When the session on screen was sent its first prompt, if one is
    /// showing, as far as it is known.
    pub(crate) fn active_began(&self, cx: &App) -> Option<onehand_core::git::start::Began> {
        let session = self.session_of(self.active?)?;
        Some(session.read(cx).chat().began().clone())
    }

    /// `uid`'s live session, if it has reached one.
    /// The window this pane is in.
    pub(crate) fn window_handle(&self) -> gpui::AnyWindowHandle {
        self.window
    }

    fn session_of(&self, uid: u64) -> Option<&Entity<ChatSession>> {
        self.conversations.get(&uid)?.session()
    }

    /// Session `uid`'s session whose agent is up, on screen or held while a
    /// past conversation is chosen.
    fn up(&self, uid: u64) -> Option<&Entity<ChatSession>> {
        self.conversations.get(&uid)?.up()
    }

    /// Session `uid`'s live session, for a caller outside the pane that has to
    /// watch it.
    pub fn session_entity(&self, uid: u64) -> Option<Entity<ChatSession>> {
        self.session_of(uid).cloned()
    }

    /// The conversations open in this pane, each with where its session
    /// stands, one whose agent is lost among them, one held while a past
    /// conversation is chosen, and one listed to resume its own and not up
    /// yet. A session whose conversation is not named yet is left out.
    pub fn live_sessions(&self, cx: &App) -> Live {
        let mut live = Live::default();
        for (uid, conversation) in &self.conversations {
            let Some(session) = conversation.up() else {
                continue;
            };
            let chat = session.read(cx).chat();
            if let Some(key) = chat.conversation_key() {
                let doing = Doing {
                    asks: chat.awaiting_permission(),
                    runs: chat.running(),
                };
                let standing =
                    Standing::of_live(chat.link, Self::signal_of(*uid, session, cx), doing);
                live.add(key.to_string(), standing);
            }
        }
        for (uid, conversation) in self.not_up() {
            // One held while a past conversation is chosen is up, and said.
            if self.up(uid).is_none() {
                live.add_not_started(conversation.to_string());
            }
        }
        live
    }

    /// The conversation session `uid` is on, or resumes once it is up.
    pub fn conversation_of(&self, uid: u64, cx: &App) -> Option<String> {
        if let Some(session) = self.up(uid) {
            return session.read(cx).chat().conversation_key().map(String::from);
        }
        self.not_up()
            .find_map(|(listed, id)| (listed == uid).then(|| id.to_string()))
    }

    /// The session holding the conversation keyed `id`, if one in
    /// this pane does, one held while a past conversation is chosen too, and
    /// one listed to resume it and not up yet.
    pub fn uid_of_conversation(&self, id: &str, cx: &App) -> Option<u64> {
        let up = self.conversations.iter().find_map(|(uid, conversation)| {
            let session = conversation.up()?;
            (session.read(cx).chat().conversation_key() == Some(id)).then_some(*uid)
        });
        up.or_else(|| {
            self.not_up()
                .find_map(|(uid, kept)| (kept == id).then_some(uid))
        })
    }
}

/// Only the behaviour half of the dock's panel trait: the dock here draws no
/// tab bar, so the title, toolbar and menu the presentation half supplies
/// would have nowhere to go. The conversation's name is the header's to say.
///
/// Left zoomable, as the trait has it: maximizing a panel is the dock zooming
/// its group, and a group refuses a panel that says no.
impl onehand_ui::DockPanel for ChatPane {
    fn panel_name(&self) -> &'static str {
        "AgentPane"
    }

    fn panel_visible(&self, _: &App) -> bool {
        self.shown
    }
}

onehand_ui::dock_panel!(ChatPane);

impl EventEmitter<ChatPaneEvent> for ChatPane {}

impl Focusable for ChatPane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ChatPane {
    /// The pane's own key context, so chat commands resolve while the
    /// conversation has focus and nowhere else. The body is wrapped rather
    /// than repeated: the pane has three shapes (picker, empty hint, live
    /// conversation) and all three answer to the same keys.
    ///
    /// **The focus handle is tracked here** as well as by the dock's frame
    /// around the pane: without an entry in the dispatch tree
    /// `contains_focused` answers "no" however deep inside the pane the caret
    /// actually is. Everything that asks which panel a command belongs to reads
    /// that answer, so the whole three-state panel keymap would quietly address
    /// the wrong panel. Clicking a blank part of the pane focuses the pane
    /// itself: an inner focusable takes the click first and stops it.
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.travelled = self
            .travelled
            .take()
            .filter(|travelled| !travelled.drawn)
            .map(|travelled| Travelled {
                drawn: true,
                ..travelled
            });
        let zoom = self.zoom;
        let line_h = runs::key_line(window) * zoom.factor();
        self.track_turn(window, cx);
        let body = self.body(window, cx);
        // A column, so what the body says alone is centred down it.
        let pane = div()
            .size_full()
            .v_flex()
            .track_focus(&self.focus_handle)
            .key_context("Chat")
            // Past what scrolls by itself, and with the keyboard on nothing
            // that does. Over a page, each key is left be.
            .on_action(
                cx.listener(move |pane: &mut Self, key: &transcript::Scroll, _, cx| {
                    match pane.travel(key.to, line_h) {
                        true => cx.notify(),
                        false => cx.propagate(),
                    }
                }),
            )
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::ToComposer, window, cx| {
                    match pane.composer_drawn {
                        true => pane.focus_composer(window, cx),
                        false => cx.propagate(),
                    }
                }),
            )
            // The pinned card's answers with the modifier, wherever the
            // keyboard is in the conversation.
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::PinnedAllow, _, cx| {
                    pane.answer_pinned(onehand_core::acp::PermissionWeight::AllowOnce, cx);
                }),
            )
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::PinnedAlways, _, cx| {
                    pane.answer_pinned(onehand_core::acp::PermissionWeight::AllowAlways, cx);
                }),
            )
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::PinnedDeny, _, cx| {
                    pane.answer_pinned(onehand_core::acp::PermissionWeight::Deny, cx);
                }),
            )
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::PinnedNext, _, cx| {
                    if let Some(session) = pane.session() {
                        transcript::advance_pinned(&session, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(|pane: &mut Self, _: &transcript::PinnedSkip, window, cx| {
                    if let Some(session) = pane.session() {
                        transcript::skip_pinned(&session, window, cx);
                    }
                }),
            )
            // A choice's number with the modifier, wherever the keyboard is in
            // the conversation; a card holding the keys answers its own first.
            .on_action(cx.listener(
                |pane: &mut Self, pick: &crate::chat::transcript::QuestionPick, window, cx| {
                    if let Some(session) = pane.session() {
                        crate::chat::transcript::pick_pinned(&session, pick.index, window, cx);
                    }
                },
            ))
            // Esc dismisses whichever list the composer has open.
            //
            // Handled here, on the action, rather than bound to the key: the
            // input already claims `escape` at a deeper point of the focus
            // stack, so a binding of ours would lose to it whatever context it
            // named. What the input does with an escape it has no use for is
            // let it keep travelling outward, and this is where it arrives.
            // With nothing open the same thing happens again, so anything
            // above the pane still gets its turn.
            .on_field_escape(
                cx.listener(|pane: &mut Self, _: &onehand_ui::FieldEscape, _, cx| {
                    if pane.composer.read(cx).overlay_open() {
                        pane.composer
                            .update(cx, |composer, cx| composer.close_overlay(cx));
                    } else {
                        cx.propagate();
                    }
                }),
            )
            .child(zoom.scale(body));
        crate::text_drag::region(crate::text_drag::Region::Conversation, pane, window, cx)
    }
}

pub use onehand_core::rel_time;

/// Whether the pane shows nothing but the wait.
///
/// The rule in one place because it is a rule about *hiding a conversation*,
/// and the two cases it stands between want opposite things. Coming up for the
/// first time, a resumed transcript is adopted from its archive before a word
/// of it can be sent, so showing it is the pane claiming to be ready. Coming
/// back up -- a restart, an adapter respawned after it died -- the same
/// transcript is already being read, and taking it away for the seconds a spawn
/// costs reads as data loss.
fn waits_alone(link: Link, was_live: bool) -> bool {
    link == Link::Connecting && !was_live
}

/// Whether the composer takes the keyboard as it first appears.
///
/// A session shown for the first time is given the composer's focus while the
/// pane draws nothing but the wait, so the composer is not in the frame: the
/// keyboard falls back to the pane's own handle, and stays there once the
/// composer arrives unless something hands it over. Only a first connect, and
/// only a keyboard parked on the pane: one the person moved elsewhere
/// meanwhile (the Workbench, a terminal) is theirs.
fn caret_to_composer(link: Link, was_live: bool, parked_on_pane: bool) -> bool {
    link == Link::Connected && !was_live && parked_on_pane
}

/// Whether showing `next` means putting down whatever the pane was showing.
///
/// Pure so the rule has one statement rather than one per call site: the pane
/// stops showing a session from two directions -- picking a different one, and
/// landing on a project with no sessions at all -- and for a while only the
/// second of those put anything down.
///
/// `None` counts as a switch. It does not mean "the composer is empty"; it
/// means the composer is addressed to nobody, which is the state a closed
/// session leaves behind.
fn switching_away(current: Option<u64>, next: u64) -> bool {
    current != Some(next)
}

#[cfg(test)]
mod tests;
