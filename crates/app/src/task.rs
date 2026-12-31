//! Tasks, as the app carries them: the tasks' drive, which keeps every task
//! and decides where each works, and the runs under way, each its own drive.
//!
//! Everything a task or a run decides is `onehand_core`'s
//! ([`TasksDrive`], `RunDrive`); what is here is what needs a session, a
//! timer, a window or the disk.
//!
//! The one [`Tasks`] global carries the tasks' drive (every task, the queue,
//! the window each queued task was asked from) and holds the runs under way
//! by task id, each with its session's uid when it has one. Every start asks
//! the drive for its place, given a window handle to speak in so nothing that
//! starts a task need be inside a window: a new task is kept and then asks
//! (the launcher, *Run check*), one a schedule or a tool starts off screen
//! asks once kept, and Retry and Resume ask for an existing one. Every Stop
//! goes through one door, whatever the task does: a queued start is called
//! off, a live run stopped, a running check's command called off. The
//! history cap runs once the tasks are read at boot and whenever a task lets
//! go of its place, is dismissed or is called off; its files go through the
//! one writer and its marks are dropped off the UI thread.
//!
//! A check is a run of a template named *Check*, made on the spot and never
//! saved or validated, with one command step and no `on_fail`, driven like
//! every run but with no session: it arms no timeout, and says *Check passed
//! in <project>* or *Check failed in <project>* where it was asked (nothing
//! when stopped).

use gpui::{AnyWindowHandle, App, BorrowAppContext as _, Global, SharedString, Window};
use onehand_core::task::tasks::link::Seen;
use onehand_core::task::tasks::{Begin, Effect, Retry, Start, TasksDrive};
use onehand_core::task::work::UnderReview;
use onehand_core::task::{Task, Working, files};
use onehand_core::workflow::{Run, Template};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(crate) mod approval;
mod carrier;
pub(crate) mod facts;
mod listing;
mod place;
pub(crate) use carrier::{board_cap, board_policy_changed, give_place, start, stop, verdict};

/// Session `uid`, just restarted, held under its board's policy again when
/// it is a lane of a task a board holds.
pub(crate) fn cap_restarted(
    uid: u64,
    session: &gpui::Entity<crate::chat::session::ChatSession>,
    cx: &mut App,
) {
    if let Some(task) = cx.try_global::<Tasks>().and_then(|t| t.task_on(uid)) {
        carrier::cap_lane(&task, session, cx);
    }
}
pub(crate) use listing::*;
pub(crate) use onehand_core::task::tasks::Placed;
pub(crate) use place::{not_started, start_off_screen, submit};

/// Every task in this process and what each is doing.
pub(crate) struct Tasks {
    /// Every task kept, the queue, and what ended runs still hold. Empty
    /// until the boot read lands.
    drive: TasksDrive<AnyWindowHandle>,
    /// Runs under way, by their task's id; a check's has no session.
    live: HashMap<String, carrier::Driven>,
    /// What watches each run that ended while its session's turn still goes.
    draining: HashMap<String, place::Drain>,
    /// Whoever asked to be told where a task's request landed.
    told: HashMap<String, futures::channel::oneshot::Sender<Placed>>,
    /// How many commands, a check's or a step's, have not exited yet.
    commands: Arc<AtomicUsize>,
    writer: files::Writer,
}

