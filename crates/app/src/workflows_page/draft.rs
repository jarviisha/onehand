use gpui::{App, Window};
use onehand_core::workflow::{self as core, GateKind, Place, StepKind, StepSpec, Template};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The lines a step's prompt shows when it is short.
const PROMPT_MIN_ROWS: usize = 6;

/// The lines a step's prompt grows to before it scrolls.
const PROMPT_MAX_ROWS: usize = 24;

/// The template form's fields.
///
/// `file` is the template being changed, or `None` for a new one or a
/// duplicate; `original` is what it was when the form opened or was last
/// saved, which is what "not saved" is measured against.
pub struct WorkflowDraft {
    pub file: Option<PathBuf>,
    pub original: Template,
    pub name: onehand_ui::TextBox,
    pub description: onehand_ui::TextBox,
    pub misses: onehand_ui::TextBox,
    pub timeout: onehand_ui::TextBox,
    pub place: Place,
    pub steps: Vec<StepDraft>,
    /// The one step open under its row, if any.
    pub open_step: Option<usize>,
    /// One onehand ships, shown read-only: it is changed by duplicating it.
    pub shipped: bool,
    /// The agent whose offer the steps' options were last sorted into picks
    /// and typed rows by, while one was known.
    sorted_by: Option<onehand_core::config::AgentSpec>,
}

/// A step's kind as the form holds it: the kind alone, its fields kept apart
/// on [`StepDraft`] so switching kinds and back loses nothing typed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Agent,
    Review,
    Command,
    Approval,
    Push,
    PullRequest,
    StatusChecks,
}

impl Kind {
    pub(super) const ALL: [Self; 7] = [
        Self::Agent,
        Self::Review,
        Self::Command,
        Self::Approval,
        Self::Push,
        Self::PullRequest,
        Self::StatusChecks,
    ];

    /// What a person calls it.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Review => "Review",
            Self::Command => "Command",
            Self::Approval => "Approval",
            Self::Push => "Push",
            Self::PullRequest => "Pull request",
            Self::StatusChecks => "Status checks",
        }
    }
}

/// One step's fields. The prompt, gates, command and the step another kind
/// points at are all kept whatever the kind, so switching kinds and back
/// loses nothing typed.
pub struct StepDraft {
    /// Its row's place in the Tab order, kept as the step is moved.
    pub(super) focus: gpui::FocusHandle,
    pub id: onehand_ui::TextBox,
    pub label: onehand_ui::TextBox,
    pub kind: Kind,
    pub prompt: onehand_ui::TextArea,
    pub gates: Vec<GateKind>,
    pub keep_answer: bool,
    /// The level an agent step's visits run at; `None`, the run's own.
    pub permissions: Option<onehand_core::chat::Permissions>,
    /// Whether an agent step's visits plan first; `None`, the run's own.
    pub plan: Option<bool>,
    /// The mode an agent step's visits run in; empty, the run's own. Typed,
    /// or set by picking one the agent offers.
    pub mode: onehand_ui::TextBox,
    /// An agent step's options picked from what the agent offers, by id.
    pub picked: BTreeMap<String, String>,
    /// The agent an agent step runs on, by name; `None`, the run's own.
    /// Kept when it is no longer in the agent list.
    pub agent: Option<String>,
    /// An agent step's other options, typed, a row each: the option's id,
    /// its value.
    pub options: Vec<(onehand_ui::TextBox, onehand_ui::TextBox)>,
    pub command: onehand_ui::TextBox,
    /// How long status checks are waited on.
    pub wait: onehand_ui::TextBox,
    /// How long a command step's command may run, as typed; empty, the
    /// default.
    pub timeout: onehand_ui::TextBox,
    /// The step a command or status checks go back to, an approval
    /// approves, or a review reviews, by id.
    pub target: String,
    /// The step a review sends back to, by id; empty, the one it reviews.
    pub reject: String,
    /// How many runs may hold the step at once, as typed; empty, no limit.
    pub limit: onehand_ui::TextBox,
}

