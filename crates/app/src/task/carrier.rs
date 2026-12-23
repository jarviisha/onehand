//! The run's carrier: what the run's session says, and what a person
//! presses, goes to its [`RunDrive`], which decides, and what the drive says
//! to do is done here — the marks pinned, the command run, the forge
//! called, the clock armed — and what came of it goes back. What the run asks
//! of its session (a note, its prompt, a cancel) is made by their link, which
//! every call goes through; here only the session's effects are carried.
//!
//! Every rule is the drive's (`onehand_core::task::drive`); nothing here
//! decides what a run does next. A run is found by its task; a check's run
//! has no session at all.
//!
//! A run works in lanes, one session each: every call into the drive goes
//! with the session of the lane it works in now, and what another lane's
//! session says reaches it as that lane's, so the drive alone decides what
//! a lane it is not working in may still do to it.
//!
//! What the session says, as the drive hears it: a turn the run sent ending
//! is read for its facts in the background and reported ended (a review's
//! turn is judged at once on its verdict, its work never read, since a
//! failed read would fail a run its reviewer had judged; a turn whose agent
//! still works on the step is reported once it no longer does); a turn
//! cancelled is a person's Stop; one that failed (an error, a refusal, a
//! limit reached) fails the run in its words; a prompt the run did not send
//! is a take over; the adapter going is the link lost; the session released
//! is closed. *Stop* on the strip cancels the turn first. The forge calls'
//! answers and each look at the status checks, on the clock the drive arms,
//! come back the same way.

use super::Tasks;
use crate::chat::session::{ChatEvent, ChatSession, Owed};
use gpui::{AnyWindowHandle, App, BorrowAppContext as _, Entity, Subscription, Task, WeakEntity};
use onehand_core::Now;
use onehand_core::chat::Chat;
use onehand_core::git::snapshot;
use onehand_core::task::Approval;
use onehand_core::task::drive::link::{self, Joined, Out};
use onehand_core::task::drive::{Aim, Effect, Input, Lane, NotOpened, RunDrive, Signal, Timer};
use onehand_core::task::tasks::{Start, link as tasks_link};
use onehand_core::workflow::{Facts, Mark, Run, Verdict, run_command_blocking};
use onehand_ui::Overlays as _;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

mod forge;

// Where a lane's session is opened: on the run's window's shell, and in a
// test on whatever session that test hands it.
#[cfg(test)]
use crate::task::tests::open_lane as open;
#[cfg(not(test))]
use open_lane as open;

/// A run under way, on a session or, for a check, on none.
pub(super) struct Driven {
    drive: RunDrive,
    /// The session of each lane opened; none for a check.
    sessions: BTreeMap<Lane, Held>,
    /// The sessions of lanes that went and were forgotten, kept on screen
    /// for a person to read why, and closed with the rest when the run's
    /// sessions close.
    forgot: Vec<(u64, WeakEntity<ChatSession>)>,
    /// The window the sessions are in, or the check was asked from.
    pub(super) window: AnyWindowHandle,
    /// Set to call off the step's command, while one is running.
    pub(super) command: Option<Arc<AtomicBool>>,
    /// The clock for the run's timeout, and the one for its next look at its
    /// status checks.
    _timeout: Option<Task<()>>,
    _checks: Option<Task<()>>,
}

/// A lane's session, its uid, and what listens to it for the run.
struct Held {
    uid: u64,
    session: WeakEntity<ChatSession>,
    _subscriptions: Vec<Subscription>,
}

impl Driven {
    /// The run's drive, to read.
    pub(super) fn drive(&self) -> &RunDrive {
        &self.drive
    }

    /// The task the run is of.
    pub(super) fn task(&self) -> &str {
        self.drive.task()
    }

    pub(super) fn run(&self) -> &Run {
        self.drive.run()
    }

    /// The uid of the session of the lane the run works in now.
    pub(super) fn uid(&self) -> Option<u64> {
        self.sessions
            .get(self.drive.current_lane())
            .map(|held| held.uid)
    }