/// A command counted as running until this drops, which its background work
/// does the moment the command has exited.
pub(super) struct Running(Arc<AtomicUsize>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Default for Tasks {
    fn default() -> Self {
        Self::in_dir(files::dir())
    }
}

impl Tasks {
    /// No task yet, with their files kept in `dir`.
    pub(crate) fn in_dir(dir: PathBuf) -> Self {
        Self {
            drive: TasksDrive::default(),
            live: HashMap::new(),
            draining: HashMap::new(),
            told: HashMap::new(),
            commands: Arc::default(),
            writer: files::Writer::spawn(dir),
        }
    }
}

impl Global for Tasks {}

impl Tasks {
    fn tasks(&self) -> &[Task] {
        self.drive.tasks()
    }

    pub(crate) fn task(&self, id: &str) -> Option<&Task> {
        self.drive.task(id)
    }

    /// Count a command as running until the guard drops.
    pub(super) fn command_started(&self) -> Running {
        self.commands.fetch_add(1, Ordering::SeqCst);
        Running(self.commands.clone())
    }

    /// Stop was pressed on task `id` and it has not given its place up
    /// yet: its step's command, or its check, is still being stopped.
    fn stopping(&self, id: &str) -> bool {
        self.live.get(id).is_some_and(|d| d.stopping())
    }

    /// Whether task `id` is running or waiting for its place.
    fn busy(&self, id: &str) -> bool {
        self.drive.busy(id)
    }

    /// The carrier running task `id`'s run, if one is.
    fn driven(&self, id: &str) -> Option<&carrier::Driven> {
        self.live.get(id)
    }

    /// The task whose run is driven on session `uid`, any lane's, if one is.
    fn task_on(&self, uid: u64) -> Option<String> {
        self.live
            .iter()
            .find(|(_, d)| d.on(uid))
            .map(|(id, _)| id.clone())
    }

    /// What task `id` is doing, if anything: its place's word, and a run
    /// under way waiting on a person, its drive's.
    fn working(&self, id: &str) -> Option<Working> {
        self.seen().working(id)
    }

    /// Whether task `id` holds a place on `board`'s team, the board holding it.
    fn holds_team(&self, id: &str, board: Option<&onehand_core::board::Board>) -> bool {
        self.seen().holds_team(id, board)
    }

    /// When task `id`'s extend asked for a place, while it waits for one.
    fn return_asked(&self, id: &str) -> Option<u64> {
        self.live.get(id)?.drive().queued_return_at()
    }

    /// Every task and the runs under way, to read.
    fn seen(&self) -> Seen<'_, AnyWindowHandle> {
        Seen::new(&self.drive, self.live.values().map(carrier::Driven::drive))
    }
}

/// Keep `task` holding its place, as one at work does, from `window`: what
/// its start would ask is left undone. For a test that needs a task at work.
#[cfg(test)]
pub(crate) fn hold_place(task: Task, window: AnyWindowHandle, cx: &mut App) {
    let id = task.id().to_string();
    keep(task, cx);
    occupy(&id, window, cx);
}

/// Put kept task `id` at work holding its place, from `window`, as
/// [`hold_place`] does.
#[cfg(test)]
pub(crate) fn occupy(id: &str, window: AnyWindowHandle, cx: &mut App) {
    let id = id.to_string();
    let place = task(&id, cx).unwrap().setup().dir.clone();
    cx.update_global::<Tasks, _>(|t, _| {
        let _ = t.drive.request(&id, window);
        let _ = t
            .drive
            .handle(onehand_core::task::tasks::Input::PlaceFound {
                task: id.clone(),
                place,
                window,
                window_open: true,
            });
    });
}

/// Keep `task` as one read at boot is kept, doing nothing. For a test that
/// needs a task that ran.
#[cfg(test)]
pub(crate) fn keep(task: Task, cx: &mut App) {
    cx.update_global::<Tasks, _>(|t, _| {
        let _ = t.drive.add(task);
    });
}

/// Give task `id` a new run `run`, as a Retry does, without carrying out
/// what the drive asks next.
#[cfg(test)]
pub(crate) fn retry_quietly(id: &str, run: &str, window: AnyWindowHandle, cx: &mut App) {
    cx.update_global::<Tasks, _>(|t, _| {
        let template = t.drive.task(id).unwrap().runs()[0].template.clone();
        let (made, _) = t
            .drive
            .retry(id, run.to_string(), template, None, None, window);
        assert!(made, "task {id} could not be retried");
    });
}

