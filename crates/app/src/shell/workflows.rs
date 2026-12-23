//! Starting a task from the launcher, and driving one once its place is
//! free.

use super::Shell;
use crate::state::Shared;
use gpui::{Context, SharedString, Window};
use onehand_core::base::{self, Choices, Kept, Refusal, StartFrom, UnderWay};
use onehand_core::git::repo;
use onehand_core::preflight;
use onehand_core::task::drive::Lane;
use onehand_core::task::tasks::{Begin, SESSION_NOT_STARTED};
use onehand_core::task::{Launch, Task};
use onehand_core::workflow::{Brief, Failure, Setup, Template};
use onehand_ui::Overlays as _;
use std::path::PathBuf;

/// The launcher's fields, while it is on screen.
pub struct WorkflowLauncher {
    /// The project it runs on, and what the dialog calls it.
    pub root: PathBuf,
    pub project: String,
    /// The template picked, by position among those on offer.
    pub template: usize,
    pub title: onehand_ui::TextBox,
    pub body: onehand_ui::TextArea,
    pub instructions: onehand_ui::TextArea,
    /// Why the last press of *Run* did not start anything.
    pub error: Option<String>,
    /// What a person picked for its new branch to start from; `None` for
    /// what the project says.
    pub from: Option<StartFrom>,
    /// The last copy of the branch that could not be fetched, to start from
    /// when the person says so.
    pub kept: Option<Kept>,
    /// What the last press of *Run* is still doing.
    pub starting: Option<Starting>,
    /// The preview of what the run starts with is open.
    pub preview: bool,
    /// Whether the project is in git, the forge serving it and its place,
    /// `None` while they are being found out; the cached git status cannot
    /// say, since it is empty until its first read lands.
    pub ground: Option<Ground>,
}

/// What a start on a worktree does before its run is kept.
pub enum Starting {
    /// The branch it starts from is being fetched, which can be called off.
    Fetching(UnderWay),
    /// Its worktree is being made, which cannot.
    Cutting,
}

/// What the launcher learns of its project off the UI loop.
pub struct Ground {
    /// What a new branch may start from.
    pub bases: Choices,
    pub in_git: bool,
    pub forge: Option<&'static dyn onehand_core::connector::Connector>,
    /// The place a run working on the checkout would wait for.
    pub place: std::path::PathBuf,
}

impl Shell {
    pub fn workflow_launcher(&self) -> Option<&WorkflowLauncher> {
        self.workflow_launcher.as_ref()
    }