    /// The uids of every session the run opened that is still open, the
    /// forgotten ones' included.
    pub(super) fn uids(&self) -> Vec<u64> {
        let held = self.sessions.values().map(|held| (held.uid, &held.session));
        let forgot = self.forgot.iter().map(|(uid, session)| (*uid, session));
        held.chain(forgot)
            .filter(|(_, session)| session.upgrade().is_some())
            .map(|(uid, _)| uid)
            .collect()
    }

    /// Hold `held` as `lane`'s session; one it replaces that is still alive
    /// is forgotten, not dropped, so closing the run still closes it.
    fn keep_replaced(&mut self, lane: Lane, held: Held) {
        if let Some(old) = self.sessions.insert(lane, held)
            && old.session.upgrade().is_some()
        {
            self.forgot.push((old.uid, old.session));
        }
    }

    /// Whether session `uid` is one of the run's lanes'.
    pub(super) fn on(&self, uid: u64) -> bool {
        self.sessions.values().any(|held| held.uid == uid)
    }

    /// The run waits on a person at session `uid`: an approval, which marks
    /// every lane's session, or a card, which exists only in the current one.
    pub(super) fn waits_on_person(&self, uid: u64) -> bool {
        self.drive.waits_on_person(self.uid() == Some(uid))
    }

    /// Stop was pressed and waits on a command or forge call to land.
    pub(super) fn stopping(&self) -> bool {
        self.drive.stopping()
    }

    /// The session of the lane the run works in now: read through the run,
    /// never through a window's shell, so a row may ask it from inside a
    /// shell's update.
    pub(super) fn session(&self) -> Option<Entity<ChatSession>> {
        self.session_of(self.drive.current_lane())
    }

    fn session_of(&self, lane: &Lane) -> Option<Entity<ChatSession>> {
        self.sessions.get(lane)?.session.upgrade()
    }
}

/// What task `id`'s run hears from `session`, its lane `lane`'s: what moves
/// the run, asked of the link as the lane is current or not.
fn listen(id: &str, lane: &Lane, session: &Entity<ChatSession>, cx: &mut App) -> Vec<Subscription> {
    let (task, at) = (id.to_string(), lane.clone());
    let watch = cx.subscribe(session, move |session, event: &ChatEvent, cx| {
        let input = match event {
            // Which signal moves the run, and which streamed chunk is worth
            // asking it about, is the link's.
            ChatEvent::Session(signal) => {
                let chat = &session.read(cx).chat();
                let input = read(&task, cx, |d| link::said(signal, &at, &d.drive, chat));
                match input.flatten() {
                    Some(input) => input,
                    None => return,
                }
            }
            // A fork asked for, what a host says of its session and news for a
            // person move no run.
            ChatEvent::OpenFile(_)
            | ChatEvent::Fork(_)
            | ChatEvent::HostSession(_)
            | ChatEvent::HostBusy
            | ChatEvent::RestartHost(_)
            | ChatEvent::Look(_)
            | ChatEvent::Unsent(_)
            | ChatEvent::OpenSubagent(_)
            | ChatEvent::SwitchAgent(_) => return,
        };
        feed(&task, input, cx);
    });
    // Fires on every notify the session makes, so it reads before it borrows:
    // only a parked card, or work a turn left running, has anything to learn
    // from one, and only in the lane the run works in.
    let (task, at) = (id.to_string(), lane.clone());
    let answered = cx.observe(session, move |session, cx| {
        let chat = &session.read(cx).chat();
        let input = read(&task, cx, |d| link::notified(&d.drive, &at, chat));
        if let Some(input) = input.flatten() {
            feed(&task, input, cx);
        }
    });
    // The session went with the run still going: its window or the session
    // was closed. What that is to the run is the link's to say.
    let (task, at) = (id.to_string(), lane.clone());
    let release = cx.observe_release(session, move |_, cx| {
        let (task, lane) = (task.clone(), at.clone());
        cx.defer(move |cx| {
            if let Some(input) = read(&task, cx, |d| link::gone(&d.drive, lane)) {
                feed(&task, input, cx);
            }
        });
    });
    vec![watch, answered, release]
}

