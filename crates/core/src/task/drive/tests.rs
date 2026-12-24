use super::*;
use crate::acp::{AcpEvent, ConfigChoice, ConfigOption, Mode, ReqTx};
use crate::connector::{Check, CheckState, PrState, PullRequest};
use crate::task::Task;
use crate::workflow::{builtin, Brief, Setup, StepKind, StepSpec, Template};
use crate::workflow::{CommandResult, Facts, Mark, Outcome};
use std::path::PathBuf;

fn brief() -> Brief {
    Brief {
        title: "Fix the thing".into(),
        body: "It is broken.".into(),
        instructions: None,
        closes: None,
    }
}

fn setup(mode: Option<&str>) -> Setup {
    Setup {
        repo: PathBuf::from("/repo"),
        dir: PathBuf::from("/repo"),
        branch: None,
        agent: None,
        check: Some("make check".into()),
        permissions: None,
        plan: None,
        mode: mode.map(str::to_string),
        forge: None,
        into: None,
    }
}

fn checkout() -> Template {
    builtin::all().remove(0)
}

fn mark(head: &str, digest: &str) -> Mark {
    Mark {
        head: head.into(),
        digests: vec![digest.into()],
    }
}

fn facts(head: &str, digest: &str) -> Facts {
    Facts {
        head: head.into(),
        dirty: false,
        commits: 0,
        digest: digest.into(),
    }
}

/// A connected session, and what it sends kept alive.
fn connected() -> (
    Chat,
    tokio::sync::mpsc::UnboundedReceiver<crate::acp::AcpRequest>,
) {
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    (chat, rx)
}

/// A drive and its session, played the way the app plays them.
struct Rig {
    drive: RunDrive,
    chat: Chat,
    /// What the last call asked of the session, beside its picks.
    asked: Vec<Asked>,
    _rx: tokio::sync::mpsc::UnboundedReceiver<crate::acp::AcpRequest>,
    now: crate::Now,
    /// The session of every lane but the run's, once opened.
    others: std::collections::BTreeMap<Lane, (Chat, RxOf)>,
    /// Everything every call answered, in order.
    seen: Vec<Effect>,
    /// Every note said, with the lane whose session it was said in.
    said: Vec<(Lane, String)>,
}

impl Rig {
    fn start(template: Template, mode: Option<&str>, chat: (Chat, RxOf)) -> (Self, Vec<Effect>) {
        let task = Task::new("t1".into(), template, brief(), setup(mode));
        let mut run = task.runs[0].clone();
        let first = run.resume(0);
        Self::start_run(run, first, chat)
    }

    fn start_run(run: Run, first: Action, (chat, rx): (Chat, RxOf)) -> (Self, Vec<Effect>) {
        let now = crate::Now::read();
        let (drive, fx) = RunDrive::start("t1".into(), run, first, 0, now, Some(&chat));
        let mut rig = Self {
            drive,
            chat,
            asked: Vec::new(),
            _rx: rx,
            now,
            others: Default::default(),
            seen: fx.clone(),
            said: Vec::new(),
        };
        // The first session is the first lane's.
        let lane = rig.drive.current_lane().clone();
        if lane != Lane::Run {
            let first = std::mem::take(&mut rig.chat);
            let (_, rx) = connected();
            rig.others
                .insert(lane.clone(), (first, std::mem::replace(&mut rig._rx, rx)));
        }
        rig.play(&lane);
        (rig, fx)
    }

    /// The session of `lane`, when it has one.
    fn chat_of(&self, lane: &Lane) -> Option<&Chat> {
        match lane {
            Lane::Run => Some(&self.chat),
            Lane::Step(_) => self.others.get(lane).map(|(chat, _)| chat),
        }
    }

    fn chat_of_mut(&mut self, lane: &Lane) -> Option<&mut Chat> {
        match lane {
            Lane::Run => Some(&mut self.chat),
            Lane::Step(_) => self.others.get_mut(lane).map(|(chat, _)| chat),
        }
    }

    /// Give the run a call with its current lane's session, as the app
    /// does, and play what it asked of that session there.
    fn call(
        &mut self,
        call: impl FnOnce(&mut RunDrive, Option<&Chat>, Now) -> Vec<Effect>,
    ) -> Vec<Effect> {
        let lane = self.drive.current_lane().clone();
        let chat = match &lane {
            Lane::Run => Some(&self.chat),
            Lane::Step(_) => self.others.get(&lane).map(|(chat, _)| chat),
        };
        let fx = call(&mut self.drive, chat, self.now);
        self.play(&lane);
        self.seen.extend(fx.clone());
        fx
    }

    fn on(&mut self, input: Input) -> Vec<Effect> {
        self.call(|drive, chat, now| drive.handle(input, chat, now))
    }

    fn approve(&mut self, at: ApprovalAt) -> Vec<Effect> {
        self.call(|drive, chat, now| drive.approve(at, chat, now))
    }

    fn stop(&mut self) -> Vec<Effect> {
        self.call(|drive, chat, now| drive.stop(chat, now))
    }

    fn extend(&mut self, at: ApprovalAt) -> Vec<Effect> {
        self.call(|drive, chat, now| drive.extend(at, chat, now))
    }

    fn queue_extend(&mut self, at: ApprovalAt) -> Vec<Effect> {
        self.call(|drive, _, now| drive.queue_return(Return::Extend(at), now))
    }

    fn queue_approve(&mut self, at: ApprovalAt) -> Vec<Effect> {
        self.call(|drive, _, now| drive.queue_return(Return::Approve(at), now))
    }

    /// What the app does to `lane`'s session for what the run asked of it.
    fn play(&mut self, lane: &Lane) {
        let picks = self.drive.take_picks();
        let asked = self.drive.take_asked();
        self.asked = asked.clone();
        for asked in &asked {
            if let Asked::Note(note) = asked {
                self.said.push((lane.clone(), note.clone()));
            }
        }
        let Some(chat) = self.chat_of_mut(lane) else {
            assert!(picks.is_empty(), "picks with no session: {picks:?}");
            return;
        };
        // What the link makes on the session first: the run's mode and picks.
        for pick in picks {
            chat.pick(&pick);
        }
        // Then the rest of what it asked of the session, in order.
        for asked in &asked {
            match asked {
                Asked::Prompt { text, .. } => {
                    assert!(chat.submit(text, &[]), "the session took {text:?}");
                }
                Asked::Cancel => chat.cancel_turn(),
                Asked::StopBackground(id) => chat.stop_background(id),
                Asked::Name(name) => chat.custom_title = Some(name.clone()),
                Asked::Note(_) => {}
            }
        }
    }

    /// The notes the last call said, in order.
    fn notes(&self) -> Vec<&str> {
        self.asked
            .iter()
            .filter_map(|asked| match asked {
                Asked::Note(note) => Some(note.as_str()),
                Asked::Prompt { .. }
                | Asked::Cancel
                | Asked::StopBackground(_)
                | Asked::Name(_) => None,
            })
            .collect()
    }

    /// Whether the last call sent the run's prompt.
    fn submitted(&self) -> bool {
        self.asked.iter().any(|asked| match asked {
            Asked::Prompt { .. } => true,
            Asked::Note(_) | Asked::Cancel | Asked::StopBackground(_) | Asked::Name(_) => false,
        })
    }

    /// The agent answers the turn under way with `text`, in the current
    /// lane's session.
    fn turn_ends(&mut self, text: &str) -> Vec<Effect> {
        let lane = self.drive.current_lane().clone();
        let chat = self.chat_of_mut(&lane).expect("the lane has its session");
        chat.apply(AcpEvent::AgentChunk {
            text: text.into(),
            message: None,
        });
        chat.apply(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        });
        self.on(Input::TurnEnded)
    }
}

type RxOf = tokio::sync::mpsc::UnboundedReceiver<crate::acp::AcpRequest>;

fn has(fx: &[Effect], wanted: impl Fn(&Effect) -> bool) -> bool {
    fx.iter().any(wanted)
}

/// An effect's name, every variant listed so a new one must be named here;
/// a clock and a signal carry their own kind.
fn name(e: &Effect) -> &'static str {
    match e {
        Effect::Pin { .. } => "Pin",
        Effect::Measure { .. } => "Measure",
        Effect::ReadFacts { .. } => "ReadFacts",
        Effect::RunCommand { .. } => "RunCommand",
        Effect::CallOffCommand => "CallOffCommand",
        Effect::Push { .. } => "Push",
        Effect::FindPullRequest => "FindPullRequest",
        Effect::OpenPullRequest => "OpenPullRequest",
        Effect::ReadLogs { .. } => "ReadLogs",
        Effect::MarkReady { .. } => "MarkReady",
        Effect::Arm { timer, .. } => match timer {
            Timer::Timeout => "Arm(Timeout)",
            Timer::Checks => "Arm(Checks)",
        },
        Effect::Defer(_) => "Defer",
        Effect::Save => "Save",
        Effect::Refresh => "Refresh",
        Effect::SessionChanged => "SessionChanged",
        Effect::Signal(signal) => match signal {
            Signal::SaveFailed(_) => "Signal(SaveFailed)",
            Signal::PinFailed(_) => "Signal(PinFailed)",
        },
        Effect::Finish { .. } => "Finish",
        Effect::OpenSession { .. } => "OpenSession",
        Effect::AskRoom { .. } => "AskRoom",
        Effect::LeaveRoom => "LeaveRoom",
        Effect::Rested => "Rested",
    }
}

fn names(fx: &[Effect]) -> Vec<&'static str> {
    fx.iter().map(name).collect()
}

fn finished(fx: &[Effect]) -> Option<&Outcome> {
    fx.iter().find_map(|e| match e {
        Effect::Finish { outcome } => Some(outcome),
        Effect::Pin { .. }
        | Effect::Measure { .. }
        | Effect::ReadFacts { .. }
        | Effect::RunCommand { .. }
        | Effect::CallOffCommand
        | Effect::Push { .. }
        | Effect::FindPullRequest
        | Effect::OpenPullRequest
        | Effect::ReadLogs { .. }
        | Effect::MarkReady { .. }
        | Effect::Arm { .. }
        | Effect::Defer(_)
        | Effect::Save
        | Effect::Refresh
        | Effect::SessionChanged
        | Effect::Signal(_)
        | Effect::OpenSession { .. }
        | Effect::AskRoom { .. }
        | Effect::LeaveRoom
        | Effect::Rested => None,
    })
}

/// Why the run failed, if it finished failed.
fn failed(fx: &[Effect]) -> Option<&str> {
    match finished(fx) {
        Some(Outcome::Failed(why)) => Some(why),
        Some(Outcome::Done | Outcome::Stopped(_) | Outcome::Exhausted { .. }) | None => None,
    }
}

/// A checkout run through its plan, at its approval: started, pinned,
/// measured, its plan prompted and answered, and the next marks landed.
fn at_approval() -> Rig {
    let (mut rig, fx) = Rig::start(checkout(), None, connected());
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    let fx = rig.on(Input::Pinned(Ok("c0".into())));
    assert!(names(&fx).contains(&"Measure"), "{fx:?}");
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted(), "{fx:?}");
    let fx = rig.turn_ends("The plan.");
    assert!(names(&fx).contains(&"ReadFacts"), "{fx:?}");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    let fx = match names(&fx).contains(&"Pin") {
        true => rig.on(Input::Pinned(Ok("c1".into()))),
        false => fx,
    };
    assert!(rig.drive.run().awaiting_approval(), "{fx:?}");
    rig
}

fn approval_at(rig: &Rig) -> ApprovalAt {
    rig.drive.run().approval_at().expect("waits on an approval")
}

#[test]
fn a_pin_holds_what_is_asked_meanwhile_and_an_ending_wins() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    let fx = rig.approve(at);
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    assert!(!rig.submitted(), "the prompt waits on the pin");
    assert!(
        rig.stop().is_empty() && rig.asked.is_empty(),
        "held while the pin lands"
    );
    let fx = rig.on(Input::Pinned(Ok("c2".into())));
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
    assert!(!rig.submitted(), "no prompt to a run said to be over");
}

#[test]
fn a_turn_ending_while_a_pin_is_held_is_not_judged() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    rig.approve(at);
    let fx = rig.on(Input::TurnEnded);
    assert!(!names(&fx).contains(&"ReadFacts"), "{fx:?}");
}

/// A run at its approval waits on a person as one held by a card does,
/// though its agent's turn is over: its session's row says so, as it does
/// for a card.
#[test]
fn an_approval_waits_on_a_person_until_answered() {
    let mut rig = at_approval();
    assert!(rig.drive.waits_on_person(false) && !rig.drive.card());
    let at = approval_at(&rig);
    rig.approve(at);
    assert!(!rig.drive.waits_on_person(true));
}

#[test]
fn an_approval_answers() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    rig.approve(at.clone());
    // A second press of the same approval is judged stale and moves nothing.
    rig.on(Input::Pinned(Ok("c2".into())));
    let fx = rig.approve(at);
    assert!(!names(&fx).contains(&"Pin") && !rig.submitted(), "{fx:?}");
}

fn checking() -> (Rig, Vec<Effect>) {
    let task = Task::check("t1".into(), "make check".into(), setup(None));
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    let (mut rig, fx) = Rig::start_run(run, first, connected());
    let fx = match names(&fx).contains(&"Pin") {
        true => rig.on(Input::Pinned(Ok("c0".into()))),
        false => fx,
    };
    (rig, fx)
}

