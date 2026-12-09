use super::*;

fn agent(id: &str, keep_answer: bool) -> StepSpec {
    StepSpec {
        limit: None,
        id: id.to_string(),
        label: id.to_string(),
        kind: StepKind::Agent {
            prompt: String::new(),
            gates: Vec::new(),
            keep_answer,
            permissions: None,
            plan: None,
            mode: None,
            options: std::collections::BTreeMap::new(),
            agent: None,
        },
    }
}

fn command(id: &str, on_fail: &str) -> StepSpec {
    StepSpec {
        limit: None,
        id: id.to_string(),
        label: id.to_string(),
        kind: StepKind::Command {
            command: None,
            on_fail: on_fail.to_string(),
            timeout: None,
        },
    }
}

#[test]
fn facts_command_points_back() {
    let steps = [agent("plan", false), command("test", "plan")];
    assert_eq!(step_facts(1, &steps), vec!["on failure ↑ 1".to_string()]);
}

#[test]
fn facts_unknown_target_says_nothing() {
    let steps = [agent("plan", false), command("test", "nope")];
    assert!(step_facts(1, &steps).is_empty());
}

#[test]
fn facts_later_target_says_nothing() {
    let steps = [command("test", "plan"), agent("plan", false)];
    assert!(step_facts(0, &steps).is_empty());
}

#[test]
fn facts_agent_keeps_answer() {
    assert_eq!(
        step_facts(0, &[agent("plan", true)]),
        vec!["keeps answer".to_string()]
    );
}

#[test]
fn split_problems_first_per_step() {
    let problems = [
        (Some(1), "a".to_string()),
        (Some(1), "b".to_string()),
        (None, "c".to_string()),
        (Some(9), "d".to_string()),
    ];
    assert_eq!(
        split_problems(&problems, 3),
        vec![None, Some("a".to_string()), None]
    );
}

#[test]
fn follow_open_added() {
    assert_eq!(follow_open(Some(0), StepEdit::Added, 3), Some(2));
    assert_eq!(follow_open(None, StepEdit::Added, 1), Some(0));
}

#[test]
fn follow_open_moved_open_step() {
    assert_eq!(
        follow_open(Some(1), StepEdit::Moved { from: 1, to: 2 }, 3),
        Some(2)
    );
}

#[test]
fn follow_open_moved_neighbour() {
    assert_eq!(
        follow_open(Some(2), StepEdit::Moved { from: 1, to: 2 }, 3),
        Some(1)
    );
    assert_eq!(
        follow_open(Some(0), StepEdit::Moved { from: 1, to: 2 }, 3),
        Some(0)
    );
}

#[test]
fn follow_open_removed_open() {
    assert_eq!(follow_open(Some(1), StepEdit::Removed(1), 2), None);
}

#[test]
fn follow_open_removed_before() {
    assert_eq!(follow_open(Some(2), StepEdit::Removed(0), 2), Some(1));
}

#[test]
fn follow_open_removed_after() {
    assert_eq!(follow_open(Some(0), StepEdit::Removed(2), 2), Some(0));
}

#[test]
fn sentence_raises_the_first_letter() {
    assert_eq!(sentence("it has no name"), "It has no name");
    assert_eq!(sentence(""), "");
}

fn row(id: &str, value: &str) -> (String, String) {
    (id.to_string(), value.to_string())
}

fn map(pairs: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(id, value)| (id.to_string(), value.to_string()))
        .collect()
}

#[test]
fn a_drafts_settings_round_trip() {
    let mode = Some("plan".to_string());
    let options = map(&[("effort", "high"), ("model", "opus"), ("fast", "on")]);
    // Nothing known of the agent: every option is a row.
    let (text, picked, rows) = settings_texts(&mode, &options, &[]);
    assert!(picked.is_empty());
    assert_eq!(
        settings_of(&text, &picked, &rows),
        (mode.clone(), options.clone())
    );
    // The agent offers model and effort: those are picks, fast a row.
    let offered = ["model".to_string(), "effort".to_string()];
    let (text, picked, rows) = settings_texts(&mode, &options, &offered);
    assert_eq!(picked, map(&[("effort", "high"), ("model", "opus")]));
    assert_eq!(rows, vec![row("fast", "on")]);
    assert_eq!(settings_of(&text, &picked, &rows), (mode, options));
}

