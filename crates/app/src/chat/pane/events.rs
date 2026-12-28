//! What the pane says to the window: the signal a session shows on the rail,
//! and the events by which the pane asks its owner for what it cannot do.

use gpui::SharedString;
use onehand_core::project::split::Wanted;
use std::path::PathBuf;

pub use onehand_core::chat::SessionSignal;

/// What [`ChatPane::restart`] did, so the shell can say so.
pub enum Restart {
    /// The adapter is coming back up on the same conversation.
    Restarted,
    /// Nothing to restart -- no session, or one that never connected.
    Nothing,
}

/// The project-page menu's entries.
///
/// **Not a copy of the rail's project menu.** Two of that menu's entries are
/// missing here on purpose: *New session* is the primary button in the middle of
/// this very page, and *Open terminal* is a button at the end of the row the
/// menu hangs off. Repeating either would be the page offering the same thing
/// twice within an inch of itself.
#[derive(Clone, Copy)]
pub enum ProjectAction {
    /// Pin to the top of the rail, or take the pin off.
    TogglePin,
    /// Give the project a name of its own. Offered on its own folder only.
    Rename,
    /// Split it into a second checkout. Offered on repositories only.
    Worktree,
    /// Check a new branch out in the worktree on screen. Offered in one that
    /// takes it only.
    NewBranch,
    /// Rename the branch checked out in the folder on screen, where a person
    /// may. Offered on repositories only, for
    /// the reason above and by the same fact: a project with no status from the
    /// last sweep has no branch to rename.
    RenameBranch,
    /// Push the branch checked out in the folder on screen, asked about
    /// first. Offered where a session of it runs here and no run drives it.
    Push,
    /// Bring what `origin` added to that branch here, or stop bringing it.
    /// Offered where *Push…* is.
    Pull,
    CopyPath,
    RefreshGit,
    /// Open Settings on its Projects page, on this project.
    Settings,
    /// Run its new sessions on a host, on a copy of its folder there.
    Offload,
    /// Run an offloaded project's new sessions here again.
    RunHere,
    /// Drop it from the workspace. The shell still guards this behind a second
    /// press while anything is running in it.
    Remove,
}

/// Where a session sent from a project's page is to run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StartIn {
    /// The project's own folder.
    #[default]
    Project,
    /// One of its worktrees, by its folder.
    Folder(PathBuf),
    /// A worktree cut for it on a branch named on the page.
    NewWorktree,
}

/// What a project's page sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSend {
    /// The project's folder.
    pub root: PathBuf,
    /// What the person wrote: the first prompt, or what goes with the issue.
    pub text: String,
    /// The agent to run it.
    pub agent: Option<gpui::SharedString>,
    /// Where the session runs.
    pub start: StartIn,
    /// The new worktree's branch, when one is to be cut, and what it is to be.
    pub branch: Option<(String, Wanted)>,
    /// The branch fetched before it is cut, as a person names it.
    pub fetches: Option<String>,
    /// What was picked of the agent's offer, by config option id.
    pub picks: Vec<(String, String)>,
    /// What was staged to go with the first prompt.
    pub staged: Vec<onehand_core::attachment::StagedAttachment>,
    /// What the session answers of its cards by itself.
    pub permissions: onehand_core::chat::Permissions,
    /// Whether the session plans before it changes anything.
    pub plan: bool,
    /// What the session starts from, when it is not the words alone.
    pub carried: Option<Carried>,
}

/// What a page's session starts from: one thing at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Carried {
    /// A past conversation it continues.
    Conversation(Continuing),
    /// An issue it works.
    Issue(FromIssue),
}

/// An issue put on a project's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FromIssue {
    /// As it read when it was put there.
    pub issue: Box<onehand_core::issues::LocalIssue>,
    /// The worktree an earlier send cut for it, whose session never came up.
    pub cut: Option<PathBuf>,
}

/// A past conversation carried into a new session from a project's page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Continuing {
    /// Where it is kept.
    pub dir: PathBuf,
    pub title: String,
    /// Whether the agent is asked for a summary of it first.
    pub summarise: bool,
}

