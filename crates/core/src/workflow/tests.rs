use super::template::SCHEMA_VERSION;
use super::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn brief() -> Brief {
    Brief {
        title: "Fix the thing".into(),
        body: "It is broken.".into(),
        instructions: None,
        closes: None,
    }
}

fn setup(check: Option<&str>) -> Setup {
    Setup {
        repo: PathBuf::from("/repo"),
        dir: PathBuf::from("/repo"),
        branch: None,
        agent: None,
        check: check.map(str::to_string),
        permissions: None,
        plan: None,
        mode: None,
        forge: None,
    }
}

/// The shipped checkout template: plan, approve, implement, verify.
fn checkout() -> Template {
    builtin::all().remove(0)
}

fn mark(head: &str, digest: &str) -> Mark {
    Mark {
        head: head.into(),
        digests: vec![digest.into()],
    }
}

fn facts(head: &str, dirty: bool, commits: u64, digest: &str) -> Facts {
    Facts {
        head: head.into(),
        dirty,
        commits,
        digest: digest.into(),
    }
}

fn prompt_of(action: Action) -> String {
    match action {
        Action::Prompt(text) => text,
        other => panic!("expected a prompt, got {other:?}"),
    }
}

/// A run of `template`, started: what `Run::new` and `Run::resume` do for a
/// task that found its place free.
fn begin(id: String, template: Template, brief: Brief, setup: Setup) -> (Run, Action) {
    let mut run = Run::new(id, template, brief, setup);
    let first = run.resume(0);
    (run, first)
}

/// A checkout run past its plan and at its approval.
fn at_approval() -> Run {
    let (mut run, first) = begin("1".into(), checkout(), brief(), setup(Some("make check")));
    assert_eq!(first, Action::Measure);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0),
        Action::AwaitApproval
    );
    run
}

/// A command that passed on `commit`.
fn passed(commit: Option<String>) -> CommandResult {
    CommandResult {
        passed: true,
        exit: Some(0),
        tail: "ok".into(),
        commit,
        digest: Some("d1".into()),
    }
}

/// A command that failed, printing `tail`.
fn failed(tail: String) -> CommandResult {
    CommandResult {
        passed: false,
        exit: Some(1),
        tail,
        commit: Some("a".into()),
        digest: Some("d1".into()),
    }
}

/// What a run writes down is stamped with the time it was told, never a
/// clock of its own: a replay of the same moves stamps the same.
#[test]
fn a_run_stamps_what_it_was_told() {
    let mut run = Run::new("1".into(), checkout(), brief(), setup(Some("make check")));
    run.resume(100);
    prompt_of(run.measured(mark("a", "d0"), 200));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 300);
    let stamps: Vec<u64> = run.history.iter().map(|t| t.at).collect();
    assert_eq!(stamps, [100, 200, 300]);
    let visits: Vec<(u64, Option<u64>)> = run
        .visits()
        .iter()
        .map(|v| (v.started_at, v.ended_at))
        .collect();
    assert_eq!(visits, [(100, Some(300)), (300, None)]);
}

/// A command step's visit keeps how its command came out, a pass as well as
/// a failure, with the work it ran on.
#[test]
fn a_command_visit_keeps_its_result() {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::RunCommand("make check".into())
    );
    run.command_finished(failed("test failed: x".into()), 0);
    let failed_visit = run.visits().iter().rfind(|v| v.step == "verify").unwrap();
    let kept = failed_visit.command.as_ref().unwrap();
    assert!(!kept.passed);
    assert_eq!(kept.tail, "test failed: x");
    prompt_of(run.measured(mark("a", "d1"), 0));
    run.turn_ended(&facts("a", true, 0, "d2"), "", 0);
    run.command_finished(passed(Some("a".into())), 0);
    let passed_visit = run.visits().iter().rfind(|v| v.step == "verify").unwrap();
    let kept = passed_visit.command.as_ref().unwrap();
    assert!(kept.passed);
    assert_eq!(kept.tail, "ok", "a pass keeps its output too");
    assert_eq!(kept.digest.as_deref(), Some("d1"));
}

/// A failed run keeps what it failed on: no check command is a preflight
/// block found late, a forge failure is the forge's, the rest is other.
#[test]
fn a_failed_run_keeps_what_it_failed_on() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0);
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(matches!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::Finish(Outcome::Failed(_))
    ));
    assert_eq!(run.failed_on(), Some(Failure::Configuration));

    let mut run = at_approval();
    run.failed(
        "the agent did not take the prompt".into(),
        Failure::Other,
        0,
    );
    assert_eq!(run.failed_on(), Some(Failure::Other));

    let mut run = at_approval();
    run.stopped(Stop::ByPerson, 0);
    assert_eq!(
        run.failed_on(),
        None,
        "only a failed run failed on something"
    );
}

/// A run from before the kind was kept reads as failed on something other.
#[test]
fn a_failure_with_no_kind_kept_reads_as_other() {
    let mut run = at_approval();
    run.failed("boom".into(), Failure::Forge, 0);
    let mut json = serde_json::to_value(&run).unwrap();
    assert_eq!(json["failure"], "forge");
    json.as_object_mut().unwrap().remove("failure");
    let back: Run = serde_json::from_value(json).unwrap();
    assert_eq!(back.failed_on(), Some(Failure::Other));
}

/// Approve what `run` waits on, as a press drawn from it now does.
fn approve(run: &mut Run) -> Action {
    match run.approval_at() {
        Some(at) => run.approved(&at, 0),
        None => Action::Idle,
    }
}

/// Send what `run` waits on back with `note`, as a press drawn from it now
/// does.
fn revise(run: &mut Run, note: &str) -> Action {
    match run.approval_at() {
        Some(at) => run.revised(&at, note.to_string(), 0),
        None => Action::Idle,
    }
}

/// Window A reads the plan, B revises it, the plan runs again and waits at a
/// new approval visit: A's *Continue* names a visit that is no longer open,
/// and approves nothing it did not read.
#[test]
fn an_approval_drawn_from_a_closed_visit_is_refused() {
    let mut run = at_approval();
    let read_by_a = run.approval_at().unwrap();
    assert_eq!(read_by_a.run, "1");
    assert_eq!(
        run.revised(&read_by_a.clone(), "Smaller, please.".into(), 0),
        Action::Measure
    );
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("a", false, 0, "d0"), "A smaller plan.", 0),
        Action::AwaitApproval
    );
    let now = run.approval_at().unwrap();
    assert_ne!(now.visit, read_by_a.visit, "the plan waits at a new visit");
    assert_eq!(run.approved(&read_by_a, 0), Action::Idle);
    assert_eq!(
        run.revised(&read_by_a, "Again.".into(), 0),
        Action::Idle,
        "a revision is refused the same way"
    );
    assert!(run.awaiting_approval(), "the run has not moved");
    assert_eq!(run.approved(&now, 0), Action::Measure);
}

/// A double press, or a second press held while the next step's mark was
/// pinned, names the visit the first one closed.
#[test]
fn a_second_press_of_continue_approves_nothing() {
    let mut run = at_approval();
    let at = run.approval_at().unwrap();
    assert_eq!(run.approved(&at, 0), Action::Measure);
    assert_eq!(run.approved(&at, 0), Action::Idle);
    assert_eq!(run.revised(&at, "Late.".into(), 0), Action::Idle);
    assert_eq!(run.current().unwrap().id, "implement");
    assert!(run.approval_at().is_none(), "nothing waits on a person");
}

/// A run cut off while it waited has nothing to approve; it is resumed.
#[test]
fn an_approval_of_a_run_cut_off_is_refused() {
    let mut run = at_approval();
    let at = run.approval_at().unwrap();
    assert!(matches!(run.stopped(Stop::LinkLost, 0), Action::Finish(o) if o.resumable()));
    assert_eq!(run.approved(&at, 0), Action::Idle);
    assert!(run.approval_at().is_none());
}

/// Visit ids count from 1 in every run: a press drawn from an earlier run of
/// the same task, at a visit with the same number, is refused by its run.
#[test]
fn an_approval_drawn_from_an_earlier_run_is_refused() {
    let mut first = at_approval();
    let old = first.approval_at().unwrap();
    first.stopped(Stop::TimedOut, 0);
    let mut next = Run::retry_of(&first, "2".into(), first.template.clone(), Some("plan"));
    assert_eq!(next.resume(0), Action::Measure);
    prompt_of(next.measured(mark("a", "d0"), 0));
    assert_eq!(
        next.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0),
        Action::AwaitApproval
    );
    let now = next.approval_at().unwrap();
    assert_eq!(now.visit, old.visit, "the same number in another run");
    assert_eq!(next.approved(&old, 0), Action::Idle);
    assert_eq!(next.revised(&old, "No.".into(), 0), Action::Idle);
    assert_eq!(next.approved(&now, 0), Action::Measure);
}

#[test]
fn every_shipped_template_parses_and_validates() {
    let all = builtin::all();
    assert_eq!(all.len(), 4);
    for template in &all {
        assert_eq!(validate(template), [], "{}", template.name);
    }
    assert_eq!(all[0].place, Place::Checkout);
    assert_eq!(all[1].place, Place::Worktree);
    assert_eq!(all[2].place, Place::Worktree);
    assert_eq!(all[2].id, "builtin:issue");
}

#[test]
fn the_board_team_workflow_reviews_one_task_at_a_time() {
    let t = builtin::all().remove(3);
    assert_eq!(t.id, "builtin:board");
    assert_eq!(validate(&t), []);
    assert_eq!(t.schema_version_needed(), 2);
    assert_eq!(t.place, Place::Worktree);
    let review = t.steps.iter().find(|s| s.id == "review").unwrap();
    assert!(matches!(&review.kind, StepKind::Review { of, .. } if of == "implement"));
    assert_eq!(review.limit, Some(1));
    assert!(crate::board::usable(Some(&t)).is_ok());
}

#[test]
fn a_template_survives_a_round_trip_through_toml() {
    let template = checkout();
    let text = toml::to_string_pretty(&template).unwrap();
    assert_eq!(store::parse(&text).unwrap(), template);
}

#[test]
fn an_agent_step_reads_and_writes_its_settings() {
    let mut t = checkout();
    let StepKind::Agent { mode, options, .. } = &mut t.steps[0].kind else {
        panic!("the first step of checkout() is an agent step")
    };
    *mode = Some("code".to_string());
    options.insert("model".to_string(), "strong".to_string());
    options.insert("fast".to_string(), "on".to_string());
    let text = toml::to_string_pretty(&t).unwrap();
    let t = store::parse(&text).unwrap();
    let StepKind::Agent { mode, options, .. } = &t.steps[0].kind else {
        panic!("the first step of checkout() is an agent step")
    };
    assert_eq!(mode.as_deref(), Some("code"));
    assert_eq!(options.get("model").map(String::as_str), Some("strong"));
    assert_eq!(store::parse(&toml::to_string(&t).unwrap()).unwrap(), t);
}

#[test]
fn an_agent_step_without_settings_writes_no_keys() {
    let text = toml::to_string(&checkout()).unwrap();
    assert!(!text.contains("mode") && !text.contains("options"));
}

#[test]
fn settings_on_a_command_step_do_not_read() {
    // `verify` is the earlier command step; `mode` reads on an agent step
    // only, so this key is one the parser never kept.
    let text = toml::to_string_pretty(&checkout()).unwrap();
    let with_mode = text.replacen(
        "on_fail = \"implement\"",
        "on_fail = \"implement\"\nmode = \"plan\"",
        1,
    );
    assert!(store::parse(&with_mode)
        .unwrap_err()
        .contains("a key `steps[3].mode` that onehand does not read"));
}