fn ran(passed: bool) -> CommandResult {
    CommandResult {
        passed,
        exit: Some(if passed { 0 } else { 1 }),
        tail: "ok".into(),
        commit: Some("a".into()),
        digest: Some("d1".into()),
    }
}

#[test]
fn a_stop_while_a_command_runs_waits_for_it() {
    let (mut rig, fx) = checking();
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
    let fx = rig.stop();
    assert!(names(&fx).contains(&"CallOffCommand"));
    assert_eq!(finished(&fx), None, "ended only once the command exits");
    assert!(rig.drive.stopping());
    let fx = rig.on(Input::CommandExited(ran(false)));
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
}

#[test]
fn the_first_stop_reason_is_the_one_kept() {
    let (mut rig, _) = checking();
    rig.stop();
    rig.now += Duration::from_secs(60 * 60 * 24);
    rig.on(Input::Elapsed(Timer::Timeout));
    let fx = rig.on(Input::CommandExited(ran(true)));
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
}

#[test]
fn a_command_that_passes_is_said_and_judged() {
    let (mut rig, _) = checking();
    let fx = rig.on(Input::CommandExited(ran(true)));
    assert!(rig.notes().contains(&"The command passed"));
    assert!(finished(&fx).is_some() || names(&fx).contains(&"Pin"));
}

#[test]
fn the_budget_does_not_run_while_a_person_is_waited_on() {
    let mut rig = at_approval();
    let fired = rig.drive.run().template.timeout_limit().unwrap() * 2;
    rig.now += fired;
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert_eq!(finished(&fx), None, "{fx:?}");
    assert!(names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
}

/// The run's first prompt, sent: the clock runs from here.
fn prompted() -> Rig {
    let (mut rig, _) = Rig::start(checkout(), None, connected());
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted());
    rig
}

#[test]
fn the_clock_runs_out_once_nothing_is_left() {
    let mut rig = prompted();
    rig.now += rig.drive.run().template.timeout_limit().unwrap() + Duration::from_secs(1);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
}

/// A workflow with no limit arms no timer, and a timer that fires anyway
/// ends nothing, however long the run has worked.
#[test]
fn an_unlimited_run_arms_no_timer_and_never_times_out() {
    let mut template = checkout();
    template.timeout = "none".into();
    let (mut rig, fx) = Rig::start(template, None, connected());
    assert!(!names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    rig.now += Duration::from_secs(60 * 60 * 24 * 3);
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert_eq!(finished(&fx), None, "{fx:?}");
}

/// Pinning the mark and measuring the work before the first prompt is
/// onehand's, not the agent's: none of it is counted.
#[test]
fn the_clock_does_not_run_before_the_first_prompt() {
    let (mut rig, _) = Rig::start(checkout(), None, connected());
    rig.now += Duration::from_secs(90);
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.now += Duration::from_secs(90);
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert_eq!(rig.drive.run().spent_secs, 0);
}

/// Continue at an approval hands the work to onehand first: the pin it
/// waits on is not counted, only the agent's turn after it.
#[test]
fn the_clock_stays_still_from_an_approval_to_the_next_prompt() {
    let mut rig = at_approval();
    let before = rig.drive.run().spent_secs;
    let at = approval_at(&rig);
    let fx = rig.approve(at);
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    rig.now += Duration::from_secs(90);
    rig.on(Input::Pinned(Ok("c2".into())));
    assert_eq!(rig.drive.run().spent_secs, before);
}

/// A timer that fires while the clock stands still with almost nothing
/// left looks again a second on, not at once, however long the wait.
#[test]
fn a_timer_on_a_still_clock_looks_again_no_sooner_than_a_second() {
    let mut rig = prompted();
    let limit = rig.drive.run().template.timeout_limit().unwrap();
    rig.now += limit - Duration::from_millis(5);
    rig.turn_ends("The plan.");
    rig.now += Duration::from_secs(60);
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    let after = fx.iter().find_map(|e| match e {
        Effect::Arm {
            timer: Timer::Timeout,
            after,
        } => Some(*after),
        _ => None,
    });
    assert_eq!(finished(&fx), None, "{fx:?}");
    assert!(after.is_some_and(|a| a >= Duration::from_secs(1)), "{fx:?}");
}

/// A command step's command carries the step's own limit: fifteen
/// minutes when it names none.
#[test]
fn a_command_carries_its_step_s_limit() {
    let (_, fx) = checking();
    let limit = fx.iter().find_map(|e| match e {
        Effect::RunCommand { limit, .. } => Some(*limit),
        _ => None,
    });
    assert_eq!(limit, Some(Some(Duration::from_secs(15 * 60))), "{fx:?}");
}

/// A command step is bounded by its own limit; the run's clock stands
/// still while it runs.
#[test]
fn a_command_does_not_spend_the_clock() {
    let (mut rig, fx) = checking();
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
    rig.now += Duration::from_secs(600);
    rig.on(Input::CommandExited(ran(true)));
    assert_eq!(rig.drive.run().spent_secs, 0);
}

/// A run come back with more spent than its limit runs out at once, from
/// its first prompt.
#[test]
fn a_run_resumed_over_its_limit_runs_out_at_once() {
    let mut run = prompted().drive.run().clone();
    run.spent_secs = run.template.timeout_limit().unwrap().as_secs() + 1;
    let first = run.resume(0);
    let (mut rig, fx) = Rig::start_run(run, first, connected());
    assert!(names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
    let fx = match names(&fx).contains(&"Pin") {
        true => rig.on(Input::Pinned(Ok("c0".into()))),
        false => fx,
    };
    let _ = fx;
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
}

#[test]
fn a_finished_drive_ignores_everything() {
    let (mut rig, _) = checking();
    rig.stop();
    rig.on(Input::CommandExited(ran(true)));
    assert!(rig.stop().is_empty() && rig.asked.is_empty());
    for input in [
        Input::TurnEnded,
        Input::Elapsed(Timer::Timeout),
        Input::Appended,
    ] {
        assert!(rig.on(input).is_empty() && rig.asked.is_empty());
    }
}

#[test]
fn a_gone_session_only_lets_the_run_end() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    let now = rig.now;
    // The session went while the next step's mark was pinned.
    let fx = rig.drive.approve(at, None, now);
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    let fx = rig.drive.handle(Input::Pinned(Ok("c2".into())), None, now);
    assert!(fx.is_empty(), "nothing to prompt: {fx:?}");
    let fx = rig.drive.stop(None, now);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
    assert!(rig.drive.take_asked().is_empty(), "nowhere to say it");
}

#[test]
fn the_step_is_announced_once_per_step() {
    let (mut rig, _) = Rig::start(checkout(), None, connected());
    let steps = |rig: &Rig| {
        rig.notes()
            .iter()
            .filter(|n| n.starts_with("Step "))
            .count()
    };
    rig.on(Input::Pinned(Ok("c0".into())));
    let a = steps(&rig);
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert_eq!(a + steps(&rig), 1);
}

#[test]
fn spent_time_is_folded_into_what_is_saved() {
    let mut rig = prompted();
    rig.now += Duration::from_secs(90);
    let fx = rig.turn_ends("The plan.");
    assert!(names(&fx).contains(&"ReadFacts"), "{fx:?}");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    rig.now += Duration::from_secs(30);
    let fx = rig.on(Input::Pinned(Ok("c1".into())));
    assert!(names(&fx).contains(&"Save"), "{fx:?}");
    assert_eq!(
        rig.drive.run().spent_secs,
        90,
        "the pin after the turn is not counted"
    );
}

// ── Sending, coming up, settings ─────────────────────────────────────────

#[test]
fn a_prompt_waits_for_the_agent_to_come_up() {
    let (mut rig, _) = Rig::start(checkout(), None, (Chat::default(), connected().1));
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(!rig.submitted(), "not up yet");
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    rig._rx = rx;
    rig.chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    let fx = rig.on(Input::Appended);
    assert!(rig.submitted(), "{fx:?}");
}

#[test]
fn a_prompt_of_a_persons_own_is_a_take_over() {
    let mut rig = at_approval();
    assert!(rig.chat.submit("my own words", &[]));
    let fx = rig.on(Input::Appended);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::TakenOver)));
}

fn with_modes(ids: &[&str]) -> (Chat, RxOf) {
    let (mut chat, rx) = connected();
    chat.apply(AcpEvent::Modes {
        current: ids.first().map(|id| id.to_string()),
        available: ids
            .iter()
            .map(|id| Mode {
                id: id.to_string(),
                name: id.to_string(),
            })
            .collect(),
    });
    (chat, rx)
}

#[test]
fn a_mode_the_agent_does_not_offer_fails_the_run_on_its_mode() {
    let (mut rig, _) = Rig::start(checkout(), Some("code"), with_modes(&["default"]));
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(failed(&fx).is_some(), "{fx:?}");
    assert!(!rig.submitted());
}

#[test]
fn the_runs_mode_is_set_before_its_first_prompt() {
    let (mut rig, _) = Rig::start(
        checkout(),
        Some("architect"),
        with_modes(&["default", "architect"]),
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(rig.notes().contains(&"Mode architect set"), "{fx:?}");
    assert!(!rig.submitted(), "the prompt waits for the mode's answer");
    rig.chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "architect".into(),
    });
    let fx = rig.on(Input::Appended);
    assert_eq!(fx, vec![Effect::Defer(Input::PicksAnswered)]);
    let fx = rig.on(Input::PicksAnswered);
    assert!(rig.submitted(), "{fx:?}");
    assert!(fx.contains(&Effect::Save), "its going to work is written");
}

/// A run resumed into a wait (here its approval) sends no prompt, yet its
/// session is put in the run's mode at once, not at its next prompt: a
/// person working there meanwhile meets the mode the run works in.
#[test]
fn a_run_resumed_into_a_wait_sets_its_mode_at_once() {
    let mut run = at_approval().drive.run().clone();
    run.setup.mode = Some("code".into());
    let first = run.resume(0);
    let (rig, _) = Rig::start_run(run, first, with_modes(&["default", "code"]));
    assert!(rig.drive.run().awaiting_approval());
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(rig.notes().contains(&"Mode code set"));
    assert!(!rig.submitted(), "no prompt for a wait");
}

/// The mode answered at the wait, Continue's next prompt goes, not held for
/// an answer already given.
#[test]
fn a_run_resumed_into_a_wait_prompts_after_continue_once_its_mode_is_answered() {
    let mut run = at_approval().drive.run().clone();
    run.setup.mode = Some("code".into());
    let first = run.resume(0);
    let (mut rig, fx) = Rig::start_run(run, first, with_modes(&["default", "code"]));
    if names(&fx).contains(&"Pin") {
        rig.on(Input::Pinned(Ok("c1".into())));
    }
    rig.chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "code".into(),
    });
    assert!(rig.drive.heeds_appended(&rig.chat));
    let fx = rig.on(Input::Appended);
    assert_eq!(fx, vec![Effect::Defer(Input::PicksAnswered)]);
    rig.on(Input::PicksAnswered);
    let at = approval_at(&rig);
    let fx = rig.approve(at);
    let fx = rig.until(fx, |rig, _| rig.submitted());
    assert!(rig.submitted(), "{fx:?}");
}

/// The mode refused at the wait fails the run on its mode at once.
#[test]
fn a_run_resumed_into_a_wait_fails_on_its_mode_refused() {
    let mut run = at_approval().drive.run().clone();
    run.setup.mode = Some("code".into());
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, with_modes(&["default", "code"]));
    rig.chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "no".into(),
    });
    let fx = rig.on(Input::PickRefused("no".into()));
    assert!(
        failed(&fx).is_some_and(|why| why.contains("code")),
        "{fx:?}"
    );
}

/// One whose session's modes are not known yet sets it once they are.
#[test]
fn a_run_resumed_before_its_modes_are_known_sets_its_mode_once_they_are() {
    let mut run = at_approval().drive.run().clone();
    run.setup.mode = Some("code".into());
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, connected());
    assert!(!rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    rig.chat.apply(AcpEvent::Modes {
        current: Some("default".into()),
        available: ["default", "code"]
            .iter()
            .map(|id| Mode {
                id: id.to_string(),
                name: id.to_string(),
            })
            .collect(),
    });
    assert!(rig.drive.heeds_notified(&rig.chat));
    rig.on(Input::Notified);
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(rig.drive.run().awaiting_approval(), "still waits");
}

fn wanting_model() -> Template {
    let mut t = checkout();
    match &mut t.steps[0].kind {
        StepKind::Agent { options, .. } => options.insert("model".into(), "strong".into()),
        other @ (StepKind::Review { .. }
        | StepKind::Command { .. }
        | StepKind::Approval { .. }
        | StepKind::Push
        | StepKind::PullRequest
        | StepKind::StatusChecks { .. }) => {
            panic!("the first step of checkout() is an agent step: {other:?}")
        }
    };
    t
}

fn with_models() -> (Chat, RxOf) {
    let (mut chat, rx) = connected();
    let choice = |value: &str| ConfigChoice {
        value: value.into(),
        name: value.into(),
        description: None,
    };
    chat.apply(AcpEvent::ConfigOptions(vec![ConfigOption {
        id: "model".into(),
        name: "Model".into(),
        category: None,
        current: Some("weak".into()),
        choices: vec![choice("weak"), choice("strong")],
    }]));
    (chat, rx)
}