    /// Put the launcher up for the project on screen.
    pub fn begin_workflow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.window.workspace.active_root() else {
            window.toast(
                crate::toast::warning("Add a project before running a workflow"),
                cx,
            );
            return;
        };
        let Some(root) = root
            .local_path()
            .filter(|_| root.runs_here())
            .map(std::path::Path::to_path_buf)
        else {
            window.toast(
                crate::toast::warning(format!(
                    "{} runs its sessions on a host; workflows do not run there yet",
                    root.label
                )),
                cx,
            );
            return;
        };
        self.begin_workflow_on(&root, None, window, cx);
    }

    /// Put the launcher up for the project at `root`, the workflow of id
    /// `workflow` picked, or the first that reads.
    pub(crate) fn begin_workflow_on(
        &mut self,
        root: &std::path::Path,
        workflow: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self
            .root_index(root)
            .map(|i| &self.window.workspace.roots[i])
        else {
            return;
        };
        let (root, project) = (root.path.clone(), root.label.clone());
        self.remember_focus(window, cx);
        let entries = crate::workflow::templates(cx);
        let named = |entry: &crate::workflow::Entry| {
            entry
                .template
                .as_ref()
                .is_ok_and(|t| workflow.is_none_or(|id| t.id == id))
        };
        let template = entries.iter().position(named).unwrap_or(0);
        let title =
            onehand_ui::TextBox::new(window, cx, |b| b.placeholder("What to do, in a line"));
        let body = onehand_ui::TextArea::new(window, cx, |b| {
            b.placeholder("The details: what is wrong, what is wanted")
        });
        let instructions = onehand_ui::TextArea::new(window, cx, |b| {
            b.placeholder("Optional: asked of every step")
        });
        title.focus(window, cx);
        self.workflow_launcher = Some(WorkflowLauncher {
            root,
            project: project.to_string(),
            template,
            title,
            body,
            instructions,
            error: None,
            from: None,
            kept: None,
            starting: None,
            preview: false,
            ground: None,
        });
        cx.notify();
        let root = self.workflow_launcher.as_ref().map(|l| l.root.clone());
        cx.spawn(async move |shell, cx| {
            let Some(root) = root else {
                return;
            };
            let ground = cx
                .background_executor()
                .spawn({
                    let root = root.clone();
                    async move {
                        Ground {
                            bases: base::choices_blocking(&root),
                            in_git: repo::repo_top_blocking(&root).is_some(),
                            forge: crate::task::facts::connector_for(&root).ok(),
                            place: onehand_core::task::queue::place_blocking(&root),
                        }
                    }
                })
                .await;
            shell
                .update(cx, |shell: &mut Self, cx| {
                    // Only the launcher this read was for.
                    if let Some(launcher) =
                        shell.workflow_launcher.as_mut().filter(|l| l.root == root)
                    {
                        launcher.ground = Some(ground);
                        cx.notify();
                    }
                })
                .ok();
        })
        .detach();
    }

    pub fn pick_workflow_template(&mut self, template: usize, cx: &mut Context<Self>) {
        if let Some(launcher) =
            (self.workflow_launcher.as_mut()).filter(|launcher| launcher.starting.is_none())
        {
            launcher.template = template;
            launcher.error = None;
            launcher.kept = None;
        }
        cx.notify();
    }

    pub fn toggle_workflow_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(launcher) = self.workflow_launcher.as_mut() {
            launcher.preview = !launcher.preview;
        }
        cx.notify();
    }

    /// Start the launcher's new branch from `from`, for this run alone.
    pub fn pick_workflow_base(&mut self, from: StartFrom, cx: &mut Context<Self>) {
        // What is being fetched for a start is what it was asked for.
        if let Some(launcher) =
            (self.workflow_launcher.as_mut()).filter(|launcher| launcher.starting.is_none())
        {
            launcher.from = Some(from);
            launcher.kept = None;
            launcher.error = None;
        }
        cx.notify();
    }

    /// What the launcher's new branch starts from, as picked or as its
    /// project says.
    pub fn workflow_base(&self, cx: &gpui::App) -> Option<StartFrom> {
        let launcher = self.workflow_launcher.as_ref()?;
        let picked = launcher.from.clone();
        Some(picked.unwrap_or_else(|| crate::projects::start_from(&launcher.root, cx)))
    }

    /// Start the launcher's run from the last copy a failed fetch offered.
    pub fn commit_workflow_from_kept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kept = (self.workflow_launcher.as_mut()).and_then(|launcher| launcher.kept.take());
        if let Some(kept) = kept {
            self.pick_workflow_base(StartFrom::Kept(kept), cx);
            self.commit_workflow(window, cx);
        }
    }

    /// Put the launcher away. While its branch is fetched that is called off
    /// and the launcher stays, as it was written; while its worktree is made
    /// nothing is: that cannot be called back, and a run with nowhere to
    /// report would be a folder made for nothing.
    pub fn cancel_workflow(&mut self, cx: &mut Context<Self>) {
        let Some(launcher) = self.workflow_launcher.as_mut() else {
            return;
        };
        match launcher.starting {
            Some(Starting::Cutting) => return,
            Some(Starting::Fetching(_)) => launcher.starting = None,
            None => self.workflow_launcher = None,
        }
        cx.notify();
    }

    /// What the preflight finds of the run the launcher describes.
    pub fn launcher_preflight(&self, cx: &gpui::App) -> Option<Vec<preflight::Finding>> {
        let launcher = self.workflow_launcher.as_ref()?;
        let workflow = launcher_workflow(launcher, cx);
        let ground = launcher.ground.as_ref();
        let asked = Asked {
            base: self.workflow_base(cx),
            ..Asked::default()
        };
        Some(self.run_preflight(&launcher.root, workflow, ground, &asked, cx))
    }

    /// What the preflight finds of a new task of `workflow` on `root`, with
    /// `ground` once it is known: the launcher's question, asked by whatever
    /// starts one.
    pub(crate) fn run_preflight(
        &self,
        root: &std::path::Path,
        workflow: Result<Template, String>,
        ground: Option<&Ground>,
        asked: &Asked<'_>,
        cx: &gpui::App,
    ) -> Vec<preflight::Finding> {
        let (agent, mode) = (asked.agent, asked.mode);
        let shared = Shared::global(cx);
        // Not known yet blocks nothing: the cut says so itself if it fails.
        let (in_git, forge) = ground.map_or((true, None), |g| (g.in_git, g.forge));
        let from = (asked.base.clone()).unwrap_or_else(|| crate::projects::start_from(root, cx));
        let no_base =
            from == StartFrom::Default && ground.is_some_and(|ground| ground.bases.lacks_default());
        // Who holds the place, said only for a workflow that works there.
        let queued_behind = match (&workflow, ground) {
            (Ok(template), Some(ground)) => preflight::queued_behind_for(
                template.place,
                crate::task::holder_at(&ground.place, None, cx),
            ),
            _ => None,
        };
        let named = agent;
        let agent = onehand_core::config::agent_or_first(&shared.settings.agents, named);
        let facts = preflight::Facts {
            step_agents: crate::task::facts::step_agents(&workflow, cx),
            workflow,
            // One named and gone is said by its name, as a Retry's is.
            agent: agent
                .map(|spec| spec.name.clone())
                .or(named.map(str::to_string)),
            agent_configured: agent.is_some(),
            mode: mode.map(str::to_string),
            permissions: asked.permissions,
            native: agent.and_then(|spec| {
                onehand_core::config::native_of(&shared.settings.agents, &spec.name)
            }),
            offered: agent.and_then(|spec| crate::task::facts::offered(spec, cx)),
            has_check: self.check_of(root).is_some(),
            in_git,
            no_base,
            forge: forge.map(|forge| crate::task::facts::forge(forge, cx)),
            queued_behind,
            shared_checkout: self.own_session_in(root, cx),
            forge_read: ground.is_some(),
            ceiling: asked.ceiling,
        };
        preflight::preflight(preflight::Kind::NewRun, &facts)
    }

    /// A session of a person's own, not a run's, that has been prompted in
    /// the checkout at `root`, by its name: what a run working in the same
    /// checkout would edit beside.
    fn own_session_in(&self, root: &std::path::Path, cx: &gpui::App) -> Option<String> {
        let project = &self.window.workspace.roots[self.root_index(root)?];
        project
            .sessions
            .iter()
            .filter(|session| crate::task::shown(session.uid, cx).is_none())
            .find_map(|session| {
                self.rail_sessions
                    .iter()
                    .find(|(uid, _)| *uid == session.uid)
                    .and_then(|(_, row)| row.title.clone())
            })
            .map(|title| title.to_string())
    }

    /// The run the launcher describes as it is written now, or why it cannot
    /// go.
    fn described(&self, launcher: &WorkflowLauncher, cx: &gpui::App) -> Result<Launch, String> {
        Launch::new(
            &self.launcher_preflight(cx).unwrap_or_default(),
            launcher_workflow(launcher, cx),
            brief(&launcher.title, &launcher.body, &launcher.instructions, cx),
            &launcher.root,
            self.check_of(&launcher.root),
            first_agent(cx),
        )
    }

    /// Start the run the launcher describes, or say on it why not.
    pub fn commit_workflow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(launcher) = self.workflow_launcher.as_ref() else {
            return;
        };
        let (busy, root) = (launcher.starting.is_some(), launcher.root.clone());
        let launch = match self.described(launcher, cx) {
            Ok(launch) => launch,
            Err(why) => {
                if let Some(launcher) = self.workflow_launcher.as_mut() {
                    launcher.error = Some(why);
                }
                cx.notify();
                return;
            }
        };
        if busy {
            return;
        }
        if !launch.cuts() {
            self.workflow_launcher = None;
            return self.start_launch(launch, window, cx);
        }
        let from = self.workflow_base(cx).unwrap_or_default();
        let going = UnderWay::default();
        let flag = going.flag();
        if let Some(launcher) = self.workflow_launcher.as_mut() {
            launcher.starting = Some(Starting::Fetching(going));
            launcher.error = None;
            launcher.kept = None;
        }
        cx.notify();
        cx.spawn_in(window, async move |shell, cx| {
            let settled = {
                let (root, flag) = (root.clone(), flag.clone());
                cx.background_executor()
                    .spawn(async move {
                        let forges = crate::features::connectors();
                        base::settle_blocking(&root, &from, forges, &flag)
                    })
                    .await
            };
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| {
                // Only for the press it was: one called off, and pressed
                // again since, answers for itself.
                let Some(launcher) = (shell.workflow_launcher.as_ref()).filter(
                    |l| matches!(&l.starting, Some(Starting::Fetching(on)) if on.is(&flag)),
                ) else {
                    return;
                };
                // What was written while it was fetched is what runs.
                let described = shell.described(launcher, cx);
                let (starting, why, kept) = match (settled, described) {
                    (Ok(start), Ok(launch)) => {
                        shell.cut_for_launch(root, launch, start, window, cx);
                        (Some(Starting::Cutting), None, None)
                    }
                    (Ok(_), Err(why)) => (None, Some(why), None),
                    (Err(why), _) => {
                        let said = why.to_string();
                        let kept = match why {
                            Refusal::NotFetched { kept, .. } => kept.map(|kept| *kept),
                            Refusal::NoBase | Refusal::CalledOff | Refusal::Other(_) => None,
                        };
                        (None, Some(said), kept)
                    }
                };
                if let Some(launcher) = shell.workflow_launcher.as_mut() {
                    launcher.starting = starting;
                    launcher.error = why;
                    launcher.kept = kept;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Cut the worktree of `launch`, on the project at `root`, at `start`,
    /// then start its run there.
    fn cut_for_launch(
        &mut self,
        root: PathBuf,
        launch: Launch,
        start: base::Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = launch.title().to_string();
        // In the project's worktree folder, set on its page.
        let parent = crate::projects::worktree_parent(&root, cx);
        cx.spawn_in(window, async move |shell, cx| {
            let made = {
                let root = root.clone();
                cx.background_executor()
                    .spawn(async move {
                        let forges = crate::features::connectors();
                        let parent = parent.as_deref();
                        onehand_core::task::cut_blocking(&root, &title, parent, forges, start)
                    })
                    .await
            };
            let _ = shell.update_in(cx, |shell: &mut Self, window, cx| match made {
                Ok(cut) => {
                    shell.workflow_launcher = None;
                    let project = crate::projects::record_cut(&root, &cut, launch.issue(), cx);
                    let (_, fx) = shell
                        .window
                        .workspace
                        .keep_project(cut.dir.clone(), project.as_ref());
                    shell.carry_workspace(fx, window, cx);
                    let launch = launch.on_worktree(cut);
                    shell.start_launch(launch, window, cx);
                }
                // The launcher stays up with what was written in it, and the
                // failure is said once.
                Err(why) => {
                    if let Some(launcher) = shell.workflow_launcher.as_mut() {
                        launcher.starting = None;
                    }
                    window.toast(crate::toast::failed("Making the worktree", why), cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Keep the new task `launch` describes, then ask for its place: kept
    /// first, so one waiting for its place survives a restart, as
    /// interrupted.
    fn start_launch(&mut self, launch: Launch, window: &mut Window, cx: &mut Context<Self>) {
        let task = launch.task(onehand_core::task::new_id());
        crate::task::submit(task, window.window_handle(), cx);
    }

    /// Give `with` this window's workspace drive, for a link that joins it
    /// to another drive, and carry out what the workspace says.
    pub(crate) fn with_workspace<R>(
        &mut self,
        with: impl FnOnce(
            &mut onehand_core::workspace::WorkspaceDrive,
            &mut gpui::App,
        ) -> (R, Vec<onehand_core::workspace::drive::Effect>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> R {
        let (answer, fx) = with(&mut self.window.workspace, cx);
        self.carry_workspace(fx, window, cx);
        answer
    }

    /// Drive task `id`, whose place it now holds, as the tasks' drive begins
    /// it: show its project, adding it back if it left the workspace, start a
    /// session on it, and hand both to the run's carrier, which starts the
    /// task's last run or carries it on from the step it was at. One that
    /// cannot start is said here, and the drive decides what comes of it.
    /// Says why when it did not start.
    pub fn drive_task(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let refused =
            |why: String, then: Unstarted, window: &mut Window, cx: &mut Context<Self>| {
                window.toast(crate::toast::warning(why.clone()), cx);
                // Deferred: handing the place on may start a task in this shell.
                let id = id.clone();
                cx.defer(move |cx| match then {
                    Unstarted::Refused(why, kind) => crate::task::not_started(id, why, kind, cx),
                    Unstarted::NoSession { agent_gone } => {
                        crate::task::session_not_started(id, agent_gone, cx)
                    }
                });
                Err(why)
            };
        let there = crate::task::resumable_run(&id, cx).is_some_and(|run| run.setup.dir.is_dir());
        let (start, off_screen, grant) = match crate::task::begin(&id, there, cx) {
            Begin::Refused { why, kind } => {
                return refused(why.clone(), Unstarted::Refused(why, kind), window, cx);
            }
            Begin::Check(start) => {
                let handle = window.window_handle();
                // Deferred, as the run's carrier is below: the check reaches
                // into the global the shell may be reading from.
                cx.defer(move |cx| crate::task::start_check(id, start, handle, cx));
                return Ok(());
            }
            Begin::Session {
                start,
                off_screen,
                grant,
            } => (start, off_screen, grant),
        };
        let dir = start.run.setup.dir.clone();
        let mut agent_gone = false;
        // The first session is the lane of the step the run is at: a step
        // naming its agent opens its own, unshown wherever the run is.
        let lane = Lane::at(&start.run);
        let grant = lane.grant(&start.run, &grant);
        let session = match (&lane, off_screen) {
            (Lane::Step(_), _) => {
                let agent = lane.agent(&start.run);
                agent_gone = crate::task::facts::lane_spec(&agent, cx).is_err();
                super::open_step_session(self, dir, &agent, &grant, cx).ok()
            }
            // Nothing the person is looking at moves: a tool's task is on the
            // Tasks page and its session in the rail, and the caret stays
            // where it was.
            (Lane::Run, true) => {
                let spec = crate::task::facts::spec_for(start.run.setup.agent.as_deref(), cx);
                agent_gone = spec.is_none();
                spec.and_then(|spec| {
                    self.open_off_screen_granted(dir, spec, Vec::new(), &grant, cx)
                })
            }
            (Lane::Run, false) => {
                let project = crate::projects::of(&dir, cx);
                let (idx, fx) = self
                    .window
                    .workspace
                    .keep_project(dir.clone(), project.as_ref());
                self.carry_workspace(fx, window, cx);
                // In the run's folder, which may be a worktree of the project.
                let agent = start.run.setup.agent.clone().map(SharedString::from);
                idx.ok()
                    .and_then(|idx| self.new_session_in_folder(idx, dir, agent, window, cx))
                    .and_then(|uid| Some((uid, self.chat.read(cx).session_entity(uid)?)))
            }
        };
        let Some((uid, session)) = session else {
            let why = SESSION_NOT_STARTED.to_string();
            return refused(why, Unstarted::NoSession { agent_gone }, window, cx);
        };
        // Granted again for a session shown at once, which no grant reached
        // before it started; one that had it already is told nothing new.
        crate::control::grant(uid, &grant, cx);
        // Deferred: the run's carrier reaches into the session and the global
        // the shell is reading from while this runs.
        let handle = window.window_handle();
        cx.defer(move |cx| crate::task::start(uid, &session, handle, id, start, cx));
        Ok(())
    }

    /// Run the check command of the project selected as a task of its own,
    /// once its place is free; or say why there is none to run.
    pub fn run_check(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (target, fx) = self.window.workspace.check_target();
        self.carry_workspace(fx, window, cx);
        let Ok((root, check)) = target else {
            return;
        };
        let setup = Setup {
            repo: root.clone(),
            dir: root,
            branch: None,
            agent: None,
            check: Some(check.clone()),
            permissions: None,
            plan: None,
            mode: None,
            forge: None,
            into: None,
        };
        let id = onehand_core::task::new_id();
        crate::task::submit(Task::check(id, check, setup), window.window_handle(), cx);
    }
}

/// What a start asks for beside its workflow, as its preflight judges it:
/// all none for a run started from the launcher.
#[derive(Default)]
pub(crate) struct Asked<'a> {
    /// The agent it names; none for the first configured.
    pub(crate) agent: Option<&'a str>,
    /// What its new branch starts from; none for what the project says.
    pub(crate) base: Option<StartFrom>,
    /// The agent's own mode it names.
    pub(crate) mode: Option<&'a str>,
    /// The level it starts at.
    pub(crate) permissions: Option<onehand_core::chat::Permissions>,
    /// The most its board lets it do, for a board's task.
    pub(crate) ceiling: Option<onehand_core::chat::Permissions>,
}

/// What the tasks' drive is told of a task that did not start.
enum Unstarted {
    /// It was refused before a session was asked for.
    Refused(String, Failure),
    /// Its session did not start, its agent gone from Settings or not.
    NoSession { agent_gone: bool },
}

/// The agent a new session takes: the first configured.
pub(crate) fn first_agent(cx: &gpui::App) -> Option<String> {
    Shared::global(cx)
        .settings
        .agents
        .first()
        .map(|spec| spec.name.clone())
}

/// The workflow the launcher has picked, or why it cannot run.
fn launcher_workflow(launcher: &WorkflowLauncher, cx: &gpui::App) -> Result<Template, String> {
    let entries = crate::workflow::templates(cx);
    match entries.get(launcher.template) {
        Some(entry) => entry
            .template
            .clone()
            .map_err(|why| format!("{} cannot be read: {why}", entry.name())),
        None => Err("pick a workflow".to_string()),
    }
}

/// The brief the launcher's fields say, as typed so far.
pub(crate) fn brief(
    title: &onehand_ui::TextBox,
    body: &onehand_ui::TextArea,
    instructions: &onehand_ui::TextArea,
    cx: &gpui::App,
) -> Brief {
    let instructions = instructions.value(cx).trim().to_string();
    Brief {
        title: title.value(cx).trim().to_string(),
        body: body.value(cx).trim().to_string(),
        instructions: (!instructions.is_empty()).then_some(instructions),
        closes: None,
    }
}

#[cfg(test)]
mod tests;