#[test]
fn validate_names_each_kind_of_problem() {
    let said =
        |t: &Template| -> Vec<String> { validate(t).iter().map(|p| p.to_string()).collect() };
    let has = |t: &Template, part: &str| {
        let all = said(t);
        assert!(
            all.iter().any(|s| s.contains(part)),
            "{part:?} not in {all:?}"
        );
    };

    let mut t = Template::blank("");
    t.timeout = "soon".into();
    t.schema_version = SCHEMA_VERSION + 1;
    has(&t, "no name");
    has(&t, "no steps");
    has(&t, "timeout");
    has(&t, "schema");

    let mut t = checkout();
    t.steps[2].id = "plan".into();
    has(&t, "used by an earlier step");
    t.steps[2].id = "Bad Id".into();
    has(&t, "must be lowercase");

    let mut t = checkout();
    if let StepKind::Agent { prompt, .. } = &mut t.steps[0].kind {
        prompt.push_str(" {nonsense} {output.implement} and code {} { x }");
    }
    has(&t, "`{nonsense}`, which is no variable");
    has(&t, "`{output.implement}`, which is no earlier step");
    assert_eq!(said(&t).len(), 2, "braces that are not names are text");

    let mut t = checkout();
    if let StepKind::Agent { keep_answer, .. } = &mut t.steps[0].kind {
        *keep_answer = false;
    }
    has(&t, "keeps no answer");

    // A step pointing at no step yet says to pick one, not a blank name.
    let mut t = checkout();
    t.steps[3].kind = StepKind::Approval { of: String::new() };
    has(
        &t,
        "it approves no step yet: pick the agent step it approves",
    );
    t.steps[3].kind = StepKind::Command {
        command: None,
        on_fail: String::new(),
        timeout: None,
    };
    has(
        &t,
        "on failure it goes back to no step yet: pick the agent step",
    );

    let mut t = checkout();
    t.steps[3].kind = StepKind::Command {
        command: Some(" ".into()),
        on_fail: "approve".into(),
        timeout: None,
    };
    has(&t, "command is blank");
    has(&t, "no earlier agent step");

    let mut t = checkout();
    if let StepKind::Agent { gates, .. } = &mut t.steps[2].kind {
        gates.push(GateKind::Committed);
        gates.push(GateKind::CodeUnchanged);
    }
    has(&t, "cannot hold in a checkout");
    has(&t, "both changed and unchanged");

    let mut t = checkout();
    if let StepKind::Agent { mode, .. } = &mut t.steps[0].kind {
        *mode = Some(String::new());
    }
    has(&t, "Step 1: its mode is empty");

    let mut t = checkout();
    if let StepKind::Agent { options, .. } = &mut t.steps[0].kind {
        options.insert(String::new(), "x".into());
    }
    has(&t, "Step 1: an option has no name");

    let mut t = checkout();
    if let StepKind::Agent { options, .. } = &mut t.steps[0].kind {
        options.insert("effort".into(), String::new());
    }
    has(&t, "Step 1: the option effort has no value");

    let mut t = checkout();
    if let StepKind::Agent { options, .. } = &mut t.steps[0].kind {
        options.insert("mode".into(), "plan".into());
    }
    has(
        &t,
        "Step 1: the mode is set with mode, not among the options",
    );

    let mut t = checkout();
    if let StepKind::Agent { prompt, .. } = &mut t.steps[0].kind {
        prompt.push_str(" {check_output}");
    }
    if let StepKind::Agent { prompt, .. } = &mut t.steps[2].kind {
        prompt.push_str(" {check_output} {revise}");
    }
    let all = said(&t);
    assert_eq!(all.len(), 2, "{all:?}");
    has(
        &t,
        "Step 1: its prompt names `{check_output}`, but no later command or status checks step",
    );
    has(
        &t,
        "Step 3: its prompt names `{revise}`, but no later approval",
    );

    let mut t = checkout();
    if let StepKind::Agent { prompt, .. } = &mut t.steps[0].kind {
        prompt.push_str(" {revise}");
    }
    assert_eq!(said(&t), Vec::<String>::new(), "the approval sends it back");

    let mut t = builtin::all().remove(1);
    if let StepKind::Agent { gates, .. } = &mut t.steps[1].kind {
        gates.retain(|gate| *gate != GateKind::Committed);
    }
    has(&t, "no agent step has the gate Committed");

    let mut t = checkout();
    t.steps[2].label = " Plan ".into();
    has(&t, "Step 3: its label `Plan` is used by an earlier step");
    let mut t = checkout();
    t.steps.push(StepSpec {
        limit: None,
        id: "push".into(),
        label: "Push".into(),
        kind: StepKind::Push,
    });
    has(&t, "only a workflow on a worktree");

    let mut t = builtin::all().remove(2);
    t.steps
        .retain(|step| step.id != "verify" && step.id != "push");
    if let Some(StepSpec {
        kind: StepKind::StatusChecks { on_fail, wait },
        ..
    }) = t.steps.last_mut()
    {
        *on_fail = "plan_x".into();
        *wait = "later".into();
    }
    has(&t, "no earlier step pushes");
    has(&t, "on failure it goes back to `plan_x`");
    has(&t, "its wait `later`");

    let mut t = builtin::all().remove(2);
    t.steps
        .retain(|step| step.id != "verify" && step.id != "pull_request");
    has(&t, "no earlier step is a command");
    has(&t, "no earlier step opens one");
}

#[test]
fn a_prompt_is_filled_in_and_told_where_it_works_and_what_is_checked() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(text.contains("Title: Fix the thing\n\nIt is broken."));
    assert!(!text.contains("{brief}"));
    assert!(text.contains("You are in this checkout"));
    assert!(text.contains("Do not edit any file or commit"));
    assert!(!text.contains("Instructions from the person"));

    let mut with = brief();
    with.instructions = Some("Keep it small.".into());
    let (mut run, _) = begin("1".into(), checkout(), with, setup(None));
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(
        text.contains("> Keep it small."),
        "instructions are added when not placed"
    );
}

#[test]
fn an_agent_step_passes_on_its_gates_and_keeps_its_answer() {
    let mut run = at_approval();
    assert!(run.awaiting_approval());
    assert_eq!(run.outputs["plan"], "The plan.");
    assert_eq!(approve(&mut run), Action::Measure);
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(
        text.contains("The plan."),
        "the plan is carried into the change"
    );
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::RunCommand("make check".into())
    );
    assert_eq!(
        run.command_finished(passed(Some("a".into())), 0),
        Action::Finish(Outcome::Done)
    );
    assert_eq!(run.marks.verified_at.as_deref(), Some("a"));
    assert!(run.over());
    let done = Outcome::Done.said();
    assert_eq!(
        run.visits.last().unwrap().why.as_deref(),
        Some(done.as_str())
    );
}

#[test]
fn a_missed_gate_carries_on_and_too_many_exhaust_the_step() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    prompt_of(run.measured(mark("a", "d0"), 0));
    for missed in 1..=3 {
        let text = prompt_of(run.turn_ended(&facts("a", false, 0, "d0"), "  ", 0));
        assert!(text.contains("gave no answer"), "{text}");
        assert_eq!(run.misses, missed);
    }
    assert_eq!(
        run.turn_ended(&facts("a", false, 0, "d0"), "", 0),
        Action::Finish(Outcome::Exhausted {
            step: "Plan".into()
        })
    );
}

#[test]
fn a_change_in_a_checkout_plan_is_measured_again_so_a_persons_edit_may_stay() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    prompt_of(run.measured(mark("a", "d0"), 0));
    // The plan turn left the checkout changed: perhaps the person's edit.
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "The plan.", 0),
        Action::Measure
    );
    let text = prompt_of(run.measured(mark("a", "d1"), 0));
    assert!(text.contains("leave every change that is not yours"));
    // As the step found it or as that turn left it both pass now.
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "The plan.", 0),
        Action::AwaitApproval
    );
}

#[test]
fn a_failed_command_goes_back_with_its_output_and_keeps_counting() {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", true, 0, "d1"), "", 0);
    assert_eq!(
        run.command_finished(failed("test failed: x".into()), 0),
        Action::Measure
    );
    assert_eq!(run.current().unwrap().id, "implement");
    let text = prompt_of(run.measured(mark("a", "d1"), 0));
    assert!(text.contains("What onehand checked failed:\n\n```\ntest failed: x\n```"));
    // Back and forth between the change and the check is bounded too.
    for n in 2..4 {
        let digest = format!("d{n}");
        run.turn_ended(&facts("a", true, 0, &digest), "", 0);
        run.command_finished(failed("again".into()), 0);
        prompt_of(run.measured(mark("a", &digest), 0));
    }
    run.turn_ended(&facts("a", true, 0, "d9"), "", 0);
    assert!(matches!(
        run.command_finished(failed("again".into()), 0),
        Action::Finish(Outcome::Exhausted { .. })
    ));
}

#[test]
fn a_revision_sends_the_plan_back_with_the_note_and_the_old_plan() {
    let mut run = at_approval();
    assert_eq!(revise(&mut run, "Smaller, please."), Action::Measure);
    assert_eq!(run.current().unwrap().id, "plan");
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(text.contains("> Smaller, please."));
    assert!(text.contains("> The plan."));
    assert_eq!(
        run.turn_ended(&facts("a", false, 0, "d0"), "A smaller plan.", 0),
        Action::AwaitApproval
    );
    assert_eq!(run.revise, None);
    assert_eq!(run.outputs["plan"], "A smaller plan.");
    assert_eq!(run.misses, 0, "a revision is not a miss");
}

/// Finding #1 of the closed pull request: a Stop ends the run whatever it was
/// waiting for, and the turn it cut short is never judged.
#[test]
fn every_stop_ends_the_run_without_judging_the_turn() {
    for stop in [
        Stop::ByPerson,
        Stop::TakenOver,
        Stop::TimedOut,
        Stop::LinkLost,
        Stop::Closed,
    ] {
        let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
        prompt_of(run.measured(mark("a", "d0"), 0));
        assert_eq!(run.stopped(stop, 0), Action::Finish(Outcome::Stopped(stop)));
        assert!(run.outputs.is_empty(), "a cut-short plan is not kept");
        // The turn ending after the Stop changes nothing.
        assert_eq!(
            run.turn_ended(&facts("a", false, 0, "d0"), "Half a plan", 0),
            Action::Idle
        );
        assert_eq!(run.stopped(stop, 0), Action::Idle);
        assert_eq!(run.current().unwrap().id, "plan");
    }
    let mut run = at_approval();
    assert!(matches!(run.stopped(Stop::ByPerson, 0), Action::Finish(_)));
    assert_eq!(approve(&mut run), Action::Idle);
}

/// Finding #3: a resumed run keeps the mark its step was measured from, so
/// work done before the restart still counts.
#[test]
fn resume_keeps_where_the_step_started() {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    let text = serde_json::to_string(&run).unwrap();
    let mut back: Run = serde_json::from_str(&text).unwrap();
    assert!(!back.awaiting_turn(), "what it waits for is not kept");
    let prompt = prompt_of(back.resume(0));
    assert!(prompt.contains("This step is the change"));
    assert_eq!(back.marks.step_from, Some(mark("a", "d0")));
    // The change made before the restart passes the gate.
    assert_eq!(
        back.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::RunCommand("make check".into())
    );

    // A run waiting for its approval waits again; one restarted before its
    // step was measured measures.
    let mut waiting: Run =
        serde_json::from_str(&serde_json::to_string(&at_approval()).unwrap()).unwrap();
    assert_eq!(waiting.resume(0), Action::AwaitApproval);
    // What it waits on comes back with it, for the new session to show.
    let (step, answer) = waiting.under_review().unwrap();
    assert_eq!((step.id.as_str(), answer), ("plan", "The plan."));
    approve(&mut waiting);
    assert!(waiting.under_review().is_none());
    let (fresh, _) = begin("1".into(), checkout(), brief(), setup(None));
    let mut fresh: Run = serde_json::from_str(&serde_json::to_string(&fresh).unwrap()).unwrap();
    assert_eq!(fresh.resume(0), Action::Measure);
}

/// A run parked in this process, its agent gone or its session closed,
/// resumes without a trip through its file.
#[test]
fn a_run_parked_in_this_process_resumes() {
    for stop in [Stop::LinkLost, Stop::Closed] {
        let mut run = at_approval();
        approve(&mut run);
        prompt_of(run.measured(mark("a", "d0"), 0));
        assert!(matches!(run.stopped(stop, 0), Action::Finish(outcome) if outcome.resumable()));
        let mut parked = run.clone();
        assert!(prompt_of(parked.resume(0)).contains("This step is the change"));
    }
    // A run that ended on its own outcome does not come back.
    let mut run = at_approval();
    assert!(!matches!(run.stopped(Stop::ByPerson, 0), Action::Finish(o) if o.resumable()));
    assert_eq!(run.resume(0), Action::Idle);
}

#[test]
fn a_template_needs_a_check_command_only_for_a_command_step_naming_none() {
    assert!(checkout().needs_check());
    let mut named = checkout();
    named.steps[3].kind = StepKind::Command {
        command: Some("make check".into()),
        on_fail: "implement".into(),
        timeout: None,
    };
    assert!(!named.needs_check());
    named.steps.pop();
    assert!(!named.needs_check());
}

/// A workflow that needs the project's check command, run where there is
/// none, says which workflow; anything else runs.
#[test]
fn a_template_lacking_its_check_command_names_itself() {
    let needs = checkout();
    let why = needs
        .lacks_check(false)
        .expect("no check command, and it needs one");
    assert!(why.contains(&format!("`{}`", needs.name)), "{why}");
    assert_eq!(needs.lacks_check(true), None);
    let mut named = checkout();
    named.steps[3].kind = StepKind::Command {
        command: Some("make check".into()),
        on_fail: "implement".into(),
        timeout: None,
    };
    assert_eq!(named.lacks_check(false), None);
}

/// A timeout that does not read gives a run what a new workflow is given.
#[test]
fn a_timeout_that_does_not_read_falls_back_to_a_new_workflows() {
    let mut template = checkout();
    template.timeout = "10m".into();
    assert_eq!(template.timeout_limit(), Some(Duration::from_secs(10 * 60)));
    template.timeout = "soon".into();
    let fresh = Template::blank("new").timeout_limit();
    assert_eq!(template.timeout_limit(), fresh);
    assert_eq!(fresh, Some(Duration::from_secs(45 * 60)));
}

/// What a retry keeps is said the same way whether it changed or not.
#[test]
fn a_kept_field_reads_the_same_as_its_change() {
    let prev = failed_at_push();
    let now = Current {
        agent: Some("codex".into()),
        ..same_now()
    };
    let plan = Run::with_current(&prev, Ok(packaged()), &now, false).unwrap();
    let change = &plan.changes[0];
    assert_eq!(change.field, Field::Agent);
    assert_eq!(change.old, Field::Agent.shown(&prev.template, &prev.setup));
    assert_eq!(Field::Agent.label(), "Agent");
}