/// Give the tasks' drive `command`, and carry out what it says.
pub(crate) fn with_drive<R>(
    cx: &mut App,
    command: impl FnOnce(&mut TasksDrive<AnyWindowHandle>) -> (R, Vec<Effect<AnyWindowHandle>>),
) -> Option<R> {
    if !cx.has_global::<Tasks>() {
        return None;
    }
    let (answer, fx) = cx.update_global::<Tasks, _>(|t, _| command(&mut t.drive));
    place::perform(fx, None, cx);
    Some(answer)
}

/// How long quitting waits for the task files still being written.
pub(crate) const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Read every task kept, off the UI thread. Nothing starts by itself: a task
/// that was running or queued when the last process ended reads as
/// interrupted, and waits for a person to resume it.
pub(crate) fn boot(cx: &mut App) {
    cx.default_global::<Tasks>();
    // Before anything here can take an issue: a hold taken since is a
    // start's, its task perhaps not kept when the boot reads the issues.
    let booted = onehand_core::Now::read().secs;
    // The process exits right after its last window closes, and a run's last
    // save still queued would die with it. The wait is in the future, which
    // runs once the windows are gone and their sessions have let go of their
    // runs, so those last writes are already queued ahead of it.
    //
    // A command still running is called off and waited for as well: left
    // alone, it would go on writing to the work after the app is gone, beside
    // whatever task starts there next.
    let writer = cx.global::<Tasks>().writer.clone();
    let commands = cx.global::<Tasks>().commands.clone();
    cx.on_app_quit(move |cx| {
        if let Some(t) = cx.try_global::<Tasks>() {
            let steps = t.live.values().filter_map(|d| d.command.as_ref());
            for cancel in steps {
                cancel.store(true, Ordering::SeqCst);
            }
        }
        let (writer, commands) = (writer.clone(), commands.clone());
        async move {
            let until = std::time::Instant::now() + QUIT_WAIT;
            while commands.load(Ordering::SeqCst) > 0 && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            if commands.load(Ordering::SeqCst) > 0 {
                eprintln!("onehand: a command was still running at quit");
            }
            if !writer.flush(QUIT_WAIT) {
                eprintln!("onehand: a task's last write may not have landed");
            }
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        let found = cx
            .background_executor()
            .spawn(async { files::load_all_blocking(&files::dir()) })
            .await;
        cx.update(|cx| {
            let tasks: Vec<Task> = found
                .into_iter()
                .filter_map(|(path, read)| {
                    read.inspect_err(|why| {
                        eprintln!("onehand: a task in {} was not read: {why}", path.display())
                    })
                    .ok()
                })
                .collect();
            // What the boards hold is not let go of by the cap that runs
            // as the tasks land.
            let held = crate::state::Shared::global(cx).boards.held();
            with_drive(cx, |d| ((), d.loaded(tasks, held)));
            // What the boards hold is said again, now the tasks are in.
            crate::board::tasks_read(cx);
            // A board task cut off by the last exit is not counted, so its
            // team has room again.
            crate::board::pull_all(cx);
            // What a write cut off by the last exit still owes the issues.
            crate::holds::settle(booted, cx);
            // What was delivered is read once the tasks say what they opened.
            crate::pulls::look(cx);
        });
    })
    .detach();
}

/// Keep `task`, new, and write it.
pub(crate) fn add(task: Task, cx: &mut App) {
    with_drive(cx, |d| ((), d.add(task)));
}

/// The last run of task `id`, to drive, while the task may be picked up:
/// not dismissed, and its run not ended on its own outcome.
pub(crate) fn resumable_run(id: &str, cx: &App) -> Option<Run> {
    cx.try_global::<Tasks>()?.drive.resumable_run(id)
}

/// A person let interrupted task `id` go: it is kept as history and never
/// offered again.
pub(crate) fn dismiss(id: &str, window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    with_drive(cx, |d| ((), d.dismiss(id, handle)));
}

/// Where the run on session `uid` stands, as its strip draws it.
pub(crate) struct Shown {
    pub(crate) task: SharedString,
    pub(crate) name: SharedString,
    pub(crate) steps: Vec<SharedString>,
    pub(crate) at: usize,
    /// What it waits on *Continue* or *Revise…* for.
    pub(crate) review: Option<UnderReview>,
    /// It ran out of time here, and waits on *Extend* or *Stop*.
    pub(crate) out_of_time: Option<onehand_core::workflow::ApprovalAt>,
    /// Stop was pressed and its step's command is still being stopped.
    pub(crate) stopping: bool,
}

/// What task `id`'s run, under way, waits for approval on now.
pub(crate) fn review_of(id: &str, cx: &App) -> Option<UnderReview> {
    UnderReview::of(cx.try_global::<Tasks>()?.driven(id)?.run())
}

/// Extend the run that ran out of time at what `approval` names. A board's
/// task asks its team for a place first, given at once when there is one;
/// any other goes on at once. One naming an issue takes it for the run it
/// continues first: refused, nothing is extended and why is said in a
/// window holding its project.
pub(crate) fn extend(approval: onehand_core::task::Approval, cx: &mut App) {
    let task = task(&approval.task, cx);
    let issue = task.as_ref().and_then(Task::issue);
    let by = onehand_core::issues::link::take_for(&approval.task, &approval.at.run);
    let repo = task.map(|t| t.setup().repo.clone());
    crate::holds::then(
        issue,
        by,
        move |taken, cx| match taken {
            Ok(()) => extend_held(approval, cx),
            Err(why) => {
                let at = repo
                    .and_then(|repo| crate::windows::holding_root(&repo, cx).into_iter().next());
                if let Some((window, _)) = at {
                    crate::holds::refused(window, why, cx);
                }
            }
        },
        cx,
    );
}

/// How an answer putting task `id` back to work goes: at once, or once its
/// board's team has a place for it.
fn return_way_of(id: &str, cx: &App) -> onehand_core::board::ReturnWay {
    let boards = &crate::state::Shared::global(cx).boards;
    task(id, cx).map_or(onehand_core::board::ReturnWay::Now, |task| {
        let board =
            (task.board_issue()).and_then(|(project, _)| Some((project, boards.board(project)?)));
        let on_board = board.is_some_and(|(_, board)| board.holds(task.id()));
        let holds = (cx.try_global::<Tasks>())
            .is_some_and(|t| t.holds_team(id, board.map(|(_, board)| board)));
        // A place is free when fewer than the team hold one and no return
        // waits for it first.
        let room = board.is_some_and(|(project, board)| {
            let taken = board_running(project, cx) + board_returns_waiting(project, cx).len();
            taken < usize::from(board.team)
        });
        onehand_core::board::return_way(&task, on_board, holds, room)
    })
}

/// Whether task `id`'s Extend or Continue waits for a team place.
pub(crate) fn waits_for_place(id: &str, cx: &App) -> bool {
    cx.try_global::<Tasks>()
        .is_some_and(|t| t.return_asked(id).is_some())
}

/// [`extend`], its issue, if it names one, held for the run it continues.
fn extend_held(approval: onehand_core::task::Approval, cx: &mut App) {
    use onehand_core::board::ReturnWay;
    match return_way_of(&approval.task, cx) {
        ReturnWay::WaitForPlace(project) => {
            carrier::queue_extend(approval, cx);
            crate::board::look(&project, cx);
        }
        ReturnWay::Now => carrier::extend(approval, cx),
    }
}

/// *Continue* on what `approval` names. A board's task gave its team place
/// up while it waited: it takes a free one at once, or waits for one; any
/// other goes on at once.
pub(crate) fn approve(approval: onehand_core::task::Approval, cx: &mut App) {
    use onehand_core::board::ReturnWay;
    match return_way_of(&approval.task, cx) {
        ReturnWay::WaitForPlace(project) => {
            carrier::queue_approve(approval, cx);
            crate::board::look(&project, cx);
        }
        ReturnWay::Now => carrier::approve(approval, cx),
    }
}

/// Revise task `approval.task`'s run with `note`; a board task waits for a
/// team place first, as Continue does.
pub(crate) fn revise(approval: onehand_core::task::Approval, note: String, cx: &mut App) {
    use onehand_core::board::ReturnWay;
    match return_way_of(&approval.task, cx) {
        ReturnWay::WaitForPlace(project) => {
            carrier::queue_revise(approval, note, cx);
            crate::board::look(&project, cx);
        }
        ReturnWay::Now => carrier::revise(approval, note, cx),
    }
}

/// Extend task `id`'s run, which ran out of time, where it waits now.
pub(crate) fn extend_task(id: &str, cx: &mut App) {
    let at = cx
        .try_global::<Tasks>()
        .and_then(|t| t.driven(id))
        .and_then(|driven| driven.run().out_of_time_at());
    if let Some(at) = at {
        extend(
            onehand_core::task::Approval {
                task: id.to_string(),
                at,
            },
            cx,
        );
    }
}

/// Why a session a run works in is left as it is.
pub(crate) const RUN_WORKS: &str = "A run works in this session: stop it first";

/// Whether a run works in session `uid` as its current lane's: leaving its
/// conversation there would end the run as if its session closed. A step's
/// own session the run has left is not counted.
pub(crate) fn works_in(uid: u64, cx: &App) -> bool {
    cx.try_global::<Tasks>()
        .is_some_and(|t| t.live.values().any(|driven| driven.uid() == Some(uid)))
}

/// Where the run on session `uid` stands, if one drives it.
pub(crate) fn shown(uid: u64, cx: &App) -> Option<Shown> {
    let t = cx.try_global::<Tasks>()?;
    let driven = t.live.get(&t.task_on(uid)?)?;
    let run = driven.run();
    Some(Shown {
        task: driven.task().to_string().into(),
        name: run.template.name.clone().into(),
        // A prompt's one step is the run itself, already named.
        steps: match run.template.is_prompt() {
            true => Vec::new(),
            false => run
                .template
                .steps
                .iter()
                .map(|step| step.label.clone().into())
                .collect(),
        },
        at: run.step,
        // Pressed already, either waits for a team place.
        review: UnderReview::of(run).filter(|_| driven.drive().queued_return_at().is_none()),
        out_of_time: run
            .out_of_time_at()
            .filter(|_| driven.drive().queued_return_at().is_none()),
        stopping: driven.stopping(),
    })
}

/// Whether the run on session `uid` waits on a person: an approval, which
/// the session's own chat cannot tell, its agent's turn being over, or a card.
pub(crate) fn waits_on_person(uid: u64, cx: &App) -> bool {
    let Some(t) = cx.try_global::<Tasks>() else {
        return false;
    };
    t.task_on(uid)
        .and_then(|id| t.driven(&id))
        .is_some_and(|d| d.waits_on_person(uid))
}

/// Whether session `uid` runs a step of a task at work.
pub(crate) fn lane_at_work(uid: u64, cx: &App) -> bool {
    cx.try_global::<Tasks>()
        .is_some_and(|t| t.task_on(uid).is_some_and(|id| t.driven(&id).is_some()))
}

/// What `look` makes of each task, told whether it is working, oldest first.
pub(crate) fn each<R>(cx: &App, look: impl Fn(&Task, bool) -> Option<R>) -> Vec<R> {
    let Some(t) = cx.try_global::<Tasks>() else {
        return Vec::new();
    };
    t.tasks()
        .iter()
        .filter_map(|task| look(task, t.busy(task.id())))
        .collect()
}

/// The work on each issue kept in `file`, from every task that names one of
/// its project's issues, and what its board says of each, the issues as the
/// views last read them: asked while a view draws.
pub(crate) fn work_of_file(
    file: &std::path::Path,
    cx: &App,
) -> onehand_core::issues::work::ByNumber {
    match onehand_issues::kept(file, cx) {
        Some(kept) => work_on(file, kept, cx),
        None => Default::default(),
    }
}

/// [`work_of_file`], on `kept`, the issues of `file` as read now.
pub(crate) fn work_on(
    file: &std::path::Path,
    kept: &onehand_core::issues::Issues,
    cx: &App,
) -> onehand_core::issues::work::ByNumber {
    let Some(t) = cx.try_global::<Tasks>() else {
        return Default::default();
    };
    let mut by = onehand_core::issues::work::of_file(
        file,
        t.tasks().iter(),
        |task| t.working(task.id()),
        |number| kept.get(number)?.current().cloned(),
    );
    // What the card the work in hand waits on is about, or what it waits for
    // while it runs, as its row says, and what is known of its pull request.
    let pulls = &crate::state::Shared::global(cx).pulls;
    for worked in by.values_mut().filter_map(|on| on.in_hand.as_mut()) {
        worked.known = (worked.pull_request.as_ref())
            .and_then(|ask| pulls.known_of(ask))
            .cloned();
        worked.work.card = card_of(&worked.task, cx);
        worked.work.waits_for = (t.task(&worked.task))
            .filter(|task| t.working(task.id()).is_some())
            .and_then(|task| listing::waits_for(t, task));
    }
    for (number, line) in crate::board::lines(file, kept, cx) {
        by.entry(number).or_default().board = Some(line);
    }
    if let Some(id) = crate::board::project_of_file(file, cx) {
        for (number, pull) in pulls.on(&id, kept) {
            by.entry(number).or_default().pull = Some(pull);
        }
    }
    by
}

/// The session task `id`'s run is on, with the window that holds it, if a
/// run is under way on one.
pub(crate) fn session_of(id: &str, cx: &App) -> Option<(u64, AnyWindowHandle)> {
    let driven = cx.try_global::<Tasks>()?.live.get(id)?;
    Some((driven.uid()?, driven.window))
}

/// What a person pressed on task `id` that is still being done, Stop
/// included, so its button waits.
pub(crate) fn pressed(id: &str, cx: &App) -> Option<onehand_core::task::work::Act> {
    let t = cx.try_global::<Tasks>()?;
    t.drive.acting(id).or_else(|| {
        t.stopping(id)
            .then_some(onehand_core::task::work::Act::Stop)
    })
}

/// *Remove worktree…* pressed on task `id` in `window`, or, `confirmed`, the
/// person's yes to it.
pub(crate) fn remove_worktree(id: &str, confirmed: bool, window: AnyWindowHandle, cx: &mut App) {
    with_drive(cx, |d| ((), d.remove_worktree(id, confirmed, window)));
}

/// Task `id` as it is kept.
pub(crate) fn task(id: &str, cx: &App) -> Option<Task> {
    cx.try_global::<Tasks>()?.task(id).cloned()
}

/// `task` as what to do about it is decided from, given what it is doing
/// now: without that, a task at work reads as one cut off.
pub(crate) fn work_now(task: &Task, cx: &App) -> onehand_core::task::work::Work {
    let working = cx.try_global::<Tasks>().and_then(|t| t.working(task.id()));
    let mut work = onehand_core::task::work::Work::of(task, working, None);
    work.timeout_moved = facts::timeout_moved(task, cx);
    work.card = card_of(task.id(), cx);
    work
}

/// The chat of the session task `id`'s run is on, while one is.
pub(crate) fn session_chat<'a>(id: &str, cx: &'a App) -> Option<&'a onehand_core::chat::Chat> {
    let session = cx.try_global::<Tasks>()?.live.get(id)?.session()?;
    Some(session.read(cx).chat())
}