impl StepDraft {
    pub(super) fn new(spec: &StepSpec, window: &mut Window, cx: &mut App) -> Self {
        let input = |text: &str, window: &mut Window, cx: &mut App| {
            let text = text.to_string();
            onehand_ui::TextBox::new(window, cx, |b| b.default_value(text))
        };
        let mut wait = core::DEFAULT_WAIT;
        let mut timeout = "";
        let mut reject = String::new();
        let (kind, prompt, gates, keep_answer, mode, options, command, target) = match &spec.kind {
            StepKind::Agent {
                prompt,
                gates,
                keep_answer,
                mode,
                options,
                agent: _,
                permissions: _,
                plan: _,
            } => (
                Kind::Agent,
                prompt.as_str(),
                gates.clone(),
                *keep_answer,
                mode.clone(),
                options.clone(),
                "",
                "",
            ),
            StepKind::Review {
                of,
                on_reject,
                agent: _,
                prompt,
                mode,
                options,
                permissions: _,
                plan: _,
            } => {
                reject = on_reject.clone().unwrap_or_default();
                (
                    Kind::Review,
                    prompt.as_str(),
                    Vec::new(),
                    false,
                    mode.clone(),
                    options.clone(),
                    "",
                    of.as_str(),
                )
            }
            StepKind::Command {
                command,
                on_fail,
                timeout: limit,
            } => {
                timeout = limit.as_deref().unwrap_or_default();
                (
                    Kind::Command,
                    "",
                    Vec::new(),
                    false,
                    None,
                    BTreeMap::new(),
                    command.as_deref().unwrap_or_default(),
                    on_fail.as_str(),
                )
            }
            StepKind::Approval { of } => (
                Kind::Approval,
                "",
                Vec::new(),
                false,
                None,
                BTreeMap::new(),
                "",
                of.as_str(),
            ),
            StepKind::Push => (
                Kind::Push,
                "",
                Vec::new(),
                false,
                None,
                BTreeMap::new(),
                "",
                "",
            ),
            StepKind::PullRequest => (
                Kind::PullRequest,
                "",
                Vec::new(),
                false,
                None,
                BTreeMap::new(),
                "",
                "",
            ),
            StepKind::StatusChecks {
                on_fail,
                wait: waits,
            } => {
                wait = waits.as_str();
                (
                    Kind::StatusChecks,
                    "",
                    Vec::new(),
                    false,
                    None,
                    BTreeMap::new(),
                    "",
                    on_fail.as_str(),
                )
            }
        };
        let prompt = prompt.to_string();
        // An option the agent runs take is known to offer opens as a pick;
        // the rest, or all while nothing is known, as rows to type in.
        let offered: Vec<String> = agent_offer(spec.agent(), cx)
            .and_then(|(_, offer)| offer)
            .map(|offer| offer.options.into_iter().map(|(id, _)| id).collect())
            .unwrap_or_default();
        let (mode, picked, options) = settings_texts(&mode, &options, &offered);
        let (permissions, plan) = match &spec.kind {
            StepKind::Agent {
                permissions, plan, ..
            }
            | StepKind::Review {
                permissions, plan, ..
            } => (*permissions, *plan),
            _ => (None, None),
        };
        Self {
            focus: cx.focus_handle().tab_stop(true),
            permissions,
            plan,
            id: input(&spec.id, window, cx),
            label: input(&spec.label, window, cx),
            kind,
            limit: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder("No limit")
                    .default_value(spec.limit.map(|n| n.to_string()).unwrap_or_default())
            }),
            agent: spec.agent().map(str::to_string),
            // A prompt is the step's whole instruction: it grows with what is
            // written, from a paragraph to most of a screen, and scrolls past
            // that. Only one step is open at a time, so its height pushes
            // nothing a person is reading.
            prompt: onehand_ui::TextArea::new(window, cx, |b| {
                b.auto_grow(PROMPT_MIN_ROWS, PROMPT_MAX_ROWS)
                    .default_value(prompt)
            }),
            gates,
            keep_answer,
            mode: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder("Empty: the run's mode").default_value(mode)
            }),
            picked,
            options: options
                .into_iter()
                .map(|(id, value)| option_row(&id, &value, window, cx))
                .collect(),
            command: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder("Empty: the project's check command")
                    .default_value(command.to_string())
            }),
            wait: input(wait, window, cx),
            timeout: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder(format!("Empty: {}", core::DEFAULT_COMMAND_TIMEOUT))
                    .default_value(timeout.to_string())
            }),
            target: target.to_string(),
            reject,
        }
    }

    /// Add an empty option row at the end, the keyboard on its id.
    pub(super) fn add_option(&mut self, window: &mut Window, cx: &mut App) {
        let row = option_row("", "", window, cx);
        let focus = row.0.focus_handle(cx);
        window.focus(&focus, cx);
        self.options.push(row);
    }

    /// The option rows' texts, as typed.
    pub(super) fn option_texts(&self, cx: &App) -> Vec<(String, String)> {
        self.options
            .iter()
            .map(|(id, value)| (id.value(cx).to_string(), value.value(cx).to_string()))
            .collect()
    }

    pub(super) fn to_spec(&self, cx: &App) -> StepSpec {
        let command = self.command.value(cx).trim().to_string();
        let (mode, options) =
            settings_of(&self.mode.value(cx), &self.picked, &self.option_texts(cx));
        StepSpec {
            id: self.id.value(cx).trim().to_string(),
            label: self.label.value(cx).trim().to_string(),
            limit: self.limit.value(cx).trim().parse().ok(),
            kind: match self.kind {
                Kind::Review => StepKind::Review {
                    of: self.target.clone(),
                    on_reject: (!self.reject.is_empty() && self.reject != self.target)
                        .then(|| self.reject.clone()),
                    agent: self.agent.clone(),
                    prompt: self.prompt.value(cx).to_string(),
                    permissions: self.permissions,
                    plan: self.plan,
                    mode,
                    options,
                },
                Kind::Agent => StepKind::Agent {
                    prompt: self.prompt.value(cx).to_string(),
                    gates: self.gates.clone(),
                    keep_answer: self.keep_answer,
                    permissions: self.permissions,
                    plan: self.plan,
                    mode,
                    options,
                    agent: self.agent.clone(),
                },
                Kind::Command => {
                    let timeout = self.timeout.value(cx).trim().to_string();
                    StepKind::Command {
                        command: (!command.is_empty()).then_some(command),
                        on_fail: self.target.clone(),
                        timeout: (!timeout.is_empty()).then_some(timeout),
                    }
                }
                Kind::Approval => StepKind::Approval {
                    of: self.target.clone(),
                },
                Kind::Push => StepKind::Push,
                Kind::PullRequest => StepKind::PullRequest,
                Kind::StatusChecks => StepKind::StatusChecks {
                    on_fail: self.target.clone(),
                    wait: self.wait.value(cx).trim().to_string(),
                },
            },
        }
    }
}