#[test]
fn picks_go_one_at_a_time_and_the_prompt_waits() {
    let (mut rig, _) = Rig::start(wanting_model(), None, with_models());
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.chat.pick_waiting("model"), "{fx:?}");
    assert!(!rig.submitted());
    rig.chat.apply(AcpEvent::PickConfirmed {
        group: "model".into(),
        value: "strong".into(),
    });
    let fx = rig.on(Input::PicksAnswered);
    assert!(rig.submitted(), "{fx:?}");
    assert!(rig.notes().iter().any(|n| n.starts_with("Settings: ")));
}

#[test]
fn a_refused_pick_fails_the_run_at_the_step() {
    let (mut rig, _) = Rig::start(wanting_model(), None, with_models());
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    rig.chat.apply(AcpEvent::PickRefused {
        group: "model".into(),
        why: "no".into(),
    });
    let fx = rig.on(Input::PickRefused("no".into()));
    assert!(
        failed(&fx).is_some_and(|why| why.contains("strong")),
        "{fx:?}"
    );
}

#[test]
fn a_refusal_of_the_runs_mode_is_not_a_steps() {
    let (mut rig, _) = Rig::start(
        checkout(),
        Some("architect"),
        with_modes(&["default", "architect"]),
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    rig.chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not now".into(),
    });
    let fx = rig.on(Input::PickRefused("not now".into()));
    assert!(failed(&fx).is_some_and(|why| why.contains("mode `architect`")));
}

#[test]
fn a_persons_own_pick_refused_is_not_the_runs() {
    let mut rig = at_approval();
    let fx = rig.on(Input::PickRefused("no".into()));
    assert!(fx.is_empty() && rig.asked.is_empty(), "{fx:?}");
}

#[test]
fn a_prompt_not_taken_fails_the_run() {
    let mut rig = at_approval();
    let fx = rig.on(Input::NotTaken);
    assert!(failed(&fx).is_some());
}

// ── The session's events ─────────────────────────────────────────────────

/// A checkout run with its plan prompt sent, waiting on the turn.
fn in_turn() -> Rig {
    let (mut rig, _) = Rig::start(checkout(), None, connected());
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted());
    rig
}

#[test]
fn a_step_is_judged_once_the_work_its_turn_left_is_done() {
    use crate::acp::{BackgroundReport, Usage};
    let read = |fx: &[Effect]| names(fx).contains(&"ReadFacts");
    let mut rig = in_turn();
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Spawned {
            id: "t1".into(),
            name: "cargo test".into(),
            kind: "shell".into(),
        }));
    let fx = rig.turn_ends("Tests run in the background.");
    assert!(!read(&fx), "the build still runs: {fx:?}");
    assert!(!rig.drive.heeds_notified(&rig.chat), "nothing to learn yet");
    assert!(!read(&rig.on(Input::Notified)));

    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Ended {
            id: "t1".into(),
            end: crate::acp::BackgroundEnd::Completed,
        }));
    assert!(
        !read(&rig.on(Input::Notified)),
        "its answer is still to come"
    );
    rig.chat.apply(AcpEvent::AgentChunk {
        text: "The tests pass.".into(),
        message: None,
    });
    assert!(!read(&rig.on(Input::Notified)));
    rig.chat.apply(AcpEvent::Usage(Usage {
        used: 1,
        size: 10,
        limit: None,
        cycle_end: true,
        marks_cycles: true,
    }));
    assert!(rig.drive.heeds_notified(&rig.chat));
    let fx = rig.on(Input::Notified);
    assert!(read(&fx), "{fx:?}");
    assert!(!rig.drive.heeds_notified(&rig.chat));
}

#[test]
fn work_an_earlier_step_left_running_does_not_hold_this_one() {
    use crate::acp::BackgroundReport;
    let (mut rig, _) = Rig::start(checkout(), None, connected());
    rig.chat.tell_time(crate::Now {
        secs: crate::chat::now_secs(),
        at: Instant::now(),
    });
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Spawned {
            id: "server".into(),
            name: "npm run dev".into(),
            kind: "shell".into(),
        }));
    // The step's prompt goes after the server started.
    std::thread::sleep(std::time::Duration::from_millis(2));
    rig.now = crate::Now::read();
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted());
    let fx = rig.turn_ends("The plan.");
    assert!(names(&fx).contains(&"ReadFacts"), "{fx:?}");
}

#[test]
fn a_cancelled_turn_is_a_persons_stop() {
    let mut rig = in_turn();
    rig.chat.cancel_turn();
    rig.chat.apply(AcpEvent::TurnEnded {
        stop_reason: "cancelled".into(),
    });
    let fx = rig.on(Input::TurnEnded);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
}

#[test]
fn a_failed_turn_fails_the_run_in_its_words() {
    let mut rig = in_turn();
    rig.chat.apply(AcpEvent::Error {
        text: "The turn failed: out of credit".into(),
        detail: None,
    });
    rig.chat.apply(AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    });
    let fx = rig.on(Input::TurnEnded);
    assert!(
        failed(&fx).is_some_and(|why| why.contains("out of credit")),
        "{fx:?}"
    );
}

#[test]
fn a_card_pauses_the_budget() {
    let mut rig = in_turn();
    rig.on(Input::AwaitingUser);
    assert!(
        rig.drive.card() && rig.drive.waits_on_person(true) && !rig.drive.waits_on_person(false)
    );
    rig.now += rig.drive.run().template.timeout_limit().unwrap() * 2;
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert_eq!(finished(&fx), None, "a person is waited on");
}

#[test]
fn an_answered_card_resumes() {
    let mut rig = in_turn();
    rig.on(Input::AwaitingUser);
    assert!(rig.on(Input::Notified).is_empty());
    assert!(!rig.drive.card());
    assert!(rig.on(Input::Notified).is_empty() && rig.asked.is_empty());
}

#[test]
fn a_lost_link_ends_the_run() {
    let mut rig = in_turn();
    let fx = rig.on(Input::Disconnected);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::LinkLost)));
}

#[test]
fn a_closed_session_ends_the_run() {
    let mut rig = in_turn();
    let fx = rig.drive.handle(Input::SessionGone, None, rig.now);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::Closed)));
}

#[test]
fn a_turn_read_judges_the_answer_since_the_prompt() {
    let mut rig = in_turn();
    rig.turn_ends("The plan.");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    assert!(
        rig.drive.run().awaiting_approval() || names(&fx).contains(&"Pin"),
        "{fx:?}"
    );
    assert_eq!(
        rig.drive.run().outputs.get("plan").map(String::as_str),
        Some("The plan.")
    );
}

/// An agent whose step does something once each time it is told to do the step:
/// what a run must not make it do twice.
struct Worker {
    rig: Rig,
    done: usize,
}

impl Worker {
    fn new(rig: Rig) -> Self {
        let mut worker = Self { rig, done: 0 };
        worker.read();
        worker
    }

    /// Do what the prompt it was last sent says: the step's own holds the
    /// brief, and it does the step; any other leaves its work alone.
    fn read(&mut self) {
        let prompts = self.rig.asked.iter().filter_map(|asked| match asked {
            Asked::Prompt { text, .. } => Some(text),
            Asked::Note(_) | Asked::Cancel | Asked::StopBackground(_) | Asked::Name(_) => None,
        });
        self.done += prompts
            .filter(|text| text.contains("It is broken."))
            .count();
    }

    /// End the turn on `events`, and let the run judge it.
    fn turn(&mut self, events: Vec<AcpEvent>) -> Vec<Effect> {
        for event in events {
            self.rig.chat.apply(event);
        }
        self.rig.chat.apply(AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        });
        self.rig.on(Input::TurnEnded);
        let fx = self.rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
        self.read();
        fx
    }
}

fn words(text: &str, phase: Option<crate::acp::Phase>) -> AcpEvent {
    AcpEvent::AgentChunk {
        text: text.into(),
        message: phase.map(|phase| crate::acp::Message {
            id: "m1".into(),
            phase: Some(phase),
        }),
    }
}

fn thinks() -> AcpEvent {
    AcpEvent::ThoughtChunk("hm".into())
}

/// Finishing without an answer is not failing: the agent is asked for the
/// answer in the same session, and its work is done once.
#[test]
fn a_step_without_an_answer_is_asked_for_it_and_never_done_again() {
    let mut worker = Worker::new(in_turn());
    for missed in 1..=2 {
        let fx = worker.turn(vec![words("Let me check.", None), thinks()]);
        assert!(worker.rig.submitted(), "{fx:?}");
        assert_eq!(worker.rig.drive.run().misses, missed);
        assert_eq!(worker.rig.drive.run().step, 0, "it does not move back");
    }
    worker.turn(vec![words("The plan.", None)]);
    let run = worker.rig.drive.run();
    assert_eq!(
        run.outputs.get("plan").map(String::as_str),
        Some("The plan.")
    );
    assert_eq!(run.step, 1, "on to the next step");
    assert_eq!(worker.done, 1);
}

#[test]
fn an_answer_the_agent_worked_on_after_is_taken() {
    let mut worker = Worker::new(in_turn());
    let stated = words("The plan.", Some(crate::acp::Phase::FinalAnswer));
    worker.turn(vec![stated, thinks()]);
    let run = worker.rig.drive.run();
    assert_eq!((run.misses, run.step), (0, 1));
    assert_eq!(worker.done, 1);
}

/// Out of misses, the run says the turns finished and that a retry does the
/// step again; only that retry, which a person asks for, does.
#[test]
fn a_run_out_of_misses_for_want_of_an_answer_says_what_a_retry_does() {
    let mut worker = Worker::new(in_turn());
    let mut fx = Vec::new();
    for _ in 0..=worker.rig.drive.run().template.misses {
        fx = worker.turn(vec![thinks()]);
    }
    fx.extend(worker.rig.on(Input::Pinned(Ok("c1".into()))));
    assert_eq!(
        worker.done, 1,
        "asked for the answer every time, never the step"
    );
    let last = worker.rig.drive.run().clone();
    let outcome = last.outcome.clone().expect("the run is over");
    assert!(
        matches!(
            outcome,
            Outcome::Exhausted {
                unanswered: true,
                ..
            }
        ),
        "{outcome:?}, {fx:?}"
    );
    assert!(outcome.said().contains("a retry does the step again"));

    let mut task = Task::new("t1".into(), last.template.clone(), brief(), setup(None));
    task.runs[0] = last.clone();
    let retry = task
        .retry("2".into(), last.template.clone(), None, None)
        .expect("it can be retried");
    let mut run = retry.clone();
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, connected());
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert_eq!(Worker::new(rig).done, 1, "the retry does the step, once");
}

/// Streamed chunks are most of what a session says: only one that can move
/// the run is worth handing over.
#[test]
fn a_chunk_is_heeded_only_when_it_can_move_the_run() {
    let mut rig = in_turn();
    rig.chat.apply(AcpEvent::AgentChunk {
        text: "thinking".into(),
        message: None,
    });
    assert!(!rig.drive.heeds_appended(&rig.chat), "a reply streaming in");
    let mut taken = at_approval();
    assert!(taken.chat.submit("my own words", &[]));
    assert!(taken.drive.heeds_appended(&taken.chat), "a person's prompt");

    let (mut picking, _) = Rig::start(wanting_model(), None, with_models());
    picking.on(Input::Pinned(Ok("c0".into())));
    picking.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(picking.drive.heeds_appended(&picking.chat), "a pick out");

    let (mut waiting, _) = Rig::start(checkout(), None, (Chat::default(), connected().1));
    waiting.on(Input::Pinned(Ok("c0".into())));
    waiting.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(!waiting.drive.heeds_appended(&waiting.chat), "not up yet");
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    waiting._rx = rx;
    waiting.chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    assert!(
        waiting.drive.heeds_appended(&waiting.chat),
        "the held prompt can go"
    );
}

// ── A drive without a session: a check ───────────────────────────────────

fn check_drive() -> (RunDrive, Vec<Effect>) {
    let task = Task::check("t1".into(), "make check".into(), setup(None));
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    RunDrive::start("t1".into(), run, first, 0, crate::Now::read(), None)
}

#[test]
fn a_check_runs_its_command_and_finishes_without_a_session() {
    let (mut drive, fx) = check_drive();
    let now = crate::Now::read();
    let fx = match names(&fx).contains(&"Pin") {
        true => drive.handle(Input::Pinned(Ok("c0".into())), None, now),
        false => fx,
    };
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
    let fx = drive.handle(Input::CommandExited(ran(true)), None, now);
    let fx = match names(&fx).contains(&"Pin") {
        true => drive.handle(Input::Pinned(Ok("c1".into())), None, now),
        false => fx,
    };
    assert_eq!(finished(&fx), Some(&Outcome::Done), "{fx:?}");
}