#[test]
fn a_run_keeps_the_template_it_began_with() {
    let mut template = checkout();
    let (run, _) = begin("1".into(), template.clone(), brief(), setup(None));
    template.steps.remove(1);
    template.name = "Edited".into();
    assert_eq!(run.template, checkout());
}

#[test]
fn a_command_step_with_no_command_and_no_check_fails() {
    let mut run = at_approval();
    run.setup.check = None;
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(matches!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::Finish(Outcome::Failed(_))
    ));
}

#[test]
fn every_move_is_in_the_history() {
    let mut run = at_approval();
    approve(&mut run);
    let moves: Vec<(&str, &str)> = run
        .history
        .iter()
        .filter(|t| t.from != t.to)
        .map(|t| (t.from.as_str(), t.to.as_str()))
        .collect();
    assert_eq!(
        moves,
        [
            ("start", "plan"),
            ("plan", "approve"),
            ("approve", "implement")
        ]
    );
}

#[test]
fn a_run_not_started_has_no_visits_and_starts_on_resume() {
    let mut run = Run::new("1".into(), checkout(), brief(), setup(None));
    assert!(run.visits.is_empty() && run.history.is_empty() && !run.over());
    assert_eq!(run.resume(0), Action::Measure);
    assert_eq!(run.visits.len(), 1);
    assert_eq!(run.visits[0].step, "plan");
    assert_eq!(run.history[0].from, "start");
}

#[test]
fn going_back_is_a_new_visit_and_each_keeps_how_it_came_out() {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", true, 0, "d1"), "", 0);
    run.command_finished(failed("test failed".into()), 0);
    let steps: Vec<&str> = run.visits.iter().map(|v| v.step.as_str()).collect();
    assert_eq!(
        steps,
        ["plan", "approve", "implement", "verify", "implement"]
    );
    let ids: Vec<u32> = run.visits.iter().map(|v| v.id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5]);
    assert_eq!(run.visits[0].output.as_deref(), Some("The plan."));
    assert_eq!(run.visits[0].why.as_deref(), Some("its gates held"));
    assert_eq!(run.visits[3].output.as_deref(), Some("test failed"));
    assert_eq!(run.visits[3].why.as_deref(), Some("the command failed"));
    assert!(run.visits[4].ended_at.is_none(), "the last is the open one");

    run.stopped(Stop::ByPerson, 0);
    let said = Outcome::Stopped(Stop::ByPerson).said();
    // A Stop may come from a person or a tool, so it gives no reason.
    assert_eq!(said, "Workflow stopped");
    assert_eq!(run.visits[4].why.as_deref(), Some(said.as_str()));
}

#[test]
fn resume_closes_the_cut_off_visit_and_opens_one_of_the_same_step() {
    let mut run = at_approval();
    // As a restart finds it: nothing ended the visit.
    let mut back: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(back.resume(0), Action::AwaitApproval);
    assert_eq!(back.visits.len(), 3);
    assert_eq!(back.visits[1].why.as_deref(), Some("interrupted"));
    assert_eq!(back.visits[2].step, "approve");

    // Stopped by its agent going: the visit was ended then, and resume opens
    // the next one.
    run.stopped(Stop::LinkLost, 0);
    assert_eq!(run.resume(0), Action::AwaitApproval);
    assert_eq!(run.visits.len(), 3);
    assert_ne!(run.visits[1].why.as_deref(), Some("interrupted"));
    assert_eq!(run.outcome, None, "a resumed run has not ended");
}

#[test]
fn one_commit_pins_a_visits_end_and_the_next_ones_start() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    assert_eq!(run.boundaries(), [(1, false)]);
    run.pinned("c1", 0);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0);
    assert_eq!(run.boundaries(), [(1, false), (1, true), (2, false)]);
    run.pinned("c2", 1);
    assert_eq!(run.visits[0].start.as_deref(), Some("c1"));
    assert_eq!(run.visits[0].end.as_deref(), Some("c2"));
    assert_eq!(run.visits[1].start.as_deref(), Some("c2"));
    assert_eq!(run.visits[1].end, None);
}

/// A mark lost when the app quit before it landed is pinned again on resume,
/// never counted as made.
#[test]
fn a_boundary_counts_as_pinned_only_up_to_the_last_one_that_landed() {
    let (mut run, _) = begin("1".into(), checkout(), brief(), setup(None));
    assert_eq!(run.pinned_count(), 0);
    run.pinned("c1", 0);
    assert_eq!(run.pinned_count(), 1);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.stopped(Stop::Closed, 0);
    assert_eq!(run.boundaries().len(), 2);
    assert_eq!(run.pinned_count(), 1, "the end mark never landed");
    run.pinned("c2", 1);
    assert_eq!(run.pinned_count(), 2);
}

#[test]
fn the_outcome_is_kept_and_an_old_run_without_it_still_loads() {
    let mut run = at_approval();
    run.stopped(Stop::TimedOut, 0);
    let mut back: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(back.outcome, Some(Outcome::Stopped(Stop::TimedOut)));
    assert!(back.over());
    assert_eq!(back.resume(0), Action::Idle, "a timeout is not resumed");

    let mut old = serde_json::to_value(at_approval()).unwrap();
    let fields = old.as_object_mut().unwrap();
    fields.remove("visits");
    fields.remove("outcome");
    let mut old: Run = serde_json::from_value(old).unwrap();
    assert!(old.visits.is_empty() && !old.over());
    assert_eq!(old.resume(0), Action::AwaitApproval);
}

/// What the agent came up running is kept the first time it is told; a
/// later call does not replace it.
#[test]
fn the_start_is_kept_once() {
    let mut run = at_approval();
    let first = Settings {
        permissions: None,
        plan: None,
        mode: Some("plan".into()),
        options: BTreeMap::from([("model".to_string(), "opus".to_string())]),
    };
    run.start_settings(first.clone());
    assert_eq!(run.started_with, Some(first.clone()));
    run.start_settings(Settings {
        permissions: None,
        plan: None,
        mode: Some("code".into()),
        options: BTreeMap::new(),
    });
    assert_eq!(
        run.started_with,
        Some(first),
        "the second call did not replace it"
    );
}

/// What a visit ran with is set on the open visit, survives a round trip
/// through its file, and with no open visit does nothing.
#[test]
fn a_visit_keeps_what_it_ran_with() {
    let mut run = at_approval();
    let settings = Settings {
        permissions: None,
        plan: None,
        mode: Some("plan".into()),
        options: BTreeMap::from([("effort".to_string(), "high".to_string())]),
    };
    run.ran_with(settings.clone());
    assert_eq!(run.visits.last().unwrap().ran_with, Some(settings.clone()));
    let back: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(back.visits.last().unwrap().ran_with, Some(settings));

    let mut none_open = at_approval();
    none_open.stopped(Stop::ByPerson, 0);
    none_open.ran_with(Settings::default());
    assert_eq!(none_open.visits.last().unwrap().ran_with, None);
}