impl WorkflowDraft {
    /// A form on `template`, kept in `file`.
    pub fn load(
        template: &Template,
        file: Option<PathBuf>,
        shipped: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let input = |text: String, window: &mut Window, cx: &mut App| {
            onehand_ui::TextBox::new(window, cx, |b| b.default_value(text))
        };
        Self {
            file,
            original: template.clone(),
            name: input(template.name.clone(), window, cx),
            description: input(template.description.clone(), window, cx),
            misses: input(template.misses.to_string(), window, cx),
            timeout: input(template.timeout.clone(), window, cx),
            place: template.place,
            steps: template
                .steps
                .iter()
                .map(|step| StepDraft::new(step, window, cx))
                .collect(),
            open_step: None,
            shipped,
            sorted_by: run_agent_offer(cx)
                .filter(|(_, offer)| offer.is_some())
                .map(|(spec, _)| spec),
        }
    }

    /// Once what the agent runs take offers becomes known (a check came
    /// back, or that agent changed), a typed row naming an option it
    /// offers, with one of its values, becomes that option's pick, so each
    /// id has one place. A row being typed in is left as it is: moving it
    /// would take the keyboard from under the person.
    pub fn adopt_offer(&mut self, window: &Window, cx: &App) {
        let known = run_agent_offer(cx).and_then(|(spec, offer)| Some((spec, offer?)));
        let Some((spec, offer)) = known else {
            self.sorted_by = None;
            return;
        };
        if self.sorted_by.as_ref() == Some(&spec) {
            return;
        }
        for step in &mut self.steps {
            // A step on an agent of its own is sorted by that one's offer
            // when it opens, not by the run's.
            if step.agent.is_some() {
                continue;
            }
            let rows = step.option_texts(cx);
            for at in adoptable(&rows, &step.picked, &offer).into_iter().rev() {
                let (id_field, value_field) = &step.options[at];
                if id_field.focus_handle(cx).is_focused(window)
                    || value_field.focus_handle(cx).is_focused(window)
                {
                    continue;
                }
                let (id, value) = &rows[at];
                set_pick(&mut step.picked, id.trim(), Some(value.trim()));
                step.options.remove(at);
            }
        }
        self.sorted_by = Some(spec);
    }