#[test]
fn blank_option_rows_are_dropped() {
    let rows = [row(" model ", " opus "), row("  ", ""), row("effort", "")];
    let (mode, options) = settings_of("  ", &map(&[("fast", "on")]), &rows);
    assert_eq!(mode, None);
    // A row with one side blank stays, for validation to name it.
    assert_eq!(
        options,
        map(&[("effort", ""), ("fast", "on"), ("model", "opus")])
    );
}

#[test]
fn clearing_a_pick_leaves_it_to_the_run() {
    let mut picked = map(&[("model", "opus")]);
    set_pick(&mut picked, "effort", Some("high"));
    set_pick(&mut picked, "model", Some("haiku"));
    assert_eq!(picked, map(&[("effort", "high"), ("model", "haiku")]));
    set_pick(&mut picked, "model", None);
    assert_eq!(settings_of("", &picked, &[]).1, map(&[("effort", "high")]));
}

#[test]
fn an_option_set_twice_is_found() {
    let none = std::collections::BTreeMap::new();
    let rows = [
        row("model", "opus"),
        row(" model ", "haiku"),
        row("effort", "high"),
        row("model", "sonnet"),
        row("", "x"),
        row(" ", "y"),
    ];
    assert_eq!(options_set_twice(&none, &rows), vec!["model".to_string()]);
    assert!(options_set_twice(&none, &[row("model", "a"), row("fast", "on")]).is_empty());
    // A pick and a row on one id is set twice too.
    let picked = map(&[("model", "opus"), ("effort", "high")]);
    assert_eq!(
        options_set_twice(&picked, &[row(" model ", "haiku"), row("fast", "on")]),
        vec!["model".to_string()]
    );
}

#[test]
fn typed_rows_the_agent_offers_become_picks() {
    let offer = onehand_core::workflow::Offer {
        modes: Vec::new(),
        options: vec![
            (
                "model".to_string(),
                vec!["strong".to_string(), "cheap".to_string()],
            ),
            ("effort".to_string(), vec!["low".to_string()]),
            ("fast".to_string(), vec!["on".to_string()]),
        ],
    };
    let rows = [
        row(" model ", " cheap "), // offered, a value it offers: adopted
        row("effort", "high"),     // a value not offered: stays typed
        row("other", "x"),         // an id not offered: stays typed
        row("fast", "on"),         // already picked: stays, set twice
        row("", ""),
    ];
    assert_eq!(adoptable(&rows, &map(&[("fast", "on")]), &offer), vec![0]);
    // Two rows on one id are left for the person to settle.
    let twice = [row("model", "cheap"), row("model", "strong")];
    assert!(adoptable(&twice, &map(&[]), &offer).is_empty());
}

fn named(id: &str, agent: Option<&str>) -> StepSpec {
    let mut step = agent_step(id);
    if let StepKind::Agent { agent: slot, .. } = &mut step.kind {
        *slot = agent.map(str::to_string);
    }
    step
}

fn agent_step(id: &str) -> StepSpec {
    agent(id, false)
}

/// The template a form on a one-step workflow naming `agent` writes back.
fn saved(
    agent: Option<&str>,
    set: Option<Option<&str>>,
    cx: &mut gpui::TestAppContext,
) -> Template {
    let dir = crate::shell::rig::folder("step-agent");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    cx.update(|window, cx| {
        let template = Template {
            schema_version: 1,
            id: "t".into(),
            version: 1,
            name: "t".into(),
            description: String::new(),
            place: Place::Worktree,
            misses: 3,
            timeout: "45m".into(),
            steps: vec![named("work", agent)],
        };
        let mut draft = WorkflowDraft::load(&template, None, false, window, cx);
        if let Some(to) = set {
            draft.steps[0].agent = to.map(str::to_string);
        }
        draft.to_template(cx).unwrap()
    })
}