/// What the card task `id`'s run waits on is about, while one waits.
pub(crate) fn card_of(id: &str, cx: &App) -> Option<onehand_core::chat::CardAbout> {
    session_chat(id, cx)?.card_waiting()
}

/// Why Resume cannot carry `task` on now: the first thing the preflight of
/// its last run's own setup finds in the way. Pure, so the buttons that offer
/// Resume ask it as they are drawn and refuse with it.
pub(crate) fn resume_refused(task: &Task, cx: &App) -> Option<String> {
    let template = task.runs().last()?.template.clone();
    let facts = facts::of_task(task, template, cx);
    onehand_core::preflight::refusal(onehand_core::preflight::Kind::Resume, &facts)
}

/// The title of the task holding `place`, unless that task is `except`: a
/// task's own next run never waits behind itself.
pub(crate) fn holder_at(place: &std::path::Path, except: Option<&str>, cx: &App) -> Option<String> {
    let t = cx.try_global::<Tasks>()?;
    let holder = t
        .drive
        .queue()
        .holder_at(place)
        .filter(|holder| Some(*holder) != except)?;
    t.task(holder).map(|task| task.brief().title.clone())
}

/// What onehand is doing to the checkout `folder` may be in, while it is.
pub(crate) fn changing<'a>(folder: &std::path::Path, cx: &'a App) -> Option<&'a str> {
    cx.try_global::<Tasks>()?.drive.changing(folder)
}