    /// The template this form describes, or why the allowance of misses does
    /// not read as a number.
    pub fn to_template(&self, cx: &App) -> Result<Template, String> {
        let misses = self.misses.value(cx).trim().to_string();
        let misses = misses
            .parse()
            .map_err(|_| format!("the misses allowed, `{misses}`, is not a whole number"))?;
        Ok(Template {
            schema_version: onehand_core::workflow::SCHEMA_VERSION,
            id: self.original.id.clone(),
            version: self.original.version,
            name: self.name.value(cx).trim().to_string(),
            description: self.description.value(cx).trim().to_string(),
            place: self.place,
            misses,
            timeout: self.timeout.value(cx).trim().to_string(),
            steps: self.steps.iter().map(|step| step.to_spec(cx)).collect(),
        })
    }

    /// Everything that keeps the form from being saved, each with the step
    /// it is about, if one.
    pub fn problem_list(&self, cx: &App) -> Vec<(Option<usize>, String)> {
        let mut problems: Vec<(Option<usize>, String)> = match self.to_template(cx) {
            Ok(template) => core::validate(&template)
                .into_iter()
                .map(|problem| (problem.step, problem.said))
                .collect(),
            Err(why) => vec![(None, why)],
        };
        // The spec holds an option once, so a second row with its id would
        // be lost on save without a word: said here, before that.
        for (at, step) in self.steps.iter().enumerate() {
            if matches!(step.kind, Kind::Agent | Kind::Review) {
                problems.extend(
                    options_set_twice(&step.picked, &step.option_texts(cx))
                        .into_iter()
                        .map(|id| (Some(at), format!("the option {id} is set twice"))),
                );
            }
        }
        // A limit that is not a whole number reads as no limit, so it is said
        // here rather than dropped on save without a word.
        for (at, step) in self.steps.iter().enumerate() {
            let limit = step.limit.value(cx).trim().to_string();
            if !limit.is_empty() && limit.parse::<u32>().is_err() {
                problems.push((
                    Some(at),
                    format!("the limit, `{limit}`, is not a whole number"),
                ));
            }
        }
        problems
    }

    /// Everything that keeps the form from being saved, as sentences.
    pub fn problems(&self, cx: &App) -> Vec<String> {
        self.problem_list(cx)
            .into_iter()
            .map(|(step, said)| match step {
                Some(at) => format!("Step {}: {said}", at + 1),
                // Said as a sentence on its own, so it starts as one.
                None => sentence(&said),
            })
            .collect()
    }

    /// Whether the form holds something not yet saved. The schema it would
    /// be saved at is not something the person changed.
    pub fn dirty(&self, cx: &App) -> bool {
        let original = Template {
            schema_version: onehand_core::workflow::SCHEMA_VERSION,
            ..self.original.clone()
        };
        self.to_template(cx).ok().as_ref() != Some(&original)
    }

    /// Add a step of `kind` at the end, with an id no other step has.
    pub fn add_step(&mut self, kind: Kind, window: &mut Window, cx: &mut App) {
        let taken: Vec<String> = self
            .steps
            .iter()
            .map(|step| step.id.value(cx).to_string())
            .collect();
        let id = (1..)
            .map(|n| format!("step-{n}"))
            .find(|id| !taken.contains(id))
            .unwrap_or_default();
        let spec = StepSpec {
            id,
            label: kind.label().to_string(),
            limit: None,
            kind: match kind {
                Kind::Agent => StepKind::Agent {
                    prompt: String::new(),
                    gates: Vec::new(),
                    keep_answer: false,
                    permissions: None,
                    plan: None,
                    mode: None,
                    options: BTreeMap::new(),
                    agent: None,
                },
                Kind::Review => StepKind::Review {
                    of: String::new(),
                    on_reject: None,
                    agent: None,
                    prompt: String::new(),
                    permissions: None,
                    plan: None,
                    mode: None,
                    options: BTreeMap::new(),
                },
                Kind::Command => StepKind::Command {
                    command: None,
                    on_fail: String::new(),
                    timeout: None,
                },
                Kind::Approval => StepKind::Approval { of: String::new() },
                Kind::Push => StepKind::Push,
                Kind::PullRequest => StepKind::PullRequest,
                Kind::StatusChecks => StepKind::StatusChecks {
                    on_fail: String::new(),
                    wait: core::DEFAULT_WAIT.to_string(),
                },
            },
        };
        self.steps.push(StepDraft::new(&spec, window, cx));
        self.open_step = follow_open(self.open_step, StepEdit::Added, self.steps.len());
    }