/// Drive task `task`'s run on session `uid`, from `start`, as the tasks'
/// drive began it.
pub(crate) fn start(
    uid: u64,
    session: &Entity<ChatSession>,
    window: AnyWindowHandle,
    task: String,
    start: Start,
    cx: &mut App,
) {
    let Start { run, first, pinned } = start;
    // Capped before the run takes it up: its first picks meet the board's
    // policy, whatever level the run saved.
    cap_lane(&task, session, cx);
    // The first session is the lane of the step the run starts at.
    let lane = Lane::at(&run);
    let held = Held {
        uid,
        session: session.downgrade(),
        _subscriptions: listen(&task, &lane, session, cx),
    };
    let ((drive, effects, told), owed) = session.update(cx, |session, _| {
        session.lend(|chat, now| {
            let (drive, out) = Joined::start(task.clone(), run, first, pinned, now, Some(chat));
            ((drive, out.run, out.told), out.session)
        })
    });
    let driven = Driven {
        drive,
        sessions: BTreeMap::from([(lane, held)]),
        forgot: Vec::new(),
        window,
        command: None,
        _timeout: None,
        _checks: None,
    };
    cx.default_global::<Tasks>()
        .live
        .insert(task.clone(), driven);
    // Only once the run is listed: what the session says of its first prompt
    // has a run to reach.
    carry_session(session, owed, told, cx);
    perform(&task, effects, cx);
}

/// Carry out what a joined call said of the run's session, and tell
/// whatever watches the session when it was told something.
fn carry_session(session: &Entity<ChatSession>, owed: Owed, told: bool, cx: &mut App) {
    if owed.is_empty() && !told {
        // Nothing to carry out and nothing told.
        return;
    }
    session.update(cx, |session, cx| session.settle(owed, cx));
}

/// Drive check task `task`'s run with no session, from `start`; what it
/// found is said in `window`.
pub(crate) fn start_check(task: String, start: Start, window: AnyWindowHandle, cx: &mut App) {
    let Start {
        run, first, pinned, ..
    } = start;
    let (drive, out) = Joined::start(task.clone(), run, first, pinned, Now::read(), None);
    let effects = out.run;
    let driven = Driven {
        drive,
        sessions: BTreeMap::new(),
        forgot: Vec::new(),
        window,
        command: None,
        _timeout: None,
        _checks: None,
    };
    cx.default_global::<Tasks>()
        .live
        .insert(task.clone(), driven);
    perform(&task, effects, cx);
    // Busy from the press, not from when its first mark lands.
    cx.refresh_windows();
}

/// A person approved what they read, as `approval` names it.
pub(crate) fn approve(approval: Approval, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| run.approve(at, now));
}

/// A person gave the run that ran out of time, at what `approval` names, its
/// timeout again.
pub(crate) fn extend(approval: Approval, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| run.extend(at, now));
}

/// Extend pressed on a board task out of time, as `approval` names it, whose
/// team has no place: it waits for one.
pub(crate) fn queue_extend(approval: Approval, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| {
        run.queue_extend(at, now)
    });
}

/// Continue pressed on a board task at its approval, as `approval` names it,
/// whose team has no place: it waits for one.
pub(crate) fn queue_approve(approval: Approval, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| {
        run.queue_approve(at, now)
    });
}

/// Revise pressed on board task `approval.task` with `note`, its team full:
/// it waits for a place.
pub(crate) fn queue_revise(approval: Approval, note: String, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| {
        run.queue_revise(at, note, now)
    });
}

/// Task `task`'s Extend, Continue or Revise, waiting for a place, was given
/// one: it goes on.
pub(crate) fn give_place(task: &str, cx: &mut App) {
    give(task, cx, |run, now| run.give_place(now));
}

/// A person sent what they read, as `approval` names it, back with `note`.
pub(crate) fn revise(approval: Approval, note: String, cx: &mut App) {
    let at = approval.at;
    give(&approval.task, cx, move |run, now| {
        run.revise(at, note, now)
    });
}

/// A person pressed Stop on the run driven on session `uid`: the turn is
/// cancelled and the run ends.
pub(crate) fn stop(uid: u64, cx: &mut App) {
    if let Some(task) = cx.try_global::<Tasks>().and_then(|t| t.task_on(uid)) {
        stop_task(&task, cx);
    }
}