#[gpui::test]
fn a_drafts_step_agent_round_trips(cx: &mut gpui::TestAppContext) {
    let template = saved(Some("Codex"), None, cx);
    assert_eq!(template.steps[0].agent(), Some("Codex"));
}

#[gpui::test]
fn choosing_the_runs_agent_writes_no_key(cx: &mut gpui::TestAppContext) {
    let template = saved(Some("Codex"), Some(None), cx);
    assert_eq!(template.steps[0].agent(), None);
    assert_eq!(
        template.schema_version,
        onehand_core::workflow::SCHEMA_VERSION
    );
}

#[gpui::test]
fn a_draft_with_a_step_agent_saves_as_version_2(cx: &mut gpui::TestAppContext) {
    let template = saved(None, Some(Some("Codex")), cx);
    assert_eq!(template.schema_version, 2);
}

fn review_template(on_reject: Option<&str>) -> Template {
    Template {
        schema_version: 1,
        id: "t".into(),
        version: 1,
        name: "t".into(),
        description: String::new(),
        place: Place::Worktree,
        misses: 3,
        timeout: "45m".into(),
        steps: vec![
            agent_step("work"),
            agent_step("fix"),
            StepSpec {
                limit: None,
                id: "review".into(),
                label: "Review".into(),
                kind: StepKind::Review {
                    of: "work".into(),
                    on_reject: on_reject.map(str::to_string),
                    agent: Some("Codex".into()),
                    prompt: "Review the change.".into(),
                    permissions: None,
                    plan: None,
                    mode: Some("plan".into()),
                    options: [("model".to_string(), "strong".to_string())].into(),
                },
            },
        ],
    }
}

fn saved_review(template: &Template, cx: &mut gpui::TestAppContext) -> Template {
    let dir = crate::shell::rig::folder("review-step");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    cx.update(|window, cx| {
        let draft = WorkflowDraft::load(template, None, false, window, cx);
        assert!(draft.steps[2].kind == Kind::Review);
        draft.to_template(cx).unwrap()
    })
}

#[gpui::test]
fn a_review_draft_round_trips(cx: &mut gpui::TestAppContext) {
    let template = review_template(Some("fix"));
    let saved = saved_review(&template, cx);
    assert_eq!(saved.steps, template.steps);
    assert_eq!(saved.schema_version, 2);
}

#[gpui::test]
fn a_review_on_reject_equal_to_of_writes_no_key(cx: &mut gpui::TestAppContext) {
    let saved = saved_review(&review_template(Some("work")), cx);
    let StepKind::Review { on_reject, .. } = &saved.steps[2].kind else {
        panic!("not a review");
    };
    assert_eq!(*on_reject, None);
}

#[gpui::test]
fn a_review_draft_saves_as_version_2(cx: &mut gpui::TestAppContext) {
    let saved = saved_review(&review_template(None), cx);
    assert_eq!(saved.schema_version, 2);
}

/// The template a one-step form writes back after its limit field holds
/// `typed`, if given; the step starts with `limit`.
fn saved_limit(limit: Option<u32>, typed: Option<&str>, cx: &mut gpui::TestAppContext) -> Template {
    let dir = crate::shell::rig::folder("step-limit");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    cx.update(|window, cx| {
        let mut step = named("work", None);
        step.limit = limit;
        let template = Template {
            schema_version: 1,
            id: "t".into(),
            version: 1,
            name: "t".into(),
            description: String::new(),
            place: Place::Worktree,
            misses: 3,
            timeout: "45m".into(),
            steps: vec![step],
        };
        let draft = WorkflowDraft::load(&template, None, false, window, cx);
        if let Some(text) = typed {
            draft.steps[0].limit.set_value(text, window, cx);
        }
        draft.to_template(cx).unwrap()
    })
}