#[test]
fn a_check_has_no_timeout() {
    let (_, fx) = check_drive();
    assert!(!names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
}

#[test]
fn a_check_stopped_before_its_command_runs_none() {
    let (mut drive, fx) = check_drive();
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    let now = crate::Now::read();
    assert!(drive.stop(None, now).is_empty());
    let fx = drive.handle(Input::Pinned(Ok("c0".into())), None, now);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
    assert!(!names(&fx).contains(&"RunCommand"));
}

#[test]
fn a_failed_write_is_said_once_until_one_lands() {
    let mut rig = at_approval();
    let failed = |fx: &[Effect]| {
        names(fx)
            .iter()
            .filter(|n| **n == "Signal(SaveFailed)")
            .count()
    };
    assert_eq!(failed(&rig.on(Input::Saved(Err("disk full".into())))), 1);
    assert_eq!(failed(&rig.on(Input::Saved(Err("disk full".into())))), 0);
    assert!(rig.on(Input::Saved(Ok(()))).is_empty() && rig.asked.is_empty());
    assert_eq!(failed(&rig.on(Input::Saved(Err("disk full".into())))), 1);
}

/// A mark that could not be pinned is told, not logged by the drive, and
/// the run goes on to the action it held back.
#[test]
fn a_mark_not_pinned_is_told_and_the_run_goes_on() {
    let (mut rig, fx) = Rig::start(checkout(), None, connected());
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    let fx = rig.on(Input::Pinned(Err("no git".into())));
    assert!(
        fx.contains(&Effect::Signal(Signal::PinFailed("no git".into()))),
        "{fx:?}"
    );
    assert!(names(&fx).contains(&"Measure"), "{fx:?}");
}

/// A run on a branch with a forge: a check that passes on `a`, then the
/// push, the pull request and its status checks.
fn forging() -> Rig {
    let mut template = Template::blank("Forge");
    let step = |id: &str, kind| StepSpec {
        limit: None,
        id: id.into(),
        label: id.into(),
        kind,
    };
    template.steps = vec![
        step(
            "verify",
            StepKind::Command {
                command: Some("make check".into()),
                on_fail: String::new(),
                timeout: None,
            },
        ),
        step("push", StepKind::Push),
        step("pr", StepKind::PullRequest),
        step(
            "checks",
            StepKind::StatusChecks {
                on_fail: String::new(),
                wait: "1h".into(),
            },
        ),
    ];
    let mut setup = setup(None);
    setup.branch = Some("workflow/fix".into());
    setup.forge = Some("github".into());
    let task = Task::new("t1".into(), template, brief(), setup);
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    let (mut rig, fx) = Rig::start_run(run, first, connected());
    let mut fx = fx;
    // Pinned, measured and checked, until the push.
    for _ in 0..8 {
        if names(&fx).contains(&"Push") {
            return rig;
        }
        let next = fx.iter().find_map(|e| match e {
            Effect::Pin { .. } => Some(Input::Pinned(Ok("c".into()))),
            Effect::Measure { .. } => Some(Input::Measured(Ok(mark("a", "d1")))),
            Effect::RunCommand { .. } => Some(Input::CommandExited(ran(true))),
            Effect::ReadFacts { .. }
            | Effect::CallOffCommand
            | Effect::Push { .. }
            | Effect::FindPullRequest
            | Effect::OpenPullRequest
            | Effect::ReadLogs { .. }
            | Effect::MarkReady { .. }
            | Effect::Arm { .. }
            | Effect::Defer(_)
            | Effect::Save
            | Effect::Refresh
            | Effect::SessionChanged
            | Effect::Signal(_)
            | Effect::Finish { .. }
            | Effect::OpenSession { .. }
            | Effect::AskRoom { .. }
            | Effect::LeaveRoom
            | Effect::Rested => None,
        });
        fx = rig.on(next.expect("the run moves on to its push"));
    }
    panic!("the run never pushed: {fx:?}")
}

fn pr(draft: bool, checks: &[CheckState]) -> PullRequest {
    PullRequest {
        title: String::new(),
        url: "https://forge/pr/7".into(),
        number: 7,
        state: PrState::Open,
        draft,
        approved: false,
        head: "a".into(),
        conflicting: false,
        checks: checks
            .iter()
            .enumerate()
            .map(|(i, state)| Check {
                name: format!("job{i}"),
                state: *state,
                link: None,
            })
            .collect(),
    }
}

/// From the push to waiting on the status checks, with no pull request
/// open on the branch yet.
fn watching() -> Rig {
    let mut rig = forging();
    let fx = rig.on(Input::Pushed(Ok(())));
    let fx = match names(&fx).contains(&"Pin") {
        true => rig.on(Input::Pinned(Ok("c".into()))),
        false => fx,
    };
    assert!(has(&fx, |e| *e == Effect::FindPullRequest), "{fx:?}");
    let fx = rig.on(Input::PullRequestFound(Ok(None)));
    assert!(has(&fx, |e| *e == Effect::OpenPullRequest), "{fx:?}");
    let fx = rig.on(Input::PullRequestOpened(Ok(Ok(Some(pr(true, &[]))))));
    let fx = match names(&fx).contains(&"Pin") {
        true => rig.on(Input::Pinned(Ok("c".into()))),
        false => fx,
    };
    assert!(
        has(&fx, |e| *e
            == Effect::Arm {
                timer: Timer::Checks,
                after: Duration::from_secs(60)
            }),
        "{fx:?}"
    );
    assert_eq!(
        rig.drive.run().pull_request.as_ref().map(|p| p.number),
        Some(7)
    );
    rig
}

#[test]
fn a_pull_request_open_on_the_branch_is_taken_up_not_opened_again() {
    let mut rig = forging();
    rig.on(Input::Pushed(Ok(())));
    let fx = rig.on(Input::Pinned(Ok("c".into())));
    assert!(has(&fx, |e| *e == Effect::FindPullRequest), "{fx:?}");
    let fx = rig.on(Input::PullRequestFound(Ok(Some(pr(false, &[])))));
    assert!(!has(&fx, |e| *e == Effect::OpenPullRequest), "{fx:?}");
    assert_eq!(
        rig.drive.run().pull_request.as_ref().map(|p| p.number),
        Some(7)
    );
}

/// A Stop while the branch is read for a pull request waits for the read,
/// and then opens nothing.
#[test]
fn a_stop_while_the_pull_request_is_looked_for_opens_none() {
    let mut rig = forging();
    rig.on(Input::Pushed(Ok(())));
    rig.on(Input::Pinned(Ok("c".into())));
    let fx = rig.stop();
    assert!(finished(&fx).is_none(), "waits for the read: {fx:?}");
    let fx = rig.on(Input::PullRequestFound(Ok(None)));
    assert!(!has(&fx, |e| *e == Effect::OpenPullRequest), "{fx:?}");
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
}

/// An answer the run did not ask for now (a log read, a draft taken out of
/// draft) lands on nothing: the run still waits on its status checks, and
/// looks again on the clock.
#[test]
fn a_forge_answer_not_asked_for_leaves_the_checks_waited_on() {
    let mut rig = watching();
    assert!(rig.on(Input::LogsRead(Vec::new())).is_empty() && rig.asked.is_empty());
    assert!(rig.on(Input::MarkedReady(Ok(()))).is_empty() && rig.asked.is_empty());
    let fx = rig.on(Input::Elapsed(Timer::Checks));
    assert_eq!(fx, vec![Effect::FindPullRequest]);
}

#[test]
fn checks_still_running_are_looked_at_again_on_the_clock() {
    let mut rig = watching();
    let fx = rig.on(Input::Elapsed(Timer::Checks));
    assert_eq!(fx, vec![Effect::FindPullRequest]);
    let fx = rig.on(Input::PullRequestFound(Ok(Some(pr(
        true,
        &[CheckState::Pending],
    )))));
    assert_eq!(
        fx,
        vec![Effect::Arm {
            timer: Timer::Checks,
            after: Duration::from_secs(60)
        }]
    );
}

/// All passing takes the draft out of draft, and a Stop meanwhile waits for
/// it to land.
#[test]
fn passing_checks_take_the_draft_out_of_draft_and_a_stop_waits_for_it() {
    let mut rig = watching();
    rig.on(Input::Elapsed(Timer::Checks));
    let fx = rig.on(Input::PullRequestFound(Ok(Some(pr(
        true,
        &[CheckState::Passed],
    )))));
    assert_eq!(fx, vec![Effect::MarkReady { number: 7 }]);
    let fx = rig.stop();
    assert!(finished(&fx).is_none(), "waits for the draft: {fx:?}");
    let fx = rig.on(Input::MarkedReady(Ok(())));
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
}

#[test]
fn a_draft_that_cannot_leave_draft_is_waited_on() {
    let mut rig = watching();
    rig.on(Input::Elapsed(Timer::Checks));
    rig.on(Input::PullRequestFound(Ok(Some(pr(
        true,
        &[CheckState::Passed],
    )))));
    let fx = rig.on(Input::MarkedReady(Err("forbidden".into())));
    assert!(names(&fx).contains(&"Arm(Checks)"), "{fx:?}");
}

/// Failing checks hand at most three logs to the repair, a log that could
/// not be read saying why.
#[test]
fn failing_checks_carry_at_most_three_logs_to_the_repair() {
    let mut rig = watching();
    rig.on(Input::Elapsed(Timer::Checks));
    let failed = [CheckState::Failed; 4];
    let fx = rig.on(Input::PullRequestFound(Ok(Some(pr(false, &failed)))));
    let checks = fx.iter().find_map(|e| match e {
        Effect::ReadLogs { checks } => Some(checks.len()),
        Effect::Pin { .. }
        | Effect::Measure { .. }
        | Effect::ReadFacts { .. }
        | Effect::RunCommand { .. }
        | Effect::CallOffCommand
        | Effect::Push { .. }
        | Effect::FindPullRequest
        | Effect::OpenPullRequest
        | Effect::MarkReady { .. }
        | Effect::Arm { .. }
        | Effect::Defer(_)
        | Effect::Save
        | Effect::Refresh
        | Effect::SessionChanged
        | Effect::Signal(_)
        | Effect::Finish { .. }
        | Effect::OpenSession { .. }
        | Effect::AskRoom { .. }
        | Effect::LeaveRoom
        | Effect::Rested => None,
    });
    assert_eq!(checks, Some(3), "{fx:?}");
    let logs = vec![
        ("job0".to_string(), Ok("boom".to_string())),
        ("job1".to_string(), Err("gone".to_string())),
    ];
    rig.on(Input::LogsRead(logs));
    let kept = rig
        .drive
        .run()
        .visits()
        .last()
        .and_then(|v| v.output.clone());
    let kept = kept.unwrap_or_default();
    assert!(
        kept.contains("boom") && kept.contains("(no log: gone)"),
        "{kept}"
    );
}

/// A look that lands after the run stopped finds nothing to do.
#[test]
fn a_look_after_the_run_stopped_is_dropped() {
    let mut rig = watching();
    rig.on(Input::Elapsed(Timer::Checks));
    let fx = rig.stop();
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::ByPerson)));
    assert!(rig
        .on(Input::PullRequestFound(Ok(Some(pr(
            true,
            &[CheckState::Passed]
        )))))
        .is_empty());
}

/// An agent step of `id`, on `agent` when it names one.
fn agent_step(id: &str, label: &str, agent: Option<&str>) -> StepSpec {
    StepSpec {
        limit: None,
        id: id.into(),
        label: label.into(),
        kind: StepKind::Agent {
            prompt: format!("{label} it."),
            gates: Vec::new(),
            keep_answer: true,
            permissions: None,
            plan: None,
            mode: None,
            options: Default::default(),
            agent: agent.map(str::to_string),
        },
    }
}

fn verify_step(on_fail: &str) -> StepSpec {
    StepSpec {
        limit: None,
        id: "verify".into(),
        label: "Verify".into(),
        kind: StepKind::Command {
            command: Some("make check".into()),
            on_fail: on_fail.into(),
            timeout: None,
        },
    }
}

/// Implement on the run's agent, verify, then review on Claude, and an
/// approval that can send the work back to implement.
fn reviewed() -> Template {
    let mut template = Template::blank("Reviewed");
    template.steps = vec![
        agent_step("implement", "Implement", None),
        verify_step("implement"),
        agent_step("review", "Review", Some("Claude")),
        StepSpec {
            limit: None,
            id: "approve".into(),
            label: "Approve".into(),
            kind: StepKind::Approval {
                of: "implement".into(),
            },
        },
    ];
    template
}

fn review() -> Lane {
    Lane::Step("review".into())
}

impl Rig {
    /// Answer what the run asks, as the app would, until `until` holds of
    /// what the last call answered, the run waits on a person, or it is
    /// over: what that call answered. A lane's session is not opened here.
    fn until(
        &mut self,
        mut fx: Vec<Effect>,
        until: impl Fn(&Self, &[Effect]) -> bool,
    ) -> Vec<Effect> {
        for _ in 0..40 {
            // An approval waits on its marks too.
            let approval = self.drive.run().awaiting_approval() && !names(&fx).contains(&"Pin");
            if until(self, &fx) || finished(&fx).is_some() || approval {
                return fx;
            }
            if self.submitted() {
                fx = self.turn_ends("Done.");
                continue;
            }
            // The work changed when the step wants it changed.
            let changes = matches!(
                self.drive.run().current().map(|step| &step.kind),
                Some(StepKind::Agent { gates, .. }) if gates.contains(&crate::workflow::GateKind::CodeChanged)
            );
            let digest = if changes { "d2" } else { "d1" };
            let next = fx.iter().find_map(|e| match e {
                Effect::Pin { .. } => Some(Input::Pinned(Ok("c".into()))),
                Effect::Measure { .. } => Some(Input::Measured(Ok(mark("a", "d1")))),
                Effect::ReadFacts { .. } => Some(Input::TurnRead(Ok(facts("a", digest)))),
                Effect::RunCommand { .. } => Some(Input::CommandExited(ran(true))),
                Effect::Defer(input) => Some(input.clone()),
                Effect::CallOffCommand
                | Effect::Push { .. }
                | Effect::FindPullRequest
                | Effect::OpenPullRequest
                | Effect::ReadLogs { .. }
                | Effect::MarkReady { .. }
                | Effect::Arm { .. }
                | Effect::Save
                | Effect::Refresh
                | Effect::SessionChanged
                | Effect::Signal(_)
                | Effect::Finish { .. }
                | Effect::OpenSession { .. }
                | Effect::AskRoom { .. }
                | Effect::LeaveRoom
                | Effect::Rested => None,
            });
            match next {
                Some(input) => fx = self.on(input),
                None => return fx,
            }
        }
        panic!("the run never got there: {fx:?}")
    }