/// The agent of session `uid` gave `verdict` on the review its run asked of
/// it: what it is told, or why it was refused. Held until the review's turn
/// ends, so nothing is carried out now.
pub(crate) fn verdict(uid: u64, verdict: Verdict, cx: &mut App) -> Result<String, String> {
    const NONE_WAITING: &str = "No review is waiting on this session.";
    let id = (cx.try_global::<Tasks>())
        .and_then(|t| t.task_on(uid))
        .ok_or(NONE_WAITING)?;
    with(&id, cx, |d| {
        let lane = (d.sessions.iter())
            .find(|(_, held)| held.uid == uid)
            .map(|(lane, _)| lane.clone())
            .ok_or(NONE_WAITING)?;
        Joined::new(&mut d.drive, None).verdict(&lane, verdict)
    })
    .unwrap_or(Err(NONE_WAITING.to_string()))
}

/// A person pressed Stop on task `task`'s run, a check's included.
pub(super) fn stop_task(task: &str, cx: &mut App) {
    give(task, cx, |run, now| run.stop(now));
}

/// Read task `id`'s run. Apart from [`with`] because every event the session
/// sends asks, and a mutable borrow would tell every observer of the global
/// that it changed.
pub(super) fn read<R>(id: &str, cx: &App, look: impl FnOnce(&Driven) -> R) -> Option<R> {
    cx.try_global::<Tasks>()?.live.get(id).map(look)
}

pub(super) fn with<R>(id: &str, cx: &mut App, act: impl FnOnce(&mut Driven) -> R) -> Option<R> {
    if !cx.has_global::<Tasks>() {
        return None;
    }
    cx.update_global::<Tasks, _>(|t, _| t.live.get_mut(id).map(act))
}

/// Tell task `id`'s run what happened, with its session as it stands, and do
/// what it says.
pub(super) fn feed(id: &str, input: Input, cx: &mut App) {
    // A person's prompt in another lane is read with that lane's session;
    // another lane's session that went is forgotten, so nothing the run
    // asks before the lane opens again reaches it, and what it says no
    // longer moves the run.
    let (lane, forget) = match input.aim() {
        Aim::Current => (None, None),
        Aim::Speaks(lane) => (Some(lane.clone()), None),
        Aim::Gone(lane) => (None, Some(lane.clone())),
    };
    give_in(id, lane, cx, move |run, now| run.handle(input, now));
    if let Some(lane) = forget {
        forget_lane(id, lane, cx);
    }
}

/// Let task `id`'s lane `lane` drop its session, unless the run works in
/// it now. Deferred: the session's own signal may be what is delivering
/// this, and its subscription must not be dropped inside it.
fn forget_lane(id: &str, lane: Lane, cx: &mut App) {
    let Some(uid) = read(id, cx, |d| d.sessions.get(&lane).map(|held| held.uid)).flatten() else {
        return;
    };
    let task = id.to_string();
    cx.defer(move |cx| {
        let gone = with(&task, cx, |d| {
            let held = d.sessions.get(&lane).map(|held| held.uid);
            let gone = (d.drive.forgets(&lane, held, uid))
                .then(|| d.sessions.remove(&lane))
                .flatten();
            if let Some(held) = &gone {
                d.forgot.push((held.uid, held.session.clone()));
            }
            gone
        });
        drop(gone);
    });
}