/// A run from before it kept its starting settings, or a visit what it ran
/// with, reads with both `None`.
#[test]
fn a_run_from_before_settings_reads() {
    let mut run = at_approval();
    run.start_settings(Settings {
        permissions: None,
        plan: None,
        mode: Some("plan".into()),
        options: BTreeMap::new(),
    });
    run.ran_with(Settings {
        permissions: None,
        plan: None,
        mode: Some("plan".into()),
        options: BTreeMap::new(),
    });
    let mut json = serde_json::to_value(&run).unwrap();
    json.as_object_mut().unwrap().remove("started_with");
    for visit in json["visits"].as_array_mut().unwrap() {
        visit.as_object_mut().unwrap().remove("ran_with");
    }
    let back: Run = serde_json::from_value(json).unwrap();
    assert_eq!(back.started_with, None);
    assert!(back.visits.iter().all(|v| v.ran_with.is_none()));
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("onehand-workflow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_template_written_by_a_newer_onehand_is_refused_and_never_written_over() {
    let dir = temp_dir("newer");
    let file = dir.join("future.toml");
    let text = format!(
        "schema_version = {}\nname = \"Future\"\n",
        SCHEMA_VERSION + 1
    );
    std::fs::write(&file, &text).unwrap();
    let loaded = store::load_all_blocking(&dir);
    assert!(loaded[0].1.as_ref().unwrap_err().contains("newer onehand"));
    assert!(store::save_blocking(&dir, Some(&file), &checkout()).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn templates_are_saved_one_file_each_under_their_name() {
    let dir = temp_dir("save");
    let first = store::save_blocking(&dir, None, &checkout()).unwrap().0;
    let second = store::save_blocking(&dir, None, &checkout()).unwrap().0;
    assert_eq!(first, dir.join("work-in-checkout.toml"));
    assert_eq!(second, dir.join("work-in-checkout-2.toml"));
    let mut renamed = checkout();
    renamed.name = "Renamed".into();
    assert_eq!(
        store::save_blocking(&dir, Some(&first), &renamed)
            .unwrap()
            .0,
        first
    );
    let loaded = store::load_all_blocking(&dir);
    assert_eq!(loaded.len(), 2);
    let (_, kept) = loaded.iter().find(|(path, _)| *path == first).unwrap();
    assert_eq!(kept.as_ref().unwrap().name, "Renamed");
    store::delete_blocking(&second).unwrap();
    assert_eq!(store::load_all_blocking(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_save_sets_the_id_and_counts_versions_of_what_changed() {
    let dir = temp_dir("versions");
    let (file, first) = store::save_blocking(&dir, None, &checkout()).unwrap();
    assert_eq!((first.id.as_str(), first.version), ("work-in-checkout", 1));

    let (_, same) = store::save_blocking(&dir, Some(&file), &first).unwrap();
    assert_eq!(same.version, 1, "nothing changed");

    let mut renamed = same.clone();
    renamed.name = "Renamed".into();
    // Whatever the caller says, the file's own id and version count.
    renamed.id = "elsewhere".into();
    renamed.version = 9;
    let (_, saved) = store::save_blocking(&dir, Some(&file), &renamed).unwrap();
    assert_eq!((saved.id.as_str(), saved.version), ("work-in-checkout", 2));
    let loaded = store::load_all_blocking(&dir);
    assert_eq!(loaded[0].1.as_ref().unwrap(), &saved);

    // A duplicate is a new file, and so a new id.
    let (_, copy) = store::save_blocking(&dir, None, &saved).unwrap();
    assert_eq!((copy.id.as_str(), copy.version), ("renamed", 1));

    // A file from before ids takes its file's name.
    let old = dir.join("old.toml");
    let text = toml::to_string_pretty(&checkout()).unwrap();
    let text: String = text
        .lines()
        .filter(|line| *line != "id = \"builtin:checkout\"" && !line.starts_with("version ="))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&old, text).unwrap();
    let loaded = store::load_all_blocking(&dir);
    let (_, read) = loaded.iter().find(|(path, _)| *path == old).unwrap();
    let read = read.as_ref().unwrap();
    assert_eq!((read.id.as_str(), read.version), ("old", 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_export_is_offered_under_the_name_as_a_file_name() {
    assert_eq!(store::export_name(&checkout()), "work-in-checkout.toml");
}

#[test]
fn a_key_onehand_does_not_read_is_refused() {
    let text = toml::to_string_pretty(&checkout()).unwrap();
    let top = format!("colour = \"red\"\n{text}");
    assert!(store::parse(&top)
        .unwrap_err()
        .contains("a key `colour` that onehand does not read"));
    let in_step = text.replacen("of = \"plan\"", "of = \"plan\"\ngate = \"x\"", 1);
    assert!(store::parse(&in_step)
        .unwrap_err()
        .contains("`steps[1].gate`"));
    assert!(store::parse(&text).is_ok());
}

/// A run's workflow is found again by its id, whatever it was renamed to;
/// one kept before ids by its name.
#[test]
fn a_workflow_is_found_again_by_its_id() {
    let mut snapshot = checkout();
    let mut later = snapshot.clone();
    later.name = "Renamed".into();
    later.version = 2;
    assert!(later.same_workflow(&snapshot), "found by id after a rename");
    later.id = "other".into();
    assert!(!later.same_workflow(&snapshot));
    snapshot.id.clear();
    assert!(checkout().same_workflow(&snapshot), "by name, before ids");
    assert!(!later.same_workflow(&snapshot));
}

#[test]
fn the_first_prompt_is_filled_with_the_brief_and_the_gates() {
    let text = first_prompt(&checkout(), &brief()).unwrap();
    assert!(text.contains("Title: Fix the thing\n\nIt is broken."));
    assert!(text.contains("Do not edit any file or commit"));
    assert!(first_prompt(&Template::blank("x"), &brief()).is_none());
}

#[test]
fn a_step_says_what_it_does_in_a_line() {
    let t = checkout();
    let said: Vec<String> = t.steps.iter().map(StepSpec::summary).collect();
    assert_eq!(
        said,
        [
            "Agent · Answered, Code unchanged · keeps its answer",
            "Approval of plan",
            "Agent · Code changed, Uncommitted",
            "Command · the project's check · back to implement on failure",
        ]
    );
}

#[test]
fn gates_read_the_work_against_the_mark() {
    let from = mark("a", "d0");
    let holds = |gate, f: &Facts, answer| facts::holds(gate, f, &from, answer);
    let same = facts("a", false, 0, "d0");
    let edited = facts("a", true, 0, "d1");
    let committed = facts("b", false, 1, "d0");
    assert!(holds(GateKind::Answered, &same, "yes") && !holds(GateKind::Answered, &same, " "));
    assert!(
        holds(GateKind::CodeUnchanged, &same, "") && !holds(GateKind::CodeUnchanged, &edited, "")
    );
    assert!(
        holds(GateKind::CodeChanged, &committed, "") && !holds(GateKind::CodeChanged, &same, "")
    );
    assert!(holds(GateKind::Committed, &committed, "") && !holds(GateKind::Committed, &edited, ""));
    assert!(
        holds(GateKind::Uncommitted, &edited, "") && !holds(GateKind::Uncommitted, &committed, "")
    );
}

#[test]
fn templates_move_to_the_new_directory_and_the_old_one_goes() {
    let root = temp_dir("migrate");
    let (old, new) = (root.join("old"), root.join("new"));
    std::fs::create_dir_all(&old).unwrap();
    let text = toml::to_string_pretty(&checkout()).unwrap();
    std::fs::write(old.join("plain.toml"), &text).unwrap();
    assert!(store::migrate_blocking(&old, &new).is_empty());
    assert_eq!(
        std::fs::read_to_string(new.join("plain.toml")).unwrap(),
        text
    );
    assert!(!old.exists());
    // A missing `old` is nothing to do.
    assert!(store::migrate_blocking(&old, &new).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_crash_between_the_write_and_the_removal_ends_with_one_copy() {
    let root = temp_dir("migrate-twice");
    let (old, new) = (root.join("old"), root.join("new"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    let text = toml::to_string_pretty(&checkout()).unwrap();
    // As a crash between the write and the removal leaves it.
    std::fs::write(old.join("same.toml"), &text).unwrap();
    std::fs::write(new.join("same.toml"), &text).unwrap();
    assert!(store::migrate_blocking(&old, &new).is_empty());
    assert_eq!(
        std::fs::read_to_string(new.join("same.toml")).unwrap(),
        text
    );
    assert!(!old.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_old_copy_that_differs_from_the_moved_one_is_kept_and_reported() {
    let root = temp_dir("migrate-differs");
    let (old, new) = (root.join("old"), root.join("new"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&new).unwrap();
    let moved = toml::to_string_pretty(&checkout()).unwrap();
    // An older build, finding nothing in `old`, saved an edit there.
    let mut edited = checkout();
    edited.name = "Edited".into();
    let edited = toml::to_string_pretty(&edited).unwrap();
    std::fs::write(new.join("same.toml"), &moved).unwrap();
    std::fs::write(old.join("same.toml"), &edited).unwrap();
    let problems = store::migrate_blocking(&old, &new);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(
        std::fs::read_to_string(old.join("same.toml")).unwrap(),
        edited
    );
    assert_eq!(
        std::fs::read_to_string(new.join("same.toml")).unwrap(),
        moved
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_template_this_build_cannot_read_stays_where_it_is() {
    let root = temp_dir("migrate-unreadable");
    let (old, new) = (root.join("old"), root.join("new"));
    std::fs::create_dir_all(&old).unwrap();
    let future = format!("schema_version = {}\n", SCHEMA_VERSION + 1);
    std::fs::write(old.join("future.toml"), &future).unwrap();
    std::fs::write(old.join("notes.txt"), "mine").unwrap();
    let problems = store::migrate_blocking(&old, &new);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(
        std::fs::read_to_string(old.join("future.toml")).unwrap(),
        future
    );
    assert!(old.join("notes.txt").exists());
    assert!(!new.join("future.toml").exists());
    // Nor is it removed when a file of the same name is already there.
    std::fs::create_dir_all(&new).unwrap();
    std::fs::write(new.join("future.toml"), "mine").unwrap();
    assert_eq!(store::migrate_blocking(&old, &new).len(), 1);
    assert_eq!(
        std::fs::read_to_string(old.join("future.toml")).unwrap(),
        future
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn an_old_directory_that_cannot_be_read_is_reported() {
    let root = temp_dir("migrate-unlistable");
    // Something is at `old`, but it cannot be listed.
    let (old, new) = (root.join("old"), root.join("new"));
    std::fs::write(&old, "not a directory").unwrap();
    let problems = store::migrate_blocking(&old, &new);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(old.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_an_ending_nobody_chose_needs_attention() {
    for (outcome, needs) in [
        (Outcome::Done, false),
        (Outcome::Stopped(Stop::ByPerson), false),
        (Outcome::Stopped(Stop::TakenOver), false),
        (Outcome::Stopped(Stop::TimedOut), true),
        (Outcome::Stopped(Stop::LinkLost), true),
        (Outcome::Stopped(Stop::Closed), true),
        (Outcome::Exhausted { step: "x".into() }, true),
        (Outcome::Failed("x".into()), true),
    ] {
        assert_eq!(outcome.needs_attention(), needs, "{outcome:?}");
    }
}

/// A run a person took over keeps the conversation it ended in, written
/// and read back; one that ended any other way keeps none.
#[test]
fn a_taken_over_run_keeps_its_conversation() {
    let mut run = Run::new("r1".into(), checkout(), brief(), setup(None));
    run.outcome = Some(Outcome::Stopped(Stop::TakenOver));
    run.ended_in(Some("c1".into()));
    assert_eq!(run.session.as_deref(), Some("c1"));
    let read: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(read.session.as_deref(), Some("c1"));
    run.outcome = Some(Outcome::Done);
    run.ended_in(Some("c1".into()));
    assert_eq!(run.session, None);
    assert!(!serde_json::to_string(&run).unwrap().contains("\"session\""));
}

/// A checkout run that passed its plan and its approval, then ran out of
/// misses at the change.
fn exhausted_at_implement() -> Run {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    for _ in 0..4 {
        run.turn_ended(&facts("a", false, 0, "d0"), "", 0);
    }
    assert!(matches!(run.outcome, Some(Outcome::Exhausted { .. })));
    assert_eq!(run.current().unwrap().id, "implement");
    run
}

#[test]
fn a_retry_on_the_same_template_starts_where_the_last_run_stopped() {
    let prev = exhausted_at_implement();
    let mut next = Run::retry_of(&prev, "2".into(), prev.template.clone(), None);
    assert_eq!((next.step, next.misses), (2, 0));
    assert_eq!(
        next.outputs.get("plan").map(String::as_str),
        Some("The plan.")
    );
    assert_eq!(next.resume(0), Action::Measure);
    assert_eq!(next.current().unwrap().id, "implement");
    let text = prompt_of(next.measured(mark("a", "d0"), 0));
    assert!(
        text.contains("The plan."),
        "the plan it carried is filled in"
    );
}

/// A retry is a new run: it starts with no settings, even when the last
/// run kept some, never carrying over what it started with before.
#[test]
fn a_retry_starts_with_no_settings() {
    let mut prev = exhausted_at_implement();
    prev.start_settings(Settings {
        permissions: None,
        plan: None,
        mode: Some("plan".into()),
        options: BTreeMap::new(),
    });
    let next = Run::retry_of(&prev, "2".into(), prev.template.clone(), None);
    assert_eq!(next.started_with, None);
}

#[test]
fn a_retry_from_an_earlier_step_drops_what_came_after() {
    let prev = exhausted_at_implement();
    let next = Run::retry_of(&prev, "2".into(), prev.template.clone(), Some("plan"));
    assert_eq!(next.step, 0);
    assert!(next.outputs.is_empty(), "the plan runs again");
}

#[test]
fn a_retry_ignores_a_step_it_lacks_or_one_past_its_start() {
    let prev = exhausted_at_implement();
    for from in ["nope", "verify"] {
        let next = Run::retry_of(&prev, "2".into(), prev.template.clone(), Some(from));
        assert_eq!(next.step, 2, "{from}");
        assert_eq!(next.outputs.len(), 1);
    }
}

#[test]
fn a_done_run_retries_from_past_its_last_step_and_offers_the_first() {
    let mut prev = at_approval();
    approve(&mut prev);
    prompt_of(prev.measured(mark("a", "d0"), 0));
    prev.turn_ended(&facts("a", true, 0, "d1"), "", 0);
    assert_eq!(
        prev.command_finished(passed(Some("a".into())), 0),
        Action::Finish(Outcome::Done)
    );
    assert_eq!(
        Run::retry_start(&prev, &prev.template),
        prev.template.steps.len()
    );
    assert_eq!(Run::retry_offered(&prev, &prev.template), 0);
}

#[test]
fn work_changed_since_is_checked_again_before_anything_past_the_check() {
    let t = builtin::all().remove(2);
    let at = |id: &str| t.index_of(id).unwrap();
    // Past the check, the check runs again on the work as it is now.
    assert_eq!(Run::recheck(&t, at("push")), at("verify"));
    assert_eq!(Run::recheck(&t, at("status_checks")), at("verify"));
    assert_eq!(Run::recheck(&t, t.steps.len()), at("verify"));
    // At or before it, nothing moves.
    assert_eq!(Run::recheck(&t, at("verify")), at("verify"));
    assert_eq!(Run::recheck(&t, at("implement")), at("implement"));
}

#[test]
fn a_retry_plan_says_where_it_starts_and_what_it_carries() {
    let prev = exhausted_at_implement();
    let t = &prev.template;
    assert_eq!(Run::retry_offered(&prev, t), 2);
    assert_eq!(Run::retry_plan(&prev, t, None), (2, 1));
    assert_eq!(Run::retry_plan(&prev, t, Some("plan")), (0, 0));
    assert_eq!(Run::retry_plan(&prev, t, Some("nope")), (2, 1));
    let next = Run::retry_of(&prev, "2".into(), t.clone(), Some("plan"));
    assert_eq!(
        (next.step, next.outputs.len()),
        Run::retry_plan(&prev, t, Some("plan"))
    );
}

/// A checkout run that passed its plan, its approval and its change, then
/// ran out of misses at the check.
fn exhausted_at_verify() -> Run {
    let mut run = at_approval();
    approve(&mut run);
    prompt_of(run.measured(mark("a", "d0"), 0));
    for n in 0..4 {
        let digest = format!("d{}", n + 1);
        run.turn_ended(&facts("a", true, 0, &digest), "", 0);
        if let Action::Measure = run.command_finished(failed("again".into()), 0) {
            prompt_of(run.measured(mark("a", &digest), 0));
        }
    }
    assert!(matches!(run.outcome, Some(Outcome::Exhausted { .. })));
    assert_eq!(run.current().unwrap().id, "verify");
    run
}

#[test]
fn a_retry_starts_at_the_first_step_whose_prompt_changed() {
    let prev = exhausted_at_verify();
    let mut changed = prev.template.clone();
    if let StepKind::Agent { prompt, .. } = &mut changed.steps[2].kind {
        prompt.push_str("\nAnd more.");
    }
    let next = Run::retry_of(&prev, "2".into(), changed, None);
    assert_eq!(
        next.step, 2,
        "the change runs again; plan and approval carry"
    );
    assert_eq!(next.outputs.len(), 1);
    // The plan's prompt changed: everything from it on runs again.
    let mut changed = prev.template.clone();
    if let StepKind::Agent { prompt, .. } = &mut changed.steps[0].kind {
        prompt.push_str("\nAnd more.");
    }
    let next = Run::retry_of(&prev, "2".into(), changed, None);
    assert_eq!(next.step, 0);
    assert!(next.outputs.is_empty());
}

/// A step carries over only if the last run passed it in its own template:
/// dropping a step earlier on must not move the failed one into the past.
#[test]
fn a_retry_never_skips_a_step_the_last_run_did_not_pass() {
    let prev = exhausted_at_verify();
    let mut changed = prev.template.clone();
    changed.steps.remove(1);
    let mut next = Run::retry_of(&prev, "2".into(), changed, None);
    assert_eq!(next.current().map(|s| s.id.as_str()), Some("verify"));
    assert_eq!(next.outputs.len(), 1, "the plan carries");
    assert!(matches!(next.resume(0), Action::RunCommand(_)));
}

#[test]
fn a_retry_does_not_carry_an_approval_whose_of_changed() {
    let prev = exhausted_at_implement();
    let mut changed = prev.template.clone();
    changed.steps[1].kind = StepKind::Approval {
        of: "implement".into(),
    };
    let next = Run::retry_of(&prev, "2".into(), changed, None);
    assert_eq!(next.step, 1);
    assert_eq!(next.outputs.len(), 1, "the plan before it still carries");
}

/// A step the same in both templates still runs again when a step it reads
/// is not: here the plan the approval approves is gone.
#[test]
fn a_retry_does_not_carry_a_step_that_reads_one_that_changed() {
    let prev = exhausted_at_implement();
    let mut changed = prev.template.clone();
    changed.steps.remove(0);
    assert_eq!(
        changed.steps[0], prev.template.steps[1],
        "the approval is unchanged"
    );
    let next = Run::retry_of(&prev, "2".into(), changed, None);
    assert_eq!(next.step, 0);
    assert!(next.outputs.is_empty());
}

#[test]
fn a_retry_counts_its_misses_from_zero() {
    let prev = exhausted_at_implement();
    assert!(prev.misses > 0);
    let mut next = Run::retry_of(&prev, "2".into(), prev.template.clone(), None);
    next.resume(0);
    prompt_of(next.measured(mark("a", "d0"), 0));
    // One miss is under the allowance again.
    prompt_of(next.turn_ended(&facts("a", false, 0, "d0"), "", 0));
    assert_eq!((next.misses, next.outcome.clone()), (1, None));
}

/// A command passes on its exit status: the commit it ran on is kept when
/// there is one, and a folder outside git, or a repository with no commit,
/// passes the same way.
#[test]
fn a_command_passes_on_its_exit_status_with_or_without_a_commit() {
    let mut t = crate::task::Task::check("1".into(), "true".into(), setup(None));
    let run = &mut t.runs[0];
    assert!(matches!(run.resume(0), Action::RunCommand(_)));
    assert_eq!(
        run.command_finished(passed(None), 0),
        Action::Finish(Outcome::Done)
    );
    assert_eq!(run.marks.verified_at, None);
}

/// The shipped issue workflow, on a worktree served by a forge when
/// `forge`, run until its check has passed on `verified`.
fn issue_past_check(forge: bool, verified: &str) -> (Run, Action) {
    let template = builtin::all().remove(2);
    let mut setup = setup(Some("make check"));
    setup.forge = forge.then(|| "Forge".to_string());
    let (mut run, _) = begin("1".into(), template, brief(), setup);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0);
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("b", false, 1, "d0"), "", 0);
    let next = run.command_finished(passed(Some(verified.into())), 0);
    (run, next)
}

/// [`issue_past_check`], pushed and with its pull request open.
fn at_status_checks() -> Run {
    let (mut run, _) = issue_past_check(true, "b");
    run.forge_done(Ok(None), 0);
    run.forge_done(Ok(None), 0);
    run
}

fn pull_request(state: PrState, checks: &[(&str, CheckState)], conflicting: bool) -> PullRequest {
    PullRequest {
        url: "https://forge/pr/7".into(),
        number: 7,
        state,
        draft: true,
        head: "b".into(),
        conflicting,
        checks: checks
            .iter()
            .map(|(name, state)| Check {
                name: (*name).into(),
                state: *state,
                link: None,
            })
            .collect(),
    }
}

use crate::connector::{Check, CheckState, PrState, PullRequest};
use std::time::Duration;

#[test]
fn the_push_carries_the_commit_the_check_passed_on() {
    let (mut run, next) = issue_past_check(true, "b");
    assert_eq!(next, Action::Push("b".into()));
    assert_eq!(run.forge_done(Ok(None), 0), Action::OpenPullRequest);
    let opened = PrOpened {
        number: 7,
        url: "https://example.com/pull/7".into(),
    };
    // The status checks are watched on the commit that was pushed.
    assert_eq!(
        run.forge_done(Ok(Some(opened.clone())), 0),
        Action::AwaitStatusChecks {
            wait: Duration::from_secs(3600),
            pushed: Some("b".into()),
        }
    );
    assert!(run.awaiting_status_checks());
    assert_eq!(
        run.pull_request,
        Some(opened),
        "the run keeps what it opened"
    );
    assert_eq!(run.status_checks_seen(Seen::Pending, 0), Action::Idle);
    assert_eq!(
        run.status_checks_seen(Seen::Passed, 0),
        Action::Finish(Outcome::Done)
    );
}

#[test]
fn with_no_forge_the_branch_is_the_result() {
    let (run, next) = issue_past_check(false, "b");
    assert_eq!(next, Action::Finish(Outcome::Done));
    let passed: Vec<_> = run.visits().iter().map(|v| v.step.as_str()).collect();
    assert_eq!(
        passed,
        [
            "plan",
            "implement",
            "verify",
            "push",
            "pull_request",
            "status_checks"
        ]
    );
}

#[test]
fn a_push_with_nothing_checked_fails_and_a_failed_push_ends_the_run() {
    let template = builtin::all().remove(2);
    let mut setup = setup(Some("make check"));
    setup.forge = Some("Forge".into());
    let mut run = Run::new("1".into(), template, brief(), setup);
    run.step = run.template.index_of("push").unwrap();
    assert!(matches!(run.resume(0), Action::Finish(Outcome::Failed(_))));

    let (mut run, _) = issue_past_check(true, "b");
    assert_eq!(
        run.forge_done(Err("rejected".into()), 0),
        Action::Finish(Outcome::Failed("rejected".into()))
    );
}

#[test]
fn failing_status_checks_go_back_to_the_change_with_what_failed_until_misses_run_out() {
    let mut run = at_status_checks();
    assert_eq!(
        run.status_checks_seen(Seen::Repair("Lint failed".into()), 0),
        Action::Measure
    );
    assert_eq!(run.current().unwrap().id, "implement");
    let text = prompt_of(run.measured(mark("b", "d0"), 0));
    assert!(text.contains("Lint failed"), "{text}");
    // Repair, check, push again: the push is of the newly checked commit.
    for n in 2..=3 {
        let head = format!("c{n}");
        run.turn_ended(&facts(&head, false, 1, "d0"), "", 0);
        assert_eq!(
            run.command_finished(passed(Some(head.clone())), 0),
            Action::Push(head)
        );
        run.forge_done(Ok(None), 0);
        run.forge_done(Ok(None), 0);
        run.status_checks_seen(Seen::Repair("Lint failed".into()), 0);
        prompt_of(run.measured(mark("b", "d0"), 0));
    }
    run.turn_ended(&facts("c4", false, 1, "d0"), "", 0);
    run.command_finished(passed(Some("c4".into())), 0);
    run.forge_done(Ok(None), 0);
    run.forge_done(Ok(None), 0);
    assert!(matches!(
        run.status_checks_seen(Seen::Repair("Lint failed".into()), 0),
        Action::Finish(Outcome::Exhausted { .. })
    ));
}

#[test]
fn a_merged_pull_request_is_done_and_a_failure_ends_the_run() {
    let mut run = at_status_checks();
    assert_eq!(
        run.status_checks_seen(Seen::Merged, 0),
        Action::Finish(Outcome::Done)
    );

    let mut run = at_status_checks();
    assert_eq!(
        run.status_checks_seen(Seen::Fail("it was closed".into()), 0),
        Action::Finish(Outcome::Failed("it was closed".into()))
    );
    assert_eq!(run.failed_on(), Some(Failure::Forge));
}

#[test]
fn a_stop_while_status_checks_run_ends_the_run_and_a_late_look_changes_nothing() {
    let mut run = at_status_checks();
    assert_eq!(
        run.stopped(Stop::ByPerson, 0),
        Action::Finish(Outcome::Stopped(Stop::ByPerson))
    );
    assert_eq!(run.status_checks_seen(Seen::Passed, 0), Action::Idle);
}

#[test]
fn a_retry_keeps_the_commit_that_was_checked() {
    let (mut run, _) = issue_past_check(true, "b");
    run.forge_done(Err("offline".into()), 0);
    let template = run.template.clone();
    let mut again = Run::retry_of(&run, "2".into(), template, None);
    assert_eq!(again.resume(0), Action::Push("b".into()));
}

#[test]
fn a_review_is_answered_at_the_step_status_checks_send_back_to() {
    assert_eq!(builtin::all().remove(2).repair_step(), Some("implement"));
    assert!(
        crate::workflow::parse_every(DEFAULT_WAIT).is_some(),
        "the default wait reads, or a step leaving it out waits on nothing"
    );
    assert_eq!(checkout().repair_step(), None);
}

#[test]
fn only_every_status_check_passing_on_the_pushed_commit_is_ready() {
    let hour = Duration::from_secs(3600);
    let minute = Duration::from_secs(60);
    let judged = |pr: &PullRequest, waited| judge(Ok(Some(pr)), Some("b"), waited, hour);
    let pr = |checks: &[(&str, CheckState)], conflicting| {
        pull_request(PrState::Open, checks, conflicting)
    };
    let passed = pr(&[("Build", CheckState::Passed)], false);
    assert_eq!(judged(&passed, minute), Seen::Passed);
    // Status checks on another head say nothing about what was pushed.
    let behind = PullRequest {
        head: "a".into(),
        ..passed.clone()
    };
    assert_eq!(judged(&behind, minute), Seen::Pending);
    assert!(matches!(judged(&behind, hour), Seen::Fail(_)));
    let running = pr(
        &[("Build", CheckState::Passed), ("Test", CheckState::Pending)],
        false,
    );
    assert_eq!(judged(&running, minute), Seen::Pending);
    assert!(matches!(judged(&running, hour), Seen::Fail(_)));
    // A failure wins over a check still running.
    let failing = pr(
        &[("Lint", CheckState::Failed), ("Test", CheckState::Pending)],
        false,
    );
    let Seen::Repair(said) = judged(&failing, minute) else {
        panic!("a failing check is to be repaired");
    };
    assert!(said.contains("Lint") && !said.contains("Test"), "{said}");
    let Seen::Repair(said) = judged(&pr(&[], true), minute) else {
        panic!("a conflict is to be repaired");
    };
    assert!(said.contains("conflicts"), "{said}");
    // No checks at all: none yet within the grace, none at all after it.
    let none = pr(&[], false);
    assert_eq!(judged(&none, minute), Seen::Pending);
    assert_eq!(
        judged(&none, status_checks::STATUS_CHECKS_GRACE),
        Seen::Passed
    );
    let merged = pull_request(PrState::Merged, &[], false);
    assert_eq!(judged(&merged, minute), Seen::Merged);
    let closed = pull_request(PrState::Closed, &[], false);
    assert!(matches!(judged(&closed, minute), Seen::Fail(why) if why.contains("closed")));
    let Seen::Fail(why) = judge(Ok(None), Some("b"), minute, hour) else {
        panic!("a pull request gone is the end");
    };
    assert!(why.contains("no pull request"), "{why}");
    // A forge that cannot be read is waited on, but never past the wait.
    assert_eq!(
        judge(Err("offline".into()), Some("b"), minute, hour),
        Seen::Pending
    );
    assert!(matches!(
        judge(Err("offline".into()), Some("b"), hour, hour),
        Seen::Fail(why) if why.contains("offline")
    ));
}

#[test]
fn a_wait_shorter_than_the_grace_still_lets_no_status_checks_pass() {
    let pr = pull_request(PrState::Open, &[], false);
    let wait = Duration::from_secs(300);
    assert_eq!(
        judge(Ok(Some(&pr)), Some("b"), Duration::from_secs(60), wait),
        Seen::Pending
    );
    assert_eq!(judge(Ok(Some(&pr)), Some("b"), wait, wait), Seen::Passed);
}

#[test]
fn a_log_holding_a_fence_never_closes_the_one_around_it() {
    let said = with_logs(
        "Lint failed.".into(),
        &[("Lint".into(), "before\n```\nafter\n````".into())],
    );
    assert!(
        said.starts_with("Lint failed.\n\nLint:\n\n`````\n"),
        "{said}"
    );
    assert!(said.ends_with("\n`````"), "{said}");
    assert_eq!(prompt::fenced("plain"), "```\nplain\n```");
}

/// Implement, Verify on the project's check command, Package on a command
/// of its own, then Push.
fn packaged() -> Template {
    let mut template = Template::blank("Packaged");
    template.id = "packaged".into();
    template.place = Place::Worktree;
    let step = |id: &str, kind: StepKind| StepSpec {
        limit: None,
        id: id.into(),
        label: id[..1].to_uppercase() + &id[1..],
        kind,
    };
    template.steps = vec![
        step(
            "implement",
            StepKind::Agent {
                prompt: "{brief}".into(),
                gates: vec![GateKind::CodeChanged, GateKind::Committed],
                keep_answer: false,
                permissions: None,
                plan: None,
                mode: None,
                options: BTreeMap::new(),
                agent: None,
            },
        ),
        step(
            "verify",
            StepKind::Command {
                command: None,
                on_fail: "implement".into(),
                timeout: None,
            },
        ),
        step(
            "package",
            StepKind::Command {
                command: Some("make package".into()),
                on_fail: "implement".into(),
                timeout: None,
            },
        ),
        step("push", StepKind::Push),
    ];
    template
}

/// A run of [`packaged`] that passed its commands and failed at the push.
fn failed_at_push() -> Run {
    let mut setup = setup(Some("make check"));
    setup.forge = Some("Forge".into());
    setup.agent = Some("claude".into());
    let (mut run, _) = begin("1".into(), packaged(), brief(), setup);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("b", false, 1, "d1"), "", 0),
        Action::RunCommand("make check".into())
    );
    assert_eq!(
        run.command_finished(passed(Some("a".into())), 0),
        Action::RunCommand("make package".into())
    );
    assert_eq!(
        run.command_finished(passed(Some("a".into())), 0),
        Action::Push("a".into())
    );
    run.forge_done(Err("rejected".into()), 0);
    run
}

/// What Settings say now, the same as the run in [`failed_at_push`].
fn same_now() -> Current {
    Current {
        agent: Some("claude".into()),
        mode: None,
        check: Some("make check".into()),
        timeout: None,
    }
}

/// A changed project check command starts the retry at the first step that
/// runs it, not the last command step: the push would otherwise send work
/// the new check never ran on.
#[test]
fn a_retry_with_current_settings_starts_where_a_command_changes() {
    let prev = failed_at_push();
    let index = |id: &str| prev.template.index_of(id).unwrap();
    let carried = Run::with_current(&prev, Ok(packaged()), &same_now(), false).unwrap();
    assert_eq!(
        carried.start,
        index("push"),
        "nothing changed: the carry-over start"
    );
    assert!(carried.changes.is_empty());

    let now = Current {
        check: Some("make check2".into()),
        ..same_now()
    };
    let plan = Run::with_current(&prev, Ok(packaged()), &now, false).unwrap();
    assert_eq!(plan.start, index("verify"));
    assert_eq!(plan.why, StartWhy::CommandChanged);
    assert_eq!(
        plan.changes,
        vec![Changed {
            field: Field::CheckCommand,
            old: "make check".into(),
            new: "make check2".into(),
        }]
    );
    assert_eq!(plan.setup.check.as_deref(), Some("make check2"));

    let mut newer = packaged();
    newer.version += 1;
    if let StepKind::Command { command, .. } = &mut newer.steps[2].kind {
        *command = Some("make dist".into());
    }
    let plan = Run::with_current(&prev, Ok(newer), &same_now(), false).unwrap();
    assert_eq!(plan.start, index("package"));
    assert_eq!(plan.changes[0].field, Field::WorkflowVersion);

    // Who runs it, and for how long, moves no start.
    let now = Current {
        agent: Some("codex".into()),
        mode: Some("auto".into()),
        timeout: Some("2h".into()),
        ..same_now()
    };
    let plan = Run::with_current(&prev, Ok(packaged()), &now, false).unwrap();
    assert_eq!(plan.start, index("push"));
    let fields: Vec<Field> = plan.changes.iter().map(|c| c.field).collect();
    assert_eq!(fields, [Field::Agent, Field::Mode, Field::Timeout]);
    assert_eq!(plan.template.timeout, "2h");
    assert_eq!(plan.setup.mode.as_deref(), Some("auto"));
}

/// A workflow gone, or no longer valid, leaves nothing to retry with.
#[test]
fn a_retry_with_current_settings_needs_a_workflow_that_runs() {
    let prev = failed_at_push();
    assert_eq!(
        Run::with_current(
            &prev,
            Err("there is no workflow `packaged`".into()),
            &same_now(),
            false
        ),
        Err("there is no workflow `packaged`".into())
    );
    let mut broken = packaged();
    broken.steps.clear();
    assert!(Run::with_current(&prev, Ok(broken), &same_now(), false).is_err());
}

/// Work changed since the last run stopped is checked again before anything
/// past the check, whichever retry runs.
#[test]
fn changed_work_is_checked_again_before_a_retry_goes_past_it() {
    let prev = failed_at_push();
    let index = |id: &str| prev.template.index_of(id).unwrap();
    assert_eq!(
        Run::retry_offer(&prev, &prev.template, false),
        (index("push"), index("push"))
    );
    assert_eq!(
        Run::retry_offer(&prev, &prev.template, true),
        (index("package"), index("package"))
    );
    let plan = Run::with_current(&prev, Ok(packaged()), &same_now(), true).unwrap();
    assert_eq!(
        (plan.start, plan.why),
        (index("package"), StartWhy::WorkChanged)
    );
    assert_eq!(
        StartWhy::WorkChanged.said(),
        "where the changed work is checked again"
    );
}

/// A command's result, as a clause.
#[test]
fn a_command_result_says_how_it_came_out() {
    assert_eq!(
        passed(Some("0123456789abcdef".into())).said(),
        "passed on 0123456789"
    );
    assert_eq!(failed("x".into()).said(), "failed, exiting 1");
    let cut_off = CommandResult {
        exit: None,
        ..failed("x".into())
    };
    assert_eq!(cut_off.said(), "did not finish");
}

/// A retry works on the same branch, so on the pull request the last run
/// opened.
#[test]
fn a_retry_keeps_the_pull_request_its_task_opened() {
    let mut run = at_status_checks();
    let opened = PrOpened {
        number: 7,
        url: "https://forge/pr/7".into(),
    };
    run.pull_request = Some(opened.clone());
    run.status_checks_seen(Seen::Fail("timed out".into()), 0);
    let again = Run::retry_of(&run, "2".into(), run.template.clone(), None);
    assert_eq!(again.pull_request, Some(opened));
}

/// **Whether a run did any work is the run's to say, not the session's.** A
/// run resumed at a later step and failing there sent nothing in the session
/// it failed in, and its issue was told it could not start, beside the commits
/// it had already made.
#[test]
fn a_run_that_worked_says_so_whatever_session_it_ends_in() {
    let (mut fresh, _) = begin("1".into(), checkout(), brief(), setup(Some("make check")));
    fresh.failed("the agent did not come up".into(), Failure::Other, 0);
    assert!(
        !fresh.worked(),
        "a run that never asked anything did not work"
    );

    let mut resumed = at_approval();
    resumed.ran_with(Settings::default());
    let mut back: Run = serde_json::from_str(&serde_json::to_string(&resumed).unwrap()).unwrap();
    back.failed("the push was refused".into(), Failure::Other, 0);
    assert!(back.worked());
}

#[test]
fn a_library_file_never_takes_the_id_a_schedules_prompt_keeps() {
    let dir = temp_dir("reserved");
    let (file, _) = store::save_blocking(&dir, None, &checkout()).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let id_line = text
        .lines()
        .find(|l| l.starts_with("id "))
        .unwrap()
        .to_string();
    std::fs::write(&file, text.replace(&id_line, "id = \"schedule:prompt\"")).unwrap();
    let read = store::read_blocking(&file).unwrap();
    assert_eq!(read.id, "work-in-checkout");
    assert!(!read.is_prompt());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_template_saved_as_text_goes_over_its_own_file_or_to_a_new_one() {
    let dir = temp_dir("text");
    let shipped = store::to_text(&checkout()).unwrap();
    // A shipped one keeps its name only by being renamed into a copy.
    assert!(store::save_text_blocking(&dir, &shipped)
        .unwrap_err()
        .contains("already called"));
    let copy = shipped.replacen(&checkout().name, "Mine", 1);
    let (file, saved) = store::save_text_blocking(&dir, &copy).unwrap();
    assert_eq!((saved.id.as_str(), saved.version), ("mine", 1));

    // Its own id names the file it goes over, renamed or not.
    let text = store::to_text(&saved)
        .unwrap()
        .replacen("Mine", "Still mine", 1);
    let (again, changed) = store::save_text_blocking(&dir, &text).unwrap();
    assert_eq!((again, changed.version), (file.clone(), 2));
    assert_eq!(store::load_all_blocking(&dir).len(), 1);

    // What does not read, or has problems, is refused and writes nothing.
    assert!(store::save_text_blocking(&dir, "name = 1").is_err());
    let nameless = store::to_text(&changed)
        .unwrap()
        .replacen("Still mine", "", 1);
    assert!(store::save_text_blocking(&dir, &nameless)
        .unwrap_err()
        .contains("no name"));
    assert_eq!(store::read_blocking(&file).unwrap(), changed);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The shipped checkout template with its first step naming `agent`.
fn naming(agent: &str) -> Template {
    let mut t = checkout();
    let StepKind::Agent { agent: slot, .. } = &mut t.steps[0].kind else {
        panic!("the first step of checkout() is an agent step")
    };
    *slot = Some(agent.to_string());
    t
}

#[test]
fn a_step_names_its_agent_round_trip() {
    let text = toml::to_string_pretty(&naming("Codex")).unwrap();
    assert!(text.contains("agent = \"Codex\""));
    let t = store::parse(&text).unwrap();
    assert_eq!(t.steps[0].agent(), Some("Codex"));
    assert_eq!(t.steps[1].agent(), None);
    assert_eq!(toml::to_string_pretty(&t).unwrap(), text);
    assert!(t.steps[0].summary().contains("on Codex"));
    assert!(t.steps[0].kind.does().contains("Codex"));
}

#[test]
fn a_file_without_step_agents_stays_version_1() {
    assert_eq!(checkout().schema_version_needed(), 1);
    assert_eq!(Template::blank("x").schema_version, 1);
    assert!(!toml::to_string(&checkout()).unwrap().contains("agent ="));
}

#[test]
fn a_step_agent_needs_version_2() {
    assert_eq!(naming("Codex").schema_version_needed(), 2);
}

#[test]
fn version_3_is_unreadable() {
    let text = toml::to_string_pretty(&naming("Codex")).unwrap().replacen(
        "schema_version = 1",
        "schema_version = 3",
        1,
    );
    assert!(store::parse(&text).unwrap_err().contains("newer onehand"));
}

#[test]
fn an_empty_step_agent_is_a_problem() {
    let said: Vec<String> = validate(&naming("  "))
        .iter()
        .map(|p| p.said.clone())
        .collect();
    assert!(
        said.contains(&"Name the agent, or leave the key out to use the run's.".to_string()),
        "{said:?}"
    );
}

const REVIEW_STEP: &str = r#"[[steps]]
id = "review"
label = "Review"
kind = "review"
of = "implement"
on_reject = "implement"
agent = "Claude"
prompt = "Review the change."
mode = "plan"
options = { model = "strong" }

"#;

/// The shipped checkout template with `step` (TOML) put before its verify.
fn with_step(step: &str) -> Result<Template, String> {
    let text = toml::to_string_pretty(&checkout()).unwrap().replacen(
        "schema_version = 1",
        "schema_version = 2",
        1,
    );
    let at = text.find("[[steps]]\nid = \"verify\"").unwrap();
    store::parse(&format!("{}{step}{}", &text[..at], &text[at..]))
}

/// The shipped checkout template with a review of implement, naming only
/// what it must, before its verify.
fn bare_review() -> Template {
    with_step(
        "[[steps]]\nid = \"review\"\nlabel = \"Review\"\nkind = \"review\"\n\
         of = \"implement\"\nprompt = \"Review the change.\"\n\n",
    )
    .unwrap()
}

#[test]
fn a_review_step_round_trips() {
    let t = with_step(REVIEW_STEP).unwrap();
    let review = &t.steps[3];
    assert!(review.is_review());
    assert_eq!(review.agent(), Some("Claude"));
    let StepKind::Review {
        of,
        on_reject,
        prompt,
        plan,
        mode,
        options,
        ..
    } = &review.kind
    else {
        panic!("the step is a review")
    };
    assert_eq!(of, "implement");
    assert_eq!(on_reject.as_deref(), Some("implement"));
    assert_eq!(prompt, "Review the change.");
    assert_eq!((*plan, mode.as_deref()), (Some(true), None));
    assert_eq!(options.get("model").map(String::as_str), Some("strong"));
    assert_eq!(
        store::parse(&toml::to_string_pretty(&t).unwrap()).unwrap(),
        t
    );
    assert!(validate(&t).is_empty(), "{:?}", validate(&t));

    // What it does not name, it writes no key for.
    let text = toml::to_string(&bare_review()).unwrap();
    assert!(!text.contains("on_reject") && !text.contains("mode") && !text.contains("options"));
    assert!(bare_review().steps[3].is_review());
    assert!(!t.steps[2].is_review());
}

#[test]
fn a_review_needs_version_2() {
    assert_eq!(bare_review().schema_version_needed(), 2);
}

#[test]
fn a_review_without_on_reject_sends_back_to_of() {
    assert_eq!(bare_review().steps[3].kind.rejects_to(), Some("implement"));
    let mut t = with_step(REVIEW_STEP).unwrap();
    let StepKind::Review { on_reject, .. } = &mut t.steps[3].kind else {
        panic!("the step is a review")
    };
    *on_reject = Some("plan".into());
    assert_eq!(t.steps[3].kind.rejects_to(), Some("plan"));
    assert_eq!(t.steps[2].kind.rejects_to(), None);
    // An empty on_reject reads as one left out.
    let t = with_step(&REVIEW_STEP.replacen("on_reject = \"implement\"", "on_reject = \"\"", 1))
        .unwrap();
    assert_eq!(t.steps[3].kind.rejects_to(), Some("implement"));
    assert!(validate(&t).is_empty(), "{:?}", validate(&t));
}

#[test]
fn a_review_has_a_lane_of_its_own_without_an_agent() {
    use crate::task::drive::Lane;
    let mut run = Run::new("1".into(), bare_review(), brief(), setup(None));
    run.setup.agent = Some("claude".into());
    run.step = 3;
    let lane = Lane::at(&run);
    assert_eq!(lane, Lane::Step("review".into()));
    assert_eq!(lane.agent(&run), "claude");
    run.step = 2;
    assert_eq!(Lane::at(&run), Lane::Run);
}

#[test]
fn a_review_is_checked() {
    let said = |step: &str| -> Vec<String> {
        validate(&with_step(step).unwrap())
            .iter()
            .map(|p| p.said.clone())
            .collect()
    };
    let has = |step: &str, part: &str| {
        let all = said(step);
        assert!(all.iter().any(|s| s == part), "{part:?} not in {all:?}");
    };
    let review = |rest: &str| {
        format!("[[steps]]\nid = \"review\"\nlabel = \"Review\"\nkind = \"review\"\n{rest}\n\n")
    };
    has(
        &review("of = \"\"\nprompt = \"Look.\""),
        "it reviews no step yet: name an earlier agent step in of",
    );
    has(
        &review("of = \"approve\"\nprompt = \"Look.\""),
        "of names approve, which is no earlier agent step",
    );
    has(
        &review("of = \"verify\"\nprompt = \"Look.\""),
        "of names verify, which is no earlier agent step",
    );
    has(
        &review("of = \"implement\"\non_reject = \"approve\"\nprompt = \"Look.\""),
        "on_reject names approve, which is no earlier agent step",
    );
    has(
        &review("of = \"implement\"\nprompt = \" \""),
        "its prompt is empty",
    );
    has(
        &review("of = \"implement\"\nagent = \" \"\nprompt = \"Look.\""),
        "Name the agent, or leave the key out to use the run's.",
    );
    has(
        &review("of = \"implement\"\nmode = \"\"\nprompt = \"Look.\""),
        "its mode is empty",
    );
    has(
        &review("of = \"implement\"\nprompt = \"Look at {nothing}.\""),
        "its prompt names `{nothing}`, which is no variable",
    );
    has(
        &review("of = \"implement\"\nprompt = \"Look at {revise}.\""),
        "its prompt names `{revise}`, but no later approval or review sends it back here, so it is always empty",
    );
    // A later step may read what the review answered.
    let mut t = with_step(&review("of = \"implement\"\nprompt = \"Look.\"")).unwrap();
    let StepKind::Command { .. } = &t.steps[4].kind else {
        panic!("verify follows the review")
    };
    t.steps.push(StepSpec {
        limit: None,
        id: "after".into(),
        label: "After".into(),
        kind: StepKind::Agent {
            prompt: "Read {output.review}.".into(),
            gates: Vec::new(),
            keep_answer: false,
            permissions: None,
            plan: None,
            mode: None,
            options: BTreeMap::new(),
            agent: None,
        },
    });
    assert!(validate(&t).is_empty(), "{:?}", validate(&t));
}

#[test]
fn a_review_fills_revise_in_its_on_reject() {
    let revising = |t: &mut Template| {
        let StepKind::Agent { prompt, .. } = &mut t.steps[2].kind else {
            panic!("implement is an agent step")
        };
        prompt.push_str("\n{revise}");
    };
    let mut t = bare_review();
    revising(&mut t);
    assert!(validate(&t).is_empty(), "{:?}", validate(&t));

    // A review sending back elsewhere does not fill it.
    let mut t = with_step(REVIEW_STEP).unwrap();
    let StepKind::Review { on_reject, .. } = &mut t.steps[3].kind else {
        panic!("the step is a review")
    };
    *on_reject = Some("plan".into());
    revising(&mut t);
    let said: Vec<String> = validate(&t).iter().map(|p| p.said.clone()).collect();
    assert_eq!(
        said,
        vec![
            "its prompt names `{revise}`, but no later approval or review sends it back here, \
             so it is always empty"
                .to_string()
        ]
    );
}

#[test]
fn a_review_is_prompted_and_its_answer_kept() {
    let (mut run, first) = begin(
        "1".into(),
        bare_review(),
        brief(),
        setup(Some("make check")),
    );
    assert_eq!(first, Action::Measure);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0),
        Action::AwaitApproval
    );
    assert_eq!(approve(&mut run), Action::Measure);
    prompt_of(run.measured(mark("a", "d0"), 0));
    // Implement's turn holds its gates, and the review is entered as an
    // agent step is.
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::Measure
    );
    let text = prompt_of(run.measured(mark("a", "d1"), 0));
    assert!(text.contains("Review the change."), "{text}");
    assert!(text.trim_end().ends_with(REVIEW_ENDS), "{text}");
    assert_eq!(
        run.reviewed(Some(Verdict::Approve), " Looks right. ", 0),
        Action::RunCommand("make check".into())
    );
    assert_eq!(run.outputs["review"], "Looks right.");
}

/// A run of [`bare_review`] allowing `misses`, its implement step passed, at
/// the review's turn.
fn at_the_review(misses: u32) -> Run {
    let mut template = bare_review();
    template.misses = misses;
    let (mut run, _) = begin("1".into(), template, brief(), setup(Some("make check")));
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0);
    approve(&mut run);
    implemented(&mut run);
    run
}

/// Implement's prompt, and a turn holding its gates: the review is next.
fn implemented(run: &mut Run) -> String {
    assert_eq!(run.current().unwrap().id, "implement");
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert_eq!(
        run.turn_ended(&facts("a", true, 0, "d1"), "", 0),
        Action::Measure
    );
    prompt_of(run.measured(mark("a", "d1"), 0));
    assert_eq!(run.current().unwrap().id, "review");
    text
}

#[test]
fn an_approving_review_goes_on() {
    let mut run = at_the_review(3);
    assert_eq!(
        run.reviewed(Some(Verdict::Approve), "Fine.", 0),
        Action::RunCommand("make check".into())
    );
    assert_eq!(run.misses, 0);
    assert_eq!(run.outputs["review"], "Fine.");
    assert!(!run.awaiting_approval(), "a review is not an approval");
    assert_eq!(run.history.last().unwrap().why, "approved by Review");
}

#[test]
fn a_sending_back_review_is_a_miss_and_revisits_on_reject_with_the_note() {
    let mut run = at_the_review(3);
    assert_eq!(
        run.reviewed(
            Some(Verdict::SendBack("Test the edge.".into())),
            "Not yet.",
            0
        ),
        Action::Measure
    );
    assert_eq!(run.misses, 1);
    assert_eq!(
        run.outputs["review"], "Not yet.",
        "the review's answer is kept"
    );
    assert_eq!(run.history.last().unwrap().why, "sent back by Review");
    let text = implemented(&mut run);
    assert!(text.contains("Review asked for changes:"), "{text}");
    assert!(text.contains("> Test the edge."), "{text}");
    assert!(!text.contains("A person asked"), "{text}");
    // Once implement passes, the note is done with.
    assert_eq!(run.revise, None);
}

#[test]
fn a_review_without_a_verdict_is_a_miss_and_asks_again() {
    let mut run = at_the_review(3);
    let text = prompt_of(run.reviewed(None, "Looks fine.", 0));
    assert_eq!(
        text,
        "End your review by calling review_verdict: approve, or send back with a note."
    );
    assert_eq!(run.misses, 1);
    assert_eq!(run.current().unwrap().id, "review");
    // A turn ending at a review is judged as one without a verdict.
    prompt_of(run.turn_ended(&facts("a", true, 0, "d1"), "Fine.", 0));
    assert_eq!(run.misses, 2);
    assert_eq!(
        run.reviewed(Some(Verdict::Approve), "Approved.", 0),
        Action::RunCommand("make check".into())
    );
}

#[test]
fn reviews_that_never_agree_exhaust_the_run() {
    let mut run = at_the_review(1);
    let back = |run: &mut Run| run.reviewed(Some(Verdict::SendBack("Again.".into())), "No.", 0);
    assert_eq!(back(&mut run), Action::Measure);
    implemented(&mut run);
    assert_eq!(
        back(&mut run),
        Action::Finish(Outcome::Exhausted {
            step: "Review".into()
        })
    );
    let mut run = at_the_review(0);
    assert_eq!(
        run.reviewed(None, "", 0),
        Action::Finish(Outcome::Exhausted {
            step: "Review".into()
        })
    );
}

#[test]
fn a_verdict_away_from_a_review_changes_nothing() {
    let mut run = at_approval();
    assert_eq!(run.reviewed(Some(Verdict::Approve), "", 0), Action::Idle);
    assert!(run.awaiting_approval());
}

#[test]
fn a_persons_revision_still_says_a_person() {
    // Plan, implement, its review, then a person's approval of implement.
    let mut template = bare_review();
    let mut approval = template.steps.remove(1);
    approval.kind = StepKind::Approval {
        of: "implement".into(),
    };
    template.steps.insert(3, approval);
    let (mut run, _) = begin("1".into(), template, brief(), setup(Some("make check")));
    prompt_of(run.measured(mark("a", "d0"), 0));
    run.turn_ended(&facts("a", false, 0, "d0"), "The plan.", 0);
    implemented(&mut run);
    run.reviewed(Some(Verdict::SendBack("Test it.".into())), "", 0);
    implemented(&mut run);
    assert_eq!(
        run.reviewed(Some(Verdict::Approve), "", 0),
        Action::AwaitApproval
    );
    assert_eq!(revise(&mut run, "Smaller."), Action::Measure);
    let text = prompt_of(run.measured(mark("a", "d1"), 0));
    assert!(text.contains("A person asked for changes:"), "{text}");
    assert!(!text.contains("Review asked"), "{text}");
}

/// What every review's prompt ends with.
const REVIEW_ENDS: &str = "When you have judged the work, call review_verdict: approve, or send \
     it back with a note saying what to change.";

#[test]
fn only_a_reviews_prompt_says_how_to_end_it() {
    let (mut run, _) = begin(
        "1".into(),
        bare_review(),
        brief(),
        setup(Some("make check")),
    );
    let text = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(!text.contains("review_verdict"), "{text}");
}

#[test]
fn a_step_limit_round_trips() {
    let mut t = checkout();
    t.steps[0].limit = Some(2);
    let text = toml::to_string_pretty(&t).unwrap();
    assert!(text.contains("limit = 2"));
    assert_eq!(store::parse(&text).unwrap().steps[0].limit, Some(2));
}

#[test]
fn a_step_limit_needs_version_2() {
    let mut t = Template::blank("x");
    t.steps.push(StepSpec {
        limit: None,
        id: "push".into(),
        label: "Push".into(),
        kind: StepKind::Push,
    });
    assert_eq!(t.schema_version_needed(), 1);
    t.steps[0].limit = Some(1);
    assert_eq!(t.schema_version_needed(), 2);
}

#[test]
fn a_file_without_limits_stays_version_1() {
    let t = Template::blank("x");
    assert!(!toml::to_string(&checkout()).unwrap().contains("limit"));
    assert_eq!(t.schema_version_needed(), 1);
}

#[test]
fn a_zero_limit_is_a_problem() {
    let mut t = checkout();
    t.steps[1].limit = Some(0);
    let all: Vec<String> = validate(&t).iter().map(|p| p.to_string()).collect();
    assert!(
        all.iter()
            .any(|s| s.contains("limit is 0: give at least 1, or leave the key out")),
        "{all:?}"
    );
}

/// The checkout template with its implement step limited to one run.
fn limited_implement() -> Template {
    let mut template = checkout();
    template.steps[2].limit = Some(1);
    template
}

#[test]
fn resume_at_a_limited_step_waits_for_room() {
    let mut run = at_approval();
    run.template = limited_implement();
    assert_eq!(approve(&mut run), Action::AwaitRoom);
    assert!(run.awaiting_room());
    assert_eq!(run.current().map(|s| s.id.as_str()), Some("implement"));
    assert!(
        run.visits.iter().all(|v| v.ended_at.is_some()),
        "no visit open"
    );
    assert_eq!(run.room_given(0), Action::Measure);
    assert_eq!(
        run.visits.last().map(|v| v.step.as_str()),
        Some("implement")
    );
    prompt_of(run.measured(mark("a", "d0"), 0));

    // After a restart it asks for room again before its step goes on, and
    // then takes it up from the mark it kept.
    let mut back: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(back.resume(0), Action::AwaitRoom);
    assert!(
        back.visits.iter().all(|v| v.ended_at.is_some()),
        "no visit open"
    );
    assert!(prompt_of(back.room_given(0)).contains("This step is the change"));
    assert!(back.visits.last().is_some_and(|v| v.ended_at.is_none()));
    assert_eq!(back.room_given(0), Action::Idle);
}

#[test]
fn a_workflow_without_an_id_is_never_limited() {
    let mut template = limited_implement();
    template.steps[0].limit = Some(1);
    let (_, first) = begin("1".into(), template.clone(), brief(), setup(None));
    assert_eq!(first, Action::AwaitRoom);
    template.id = String::new();
    let (_, first) = begin("1".into(), template, brief(), setup(None));
    assert_eq!(first, Action::Measure);
}

// Timeouts: a duration, or none.

/// A workflow whose timeout is `none` validates, has no limit, and says so.
#[test]
fn a_workflow_without_a_limit_has_none() {
    let mut t = checkout();
    t.timeout = "none".into();
    assert!(validate::validate(&t).is_empty());
    assert_eq!(t.timeout_limit(), None);
    assert_eq!(t.timeout_said(), "no limit");
    t.timeout = "45m".into();
    assert_eq!(
        t.timeout_limit(),
        Some(std::time::Duration::from_secs(45 * 60))
    );
    assert_eq!(t.timeout_said(), "45m");
}

/// The checkout template with its Verify step's timeout set to `timeout`.
fn verify_timing_out(timeout: Option<&str>) -> Template {
    let mut t = checkout();
    t.steps[3].kind = StepKind::Command {
        command: None,
        on_fail: "implement".into(),
        timeout: timeout.map(str::to_string),
    };
    t
}

/// A command step runs fifteen minutes unless it says otherwise; `none` is
/// no limit, and a step of another kind has none of its own.
#[test]
fn a_command_step_has_fifteen_minutes_unless_it_says() {
    use std::time::Duration;
    let limit = |t: Template| t.steps[3].command_limit();
    assert_eq!(
        limit(verify_timing_out(None)),
        Some(Duration::from_secs(900))
    );
    assert_eq!(
        limit(verify_timing_out(Some("30m"))),
        Some(Duration::from_secs(1800))
    );
    assert_eq!(limit(verify_timing_out(Some("none"))), None);
    assert_eq!(checkout().steps[0].command_limit(), None);
}

/// A command timeout that does not read is refused, on its step.
#[test]
fn an_unreadable_command_timeout_is_refused_naming_its_step() {
    let problems = validate::validate(&verify_timing_out(Some("soon")));
    assert!(
        problems.iter().any(|p| p.step == Some(3)
            && p.said == "its timeout `soon` is not a duration such as 15m or 2h, or none"),
        "{problems:?}"
    );
    assert!(validate::validate(&verify_timing_out(Some("none"))).is_empty());
}

/// A command's timeout is kept through a save and a read; a step with none
/// writes no key.
#[test]
fn a_command_timeout_survives_a_save_and_a_read() {
    let t = verify_timing_out(Some("none"));
    let text = toml::to_string(&t).unwrap();
    assert_eq!(store::parse(&text).unwrap(), t);
    let plain = toml::to_string(&verify_timing_out(None)).unwrap();
    assert!(
        !plain.contains("timeout = \"15m\"") && plain.matches("timeout").count() == 1,
        "{plain}"
    );
}

/// What a retry keeps says a timeout of `none` as no limit.
#[test]
fn a_retry_says_no_limit_for_a_timeout_of_none() {
    use crate::workflow::run::Field;
    let mut t = checkout();
    t.timeout = "none".into();
    assert_eq!(Field::Timeout.shown(&t, &setup(None)), "no limit");
    t.timeout = "45m".into();
    assert_eq!(Field::Timeout.shown(&t, &setup(None)), "45m");
}

/// A command that runs past a limit under a minute says the limit as it
/// was written, not as whole minutes.
#[test]
fn a_command_past_a_short_limit_says_its_limit() {
    let ran = facts::run_command_blocking(
        &std::env::temp_dir(),
        "sleep 5",
        Some(std::time::Duration::from_secs(1)),
        None,
        &std::sync::atomic::AtomicBool::new(false),
    );
    assert!(!ran.passed);
    assert_eq!(ran.tail, "timed out after 1s");
}

// Out of time: the run waits for a person to extend it or stop it.

/// A checkout run at its plan's turn.
fn at_the_plan_s_turn() -> Run {
    let (mut run, first) = begin("1".into(), checkout(), brief(), setup(Some("make check")));
    assert_eq!(first, Action::Measure);
    prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(run.awaiting_turn());
    run
}

#[test]
fn a_run_out_of_time_waits_with_its_visit_open() {
    let mut run = at_the_plan_s_turn();
    assert_eq!(run.ran_out(10), Action::AwaitExtend);
    assert!(run.awaiting_extend() && !run.over());
    assert!(run.visits.last().is_some_and(|v| v.ended_at.is_none()));
    assert!(run.out_of_time_at().is_some());
    assert!(run.history.last().is_some_and(|t| t.why == "out of time"));
    assert_eq!(run.ran_out(11), Action::Idle);
}

#[test]
fn extending_carries_on_the_step_and_keeps_the_extension() {
    let mut run = at_the_plan_s_turn();
    run.ran_out(10);
    let at = run.out_of_time_at().unwrap();
    let text = prompt_of(run.extended(&at, std::time::Duration::from_secs(2700), false, 20));
    assert_eq!(
        text,
        "You ran out of time at Plan. You have 45 more minutes. Carry on with the step from where you were."
    );
    assert!(run.awaiting_turn());
    assert_eq!(run.extended_secs, 2700);
    assert!(run
        .history
        .last()
        .is_some_and(|t| t.why == "extended by 45m"));
    assert_eq!(
        run.extended(&at, std::time::Duration::from_secs(2700), false, 30),
        Action::Idle
    );
    assert_eq!(run.extended_secs, 2700);
}

#[test]
fn an_extension_is_kept_through_a_save_and_a_read() {
    let mut run = at_the_plan_s_turn();
    let plain = serde_json::to_string(&run).unwrap();
    assert!(!plain.contains("extended_secs"), "{plain}");
    run.extended_secs = 2700;
    let read: Run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
    assert_eq!(read.extended_secs, 2700);
}

#[test]
fn ran_out_does_nothing_outside_a_turn() {
    let mut run = at_approval();
    assert_eq!(run.ran_out(10), Action::Idle);
    assert!(run.awaiting_approval());
}

/// What a command step with no timeout runs for is written once, in the
/// words the editor shows.
#[test]
fn a_command_step_s_default_limit_is_the_one_shown() {
    let limit = verify_timing_out(None).steps[3].command_limit();
    assert_eq!(limit, crate::workflow::parse_every(DEFAULT_COMMAND_TIMEOUT));
    assert_eq!(DEFAULT_COMMAND_TIMEOUT, "15m");
}

// The pull request a run opens.

fn commit(subject: &str, body: &str) -> crate::worktree::Commit {
    crate::worktree::Commit {
        subject: subject.into(),
        body: body.into(),
    }
}

/// One commit on the branch: the pull request is that commit, title and body.
#[test]
fn a_one_commit_branch_opens_as_its_commit() {
    let mut b = brief();
    b.closes = Some("#409".into());
    let (title, body) =
        b.pull_request_text(&[commit("test: wait for the event", "- One.\n- Two.")]);
    assert_eq!(title, "test: wait for the event");
    assert_eq!(body, "- One.\n- Two.\n\nCloses #409");
}

/// Several commits: the brief's title, and a line per commit.
#[test]
fn a_branch_of_several_commits_lists_them() {
    let (title, body) = brief().pull_request_text(&[commit("feat: a", "x"), commit("fix: b", "")]);
    assert_eq!(title, "Fix the thing");
    assert_eq!(body, "- feat: a\n- fix: b");
}

/// A body that closes its issue already is not told twice; with nothing
/// read, the brief still names the pull request.
#[test]
fn closing_is_said_once_and_nothing_read_falls_back_to_the_brief() {
    let mut b = brief();
    b.closes = Some("#409".into());
    let (_, body) = b.pull_request_text(&[commit("fix: x", "Done.\n\nCloses #409")]);
    assert_eq!(body.matches("Closes #409").count(), 1);
    let (title, body) = b.pull_request_text(&[]);
    assert_eq!(title, "Fix the thing");
    assert_eq!(body, "Closes #409");
}

/// A long branch lists at most so many commits and says how many more.
#[test]
fn a_long_branch_lists_a_bounded_number_of_commits() {
    let many: Vec<_> = (0..25).map(|n| commit(&format!("c{n}"), "")).collect();
    let (_, body) = brief().pull_request_text(&many);
    assert_eq!(body.lines().count(), 21, "{body}");
    assert!(body.ends_with("- and 5 more"), "{body}");
}

/// A command step runs on the PATH it is given, the shims an agent's
/// commands go through first, so its build goes where the agent's would.
#[test]
fn a_command_runs_on_the_path_it_is_given() {
    let path = std::ffi::OsString::from(format!(
        "/onehand-shims:{}",
        std::env::var("PATH").unwrap_or_default()
    ));
    let ran = facts::run_command_blocking(
        &std::env::temp_dir(),
        "echo \"$PATH\"",
        None,
        Some(path),
        &std::sync::atomic::AtomicBool::new(false),
    );
    assert!(ran.passed, "{}", ran.tail);
    assert!(ran.tail.starts_with("/onehand-shims:"), "{}", ran.tail);
}

/// `checkout()` with its first agent step's prompt set to `prompt`.
fn first_prompt_is(prompt: &str) -> Template {
    let mut template = checkout();
    let step = template
        .steps
        .iter_mut()
        .find(|s| matches!(s.kind, StepKind::Agent { .. }))
        .unwrap();
    if let StepKind::Agent { prompt: p, .. } = &mut step.kind {
        *p = prompt.to_string();
    }
    template
}

#[test]
fn handover_is_what_the_run_was_handed() {
    let template = first_prompt_is("Go on from: {handover}");
    let mut run = Run::new("1".into(), template.clone(), brief(), setup(None));
    run.handover = Some("the plan".into());
    assert_eq!(run.resume(0), Action::Measure);
    let said = prompt_of(run.measured(mark("a", "d0"), 0));
    assert!(said.starts_with("Go on from: the plan"), "{said}");
    let mut first = Run::new("2".into(), template, brief(), setup(None));
    assert_eq!(first.resume(0), Action::Measure);
    let said = prompt_of(first.measured(mark("a", "d0"), 0));
    assert!(said.starts_with("Go on from:\n"), "{said}");
}

#[test]
fn handover_is_a_variable_anywhere() {
    let template = first_prompt_is("Go on from: {handover}");
    assert!(validate(&template).is_empty(), "{:?}", validate(&template));
}

#[test]
fn a_retry_keeps_its_handover_and_its_column() {
    let mut prev = Run::new("1".into(), checkout(), brief(), setup(None));
    prev.handover = Some("the plan".into());
    prev.column = Some("Ship".into());
    let next = Run::retry_of(&prev, "2".into(), checkout(), None);
    assert_eq!(next.handover.as_deref(), Some("the plan"));
    assert_eq!(next.column.as_deref(), Some("Ship"));
}

#[test]
fn a_run_labels_itself_by_its_column() {
    let mut run = Run::new("1".into(), checkout(), brief(), setup(None));
    assert_eq!(run.label(2), "Run 2");
    run.column = Some("Review".into());
    assert_eq!(run.label(2), "Run 2 · Review");
}

/// The example workflow the documentation opens on is one this build reads.
#[test]
fn the_documented_example_workflow_is_read() {
    let doc = include_str!("../../../../docs/workflows.md");
    let start = doc.find("```toml\n").expect("an example") + "```toml\n".len();
    let end = start + doc[start..].find("\n```").expect("the example closes");
    if let Err(why) = super::store::parse(&doc[start..end]) {
        panic!("docs/workflows.md's example is refused: {why}");
    }
}

/// The documentation names every workflow onehand ships, by the name the
/// person sees.
#[test]
fn the_documentation_names_every_shipped_workflow() {
    let doc = include_str!("../../../../docs/workflows.md");
    for template in super::builtin::all() {
        assert!(
            doc.contains(&format!("*{}*", template.name)),
            "docs/workflows.md does not name the shipped workflow *{}*",
            template.name
        );
    }
}

/// The prompt variables the documentation lists are the ones a prompt may use.
#[test]
fn the_documented_prompt_variables_are_the_prompts() {
    let doc = include_str!("../../../../docs/workflows.md");
    let start = doc.find("### Prompts").expect("a Prompts section");
    let end = start + doc[start + 1..].find("\n#").expect("a section after it");
    let mut listed: Vec<&str> = doc[start..end]
        .split("`{")
        .skip(1)
        .filter_map(|rest| rest.split_once("}`").map(|(name, _)| name))
        .filter(|name| *name != "name" && *name != "output.<id>")
        .collect();
    listed.sort_unstable();
    listed.dedup();
    let mut want = super::prompt::NAMES.to_vec();
    want.sort_unstable();
    assert_eq!(
        listed, want,
        "docs/workflows.md's Prompts and prompt::NAMES differ"
    );
}

fn agent_step(mode: &str) -> String {
    format!(
        "[[steps]]\nid = \"extra\"\nlabel = \"Extra\"\nkind = \"agent\"\nprompt = \"Do it.\"\nmode = \"{mode}\"\n\n"
    )
}

fn levels_of(
    template: &Template,
) -> (
    Option<crate::chat::Permissions>,
    Option<bool>,
    Option<String>,
) {
    let step = template.steps.iter().find(|s| s.id == "extra").unwrap();
    match &step.kind {
        StepKind::Agent {
            permissions,
            plan,
            mode,
            ..
        } => (*permissions, *plan, mode.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_old_step_mode_reads_as_its_level_on_any_agent() {
    use crate::chat::Permissions;
    let t = with_step(&agent_step("acceptEdits")).unwrap();
    assert_eq!(levels_of(&t), (Some(Permissions::AllowEdits), None, None));
    let t = with_step(&agent_step("workspace-write")).unwrap();
    assert_eq!(levels_of(&t), (Some(Permissions::AllowEdits), None, None));
    let t = with_step(&agent_step("plan")).unwrap();
    assert_eq!(levels_of(&t), (None, Some(true), None));
}

#[test]
fn an_unknown_step_mode_is_kept_raw() {
    let t = with_step(&agent_step("code")).unwrap();
    assert_eq!(levels_of(&t), (None, None, Some("code".into())));
}

#[test]
fn a_saved_step_writes_its_level_not_a_mode() {
    let t = with_step(&agent_step("bypassPermissions")).unwrap();
    let text = toml::to_string_pretty(&t).unwrap();
    assert!(text.contains("permissions = \"bypass\""), "{text}");
    assert!(!text.contains("mode = "), "{text}");
    assert_eq!(store::parse(&text).unwrap(), t);
}