    /// Open `lane`'s session, connected, and tell the run.
    fn open(&mut self, lane: Lane) -> Vec<Effect> {
        let chat = connected();
        match &lane {
            Lane::Run => {
                self.chat = chat.0;
                self._rx = chat.1;
            }
            Lane::Step(_) => {
                self.others.insert(lane.clone(), chat);
            }
        }
        self.on(Input::LaneOpened {
            lane,
            result: Ok(()),
        })
    }
}

fn asks_for_session(fx: &[Effect]) -> bool {
    has(fx, |e| matches!(e, Effect::OpenSession { .. }))
}

/// A reviewed run, its implement step passed and verified, at the review's
/// prompt: what that call answered.
fn at_review() -> (Rig, Vec<Effect>) {
    let (mut rig, fx) = Rig::start(reviewed(), None, connected());
    let fx = rig.until(fx, |_, fx| asks_for_session(fx));
    (rig, fx)
}

#[test]
fn a_step_naming_an_agent_asks_for_its_session() {
    let (rig, fx) = at_review();
    assert!(
        fx.contains(&Effect::OpenSession {
            lane: review(),
            agent: "Claude".into(),
            name: "Fix the thing · Review".into(),
        }),
        "{fx:?}"
    );
    assert_eq!(rig.drive.current_lane(), &review());
    assert!(
        !rig.submitted(),
        "nothing is sent before the session is open"
    );
    // Only implement's prompt reached the run's session.
    assert!(!rig.chat.prompted_beyond(1));
}

#[test]
fn its_prompt_goes_once_its_session_is_opened() {
    let (mut rig, _) = at_review();
    rig.open(review());
    assert!(rig.submitted());
    assert!(rig.chat_of(&review()).unwrap().prompted_beyond(0));
    assert!(!rig.chat.prompted_beyond(1), "not to the run's session");
    let named = rig.chat_of(&review()).unwrap().custom_title.as_deref();
    assert_eq!(named, Some("Fix the thing · Review"));
    let lanes: Vec<&Lane> = rig.drive.lanes().collect();
    assert_eq!(lanes, [&review(), &Lane::Run]);
}

#[test]
fn a_command_step_keeps_the_lane() {
    let mut template = Template::blank("Reviewed first");
    template.steps = vec![
        agent_step("implement", "Implement", None),
        agent_step("review", "Review", Some("Claude")),
        verify_step("implement"),
    ];
    let (mut rig, fx) = Rig::start(template, None, connected());
    rig.until(fx, |_, fx| asks_for_session(fx));
    let fx = rig.open(review());
    let fx = rig.until(fx, |_, fx| names(fx).contains(&"RunCommand"));
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
    assert_eq!(rig.drive.current_lane(), &review());
    assert!(
        rig.notes().contains(&"Running: make check"),
        "{:?}",
        rig.asked
    );
}

#[test]
fn going_back_reuses_the_lanes_session() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    let at = approval_at(&rig);
    let fx = rig.call(|drive, chat, now| drive.revise(at, "Again.".into(), chat, now));
    let fx = rig.until(fx, |rig, _| rig.chat.prompted_beyond(1));
    assert!(
        rig.chat.prompted_beyond(1),
        "implement prompted the run's session again: {fx:?}"
    );
    assert_eq!(rig.drive.current_lane(), &Lane::Run);
    // Only the review's lane was ever opened.
    let opened = rig
        .seen
        .iter()
        .filter(|e| matches!(e, Effect::OpenSession { .. }));
    assert_eq!(opened.count(), 1);
}

#[test]
fn a_person_prompting_another_lane_takes_the_run_over() {
    let (mut rig, _) = at_review();
    rig.open(review());
    assert!(rig.chat.submit("Mine now", &[]));
    assert!(rig.drive.heeds_lane_appended(&Lane::Run, &rig.chat));
    let fx = rig.drive.handle(
        Input::LaneAppended { lane: Lane::Run },
        Some(&rig.chat),
        rig.now,
    );
    assert_eq!(
        finished(&fx),
        Some(&Outcome::Stopped(Stop::TakenOver)),
        "{fx:?}"
    );
}

#[test]
fn a_lost_lane_elsewhere_reopens_with_a_note() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    let gone = rig.on(Input::LaneGone { lane: Lane::Run });
    assert!(finished(&gone).is_none(), "{gone:?}");
    assert_eq!(rig.drive.lanes().collect::<Vec<_>>(), [&review()]);
    let at = approval_at(&rig);
    let fx = rig.call(|drive, chat, now| drive.revise(at, "Again.".into(), chat, now));
    let fx = rig.until(fx, |_, fx| asks_for_session(fx));
    assert!(
        fx.contains(&Effect::OpenSession {
            lane: Lane::Run,
            agent: String::new(),
            name: "Fix the thing".into(),
        }),
        "{fx:?}"
    );
    rig.open(Lane::Run);
    assert!(
        rig.notes()
            .contains(&"The session of Implement was gone; a new one was opened."),
        "{:?}",
        rig.asked
    );
    assert!(rig.submitted());
}

#[test]
fn a_lane_that_will_not_open_fails_the_run_for_a_retry() {
    let (mut rig, _) = at_review();
    let fx = rig.on(Input::LaneOpened {
        lane: review(),
        result: Err(NotOpened::Failed),
    });
    assert_eq!(
        failed(&fx),
        Some("The agent of Review, Claude, did not start"),
        "{fx:?}"
    );
    assert_eq!(
        rig.drive.run().failed_on(),
        Some(crate::workflow::Failure::Other)
    );
}

#[test]
fn a_lane_whose_agent_is_gone_fails_the_run_on_its_configuration() {
    let (mut rig, _) = at_review();
    rig.on(Input::LaneOpened {
        lane: review(),
        result: Err(NotOpened::AgentGone),
    });
    assert_eq!(
        rig.drive.run().failed_on(),
        Some(crate::workflow::Failure::Configuration)
    );
}

#[test]
fn a_run_whose_steps_name_no_agent_never_opens_a_session() {
    let (mut rig, fx) = Rig::start(checkout(), None, connected());
    rig.until(fx, |_, _| false);
    let at = approval_at(&rig);
    let fx = rig.approve(at);
    let fx = rig.until(fx, |_, _| false);
    assert_eq!(
        finished(&fx),
        Some(&Outcome::Done),
        "{:?}",
        names(&rig.seen)
    );
    assert!(!asks_for_session(&rig.seen), "{:?}", rig.seen);
    assert_eq!(rig.drive.lanes().collect::<Vec<_>>(), [&Lane::Run]);
}

#[test]
fn a_step_lane_runs_in_its_agents_mode_not_the_runs() {
    let mut template = Template::blank("Review first");
    template.steps = vec![agent_step("review", "Review", Some("Claude"))];
    let (mut rig, fx) = Rig::start(
        template,
        Some("architect"),
        with_modes(&["default", "architect"]),
    );
    assert_eq!(rig.drive.current_lane(), &review());
    assert!(
        !asks_for_session(&fx),
        "the first session is the step's: {fx:?}"
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted(), "{fx:?}");
    assert!(
        !rig.notes().contains(&"Mode architect set"),
        "{:?}",
        rig.asked
    );
    let chat = rig.chat_of(&review()).unwrap();
    assert!(!chat.pick_waiting(crate::chat::MODE_SELECTOR));
}

#[test]
fn a_run_lane_naming_no_agent_that_will_not_open_says_so_plainly() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    rig.on(Input::LaneGone { lane: Lane::Run });
    let at = approval_at(&rig);
    let fx = rig.call(|drive, chat, now| drive.revise(at, "Again.".into(), chat, now));
    rig.until(fx, |_, fx| asks_for_session(fx));
    let fx = rig.on(Input::LaneOpened {
        lane: Lane::Run,
        result: Err(NotOpened::Failed),
    });
    assert_eq!(
        failed(&fx),
        Some("The agent of Implement did not start"),
        "{fx:?}"
    );
}

#[test]
fn a_lane_entered_is_told_its_step() {
    let (mut rig, _) = at_review();
    rig.open(review());
    assert!(
        rig.notes().contains(&"Step 3 of 4: Review"),
        "{:?}",
        rig.asked
    );
    let review_said: Vec<&Lane> = (rig.said.iter())
        .filter(|(_, note)| note == "Step 3 of 4: Review")
        .map(|(lane, _)| lane)
        .collect();
    assert_eq!(review_said, [&review()], "said once, in its own lane");
    // A step in the run's own lane is said there as ever.
    assert!(rig
        .said
        .contains(&(Lane::Run, "Step 2 of 4: Verify".to_string())));
}

#[test]
fn a_person_prompting_the_current_lane_takes_the_run_over() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    let chat = rig.chat_of_mut(&review()).unwrap();
    assert!(chat.submit("Mine now", &[]));
    let fx = rig.on(Input::LaneAppended { lane: review() });
    assert_eq!(
        finished(&fx),
        Some(&Outcome::Stopped(Stop::TakenOver)),
        "{fx:?}"
    );
}

#[test]
fn an_input_between_a_switch_and_its_lane_opening_sends_the_prompt_once() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    let at = approval_at(&rig);
    let fx = rig.call(|drive, chat, now| drive.revise(at, "Again.".into(), chat, now));
    let fx = rig.until(fx, |_, fx| {
        has(fx, |e| {
            matches!(
                e,
                Effect::Defer(Input::LaneOpened {
                    lane: Lane::Run,
                    ..
                })
            )
        })
    });
    assert_eq!(rig.drive.current_lane(), &Lane::Run);
    assert!(
        !rig.chat.prompted_beyond(1),
        "held until the lane is told of"
    );
    // Something lands in the run's session before the deferred call: the
    // prompt may go then, in that session, but only once.
    rig.on(Input::Appended);
    rig.on(Input::Notified);
    assert!(!rig.chat.prompted_beyond(2), "{fx:?}");
    rig.on(Input::LaneOpened {
        lane: Lane::Run,
        result: Ok(()),
    });
    assert!(rig.chat.prompted_beyond(1));
    assert!(!rig.chat.prompted_beyond(2), "sent once");
}

/// Implement on the run's agent, a review of it, then verify.
fn with_a_review() -> Template {
    let mut template = Template::blank("Reviewed by an agent");
    template.steps = vec![
        agent_step("implement", "Implement", None),
        StepSpec {
            limit: None,
            id: "review".into(),
            label: "Review".into(),
            kind: StepKind::Review {
                of: "implement".into(),
                on_reject: None,
                agent: None,
                prompt: "Review it.".into(),
                permissions: None,
                plan: None,
                mode: None,
                options: Default::default(),
            },
        },
        verify_step("implement"),
    ];
    template
}

/// A run of [`with_a_review`] in its review's turn, the prompt sent in the
/// review's own session.
fn in_review() -> Rig {
    let (mut rig, fx) = Rig::start(with_a_review(), None, connected());
    rig.until(fx, |_, fx| asks_for_session(fx));
    rig.open(review());
    assert!(rig.submitted());
    assert!(rig.drive.run().awaiting_turn());
    rig
}

fn verdict(
    rig: &mut Rig,
    lane: &Lane,
    verdict: crate::workflow::Verdict,
) -> Result<String, String> {
    rig.drive.verdict(lane, verdict)
}

#[test]
fn the_last_verdict_of_the_turn_counts() {
    use crate::workflow::Verdict;
    let mut rig = in_review();
    assert_eq!(
        verdict(&mut rig, &review(), Verdict::SendBack("More tests.".into())),
        Ok("Sent back to Implement. The review ends when this turn does.".into())
    );
    assert_eq!(
        verdict(&mut rig, &review(), Verdict::Approve),
        Ok("Approved. The review ends when this turn does.".into())
    );
    let fx = rig.turn_ends("Fine.");
    let fx = rig.until(fx, |_, fx| names(fx).contains(&"RunCommand"));
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
    assert_eq!(rig.drive.run().misses, 0);
    assert_eq!(rig.drive.run().outputs["review"], "Fine.");
}

#[test]
fn a_send_back_without_a_note_is_refused() {
    use crate::workflow::Verdict;
    let mut rig = in_review();
    assert_eq!(
        verdict(&mut rig, &review(), Verdict::SendBack(" ".into())),
        Err("A send back needs a note saying what to change.".into())
    );
}