/// Give task `id`'s run `command`, joined with its session as it stands, and
/// do what comes back: the session's effects, then the run's.
///
/// The two drives are joined inside the tasks' update, which is where the
/// run's is held; what they said is carried out once that update is over, so
/// nothing the session's carrier does reads the tasks while they are lent.
fn give(id: &str, cx: &mut App, command: impl FnOnce(&mut Joined<'_>, Now) -> Out) {
    give_in(id, None, cx, command)
}

/// [`give`], joined with `lane`'s session, or, `None`, the current lane's.
fn give_in(
    id: &str,
    lane: Option<Lane>,
    cx: &mut App,
    command: impl FnOnce(&mut Joined<'_>, Now) -> Out,
) {
    if !cx.has_global::<Tasks>() {
        return;
    }
    let now = Now::read();
    let given = cx.update_global::<Tasks, _>(|t, cx| {
        let d = t.live.get_mut(id)?;
        let session = match &lane {
            Some(lane) => d.session_of(lane),
            None => d.session(),
        };
        Some(match session {
            Some(session) => {
                let ((effects, told), owed) = session.update(cx, |s, _| {
                    s.lend(|chat, _| {
                        let out = command(&mut Joined::new(&mut d.drive, Some(chat)), now);
                        ((out.run, out.told), out.session)
                    })
                });
                (effects, Some((session, owed, told)))
            }
            None => (command(&mut Joined::new(&mut d.drive, None), now).run, None),
        })
    });
    let Some((effects, session)) = given else {
        return;
    };
    if let Some((session, owed, told)) = session {
        carry_session(&session, owed, told, cx);
    }
    perform(id, effects, cx);
}

/// Do what task `id`'s run said, in order.
fn perform(id: &str, effects: Vec<Effect>, cx: &mut App) {
    for effect in effects {
        let session = read(id, cx, Driven::session).flatten();
        match effect {
            Effect::Pin { dir, refs } => spawn_feed(id, cx, move || {
                Input::Pinned(snapshot::pin_blocking(&dir, &refs))
            }),
            Effect::Measure { dir } => {
                spawn_feed(id, cx, move || Input::Measured(Mark::read_blocking(&dir)))
            }
            Effect::ReadFacts { dir, from } => spawn_feed(id, cx, move || {
                Input::TurnRead(Facts::read_blocking(&dir, &from))
            }),
            Effect::RunCommand {
                dir,
                command,
                limit,
            } => run_command(id, dir, command, limit, cx),
            Effect::CallOffCommand => {
                if let Some(cancel) = read(id, cx, |d| d.command.clone()).flatten() {
                    cancel.store(true, Ordering::SeqCst);
                }
            }
            Effect::Push { commit } => forge::push(id, commit, cx),
            Effect::FindPullRequest => forge::find(id, cx),
            Effect::OpenPullRequest => forge::open(id, cx),
            Effect::ReadLogs { checks } => forge::read_logs(id, checks, cx),
            Effect::MarkReady { number } => forge::mark_ready(id, number, cx),
            Effect::Arm { timer, after } => {
                let task = id.to_string();
                let clock = cx.spawn(async move |cx| {
                    cx.background_executor().timer(after).await;
                    cx.update(|cx| feed(&task, Input::Elapsed(timer), cx));
                });
                // Armed again, the clock before it is dropped.
                with(id, cx, |d| match timer {
                    Timer::Timeout => d._timeout = Some(clock),
                    Timer::Checks => d._checks = Some(clock),
                });
            }
            Effect::Defer(input) => {
                let task = id.to_string();
                cx.defer(move |cx| feed(&task, input, cx));
            }
            Effect::Save => save(id, cx),
            Effect::Signal(Signal::SaveFailed(why)) => {
                if let Some(window) = read(id, cx, |d| d.window) {
                    let note = crate::toast::failed("Saving the task", why);
                    let _ = window.update(cx, |_, window, cx| window.toast(note, cx));
                }
            }
            Effect::Signal(Signal::PinFailed(why)) => {
                eprintln!("onehand: a step's mark was not pinned: {why}")
            }
            Effect::Refresh => cx.refresh_windows(),
            Effect::SessionChanged => {
                if let Some(session) = session {
                    session.update(cx, |_, cx| cx.notify());
                }
            }
            Effect::Finish { .. } => finish(id, session.as_ref(), cx),
            // The lane names its session itself once it is told it is open.
            Effect::OpenSession {
                lane,
                agent,
                name: _,
            } => open_session(id, lane, agent, cx),
            // Who is given room is the tasks' drive's; it may be this run
            // itself, told so once this update is over.
            Effect::AskRoom { key, limit } => {
                super::with_drive(cx, |t| ((), t.ask_room(id, key, limit)));
            }
            Effect::LeaveRoom => {
                super::with_drive(cx, |t| ((), t.leave_room(id)));
            }
            // A board task at rest left a place on its team: the board looks
            // again.
            Effect::Rested => {
                let board = super::task(id, cx)
                    .and_then(|task| task.board_issue().map(|(project, _)| project.clone()));
                if let Some(project) = board {
                    crate::board::look(&project, cx);
                }
            }
        }
    }
}

/// Open the session of task `id`'s lane `lane`, on agent `agent`, in the
/// run's window, given what the lane's session may use of onehand's tools
/// before its agent starts, and tell the run how that went.
fn open_session(id: &str, lane: Lane, agent: String, cx: &mut App) {
    let given = (cx.global::<Tasks>().task(id))
        .map(|task| task.grant().clone())
        .unwrap_or_default();
    let Some((window, dir, grant)) = read(id, cx, |d| {
        let grant = lane.grant(d.run(), &given);
        (d.window, d.run().setup.dir.clone(), grant)
    }) else {
        return;
    };
    let task = id.to_string();
    // Deferred: the shell opening it may be the one whose update fed the run.
    cx.defer(move |cx| {
        // A run that ended meanwhile has nothing to open a session for.
        if read(&task, cx, |_| ()).is_none() {
            return;
        }
        // An agent gone from the list is the configuration's to answer for;
        // anything else that kept it from starting is not.
        let gone = crate::task::facts::lane_spec(&agent, cx).is_err();
        let opened = open(window, dir, &agent, &grant, cx).map_err(|_| match gone {
            true => NotOpened::AgentGone,
            false => NotOpened::Failed,
        });
        let result = opened.map(|(uid, session)| {
            cap_lane(&task, &session, cx);
            let held = Held {
                uid,
                session: session.downgrade(),
                _subscriptions: listen(&task, &lane, &session, cx),
            };
            // A lane that came back before its session was forgotten replaces
            // it; the replaced one stays open, kept with the forgotten.
            with(&task, cx, |d| d.keep_replaced(lane.clone(), held));
        });
        feed(&task, Input::LaneOpened { lane, result }, cx);
    });
}

/// The highest level task `id`'s sessions may run at: its board's policy,
/// while a board holds it; none for any other task.
pub(crate) fn board_cap(id: &str, cx: &App) -> Option<onehand_core::chat::Permissions> {
    let task = cx.try_global::<Tasks>()?.task(id)?;
    let (project, _) = task.board_issue()?;
    let board = crate::state::Shared::global(cx).boards.board(project)?;
    board.holds(id).then(|| board.runs_may())
}

/// Hold `session`, a lane of task `id`, under its board's policy, its
/// questions left for a person; nothing for a task no board holds.
pub(super) fn cap_lane(id: &str, session: &Entity<ChatSession>, cx: &mut App) {
    if let Some(cap) = board_cap(id, cx) {
        session.update(cx, |session, cx| {
            session.drive(cx, |chat, _| ((), chat.set_board(Some(cap), true)))
        });
    }
}

/// The policy of project `project`'s board changed: every open session of
/// the tasks it holds, and the workers they opened, is held under the new
/// one at once.
pub(crate) fn board_policy_changed(project: &onehand_core::project::ProjectId, cx: &mut App) {
    let Some(tasks) = cx.try_global::<Tasks>() else {
        return;
    };
    let lanes: Vec<(String, u64, Entity<ChatSession>)> = (tasks.live.iter())
        .filter(|(id, _)| {
            (tasks.task(id)).is_some_and(|t| t.board_issue().is_some_and(|(p, _)| p == project))
        })
        .flat_map(|(id, driven)| {
            let held = (driven.sessions.values()).map(|held| (held.uid, &held.session));
            let forgot = driven.forgot.iter().map(|(uid, session)| (*uid, session));
            held.chain(forgot)
                .filter_map(|(uid, session)| Some((id.clone(), uid, session.upgrade()?)))
                .collect::<Vec<_>>()
        })
        .collect();
    for (id, uid, session) in lanes {
        cap_lane(&id, &session, cx);
        crate::control::cap_workers(uid, cx);
    }
}

/// Hold `session`, uid `uid`, as task `id`'s lane `lane` again, as a lane
/// that came back before its old session was forgotten does.
#[cfg(test)]
pub(super) fn hold_again(
    id: &str,
    lane: Lane,
    uid: u64,
    session: &Entity<ChatSession>,
    cx: &mut App,
) {
    let held = Held {
        uid,
        session: session.downgrade(),
        _subscriptions: Vec::new(),
    };
    with(id, cx, |d| d.keep_replaced(lane, held));
}

/// Open a lane's session on the shell of `window`, which says why it did
/// not.
#[cfg(not(test))]
fn open_lane(
    window: AnyWindowHandle,
    dir: std::path::PathBuf,
    agent: &str,
    grant: &onehand_core::task::Grant,
    cx: &mut App,
) -> Result<(u64, Entity<ChatSession>), String> {
    crate::windows::with_shell(window, cx, |shell, _, cx| {
        crate::shell::open_step_session(shell, dir, agent, grant, cx)
    })
    .unwrap_or_else(|| Err("its window is closed".to_string()))
}

/// Do `work` off the UI thread, then tell task `id`'s run what came of it.
fn spawn_feed(id: &str, cx: &mut App, work: impl FnOnce() -> Input + Send + 'static) {
    let task = id.to_string();
    cx.spawn(async move |cx| {
        let input = cx.background_executor().spawn(async move { work() }).await;
        cx.update(|cx| feed(&task, input, cx));
    })
    .detach();
}

/// Write the run into its task's file, in order with every other write,
/// and tell the run how the write went.
fn save(id: &str, cx: &mut App) {
    if !cx.has_global::<Tasks>() {
        return;
    }
    let written = cx.update_global::<Tasks, _>(|t, _| {
        let (task, fx) = tasks_link::save_run(&mut t.drive, &mut t.live.get_mut(id)?.drive)?;
        Some((t.writer.save_said(task), fx))
    });
    let Some((written, fx)) = written else {
        return;
    };
    super::place::perform(fx, None, cx);
    let task = id.to_string();
    cx.spawn(async move |cx| {
        let written = written.await;
        cx.update(|cx| feed(&task, Input::Saved(written), cx));
    })
    .detach();
}

/// Run the step's command in the work, then report how it went with the
/// commit it ran on. Its flag calls it off; a quit waits for it.
fn run_command(
    id: &str,
    dir: std::path::PathBuf,
    command: String,
    limit: Option<std::time::Duration>,
    cx: &mut App,
) {
    let cancel = Arc::new(AtomicBool::new(false));
    if with(id, cx, |d| d.command = Some(cancel.clone())).is_none() {
        return;
    }
    let running = cx.global::<Tasks>().command_started();
    let task = id.to_string();
    cx.spawn(async move |cx| {
        let ran = cx
            .background_executor()
            .spawn(async move {
                // On the agent's PATH, shims first: a build the project routes
                // goes to its build host, as the agent's own would.
                let path = onehand_core::host::route::shim::agent_path_blocking(
                    std::env::var_os("PATH").as_deref(),
                )
                .map(|routing| routing.path);
                let ran = run_command_blocking(&dir, &command, limit, path, &cancel);
                drop(running);
                ran
            })
            .await;
        cx.update(|cx| {
            with(&task, cx, |d| d.command = None);
            feed(&task, Input::CommandExited(ran), cx);
        });
    })
    .detach();
}

/// End the run: keep it in its task, and let the tasks' drive decide when
/// its place goes.
///
/// Taken off the list at once, so an event the ending causes finds nothing
/// to end again; dropped only once the event delivering it is over, since
/// dropping the run drops the subscription it came through.
fn finish(id: &str, session: Option<&Entity<ChatSession>>, cx: &mut App) {
    let driven = cx
        .has_global::<Tasks>()
        .then(|| cx.update_global::<Tasks, _>(|t, _| t.live.remove(id)))
        .flatten();
    let Some(driven) = driven else {
        return;
    };
    let fx = cx.update_global::<Tasks, _>(|t, cx| {
        let chat = session.map(|session| session.read(cx).chat() as &Chat);
        tasks_link::finished(
            &mut t.drive,
            &driven.drive,
            chat,
            driven.uids(),
            driven.window,
        )
    });
    cx.defer(move |cx| {
        drop(driven);
        cx.refresh_windows();
    });
    super::place::perform(fx, session, cx);
}