#[gpui::test]
fn a_drafts_limit_round_trips(cx: &mut gpui::TestAppContext) {
    let kept = saved_limit(Some(2), None, cx);
    assert_eq!(kept.steps[0].limit, Some(2));
    assert_eq!(kept.schema_version, 2);
    let typed = saved_limit(None, Some(" 3 "), cx);
    assert_eq!(typed.steps[0].limit, Some(3));
}

#[gpui::test]
fn an_empty_limit_writes_no_key(cx: &mut gpui::TestAppContext) {
    let template = saved_limit(Some(2), Some(""), cx);
    assert_eq!(template.steps[0].limit, None);
    assert_eq!(
        template.schema_version,
        onehand_core::workflow::SCHEMA_VERSION
    );
}

#[gpui::test]
fn a_limit_that_is_not_a_number_is_a_problem(cx: &mut gpui::TestAppContext) {
    let dir = crate::shell::rig::folder("step-limit");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    cx.update(|window, cx| {
        let template = Template::blank("t");
        let mut draft = WorkflowDraft::load(&template, None, false, window, cx);
        draft.add_step(Kind::Agent, window, cx);
        let at = draft.steps.len() - 1;
        draft.steps[at].limit.set_value("two", window, cx);
        let problems = draft.problem_list(cx);
        assert!(
            problems
                .iter()
                .any(|(step, said)| *step == Some(at) && said.contains("limit"))
        );
    });
}

/// A workflow of an agent step and a command step whose timeout is
/// `timeout`, the workflow's own `none`.
fn timed_template(timeout: Option<&str>) -> Template {
    let mut template = review_template(None);
    template.timeout = "none".into();
    template.steps.truncate(1);
    template.steps.push(StepSpec {
        limit: None,
        id: "verify".into(),
        label: "Verify".into(),
        kind: StepKind::Command {
            command: None,
            on_fail: "work".into(),
            timeout: timeout.map(str::to_string),
        },
    });
    template
}

fn saved_as_is(template: &Template, cx: &mut gpui::TestAppContext) -> Template {
    let dir = crate::shell::rig::folder("timed-step");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    cx.update(|window, cx| {
        WorkflowDraft::load(template, None, false, window, cx)
            .to_template(cx)
            .unwrap()
    })
}

/// A command step's timeout, `none` included, and the workflow's `none`
/// come back from the form as they went in; an empty field writes no key.
#[gpui::test]
fn a_command_timeout_round_trips(cx: &mut gpui::TestAppContext) {
    for timeout in [Some("none"), Some("30m"), None] {
        let template = timed_template(timeout);
        let saved = saved_as_is(&template, cx);
        assert_eq!(saved.steps, template.steps, "{timeout:?}");
        assert_eq!(saved.timeout, "none");
    }
}

/// A step's level, its plan and a raw mode a file kept come back out of the
/// editor as they went in.
#[gpui::test]
fn a_step_draft_round_trips_its_level_plan_and_raw_mode(cx: &mut gpui::TestAppContext) {
    use onehand_core::chat::Permissions;
    let dir = crate::shell::rig::folder("step-level");
    let (_, _, cx) = crate::shell::rig::shell(cx, dir, vec![crate::shell::rig::nowhere()]);
    let mut step = agent_step("work");
    if let StepKind::Agent {
        permissions,
        plan,
        mode,
        ..
    } = &mut step.kind
    {
        (*permissions, *plan, *mode) = (Some(Permissions::Auto), Some(true), Some("code".into()));
    }
    let template = Template {
        schema_version: 1,
        id: "t".into(),
        version: 1,
        name: "t".into(),
        description: String::new(),
        place: Place::Worktree,
        misses: 3,
        timeout: "45m".into(),
        steps: vec![step],
    };
    let saved = cx.update(|window, cx| {
        WorkflowDraft::load(&template, None, false, window, cx)
            .to_template(cx)
            .unwrap()
    });
    let StepKind::Agent {
        permissions,
        plan,
        mode,
        ..
    } = &saved.steps[0].kind
    else {
        panic!("an agent step")
    };
    assert_eq!(
        (*permissions, *plan, mode.as_deref()),
        (Some(Permissions::Auto), Some(true), Some("code"))
    );
}