#[test]
fn a_verdict_from_another_lane_is_refused() {
    use crate::workflow::Verdict;
    let mut rig = in_review();
    assert_eq!(
        verdict(&mut rig, &Lane::Run, Verdict::Approve),
        Err("No review is waiting on this session.".into())
    );
    // Nothing was held: the turn ends without a verdict and is asked again.
    let fx = rig.turn_ends("Fine.");
    rig.until(fx, |rig, _| rig.drive.run().misses > 0);
    assert_eq!(rig.drive.run().misses, 1);
    assert_eq!(rig.drive.run().current().unwrap().id, "review");
}

#[test]
fn a_verdict_after_the_turn_is_refused() {
    use crate::workflow::Verdict;
    // Once the run has gone on to verify.
    let mut rig = in_review();
    verdict(&mut rig, &review(), Verdict::Approve).unwrap();
    let fx = rig.turn_ends("Fine.");
    rig.until(fx, |_, fx| names(fx).contains(&"RunCommand"));
    assert_eq!(
        verdict(&mut rig, &review(), Verdict::Approve),
        Err("No review is waiting on this session.".into())
    );
}

/// A review is judged on its verdict alone: its turn ending reads no work,
/// so a failed read can never fail a run its reviewer approved.
#[test]
fn a_review_is_judged_without_reading_the_work() {
    use crate::workflow::Verdict;
    let mut rig = in_review();
    verdict(&mut rig, &review(), Verdict::Approve).unwrap();
    let fx = rig.turn_ends("Fine.");
    assert!(!names(&fx).contains(&"ReadFacts"), "{fx:?}");
    let fx = rig.until(fx, |_, fx| names(fx).contains(&"RunCommand"));
    assert!(names(&fx).contains(&"RunCommand"), "{fx:?}");
}

#[test]
fn a_review_runs_the_budget() {
    let mut rig = in_review();
    assert!(!rig.drive.waits_on_person(true) && !rig.drive.waits_on_person(false));
    rig.now += rig.drive.run().template.timeout_limit().unwrap() + Duration::from_secs(1);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(
        rig.drive.run().awaiting_extend(),
        "the review's lane runs out too"
    );
}

#[test]
fn a_second_review_visit_starts_without_a_verdict() {
    use crate::workflow::Verdict;
    let mut template = with_a_review();
    template.misses = 3;
    let (mut rig, fx) = Rig::start(template, None, connected());
    rig.until(fx, |_, fx| asks_for_session(fx));
    rig.open(review());
    verdict(&mut rig, &review(), Verdict::SendBack("More tests.".into())).unwrap();
    let fx = rig.turn_ends("Not yet.");
    // Implement again, then the review's second visit.
    let fx = rig.until(fx, |rig, _| {
        rig.drive.run().current().unwrap().id == "implement"
    });
    rig.until(fx, |rig, _| {
        let run = rig.drive.run();
        run.current().unwrap().id == "review" && run.awaiting_turn()
    });
    assert_eq!(rig.drive.run().misses, 1);
    // Its turn gives no verdict: the one of the first visit does not count.
    let fx = rig.turn_ends("Fine.");
    rig.until(fx, |rig, _| rig.drive.run().misses > 1);
    assert_eq!(rig.drive.run().misses, 2);
    assert_eq!(rig.drive.run().current().unwrap().id, "review");
}

#[test]
fn a_send_back_with_nowhere_to_go_is_refused() {
    use crate::workflow::Verdict;
    let mut template = with_a_review();
    if let StepKind::Review { on_reject, .. } = &mut template.steps[1].kind {
        *on_reject = Some("gone".into());
    }
    let (mut rig, fx) = Rig::start(template, None, connected());
    rig.until(fx, |_, fx| asks_for_session(fx));
    rig.open(review());
    assert_eq!(
        verdict(&mut rig, &review(), Verdict::SendBack("More tests.".into())),
        Err("This review has no step to send the work back to.".into())
    );
}

#[test]
fn a_review_lane_is_granted_its_verdict() {
    use crate::task::Grant;
    let rig = in_review();
    let run = rig.drive.run();
    let given = Grant {
        tools: vec!["list_issues".into()],
        labels: vec!["auto".into()],
    };
    let review_grant = review().grant(run, &given);
    assert_eq!(review_grant.tools, ["list_issues", "review_verdict"]);
    assert_eq!(review_grant.labels, ["auto"]);
    assert_eq!(
        review().grant(run, &Grant::default()).tools,
        ["review_verdict"]
    );
    assert_eq!(Lane::Run.grant(run, &given), given);
}

/// The checkout template with its plan limited to one run at a time.
fn limited_plan() -> Template {
    let mut template = checkout();
    template.steps[0].limit = Some(1);
    template
}

/// A run of [`limited_plan`] given room at its plan, prompted.
fn in_limited_plan() -> Rig {
    in_limited(limited_plan())
}

/// A run of `template`, whose first step is limited, given room there and
/// prompted.
fn in_limited(template: Template) -> Rig {
    let (mut rig, _) = Rig::start(template, None, connected());
    let fx = rig.on(Input::RoomGiven);
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted());
    rig
}

#[test]
fn a_full_step_waits_with_its_note_and_pauses_the_budget() {
    let (mut rig, fx) = Rig::start(limited_plan(), None, connected());
    assert!(
        fx.contains(&Effect::AskRoom {
            key: crate::task::rooms::RoomKey {
                repo: PathBuf::from("/repo"),
                workflow: "builtin:checkout".into(),
                step: "plan".into(),
            },
            limit: 1,
        }),
        "{fx:?}"
    );
    assert!(!names(&fx).contains(&"Measure"), "{fx:?}");
    assert!(rig.drive.run().awaiting_room());
    assert!(
        rig.said
            .iter()
            .any(|(_, n)| n == "Waiting for room at Plan."),
        "{:?}",
        rig.said
    );
    // Long past its timeout, it has spent none of it waiting.
    rig.now.at += Duration::from_secs(365 * 24 * 3600);
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert_eq!(names(&fx), ["Arm(Timeout)"], "{fx:?}");
}

/// The step is said when it starts, once room is given, not when the run
/// starts to wait for it: read back, the transcript shows the step starting
/// when it did.
#[test]
fn a_step_waited_for_is_said_when_room_is_given() {
    let (mut rig, _) = Rig::start(limited_plan(), None, connected());
    let step = "Step 1 of 4: Plan";
    let said = |rig: &Rig| rig.said.iter().filter(|(_, n)| n == step).count();
    assert_eq!(said(&rig), 0, "not while it waits: {:?}", rig.said);
    rig.on(Input::RoomGiven);
    rig.on(Input::Pinned(Ok("c0".into())));
    assert_eq!(said(&rig), 1, "once room is given: {:?}", rig.said);
    let waited = rig
        .said
        .iter()
        .position(|(_, n)| n == "Waiting for room at Plan.");
    let started = rig.said.iter().position(|(_, n)| n == step);
    assert!(waited < started, "{:?}", rig.said);
}

#[test]
fn room_given_starts_the_step() {
    let (mut rig, _) = Rig::start(limited_plan(), None, connected());
    let fx = rig.on(Input::RoomGiven);
    assert!(
        names(&fx).contains(&"Pin"),
        "the visit's start is marked: {fx:?}"
    );
    let fx = rig.on(Input::Pinned(Ok("c0".into())));
    assert!(names(&fx).contains(&"Measure"), "{fx:?}");
    assert!(!rig.drive.run().awaiting_room());
    // Given twice, it moves nothing.
    assert!(rig.on(Input::RoomGiven).is_empty());
}

#[test]
fn leaving_a_limited_step_says_so() {
    let mut rig = in_limited_plan();
    rig.turn_ends("The plan.");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    assert_eq!(names(&fx).first(), Some(&"LeaveRoom"), "{fx:?}");
    assert_eq!(names(&fx).iter().filter(|n| **n == "LeaveRoom").count(), 1);
}

#[test]
fn going_back_to_the_step_it_holds_needs_no_room() {
    let mut rig = in_limited_plan();
    // No answer: the plan is asked again, in the same step.
    rig.turn_ends("");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    assert!(rig.submitted(), "{fx:?}");
    assert!(
        !names(&fx).contains(&"AskRoom") && !names(&fx).contains(&"LeaveRoom"),
        "{fx:?}"
    );
    assert!(!rig.drive.run().awaiting_room());
}

#[test]
fn a_limited_last_step_leaves_its_room_before_the_run_ends() {
    let mut template = limited_plan();
    template.steps.truncate(1);
    let mut rig = in_limited(template);
    rig.turn_ends("The plan.");
    let fx = rig.on(Input::TurnRead(Ok(facts("a", "d0"))));
    let names = names(&fx);
    let leave = names.iter().position(|n| *n == "LeaveRoom");
    let finish = names.iter().position(|n| n.starts_with("Finish"));
    assert!(leave.is_some() && leave < finish, "{fx:?}");
}

#[test]
fn a_resumed_run_at_a_limited_step_asks_again_and_takes_it_up_from_its_mark() {
    let rig = in_limited_plan();
    let mut back: Run =
        serde_json::from_str(&serde_json::to_string(rig.drive.run()).unwrap()).unwrap();
    let first = back.resume(0);
    assert_eq!(first, Action::AwaitRoom);
    // The visit cut off is marked closed first; then it asks for room.
    let (mut rig, fx) = Rig::start_run(back, first, connected());
    assert!(!names(&fx).contains(&"AskRoom"), "{fx:?}");
    let fx = rig.on(Input::Pinned(Ok("c0".into())));
    assert!(names(&fx).contains(&"AskRoom"), "{fx:?}");
    assert!(!rig.submitted());
    // Given room, the new visit is marked and the plan asked again from the
    // mark it kept, with nothing measured anew.
    let fx = rig.on(Input::RoomGiven);
    assert!(names(&fx).contains(&"Pin"), "{fx:?}");
    let fx = rig.on(Input::Pinned(Ok("c1".into())));
    assert!(!names(&fx).contains(&"Measure"), "{fx:?}");
    assert!(rig.submitted(), "{fx:?}");
}

// Out of time: the run waits for Extend or Stop in its own session.

/// A run of the checkout workflow that ran out of time in its plan's turn,
/// the turn still being cancelled.
fn out_of_time() -> Rig {
    let mut rig = prompted();
    rig.now += rig.drive.run().template.timeout_limit().unwrap() + Duration::from_secs(1);
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert_eq!(finished(&fx), None, "{fx:?}");
    rig
}

#[test]
fn running_out_waits_instead_of_ending() {
    let rig = out_of_time();
    assert!(rig.drive.run().awaiting_extend());
    assert!(
        rig.asked.iter().any(|a| matches!(a, Asked::Cancel)),
        "{:?}",
        rig.asked
    );
    assert!(
        rig.notes()
            .iter()
            .any(|n| n.starts_with("Out of time at Plan after ") && n.ends_with("Extend to go on.")),
        "{:?}",
        rig.notes()
    );
    assert!(rig.drive.waits_on_person(true));
}

#[test]
fn the_cancelled_turn_is_not_judged() {
    let mut rig = out_of_time();
    let fx = rig.turn_ends("half done");
    assert!(!names(&fx).contains(&"ReadFacts"), "{fx:?}");
    assert!(rig.drive.run().awaiting_extend());
    assert_eq!(rig.drive.run().misses, 0);
}

#[test]
fn extend_waits_for_the_cancelled_turn_then_carries_on() {
    let mut rig = out_of_time();
    let at = rig.drive.run().out_of_time_at().unwrap();
    let fx = rig.extend(at);
    assert!(!rig.submitted(), "held while the turn is cancelled: {fx:?}");
    let fx = rig.turn_ends("");
    assert!(rig.submitted(), "{fx:?}");
    assert!(names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
    let limit = rig.drive.run().template.timeout_limit().unwrap().as_secs();
    assert_eq!(rig.drive.run().extended_secs, limit);
    assert!(rig.drive.run().awaiting_turn());
}

#[test]
fn an_extended_run_runs_out_again_only_after_its_extension() {
    let mut rig = out_of_time();
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.turn_ends("");
    rig.extend(at);
    let limit = rig.drive.run().template.timeout_limit().unwrap();
    rig.now += limit - Duration::from_secs(60);
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert!(!rig.drive.run().awaiting_extend(), "{fx:?}");
    rig.now += Duration::from_secs(61);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
}

#[test]
fn stop_while_out_of_time_ends_as_a_timeout() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let fx = rig.stop();
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::TimedOut)));
}

#[test]
fn typing_while_out_of_time_is_a_take_over() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    assert!(rig.chat.submit("my own words", &[]));
    let fx = rig.on(Input::Appended);
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::TakenOver)));
}

#[test]
fn a_resumed_extended_run_keeps_its_extension() {
    let mut run = prompted().drive.run().clone();
    let limit = run.template.timeout_limit().unwrap().as_secs();
    run.spent_secs = limit + 10;
    run.extended_secs = limit;
    let first = run.resume(0);
    let (_, fx) = Rig::start_run(run, first, connected());
    let armed = fx.iter().find_map(|e| match e {
        Effect::Arm {
            timer: Timer::Timeout,
            after,
        } => Some(*after),
        _ => None,
    });
    assert_eq!(armed, Some(Duration::from_secs(limit - 10)), "{fx:?}");
}