/// A person pressed Stop on task `id`, whatever it is doing: a queued one is
/// called off, and a run under way is stopped.
pub(crate) fn stop_task(id: &str, cx: &mut App) {
    if with_drive(cx, |d| d.stop_queued(id)) == Some(false) {
        carrier::stop_task(id, cx);
    }
}

/// Why task `id` can have no next run now, if it cannot.
pub(crate) fn next_run_refused(id: &str, cx: &App) -> Option<String> {
    match cx.try_global::<Tasks>() {
        Some(t) => t.drive.next_run_refused(id),
        None => Some("no tasks are kept yet".to_string()),
    }
}

/// Give task `id` a new run of `template`, from step `from` when that is
/// earlier than where it would start, and ask for its place from `window`.
pub(crate) fn retry(
    id: &str,
    template: Template,
    from: Option<&str>,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let run = onehand_core::task::new_id();
    let (made, from) = (id.to_string(), from.map(str::to_string));
    renew(id, run.clone(), window, cx, move |d| {
        d.retry(&made, run, template, from.as_deref(), None, window)
    });
}

/// *Retry with current text* pressed on task `id` in `window`: a new run
/// from its first step on what its issue reads now, read and admitted for
/// that run in one write off the UI thread, whatever the issue's state; a
/// refusal, of the issue or of the task, is said in `window`.
pub(crate) fn retry_with_text(id: &str, window: AnyWindowHandle, cx: &mut App) {
    let Some(issue) = task(id, cx).and_then(|task| task.issue()) else {
        return;
    };
    if let Some(why) = with_drive(cx, |d| d.ask_next_run(id)).flatten() {
        return crate::holds::refused(window, why, cx);
    }
    let Some((root, file)) = crate::board::local(&issue.project, cx) else {
        return crate::holds::refused(window, "Its project is not kept here".into(), cx);
    };
    let (id, run) = (id.to_string(), onehand_core::task::new_id());
    let by = onehand_core::issues::link::take_for(&id, &run);
    let number = issue.number;
    cx.spawn(async move |cx| {
        let brief = cx
            .background_executor()
            .spawn(async move {
                let forge = crate::board::serving(&root);
                onehand_core::issues::admitted_brief_blocking(Some(file), forge, number, by, false)
            })
            .await;
        cx.update(|cx| match brief {
            Ok(brief) => {
                let made = with_drive(cx, |d| d.retry_with_brief(&id, run, brief, window))
                    .unwrap_or(false);
                if !made {
                    crate::holds::back_to_last_run(&issue, &id, cx);
                }
            }
            Err(why) => crate::holds::refused(window, why, cx),
        });
    })
    .detach();
}