    /// Remove the step at `at`.
    pub fn remove_step(&mut self, at: usize) {
        if at < self.steps.len() {
            self.steps.remove(at);
            self.open_step = follow_open(self.open_step, StepEdit::Removed(at), self.steps.len());
        }
    }

    /// Open the step at `at` under its row, closing the one open; or close it
    /// when it is the one open.
    pub fn toggle_step(&mut self, at: usize) {
        self.open_step = (self.open_step != Some(at)).then_some(at);
    }

    /// Move the step at `at` one place up, or down.
    pub fn move_step(&mut self, at: usize, up: bool) {
        let to = match up {
            true => at.checked_sub(1),
            false => Some(at + 1).filter(|to| *to < self.steps.len()),
        };
        if let Some(to) = to {
            self.steps.swap(at, to);
            self.open_step = follow_open(
                self.open_step,
                StepEdit::Moved { from: at, to },
                self.steps.len(),
            );
        }
    }
}

/// One option row's two fields, holding `id` and `value`.
fn option_row(
    id: &str,
    value: &str,
    window: &mut Window,
    cx: &mut App,
) -> (onehand_ui::TextBox, onehand_ui::TextBox) {
    let input = |placeholder: &'static str, text: &str, window: &mut Window, cx: &mut App| {
        let text = text.to_string();
        onehand_ui::TextBox::new(window, cx, |b| {
            b.placeholder(placeholder).default_value(text)
        })
    };
    (
        input("Option", id, window, cx),
        input("Value", value, window, cx),
    )
}

/// The agent runs take by default (the first configured) and what it was
/// seen to offer, if anything yet; `None` when
/// no such agent is configured.
pub(super) fn run_agent_offer(
    cx: &App,
) -> Option<(onehand_core::config::AgentSpec, Option<core::Offer>)> {
    agent_offer(None, cx)
}

/// The agent named `name`, found by exact name, or the run's own when none
/// is named, and what it was seen to offer; `None` when it is not in the
/// agent list.
pub(super) fn agent_offer(
    name: Option<&str>,
    cx: &App,
) -> Option<(onehand_core::config::AgentSpec, Option<core::Offer>)> {
    let spec = onehand_core::config::agent_or_first(
        &crate::state::Shared::global(cx).settings.agents,
        name,
    )?
    .clone();
    let offer = crate::task::facts::offered(&spec, cx);
    Some((spec, offer))
}

/// A step's mode and options as the form's fields hold them: the mode's
/// text, the options whose ids are in `offered` as picks, and a row of id
/// and value per other option.
pub(super) fn settings_texts(
    mode: &Option<String>,
    options: &BTreeMap<String, String>,
    offered: &[String],
) -> (String, BTreeMap<String, String>, Vec<(String, String)>) {
    let (picked, rows): (Vec<_>, Vec<_>) = options
        .iter()
        .map(|(id, value)| (id.clone(), value.clone()))
        .partition(|(id, _)| offered.contains(id));
    (
        mode.clone().unwrap_or_default(),
        picked.into_iter().collect(),
        rows,
    )
}

/// The mode and options the form's fields say, trimmed: a blank mode is
/// none, the picks as they are, a row blank on both sides is dropped, and a
/// row blank on one side is kept so validation names it.
pub(super) fn settings_of(
    mode: &str,
    picked: &BTreeMap<String, String>,
    rows: &[(String, String)],
) -> (Option<String>, BTreeMap<String, String>) {
    let mode = mode.trim();
    let mut options = picked.clone();
    options.extend(
        rows.iter()
            .map(|(id, value)| (id.trim().to_string(), value.trim().to_string()))
            .filter(|(id, value)| !id.is_empty() || !value.is_empty()),
    );
    ((!mode.is_empty()).then(|| mode.to_string()), options)
}