/// A second Extend pressed while the first one's prompt is under way is
/// refused, not kept to fire at the next run-out.
#[test]
fn a_stale_extend_is_not_kept_for_the_next_run_out() {
    let mut rig = out_of_time();
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.turn_ends("");
    rig.extend(at.clone());
    assert!(rig.submitted());
    rig.extend(at);
    // The extension, all of it, spent.
    let limit = rig.drive.run().template.timeout_limit().unwrap();
    rig.now += limit + Duration::from_secs(1);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
    rig.turn_ends("");
    assert!(
        rig.drive.run().awaiting_extend() && !rig.submitted(),
        "nobody extended it again"
    );
}

/// Time running out while onehand, not the agent, has the step (its mark
/// pinned, its work measured) waits for the step's prompt to go, then
/// runs out with the agent's turn to cancel.
#[test]
fn running_out_between_turns_waits_for_the_prompt() {
    let mut run = prompted().drive.run().clone();
    run.spent_secs = run.template.timeout_limit().unwrap().as_secs() + 1;
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, connected());
    let fx = rig.on(Input::Elapsed(Timer::Timeout));
    assert!(!rig.drive.run().awaiting_extend(), "{fx:?}");
    assert!(names(&fx).contains(&"Arm(Timeout)"), "{fx:?}");
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.chat.busy, "the step's prompt went");
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
    assert!(rig.asked.iter().any(|a| matches!(a, Asked::Cancel)));
}

/// A prompt waiting for the link when time runs out is not sent into a run
/// that ran out: it waits, and nothing runs out until it went.
#[test]
fn a_prompt_waiting_for_the_link_is_not_run_out_under() {
    let mut run = prompted().drive.run().clone();
    run.spent_secs = run.template.timeout_limit().unwrap().as_secs() + 1;
    let first = run.resume(0);
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    drop(tx);
    let (mut rig, _) = Rig::start_run(run, first, (Chat::default(), rx));
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(!rig.chat.busy, "the link is not up");
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(!rig.drive.run().awaiting_extend());
}

/// A card the cancelled turn parked, answered while the run waits, does not
/// set its clock going again.
#[test]
fn a_card_answered_while_out_of_time_keeps_the_clock_still() {
    let mut rig = out_of_time();
    let spent = rig.drive.run().spent_secs;
    rig.on(Input::AwaitingUser);
    rig.on(Input::Notified);
    rig.now += Duration::from_secs(600);
    rig.turn_ends("");
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.extend(at);
    assert_eq!(rig.drive.run().spent_secs, spent);
}

/// The step's turn over and its work being read when time runs out: the
/// work is judged, not run out under, and a failed read is not taken for
/// a run that ran out.
#[test]
fn a_turn_being_judged_is_not_run_out_under() {
    let mut rig = prompted();
    rig.now += rig.drive.run().template.timeout_limit().unwrap() + Duration::from_secs(1);
    let fx = rig.turn_ends("The plan.");
    assert!(names(&fx).contains(&"ReadFacts"), "{fx:?}");
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(!rig.drive.run().awaiting_extend());
}

// At rest, and waiting for a place.

/// A run of `rig`'s that ran out of time, past its limit.
fn run_out(mut rig: Rig) -> Rig {
    rig.now += rig.drive.run().template.timeout_limit().unwrap() + Duration::from_secs(1);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(rig.drive.run().awaiting_extend());
    rig
}

#[test]
fn a_run_out_of_time_rests_once_its_cancelled_turn_ends() {
    let mut rig = out_of_time();
    assert!(
        !rig.drive.gives_place(),
        "its turn is still being cancelled"
    );
    let fx = rig.turn_ends("");
    assert!(rig.drive.gives_place());
    assert!(names(&fx).contains(&"Rested"), "{fx:?}");
}

#[test]
fn work_the_cancelled_turn_left_keeps_it_from_resting() {
    use crate::acp::BackgroundReport;
    let mut rig = in_turn();
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Spawned {
            id: "t1".into(),
            name: "cargo test".into(),
            kind: "shell".into(),
        }));
    let mut rig = run_out(rig);
    rig.turn_ends("");
    assert!(!rig.drive.gives_place(), "its build still runs");
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Ended {
            id: "t1".into(),
            end: crate::acp::BackgroundEnd::Completed,
        }));
    rig.on(Input::Notified);
    assert!(
        !rig.drive.gives_place(),
        "the agent wakes to say how it ended"
    );
    rig.chat.apply(AcpEvent::Usage(crate::acp::Usage {
        used: 1,
        size: 10,
        limit: None,
        cycle_end: true,
        marks_cycles: true,
    }));
    let fx = rig.on(Input::Notified);
    assert!(rig.drive.gives_place());
    assert!(names(&fx).contains(&"Rested"), "{fx:?}");
}

#[test]
fn resting_at_a_limited_step_lets_its_room_go() {
    let mut rig = run_out(in_limited_plan());
    let fx = rig.turn_ends("");
    assert!(names(&fx).contains(&"LeaveRoom"), "{fx:?}");
}

#[test]
fn a_queued_extend_waits_for_a_place_then_carries_on() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let at = rig.drive.run().out_of_time_at().unwrap();
    let fx = rig.queue_extend(at.clone());
    assert!(names(&fx).contains(&"Refresh"), "{fx:?}");
    assert!(rig.drive.queued_return_at().is_some());
    assert!(!rig.drive.waits_on_person(true));
    assert!(rig.drive.gives_place());
    assert!(
        rig.notes().contains(&"Waiting for a team place."),
        "{:?}",
        rig.notes()
    );
    assert_eq!(
        rig.drive.take_queued_return(),
        Some(Return::Extend(at.clone()))
    );
    rig.extend(at);
    assert!(rig.submitted());
    assert!(rig.drive.queued_return_at().is_none());
    assert!(!rig.drive.gives_place());
}

#[test]
fn stop_while_waiting_for_a_place_ends_timed_out() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.queue_extend(at);
    let fx = rig.stop();
    assert_eq!(finished(&fx), Some(&Outcome::Stopped(Stop::TimedOut)));
}

#[test]
fn a_stale_queue_extend_is_refused() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let mut at = rig.drive.run().out_of_time_at().unwrap();
    at.visit += 7;
    assert!(rig.queue_extend(at).is_empty());
    assert!(rig.drive.queued_return_at().is_none());
}

/// An extend at a limited step whose room went at rest waits for it again,
/// then carries on in the same visit with the extend's own prompt.
#[test]
fn an_extend_at_a_limited_step_asks_room_again_then_carries_on() {
    let mut rig = run_out(in_limited_plan());
    rig.turn_ends("");
    let visits = rig.drive.run().visits().len();
    let at = rig.drive.run().out_of_time_at().unwrap();
    let fx = rig.extend(at);
    assert!(
        fx.iter().any(|e| matches!(e, Effect::AskRoom { .. })),
        "{fx:?}"
    );
    assert!(!rig.submitted());
    rig.on(Input::RoomGiven);
    let sent = rig.asked.iter().find_map(|a| match a {
        Asked::Prompt { text, .. } => Some(text.clone()),
        _ => None,
    });
    assert!(
        sent.as_deref()
            .is_some_and(|t| t.starts_with("You ran out of time at")),
        "{sent:?}"
    );
    assert_eq!(rig.drive.run().visits().len(), visits);
}

/// The work the cancelled turn left ending is news the app must pass on:
/// it is what lets the run rest.
#[test]
fn a_run_out_of_time_heeds_the_work_it_left_ending() {
    use crate::acp::BackgroundReport;
    let mut rig = in_turn();
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Spawned {
            id: "t1".into(),
            name: "cargo test".into(),
            kind: "shell".into(),
        }));
    let mut rig = run_out(rig);
    rig.turn_ends("");
    assert!(!rig.drive.heeds_notified(&rig.chat), "its build still runs");
    rig.chat
        .apply(AcpEvent::Background(BackgroundReport::Ended {
            id: "t1".into(),
            end: crate::acp::BackgroundEnd::Completed,
        }));
    rig.chat.apply(AcpEvent::Usage(crate::acp::Usage {
        used: 1,
        size: 10,
        limit: None,
        cycle_end: true,
        marks_cycles: true,
    }));
    assert!(rig.drive.heeds_notified(&rig.chat));
}

/// Extend pressed before the run came to rest frees no place: its agent
/// still works.
#[test]
fn an_extend_queued_before_rest_still_holds_its_place() {
    let mut rig = out_of_time();
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.queue_extend(at);
    assert!(!rig.drive.gives_place());
}

/// A second Extend while one waits for a place keeps its turn in line.
#[test]
fn a_second_queue_extend_keeps_the_first_ones_turn() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.queue_extend(at.clone());
    let asked = rig.drive.queued_return_at();
    rig.now += Duration::from_secs(60);
    assert!(rig.queue_extend(at).is_empty());
    assert_eq!(rig.drive.queued_return_at(), asked);
}

/// Given its place, the run holds it at once, before its extend is done.
#[test]
fn a_place_given_is_held_at_once() {
    let mut rig = out_of_time();
    rig.turn_ends("");
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.queue_extend(at);
    rig.drive.take_queued_return();
    assert!(!rig.drive.gives_place());
}

// What the review of the out-of-time work found.

/// Run out a second time after an extend, the note says the time it was
/// given, its extension counted.
#[test]
fn a_second_run_out_says_the_time_it_was_given() {
    let mut rig = out_of_time();
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.turn_ends("");
    rig.extend(at);
    let limit = rig.drive.run().template.timeout_limit().unwrap();
    rig.now += limit + Duration::from_secs(1);
    rig.on(Input::Elapsed(Timer::Timeout));
    assert!(
        rig.notes()
            .iter()
            .any(|n| n.contains(" of 1h 30m. Extend to go on.")),
        "{:?}",
        rig.notes()
    );
}

/// Extend pressed before the run rested, at a limited step: it holds the
/// step's room still, so it goes on in it and asks for none.
#[test]
fn an_extend_before_rest_at_a_limited_step_keeps_its_room() {
    let mut rig = run_out(in_limited_plan());
    let at = rig.drive.run().out_of_time_at().unwrap();
    rig.extend(at);
    let fx = rig.turn_ends("");
    assert!(!names(&fx).contains(&"LeaveRoom"), "{fx:?}");
    assert!(
        !fx.iter().any(|e| matches!(e, Effect::AskRoom { .. })),
        "{fx:?}"
    );
    assert!(rig.submitted(), "{fx:?}");
}

// A stopped run's work left running.

/// A run stopped stops the background work its turn started; work from
/// before the run is the person's and is left alone.
#[test]
fn a_stopped_run_stops_the_background_work_it_started() {
    use crate::acp::BackgroundReport;
    let spawned = |id: &str| {
        AcpEvent::Background(BackgroundReport::Spawned {
            id: id.into(),
            name: "cargo test".into(),
            kind: "shell".into(),
        })
    };
    let (mut chat, rx) = connected();
    // When the session was told, as the app's session drive sets it.
    chat.tell_time(crate::Now::read());
    chat.apply(spawned("before"));
    std::thread::sleep(Duration::from_millis(2));
    let (mut rig, _) = Rig::start(checkout(), None, (chat, rx));
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(rig.submitted());
    rig.chat.tell_time(rig.now);
    rig.chat.apply(spawned("mine"));
    rig.stop();
    let stopped: Vec<&str> = rig
        .asked
        .iter()
        .filter_map(|a| match a {
            Asked::StopBackground(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(stopped, ["mine"]);
}

// ── a run's permission level ──

fn start_at(level: Option<crate::chat::Permissions>, chat: (Chat, RxOf)) -> Rig {
    let mut setup = setup(None);
    setup.permissions = level;
    let task = Task::new("t1".into(), checkout(), brief(), setup);
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, chat);
    rig.on(Input::Pinned(Ok("c0".into())));
    rig.on(Input::Measured(Ok(mark("a", "d0"))));
    rig
}

#[test]
fn a_run_sets_its_level_before_its_first_prompt() {
    let rig = start_at(Some(crate::chat::Permissions::AllowEdits), connected());
    assert_eq!(rig.chat.permissions(), crate::chat::Permissions::AllowEdits);
    assert!(
        rig.said
            .iter()
            .any(|(_, n)| n == "Settings: permissions Allow edits"),
        "{:?}",
        rig.said
    );
}

#[test]
fn a_level_the_agent_lacks_does_not_fail_the_run() {
    let (mut chat, rx) = with_modes(&["read-only", "workspace-write"]);
    chat.set_native(Some(&crate::config::Preset::Codex.info().native));
    let rig = start_at(Some(crate::chat::Permissions::Auto), (chat, rx));
    assert!(failed(&rig.seen).is_none(), "{:?}", rig.seen);
    assert!(rig.submitted() || rig.chat.picks_waiting());
}

#[test]
fn a_run_naming_no_level_runs_at_manual() {
    let (mut chat, rx) = connected();
    chat.set_permissions(crate::chat::Permissions::Bypass);
    let rig = start_at(None, (chat, rx));
    assert_eq!(rig.chat.permissions(), crate::chat::Permissions::Manual);
}

/// A level whose mode goes to the agent holds the prompt until the agent
/// has answered it, so no turn runs under the looser mode before it.
#[test]
fn a_run_prompts_once_its_levels_mode_is_answered() {
    let (mut chat, rx) = with_modes(&["default", "acceptEdits", "bypassPermissions"]);
    chat.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    chat.set_permissions(crate::chat::Permissions::Bypass);
    chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "bypassPermissions".into(),
    });
    let mut rig = start_at(Some(crate::chat::Permissions::Manual), (chat, rx));
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(!rig.submitted(), "the prompt waits for the level's mode");
    rig.chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "default".into(),
    });
    rig.on(Input::Appended);
    let fx = rig.on(Input::PicksAnswered);
    assert!(rig.submitted(), "{fx:?}");
}