/// A Retry pressed on task `id` in `window`: dealt with at once, or to be
/// asked about first.
pub(crate) fn retry_asked(id: &str, window: AnyWindowHandle, cx: &mut App) -> Retry {
    let run = onehand_core::task::new_id();
    with_drive(cx, |d| d.retry_asked(id, run, window)).unwrap_or(Retry::AtOnce)
}

/// Give task `id` a new run with what Settings say now, as `plan` worked it
/// out, and ask for its place from `window`.
pub(crate) fn retry_with(
    id: &str,
    plan: onehand_core::workflow::WithCurrent,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let run = onehand_core::task::new_id();
    let made = id.to_string();
    renew(id, run.clone(), window, cx, move |d| {
        d.retry_with(&made, run, plan, window)
    });
}

/// Make task `id` its new run `run` with `make`, which answers whether it
/// made one, its issue, if it names one, taken for that run first: refused,
/// nothing is made and why is said in `window`. A task at work is refused by
/// the drive before anything is taken; one refused only after the take
/// holds its issue again for the run it last made.
fn renew(
    id: &str,
    run: String,
    window: AnyWindowHandle,
    cx: &mut App,
    make: impl FnOnce(&mut TasksDrive<AnyWindowHandle>) -> (bool, Vec<Effect<AnyWindowHandle>>)
    + 'static,
) {
    let issue = (task(id, cx).and_then(|task| task.issue())).filter(|_| !is_working(id, cx));
    let by = onehand_core::issues::link::take_for(id, &run);
    let (id, held) = (id.to_string(), issue.clone());
    crate::holds::then(
        issue,
        by,
        move |taken, cx| match taken {
            Ok(()) => {
                let made = with_drive(cx, make).unwrap_or(false);
                if let Some(issue) = held.filter(|_| !made) {
                    crate::holds::back_to_last_run(&issue, &id, cx);
                }
            }
            Err(why) => crate::holds::refused(window, why, cx),
        },
        cx,
    );
}