/// The typed rows, by place in order, that become picks under `offer`: an
/// id it offers, not picked already and set by no other row, to one of its
/// values.
pub(super) fn adoptable(
    rows: &[(String, String)],
    picked: &BTreeMap<String, String>,
    offer: &core::Offer,
) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, (id, value))| {
            let id = id.trim();
            !picked.contains_key(id)
                && rows.iter().filter(|(other, _)| other.trim() == id).count() == 1
                && offer.options.iter().any(|(offered, values)| {
                    offered == id && values.iter().any(|v| v == value.trim())
                })
        })
        .map(|(at, _)| at)
        .collect()
}

/// Pick `value` for option `id`, or with `None` leave it to the run.
pub(super) fn set_pick(picked: &mut BTreeMap<String, String>, id: &str, value: Option<&str>) {
    match value {
        Some(value) => picked.insert(id.to_string(), value.to_string()),
        None => picked.remove(id),
    };
}

/// The option ids, trimmed, set more than once, by a pick and a row or by
/// two rows, each once.
pub(super) fn options_set_twice(
    picked: &BTreeMap<String, String>,
    rows: &[(String, String)],
) -> Vec<String> {
    let mut seen: std::collections::BTreeSet<&str> = picked.keys().map(String::as_str).collect();
    let mut twice = Vec::new();
    for (id, _) in rows {
        let id = id.trim();
        if !id.is_empty() && !seen.insert(id) && !twice.iter().any(|t| t == id) {
            twice.push(id.to_string());
        }
    }
    twice
}

/// `said` with its first letter raised, as a sentence standing alone starts.
fn sentence(said: &str) -> String {
    let mut chars = said.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// What a step's row says of it beside its name, in muted words: where a
/// failure sends the run back to, by the number of an earlier step, and that
/// an agent step keeps its answer.
pub(super) fn step_facts(at: usize, steps: &[StepSpec]) -> Vec<String> {
    let step = &steps[at];
    let earlier = |id: &str| steps[..at].iter().position(|s| s.id == id);
    let mut facts = Vec::new();
    match &step.kind {
        StepKind::Command { on_fail, .. } | StepKind::StatusChecks { on_fail, .. } => {
            if let Some(k) = earlier(on_fail) {
                facts.push(format!("on failure ↑ {}", k + 1));
            }
        }
        StepKind::Agent { keep_answer, .. } => {
            if *keep_answer {
                facts.push("keeps answer".to_string());
            }
        }
        StepKind::Review { .. }
        | StepKind::Approval { .. }
        | StepKind::Push
        | StepKind::PullRequest => {}
    }
    facts
}

/// Per step, the first problem said of it, so its row shows it shut.
pub(super) fn split_problems(
    problems: &[(Option<usize>, String)],
    steps: usize,
) -> Vec<Option<String>> {
    let mut first = vec![None; steps];
    for (step, said) in problems {
        if let Some(slot) = step.and_then(|at| first.get_mut(at)) {
            slot.get_or_insert_with(|| said.clone());
        }
    }
    first
}

/// A change to the steps' order or number, which the open one follows.
#[derive(Clone, Copy)]
pub(super) enum StepEdit {
    Added,
    Moved { from: usize, to: usize },
    Removed(usize),
}

/// Which step is open after `edit`, `len_after` steps then standing: a step
/// just added, the open one where it moved to, none when it was removed.
pub(super) fn follow_open(open: Option<usize>, edit: StepEdit, len_after: usize) -> Option<usize> {
    match edit {
        StepEdit::Added => len_after.checked_sub(1),
        StepEdit::Moved { from, to } => open.map(|at| match at {
            at if at == from => to,
            at if at == to => from,
            at => at,
        }),
        StepEdit::Removed(gone) => open.and_then(|at| match at.cmp(&gone) {
            std::cmp::Ordering::Less => Some(at),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(at - 1),
        }),
    }
}

#[cfg(test)]
mod tests;