/// A Claude session at Manual, its agent then in `mode` by its own word.
fn gone_to(mode: &str) -> (Chat, RxOf) {
    let (mut chat, rx) = with_modes(&["default", "acceptEdits", "bypassPermissions"]);
    chat.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    chat.apply(AcpEvent::ModeChanged(mode.into()));
    assert_eq!(chat.permissions(), crate::chat::Permissions::Manual);
    (chat, rx)
}

/// An agent that loosened its own mode is put back before a visit's prompt.
#[test]
fn a_visit_puts_back_an_agent_looser_than_its_level() {
    let mut rig = start_at(
        Some(crate::chat::Permissions::Manual),
        gone_to("bypassPermissions"),
    );
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(!rig.submitted());
    rig.chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "default".into(),
    });
    rig.on(Input::Appended);
    let fx = rig.on(Input::PicksAnswered);
    assert!(rig.submitted(), "{fx:?}");
}

/// A mode refused before is asked for again by the next level picked, and
/// the prompt waits for that answer too.
#[test]
fn a_visit_waits_for_a_mode_refused_before() {
    let (mut chat, rx) = gone_to("bypassPermissions");
    chat.set_permissions(crate::chat::Permissions::Manual);
    chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not now".into(),
    });
    let rig = start_at(Some(crate::chat::Permissions::Manual), (chat, rx));
    assert!(rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
    assert!(!rig.submitted());
}

/// The agent refuses the mode last sent for the level, and the run hears.
fn mode_refused(rig: &mut Rig) -> Vec<Effect> {
    rig.chat.apply(AcpEvent::PickRefused {
        group: crate::chat::MODE_SELECTOR.into(),
        why: "not now".into(),
    });
    let mut fx = rig.on(Input::PickRefused("not now".into()));
    fx.extend(rig.on(Input::PicksAnswered));
    fx
}

/// An agent that stays looser than the step's level fails the run there, no
/// prompt sent.
#[test]
fn a_run_stops_on_an_agent_that_stays_looser_than_its_level() {
    let mut rig = start_at(
        Some(crate::chat::Permissions::Manual),
        gone_to("bypassPermissions"),
    );
    let fx = mode_refused(&mut rig);
    assert_eq!(
        failed(&fx),
        Some("the agent did not take permissions Manual: it is still at Bypass"),
        "{fx:?}"
    );
    assert!(!rig.submitted());
}

/// A level's mode refused is not the end while the asking mode is taken in
/// its place; that one refused too is.
#[test]
fn a_run_goes_on_in_the_asking_mode_and_stops_without_it() {
    let refused_once = || {
        let mut rig = start_at(
            Some(crate::chat::Permissions::AllowEdits),
            gone_to("bypassPermissions"),
        );
        let fx = mode_refused(&mut rig);
        assert!(failed(&fx).is_none(), "{fx:?}");
        assert!(!rig.submitted(), "the asking mode is still out");
        rig
    };
    let mut taken = refused_once();
    taken.chat.apply(AcpEvent::PickConfirmed {
        group: crate::chat::MODE_SELECTOR.into(),
        value: "default".into(),
    });
    let fx = taken.on(Input::PicksAnswered);
    assert!(failed(&fx).is_none() && taken.submitted(), "{fx:?}");
    let mut stayed = refused_once();
    let fx = mode_refused(&mut stayed);
    assert!(failed(&fx).is_some_and(|why| why.contains("still at Bypass")));
    assert!(!stayed.submitted());
}

/// A run whose setup asks for `permissions`, in a session under a board's
/// `cap`.
fn under_cap(
    permissions: Option<crate::chat::Permissions>,
    mode: Option<&str>,
    cap: crate::chat::Permissions,
    (mut chat, rx): (Chat, RxOf),
) -> (Rig, Vec<Effect>) {
    chat.set_board(Some(cap), true);
    let mut setup = setup(mode);
    setup.permissions = permissions;
    let task = Task::new("t1".into(), checkout(), brief(), setup);
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    Rig::start_run(run, first, (chat, rx))
}

/// A step asking for more than the board allows runs at what it allows.
#[test]
fn a_step_past_the_boards_ceiling_runs_at_the_ceiling() {
    use crate::chat::Permissions;
    let (mut rig, _) = under_cap(
        Some(Permissions::Bypass),
        None,
        Permissions::AllowEdits,
        connected(),
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert_eq!(rig.chat.permissions(), Permissions::AllowEdits, "{fx:?}");
    assert!(failed(&fx).is_none(), "{fx:?}");
}

/// A step naming the agent's own mode under a ceiling below Everything fails
/// as a setting the run cannot keep: onehand cannot judge the mode.
#[test]
fn a_raw_mode_under_a_ceiling_fails_the_run() {
    use crate::chat::Permissions;
    let (mut rig, _) = under_cap(
        None,
        Some("code"),
        Permissions::Auto,
        with_modes(&["default", "code"]),
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(
        failed(&fx).is_some_and(|why| why.contains("own mode `code`")),
        "{fx:?}"
    );
    assert!(!rig.submitted());
    assert!(
        !rig.chat.pick_waiting(crate::chat::MODE_SELECTOR),
        "the mode is never sent"
    );
}

/// At Everything the agent's own modes run as before.
#[test]
fn a_raw_mode_under_an_everything_ceiling_is_set() {
    use crate::chat::Permissions;
    let (mut rig, _) = under_cap(
        None,
        Some("code"),
        Permissions::Bypass,
        with_modes(&["default", "code"]),
    );
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(failed(&fx).is_none(), "{fx:?}");
    assert!(rig.notes().contains(&"Mode code set"), "{fx:?}");
}

/// A run resumed after its board was lowered meets the lower ceiling: a raw
/// mode it once ran with fails it, at once.
#[test]
fn a_run_resumed_under_a_lowered_ceiling_refuses_its_raw_mode() {
    let mut run = at_approval().drive.run().clone();
    run.setup.mode = Some("code".into());
    let first = run.resume(0);
    let (mut chat, rx) = with_modes(&["default", "code"]);
    chat.set_board(Some(crate::chat::Permissions::AllowEdits), true);
    let (rig, fx) = Rig::start_run(run, first, (chat, rx));
    let mut all = fx;
    all.extend(rig.seen.iter().cloned());
    assert!(
        failed(&all).is_some_and(|why| why.contains("own mode `code`")),
        "{all:?}"
    );
    assert!(!rig.chat.pick_waiting(crate::chat::MODE_SELECTOR));
}

/// A run resumed after its board was lowered runs its steps at the new
/// ceiling, whatever level it was started with.
#[test]
fn a_run_resumed_under_a_lowered_ceiling_runs_at_it() {
    use crate::chat::Permissions;
    let mut run = at_approval().drive.run().clone();
    run.setup.permissions = Some(Permissions::Bypass);
    let first = run.resume(0);
    let (mut chat, rx) = connected();
    chat.set_board(Some(Permissions::Manual), true);
    let (mut rig, fx) = Rig::start_run(run, first, (chat, rx));
    if names(&fx).contains(&"Pin") {
        rig.on(Input::Pinned(Ok("c1".into())));
    }
    let at = approval_at(&rig);
    let fx = rig.approve(at);
    let fx = rig.until(fx, |rig, _| rig.submitted());
    assert!(rig.submitted(), "{fx:?}");
    assert_eq!(rig.chat.permissions(), Permissions::Manual);
}

/// A run waiting on a person at its approval gives its team place up, said
/// to its board.
#[test]
fn an_approval_gives_its_place_up() {
    let rig = at_approval();
    assert!(rig.drive.gives_place());
    assert!(
        rig.seen.iter().any(|e| matches!(e, Effect::Rested)),
        "{:?}",
        rig.seen
    );
    assert!(rig.drive.waits_on_person(true));
}

/// Continue pressed with no place on the team waits for one, then carries
/// on; given its place, the run holds it while its answer goes.
#[test]
fn a_queued_continue_waits_for_a_place_then_carries_on() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    let fx = rig.queue_approve(at.clone());
    assert!(names(&fx).contains(&"Refresh"), "{fx:?}");
    assert!(rig.drive.queued_return_at().is_some());
    assert!(
        !rig.drive.waits_on_person(true),
        "it waits for a place, not a person"
    );
    assert!(rig.drive.gives_place());
    assert!(rig.notes().contains(&"Waiting for a team place."));
    assert_eq!(
        rig.drive.take_queued_return(),
        Some(Return::Approve(at.clone()))
    );
    assert!(!rig.drive.gives_place(), "its place is its own once given");
    let fx = rig.approve(at);
    let fx = rig.until(fx, |rig, _| rig.submitted());
    assert!(rig.submitted(), "{fx:?}");
    assert!(!rig.drive.gives_place());
}

/// Continue on an approval already answered, or one another visit holds, is
/// not queued.
#[test]
fn a_stale_queued_continue_is_refused() {
    let mut rig = at_approval();
    let mut at = approval_at(&rig);
    at.visit += 7;
    assert!(rig.queue_approve(at).is_empty());
    assert!(rig.drive.queued_return_at().is_none());
    let at = approval_at(&rig);
    let _ = rig.queue_approve(at.clone());
    assert!(
        rig.queue_approve(at).is_empty(),
        "one answer waits at a time"
    );
}

/// A card the agent parked gives the place up until it is answered.
#[test]
fn a_card_gives_the_place_up_until_answered() {
    let mut rig = in_turn();
    assert!(!rig.drive.gives_place());
    let fx = rig.on(Input::AwaitingUser);
    assert!(rig.drive.gives_place());
    assert!(names(&fx).contains(&"Rested"), "{fx:?}");
    let fx = rig.on(Input::AwaitingUser);
    assert!(!names(&fx).contains(&"Rested"), "said once: {fx:?}");
}

/// Continue waiting for a place, then the approval answered another way:
/// the run no longer waits for a place.
#[test]
fn a_queued_continue_is_dropped_once_the_approval_is_answered() {
    let mut rig = at_approval();
    let at = approval_at(&rig);
    let _ = rig.queue_approve(at.clone());
    assert!(rig.drive.queued_return_at().is_some());
    let fx = rig.approve(at);
    let _ = rig.until(fx, |rig, _| rig.submitted());
    assert!(rig.drive.queued_return_at().is_none());
    assert!(!rig.drive.gives_place());
}

/// A step of the workflow naming the agent's own mode, under a ceiling
/// below Everything, fails the run at its visit, before its prompt.
#[test]
fn a_steps_own_mode_under_a_ceiling_fails_the_run_at_its_visit() {
    use crate::chat::Permissions;
    let mut template = checkout();
    match &mut template.steps[0].kind {
        StepKind::Agent { mode, .. } => *mode = Some("code".into()),
        other @ (StepKind::Review { .. }
        | StepKind::Command { .. }
        | StepKind::Approval { .. }
        | StepKind::Push
        | StepKind::PullRequest
        | StepKind::StatusChecks { .. }) => panic!("an agent step first: {other:?}"),
    }
    let (mut chat, rx) = with_modes(&["default", "code"]);
    chat.set_board(Some(Permissions::Auto), true);
    let task = Task::new("t1".into(), template, brief(), setup(None));
    let mut run = task.runs[0].clone();
    let first = run.resume(0);
    let (mut rig, _) = Rig::start_run(run, first, (chat, rx));
    rig.on(Input::Pinned(Ok("c0".into())));
    let fx = rig.on(Input::Measured(Ok(mark("a", "d0"))));
    assert!(
        failed(&fx).is_some_and(|why| why.contains("own mode `code`")),
        "{fx:?}"
    );
    assert!(!rig.submitted());
}

/// Revise pressed with no place on the team waits for one with its note,
/// then sends the work back; given its place, the run holds it.
#[test]
fn a_queued_revise_waits_for_a_place_then_goes_back() {
    let (mut rig, _) = at_review();
    let fx = rig.open(review());
    rig.until(fx, |_, _| false);
    let at = approval_at(&rig);
    let fx = rig
        .call(|drive, _, now| drive.queue_return(Return::Revise(at.clone(), "Again.".into()), now));
    assert!(names(&fx).contains(&"Refresh"), "{fx:?}");
    assert!(!rig.drive.waits_on_person(true), "it waits for a place");
    assert!(rig.drive.gives_place());
    assert_eq!(
        rig.drive.take_queued_return(),
        Some(Return::Revise(at.clone(), "Again.".into()))
    );
    assert!(!rig.drive.gives_place(), "its place is its own once given");
    let fx = rig.call(|drive, chat, now| drive.revise(at, "Again.".into(), chat, now));
    let fx = rig.until(fx, |rig, _| rig.chat.prompted_beyond(1));
    assert!(rig.chat.prompted_beyond(1), "the work went back: {fx:?}");
}