/// A Resume pressed on task `id` in `window`: refused as its preflight says,
/// or by its issue held by other work, or asking for its place, the issue
/// taken for the run it continues first.
pub(crate) fn resume(id: &str, window: AnyWindowHandle, cx: &mut App) {
    let task = task(id, cx);
    let refused = task.as_ref().and_then(|task| resume_refused(task, cx));
    let id = id.to_string();
    let issue = task
        .as_ref()
        .and_then(Task::issue)
        .filter(|_| refused.is_none());
    let run = task
        .as_ref()
        .and_then(|t| t.runs().last())
        .map(|r| r.id.clone());
    let by = onehand_core::issues::link::take_for(&id, &run.unwrap_or_default());
    crate::holds::then(
        issue,
        by,
        move |taken, cx| {
            let refused = refused.or(taken.err());
            with_drive(cx, |d| ((), d.resume(&id, refused, window)));
        },
        cx,
    );
}

/// Begin task `id`, whose place it now holds, its work's folder being there
/// or not: how it is driven, or why it cannot be.
pub(crate) fn begin(id: &str, folder_there: bool, cx: &mut App) -> Begin {
    match cx.has_global::<Tasks>() {
        true => cx.update_global::<Tasks, _>(|t, _| {
            t.drive.begin(id, folder_there, onehand_core::Now::read())
        }),
        false => Begin::Refused {
            why: "That task has nothing left to run".to_string(),
            kind: onehand_core::workflow::Failure::Other,
        },
    }
}

/// Task `id`'s session did not start, its agent gone from Settings or not.
pub(crate) fn session_not_started(id: String, agent_gone: bool, cx: &mut App) {
    with_drive(cx, |d| {
        (
            (),
            d.session_not_started(&id, agent_gone, onehand_core::Now::read()),
        )
    });
}

/// Run check task `id` from `start`, whose place it now holds: pin the work,
/// run the command, and say in `window` how it went. No session: there is no
/// agent to watch.
pub(crate) fn start_check(id: String, start: Start, window: AnyWindowHandle, cx: &mut App) {
    carrier::start_check(id, start, window, cx);
}

#[cfg(test)]
mod tests;