/// What the pane asks the shell for. Kept tiny on purpose: the chat's job is
/// the conversation, and routing a file into the Workbench is the shell's.
pub enum ChatPaneEvent {
    OpenFile(PathBuf),
    /// A turn finished, so the agent has probably touched the working tree.
    ///
    /// Announced rather than acted on: the chat has no idea a file tree or a
    /// git status exists, and the two things that go stale here belong to two
    /// other panels. Which session it was does not matter — an agent writes to
    /// the root, and the panels are per root.
    WorkTreeTouched,
    /// An agent was just spawned for a session — a first connect, a
    /// restart, a resume. Announced so the shell can tell whatever keeps
    /// count of what the running agent has loaded; every path that starts one
    /// passes through here, which no caller of those paths can promise.
    AgentStarted,
    /// A session asked for from the pane: a worker picked from the lead's
    /// chip, or a worker's lead from *Back to lead* in its header.
    ShowSession(u64),
    /// Restart the agent on the conversation showing.
    ///
    /// Announced rather than done here even though the pane owns the adapter:
    /// a restart mid-turn has to be confirmed, and the confirmation is a
    /// notification the shell raises. Doing half of it here would mean two
    /// places deciding when a turn may be thrown away.
    Restart,
    /// Close the session showing, and with it its agent.
    ///
    /// The pane can drop a conversation but not the workspace row that names
    /// it, and the mid-turn guard belongs with the same one that guards the
    /// rail's ✕.
    CloseSession,
    /// Something done to the project the pane is standing on with no session.
    ///
    /// One variant carrying an action rather than five of its own, because they
    /// are one sentence with a word swapped: do this to the *selected* project.
    /// The shell answers every one of them by reaching for the same root, and
    /// the page that offers them is only ever drawn for that root.
    Project(ProjectAction),
    /// Rename the conversation showing.
    ///
    /// Announced rather than done here because the rename is a dialog, and a
    /// dialog belongs to the window: the shell already owns the field, the
    /// trigger-less dialog it lives in and the reset-to-derived-title rule, and
    /// the rail's own *Rename…* goes to the same place.
    Rename,
    /// End the session on screen on its host, asked first: its agent stops
    /// there, where closing it only stops watching it.
    EndOnHost,
    /// End host session `session` on `host`, called `label`, listed on the
    /// project page, asked first.
    EndHostSession {
        host: onehand_core::workspace::HostName,
        session: onehand_core::host::wire::HostSession,
        label: String,
    },
    /// Delete the conversation showing — the directory on disk, and with it the
    /// session that is writing to it.
    ///
    /// The pane cannot do this alone and must not try. While the session is
    /// alive its mark says the transcript so far is already on disk, so the very
    /// next turn would write the file back holding only what came after: a
    /// delete that does not stay deleted. Ending the session is what settles
    /// that, and the session is a row in the workspace tree — the shell's.
    DeleteConversation(PathBuf),
    /// Start a session on the project the pane is standing in — the project
    /// page's *New session*, and every past conversation listed under it.
    ///
    /// `agent` names the agent to run it, which is the archive's own when a
    /// past conversation was picked and nobody's when the button was; `resume`
    /// is the archive to open it on.
    ///
    /// Announced rather than done here because a session is a row in the
    /// workspace tree: the pane holds conversations, the shell holds the tree,
    /// and a pane that minted its own sessions would be the second place
    /// deciding which project one belongs to.
    StartSession {
        agent: Option<SharedString>,
        resume: Option<PathBuf>,
    },
    /// Put the conversation the agent named this on screen: its live session,
    /// else the saved one resumed in the folder it ran in, refused when that
    /// folder is gone. What a past conversation listed from a folder its
    /// project no longer holds resumes through.
    OpenConversation(String),
    /// Start a session in the project on screen, a host's, attached to the
    /// host session `session`, which `agent` runs.
    WatchHostSession {
        agent: SharedString,
        session: onehand_core::host::wire::HostSession,
    },
    /// Start a session in the project at `root` from its page: `text` its
    /// first prompt, run by `agent`, in the place `start` names; `branch` the
    /// new worktree's, when one is to be cut.
    StartFromPage(PageSend),
    /// Call off the fetch the send from the page of the project at this
    /// folder waits on.
    StopPageFetch(PathBuf),
    /// Open Settings on its Agents page — the no-agent state's way to where an
    /// agent is set up. Settings is the shell's, as every page is.
    OpenAgentSettings,
    /// Add a built-in agent found on this machine — the no-agent state's offer.
    /// The agent list is the shell's to change and to save.
    AddFoundAgent(onehand_core::config::Preset),
    /// A conversation could not be written to disk.
    ///
    /// Announced rather than shown here because the pane has no window to show
    /// it on, and because this is the one layer of the app's state the user
    /// cannot produce again: a workspace or a config that fails to save can be
    /// re-entered, a conversation that fails to save is gone. Every other write
    /// in the app says so when it fails; this one used to fail in silence.
    ArchiveFailed(String),
    /// An offloaded project's code could not go up ahead of a prompt, and
    /// why; the prompt stays where it was written.
    CodeFailed(String),
    /// A conversation the user asked to delete is still there, and why.
    ///
    /// Its own variant rather than a second use of the one above, because the
    /// two need opposite sentences: one says work was not kept, this one says
    /// work was not thrown away. Reporting a refusal as a failure to save would
    /// send the reader looking for the wrong thing entirely.
    ConversationNotDeleted(String),
    /// A session was not put on another conversation, a past one or a fresh
    /// one, or a past one was not opened in a new session: why.
    SwitchRefused(String),
    /// A rename's write failed, its name put back: why.
    RenameFailed(String),
    /// The earlier conversation could not be written out for the agent: why.
    /// The prompt stays where it was written.
    HandoffFailed(String),
    /// Switch session `uid` to the agent entry named `to`, asked for in it.
    SwitchAgent {
        uid: u64,
        to: String,
    },
    /// Session `uid` runs on the entry `spec` now: its row follows.
    AgentSwitched {
        uid: u64,
        spec: onehand_core::config::AgentSpec,
    },
    /// The agent refused a pick, put back to what it last confirmed: why.
    PickRefused(String),
    /// The adapter would not stop a background item: why.
    StopRefused(String),
    /// Messages before the first one shown could not be read, and why.
    EarlierFailed(String),
    /// A conversation is being forked: a session on the project at `root`,
    /// running `spec`, the agent of the conversation forked from. The fork
    /// itself is waiting in the pane for that session.
    Fork {
        root: PathBuf,
        spec: onehand_core::config::AgentSpec,
    },
    /// A fork could not be made, and why. `uid` is the session started for it,
    /// to end, when one was.
    ForkFailed {
        uid: Option<u64>,
        why: String,
    },
    /// The project page on screen was left, made for another project, or
    /// listed again: what waited on its host may wait no longer.
    PageChanged,
    /// Session `uid` left its conversation, called `label` where it had a
    /// name, for a fresh one: on a host, the session it watched there is to
    /// end. `conversation` is the one left, where its agent had named it.
    LeftConversation {
        uid: u64,
        label: Option<String>,
        conversation: Option<String>,
    },
    /// Show issue `number` of the project at `root` in the Workbench.
    ShowIssue {
        root: std::path::PathBuf,
        number: u64,
    },
    /// Session `uid` is on host session `id`, as its host said.
    Watching {
        uid: u64,
        id: onehand_core::host::wire::HostSession,
    },
    /// Stop the run on session `uid`.
    StopWorkflow(u64),
    /// Run the check command of the project on screen, as a task.
    RunCheck,
    /// Show the board of project `0`.
    ShowBoard(onehand_core::project::ProjectId),
    /// `host` runs another build of the host service, with sessions
    /// mid-turn, so session `uid` there was not attached, or, with no `uid`,
    /// the project page could not list its sessions: either waits for them,
    /// and carries on once the host is done.
    HostBusy {
        uid: Option<u64>,
        host: onehand_core::workspace::HostName,
    },
    /// The connection to `host` is lost, or no attach reaches it, so session
    /// `uid` there is read from what this machine has, or, with no `uid`,
    /// the project page shows what it kept: either is restarted, or listed
    /// again, once the host is attached again.
    HostLost {
        uid: Option<u64>,
        host: onehand_core::workspace::HostName,
    },
    /// *Restart now*, for what waits on `host`: restarting its service stops
    /// its busy sessions, which is the person's to agree to, in a dialog of
    /// the shell's.
    RestartHost(onehand_core::workspace::HostName),
    /// *Take the host's code* on the offloaded project at this folder, whose
    /// copy back stopped: writing over what changed here is the person's to
    /// agree to, in a dialog of the shell's.
    TakeHostCode(std::path::PathBuf),
    /// *Update host from laptop* on the offloaded project at this folder, on
    /// a branch: its last commit merged into the host's branch.
    UpdateHost(std::path::PathBuf),
}
