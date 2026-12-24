//! What happens next for a setting: shown at once, written after, put back
//! when its write fails; and what each agent offers, learned when one comes
//! up or when a person asks to check it.
//!
//! **Decided here, carried out elsewhere.** A [`SettingsDrive`] owns the
//! agents a session can be opened with, the appearance, what each agent was
//! last seen to offer, and the checks under way or failed. A change is put in
//! force at once ([`Effect::Show`]) and written after every write before it
//! ([`Effect::Write`]); a write that fails puts back each setting no later
//! write carries, to its last value known saved, and is said once
//! ([`Signal::SaveFailed`]). The ordering and the put-back are
//! [`crate::saving::Saves`]'.
//!
//! **The agent list is never put back.** Its form already waited on the
//! press, so a write that fails is said and the list on screen stands; the
//! next edit's write carries it.
//!
//! **A check is never run unasked**: it costs an agent start. It is brought up
//! as far as its session, whose answer carries the modes and config options
//! ([`fold_probe`]), and dropped, within [`CHECK_WAIT`].

use super::{AgentEdit, AgentSpec, AppConfig, Appearance, HostEdit, HostSpec, TranscriptView};
use crate::acp::AcpEvent;
use crate::host::probe::Probed;
use crate::saving::{Pending, Saves};
use crate::workflow::Offer;
use crate::workspace::HostName;
use std::ops::Deref;
use std::path::PathBuf;
use std::time::Duration;

/// How long an agent is given to come up before its check gives up on it.
pub const CHECK_WAIT: Duration = Duration::from_secs(90);

/// One setting, put back on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Setting {
    Appearance,
    /// Whether what moves on its own is held still.
    ReduceMotion,
    /// How a conversation shows the agent's work.
    Transcript,
    Agents,
    /// Whether a program outside onehand may use the tools.
    Outside,
    Hosts,
    /// Whether the Telegram bridge is switched on.
    TelegramOn,
    /// The chats allowed to reach it.
    TelegramChats,
}

/// A setting's value, as it is put in force.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Appearance(Appearance),
    ReduceMotion(Option<bool>),
    Transcript(TranscriptView),
    Outside(bool),
    TelegramOn(bool),
    TelegramChats(Vec<String>),
    /// The agent list, which is never put back.
    Agents,
    /// The declared hosts, never put back either: a failed write is said
    /// and the list on screen stands.
    Hosts,
}

/// What one write edits in the file, in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    Appearance(Appearance),
    ReduceMotion(Option<bool>),
    Transcript(TranscriptView),
    Agents(Box<AgentEdit>),
    Outside(bool),
    Hosts(HostEdit),
    TelegramOn(bool),
    TelegramChats(Vec<String>),
}

impl Edit {
    /// Make the edit on `cfg`, as it is read from the file at the write.
    pub fn apply(&self, cfg: &mut AppConfig) {
        match self {
            Self::Appearance(choice) => cfg.appearance = *choice,
            Self::ReduceMotion(on) => cfg.reduce_motion = *on,
            Self::Transcript(view) => cfg.transcript = *view,
            Self::Agents(edit) => edit.apply(&mut cfg.agents),
            Self::Outside(on) => cfg.control.outside = *on,
            Self::Hosts(edit) => edit.apply(&mut cfg.hosts),
            Self::TelegramOn(on) => cfg.remote.telegram.enabled = *on,
            Self::TelegramChats(chats) => cfg.remote.telegram.allowed_chats = chats.clone(),
        }
    }

    /// What the write is, in a person's words, for the line saying it failed.
    fn doing(&self) -> &'static str {
        match self {
            Self::Appearance(_) => "Saving the appearance",
            Self::ReduceMotion(_) => "Saving the motion setting",
            Self::Transcript(_) => "Saving the transcript's view",
            Self::Agents(_) => "Saving the agents",
            Self::Outside(_) => "Saving outside control",
            Self::Hosts(_) => "Saving the hosts",
            Self::TelegramOn(_) => "Saving the Telegram switch",
            Self::TelegramChats(_) => "Saving the allowed chats",
        }
    }
}

/// A check of an agent under way, or the last one that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checking {
    Running,
    Failed(String),
}

/// What an agent's *Test* found of its command, or that it is looking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tested {
    Running,
    /// Where it was found, and the version a built-in agent's binary gave.
    Found(PathBuf, Option<String>),
    Missing,
}

/// A probe of a host under way, or what the last one came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostProbe {
    Running,
    Found(Probed),
    Failed(String),
}

/// What the settings are, read through the drive.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    pub agents: Vec<AgentSpec>,
    pub appearance: Appearance,
    /// Whether the person chose to hold still what moves on its own; none,
    /// the desktop's wish holds.
    pub reduce_motion: Option<bool>,
    /// How a conversation shows the agent's work.
    pub transcript: TranscriptView,
    /// What each agent offered when it last came up, by the spec it was
    /// started with. For this process only: a restart forgets, so an adapter
    /// upgraded meanwhile is looked at afresh.
    pub offers_seen: Vec<(AgentSpec, Offer)>,
    /// What each agent offered when a session of it last came up, by its
    /// name, kept across launches.
    facts: super::FactsFile,
    /// The checks under way, or the last one that failed, per spec.
    pub checks: Vec<(AgentSpec, Checking)>,
    /// What the last *Test* of each command line found, or that it runs.
    /// For this process, every window's.
    tested: Vec<(String, Tested)>,
    /// The hosts a person declared.
    pub hosts: Vec<HostSpec>,
    /// The probe of each host under way, or what its last one came to. For
    /// this process only: a restart asks again when a person does.
    host_probes: Vec<(HostName, HostProbe)>,
}

impl Settings {
    /// What the last *Test* of `spec`'s command line found, if one ran.
    pub fn tested(&self, spec: &AgentSpec) -> Option<&Tested> {
        let key = super::look_key(spec);
        self.tested
            .iter()
            .find(|(seen, _)| *seen == key)
            .map(|(_, tested)| tested)
    }

    /// The probe of `host` under way, or what its last one came to.
    pub fn host_probe(&self, host: &HostName) -> Option<&HostProbe> {
        self.host_probes
            .iter()
            .find(|(seen, _)| seen == host)
            .map(|(_, probe)| probe)
    }

    /// The check of `spec` under way, or its last failure.
    pub fn checking(&self, spec: &AgentSpec) -> Option<&Checking> {
        self.checks
            .iter()
            .find(|(seen, _)| seen == spec)
            .map(|(_, checking)| checking)
    }
}

/// What a person is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// A write failed, `doing` saying what it was: why. Said once, at the
    /// edge of a run of failures.
    SaveFailed { doing: &'static str, why: String },
}

/// What the front end carries out.
pub enum Effect {
    /// Put `value` in force: the appearance drawn, outside control held.
    Show(Value),
    /// Write `edit` into the config file after every write before it, and
    /// report [`Input::Written`] with `pending` and `edit`. A late answer is
    /// **recorded**: the write landed or it did not, whatever changed since.
    Write {
        pending: Pending<Setting, Value>,
        edit: Edit,
    },
    /// Bring `spec` up in `cwd` as far as its session, fold its events with
    /// [`fold_probe`], and report [`Input::Probed`] with `token`; and report
    /// [`Input::Elapsed`] with `token` after [`CHECK_WAIT`]. A late answer of
    /// either is **dropped** by its token: the check it belongs to is over.
    Probe {
        spec: AgentSpec,
        cwd: PathBuf,
        token: u64,
    },
    /// Look for `spec`'s command where a start would, from `root` for a
    /// relative one, off the UI loop (`look_blocking`), and report
    /// [`Input::Looked`]. A late answer is **recorded**: what the machine held
    /// is filed under the command line it was looked for by, whatever changed
    /// since.
    Look {
        spec: AgentSpec,
        root: Option<PathBuf>,
    },
    /// Ask `host` what it is and what it has, off the UI loop
    /// (`probe_blocking`), and report [`Input::HostProbed`]. A late answer
    /// for a host removed meanwhile is **dropped**.
    ProbeHost {
        host: HostName,
    },
    /// Set how many builds `host` runs at once, on the host, off the UI
    /// loop (`set_max_blocking`), and report [`Input::MaxBuildsSet`].
    SetMaxBuilds {
        host: HostName,
        max: u32,
    },
    /// Call off the check `token`: drop its agent.
    CallOff {
        token: u64,
    },
    /// What the settings say changed: whatever draws them draws them again.
    Changed,
    Signal(Signal),
}

/// What the front end reports back.
pub enum Input {
    /// The write [`Effect::Write`] asked for landed, or failed.
    Written {
        pending: Pending<Setting, Value>,
        edit: Edit,
        result: Result<(), String>,
    },
    /// The check `token` found what `spec` offers, or why not.
    Probed {
        token: u64,
        found: Result<Offer, String>,
    },
    /// The check `token` ran out of time.
    Elapsed { token: u64 },
    /// What [`Effect::Look`] for `spec` found: where, and the version.
    Looked {
        spec: AgentSpec,
        found: Option<(PathBuf, Option<String>)>,
    },
    /// What [`Effect::ProbeHost`] found of `host`, or why it could not ask.
    HostProbed {
        host: HostName,
        found: Result<Probed, String>,
    },
    /// Whether [`Effect::SetMaxBuilds`] landed on `host`.
    MaxBuildsSet {
        host: HostName,
        result: Result<(), String>,
    },
}

/// The settings' drive. See the module header.
pub struct SettingsDrive {
    settings: Settings,
    saves: Saves<Setting, Value>,
    /// The checks under way, by token.
    probing: Vec<(u64, AgentSpec)>,
    minted: u64,
}

impl Deref for SettingsDrive {
    type Target = Settings;
    fn deref(&self) -> &Settings {
        &self.settings
    }
}

impl SettingsDrive {
    /// The settings as the config file was read at start.
    pub fn new(agents: Vec<AgentSpec>, appearance: Appearance, hosts: Vec<HostSpec>) -> Self {
        Self {
            settings: Settings {
                agents,
                appearance,
                hosts,
                ..Settings::default()
            },
            saves: Saves::default(),
            probing: Vec::new(),
            minted: 0,
        }
    }

    /// Draw everything in `choice`, then write it.
    pub fn set_appearance(&mut self, choice: Appearance) -> Vec<Effect> {
        let before = self.settings.appearance;
        if before == choice {
            return Vec::new();
        }
        self.settings.appearance = choice;
        let mut fx = vec![Effect::Show(Value::Appearance(choice))];
        fx.push(self.write(
            Setting::Appearance,
            Value::Appearance(before),
            Value::Appearance(choice),
            Edit::Appearance(choice),
        ));
        fx
    }

    /// Hold still what moves on its own, or let it move again, as the
    /// person's own choice over the desktop's, then write it.
    pub fn set_reduce_motion(&mut self, on: bool) -> Vec<Effect> {
        let before = self.settings.reduce_motion;
        let on = Some(on);
        if before == on {
            return Vec::new();
        }
        self.settings.reduce_motion = on;
        let mut fx = vec![Effect::Show(Value::ReduceMotion(on))];
        fx.push(self.write(
            Setting::ReduceMotion,
            Value::ReduceMotion(before),
            Value::ReduceMotion(on),
            Edit::ReduceMotion(on),
        ));
        fx
    }

    /// Show every conversation's work in `view`, then write it.
    pub fn set_transcript(&mut self, view: TranscriptView) -> Vec<Effect> {
        let before = self.settings.transcript;
        if before == view {
            return Vec::new();
        }
        self.settings.transcript = view;
        let mut fx = vec![Effect::Show(Value::Transcript(view))];
        fx.push(self.write(
            Setting::Transcript,
            Value::Transcript(before),
            Value::Transcript(view),
            Edit::Transcript(view),
        ));
        fx
    }

    /// Hold outside control `on` at once, from `before`, then write it.
    /// Whether it is held is the tools' drive's to keep; this keeps its save.
    pub fn set_outside(&mut self, before: bool, on: bool) -> Vec<Effect> {
        self.held(
            Setting::Outside,
            Value::Outside(before),
            Value::Outside(on),
            Edit::Outside(on),
        )
    }

    /// Hold the Telegram bridge `on` at once, from `before`, then write it.
    /// Whether it runs is the bridge's drive's to keep; this keeps its save.
    pub fn set_telegram_on(&mut self, before: bool, on: bool) -> Vec<Effect> {
        self.held(
            Setting::TelegramOn,
            Value::TelegramOn(before),
            Value::TelegramOn(on),
            Edit::TelegramOn(on),
        )
    }

    /// Hold the chats allowed to reach the bridge at once, from `before`,
    /// then write them.
    pub fn set_telegram_chats(&mut self, before: Vec<String>, after: Vec<String>) -> Vec<Effect> {
        let edit = Edit::TelegramChats(after.clone());
        self.held(
            Setting::TelegramChats,
            Value::TelegramChats(before),
            Value::TelegramChats(after),
            edit,
        )
    }

    /// A setting another drive holds: shown at once from `before`, then
    /// written; nothing when it does not change.
    fn held(&mut self, key: Setting, before: Value, after: Value, edit: Edit) -> Vec<Effect> {
        if before == after {
            return Vec::new();
        }
        vec![
            Effect::Show(after.clone()),
            self.write(key, before, after, edit),
        ]
    }

    /// Make `edit` to the agent list on screen, then to the file's.
    pub fn edit_agents(&mut self, edit: AgentEdit) -> Vec<Effect> {
        edit.apply(&mut self.settings.agents);
        vec![
            Effect::Changed,
            self.write(
                Setting::Agents,
                Value::Agents,
                Value::Agents,
                Edit::Agents(Box::new(edit)),
            ),
        ]
    }

    /// Probe `host`: how one is added, and how a listed one is checked. What
    /// the probe finds is declared, in place of what was. A second ask while
    /// one runs for that host starts nothing.
    #[must_use = "its effects are to be carried"]
    pub fn probe_host(&mut self, host: HostName) -> Vec<Effect> {
        if self.settings.host_probe(&host) == Some(&HostProbe::Running) {
            return Vec::new();
        }
        self.set_host_probe(&host, Some(HostProbe::Running));
        vec![Effect::Changed, Effect::ProbeHost { host }]
    }

    /// Stop declaring `host`, and forget what was learned of it. Refused, in
    /// words, while `users`, the projects that run or build on it, name it:
    /// they are another drive's to know, so they are told here.
    pub fn remove_host(&mut self, host: HostName, users: &[String]) -> Result<Vec<Effect>, String> {
        if let Some(why) = super::removal_refusal(&host, users) {
            return Err(why);
        }
        self.set_host_probe(&host, None);
        Ok(self.edit_hosts(HostEdit::Remove(host)))
    }

    /// Set how declared `host` builds, from its form: `max` builds at once
    /// (kept on the host), `keep_free` GB its disk keeps free, and whether it
    /// is `unprotected`. Refused, in words, when a field is not a count.
    pub fn set_host_builds(
        &mut self,
        host: &HostName,
        max: &str,
        keep_free: &str,
        unprotected: bool,
    ) -> Result<Vec<Effect>, String> {
        let most = crate::host::build::slots::MOST;
        let max = max
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|max| (1..=most).contains(max))
            .ok_or_else(|| format!("Builds at once is a whole number from 1 to {most}"))?;
        let keep_free = keep_free
            .trim()
            .parse::<u32>()
            .map_err(|_| "Keep free is a whole number of GB".to_string())?;
        let Some(held) = self.settings.hosts.iter().find(|spec| spec.name == *host) else {
            return Err(format!("{host} is not declared"));
        };
        let spec = HostSpec {
            reserve_gib: (keep_free != super::host::DEFAULT_RESERVE_GIB).then_some(keep_free),
            unprotected,
            ..held.clone()
        };
        let mut fx = self.edit_hosts(HostEdit::Put(spec));
        fx.push(Effect::SetMaxBuilds {
            host: host.clone(),
            max,
        });
        Ok(fx)
    }

    fn edit_hosts(&mut self, edit: HostEdit) -> Vec<Effect> {
        edit.apply(&mut self.settings.hosts);
        vec![
            Effect::Changed,
            self.write(
                Setting::Hosts,
                Value::Hosts,
                Value::Hosts,
                Edit::Hosts(edit),
            ),
        ]
    }

    fn set_host_probe(&mut self, host: &HostName, to: Option<HostProbe>) {
        self.settings.host_probes.retain(|(seen, _)| seen != host);
        if let Some(to) = to {
            self.settings.host_probes.push((host.clone(), to));
        }
    }

    /// Take the motion setting as the config file was read at launch.
    pub fn know_reduce_motion(&mut self, on: Option<bool>) {
        self.settings.reduce_motion = on;
    }

    /// Take the transcript's view as the config file was read at launch.
    pub fn know_transcript(&mut self, view: TranscriptView) {
        self.settings.transcript = view;
    }

    /// Take what the file kept of each agent, read at launch.
    pub fn know_facts(&mut self, file: super::FactsFile) {
        self.settings.facts = file;
    }

    /// What the agent called `name` offered when a session of it last came
    /// up, if one has.
    pub fn facts_of(&self, name: &str) -> Option<&super::AgentFacts> {
        self.settings.facts.agents.get(name)
    }

    /// A session of the agent called `name` offers `facts`: kept, and the
    /// whole file to write when that changed what was kept.
    #[must_use = "a change is to be written"]
    pub fn saw_facts(
        &mut self,
        name: String,
        facts: super::AgentFacts,
    ) -> Option<super::FactsFile> {
        if self.settings.facts.agents.get(&name) == Some(&facts) {
            return None;
        }
        self.settings.facts.agents.insert(name, facts);
        Some(self.settings.facts.clone())
    }

    /// `spec` came up offering `offer`: what was learned of it before is
    /// replaced.
    pub fn saw_offer(&mut self, spec: AgentSpec, offer: Offer) {
        self.settings.offers_seen.retain(|(seen, _)| *seen != spec);
        self.settings.offers_seen.push((spec, offer));
    }

    /// Check `spec` in `cwd`: start it, read what it offers, and close it. A
    /// second press while one runs starts nothing.
    pub fn check(&mut self, spec: AgentSpec, cwd: PathBuf) -> Vec<Effect> {
        if self.settings.checking(&spec) == Some(&Checking::Running) {
            return Vec::new();
        }
        self.minted += 1;
        let token = self.minted;
        self.set_check(&spec, Some(Checking::Running));
        self.probing.push((token, spec.clone()));
        vec![Effect::Changed, Effect::Probe { spec, cwd, token }]
    }

    /// *Test* `spec`: look for its command from `root`, the project on
    /// screen. A second press while one of the same command line runs starts
    /// nothing.
    #[must_use = "its effects are to be carried"]
    pub fn test(&mut self, spec: AgentSpec, root: Option<PathBuf>) -> Vec<Effect> {
        if self.settings.tested(&spec) == Some(&Tested::Running) {
            return Vec::new();
        }
        self.set_tested(&spec, Tested::Running);
        vec![Effect::Changed, Effect::Look { spec, root }]
    }

    /// What the front end reports back.
    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Written {
                pending,
                edit,
                result,
            } => {
                let Some((why, back)) = self.saves.landed(pending, result) else {
                    return Vec::new();
                };
                let doing = edit.doing();
                let mut fx = Vec::new();
                for value in back {
                    match &value {
                        Value::Appearance(choice) => self.settings.appearance = *choice,
                        Value::ReduceMotion(on) => self.settings.reduce_motion = *on,
                        Value::Transcript(view) => self.settings.transcript = *view,
                        Value::Outside(_) | Value::TelegramOn(_) | Value::TelegramChats(_) => {}
                        Value::Agents | Value::Hosts => continue,
                    }
                    fx.push(Effect::Show(value));
                }
                fx.push(Effect::Signal(Signal::SaveFailed { doing, why }));
                fx
            }
            Input::Probed { token, found } => {
                let Some(spec) = self.take_probe(token) else {
                    return Vec::new();
                };
                match found {
                    Ok(offer) => {
                        self.set_check(&spec, None);
                        self.saw_offer(spec, offer);
                    }
                    Err(why) => self.set_check(&spec, Some(Checking::Failed(why))),
                }
                vec![Effect::Changed]
            }
            Input::Elapsed { token } => {
                let Some(spec) = self.take_probe(token) else {
                    return Vec::new();
                };
                let why = format!("the agent did not come up within {}s", CHECK_WAIT.as_secs());
                self.set_check(&spec, Some(Checking::Failed(why)));
                vec![Effect::CallOff { token }, Effect::Changed]
            }
            Input::HostProbed { host, found } => {
                // Removed while its probe ran: nothing is declared again.
                if self.settings.host_probe(&host) != Some(&HostProbe::Running) {
                    return Vec::new();
                }
                match found {
                    Ok(probed) => {
                        // What a person set of the host is kept: only what
                        // the probe found is replaced.
                        let spec = HostSpec {
                            os: probed.os.clone(),
                            arch: probed.arch.clone(),
                            ..super::host::spec_for(&self.settings.hosts, &host)
                        };
                        self.set_host_probe(&host, Some(HostProbe::Found(probed)));
                        // Written even when nothing changed: a write of this
                        // host that failed before is mended by its next check.
                        self.edit_hosts(HostEdit::Put(spec))
                    }
                    Err(why) => {
                        self.set_host_probe(&host, Some(HostProbe::Failed(why)));
                        vec![Effect::Changed]
                    }
                }
            }
            Input::MaxBuildsSet { result, .. } => match result {
                Ok(()) => Vec::new(),
                Err(why) => vec![Effect::Signal(Signal::SaveFailed {
                    doing: "Setting how many builds a host runs at once",
                    why,
                })],
            },
            Input::Looked { spec, found } => {
                let tested = match found {
                    Some((at, version)) => Tested::Found(at, version),
                    None => Tested::Missing,
                };
                self.set_tested(&spec, tested);
                vec![Effect::Changed]
            }
        }
    }

    fn set_tested(&mut self, spec: &AgentSpec, to: Tested) {
        let key = super::look_key(spec);
        self.settings.tested.retain(|(seen, _)| *seen != key);
        self.settings.tested.push((key, to));
    }

    fn write(&mut self, key: Setting, before: Value, after: Value, edit: Edit) -> Effect {
        self.saves.change(key, before, after);
        Effect::Write {
            pending: self.saves.write_of([key]),
            edit,
        }
    }

    fn take_probe(&mut self, token: u64) -> Option<AgentSpec> {
        let at = self.probing.iter().position(|(held, _)| *held == token)?;
        Some(self.probing.remove(at).1)
    }

    fn set_check(&mut self, spec: &AgentSpec, to: Option<Checking>) {
        self.settings.checks.retain(|(seen, _)| seen != spec);
        if let Some(to) = to {
            self.settings.checks.push((spec.clone(), to));
        }
    }
}

/// Fold one event of an agent brought up for a check into `offer`: `Some`
/// once the check is over, found or failed. Nothing is asked of an agent that
/// is never prompted, so whatever else it says before it comes up is let go.
pub fn fold_probe(offer: &mut Offer, event: AcpEvent) -> Option<Result<(), String>> {
    match event {
        AcpEvent::Modes { available, .. } => {
            offer.modes = available.into_iter().map(|m| m.id).collect();
            None
        }
        AcpEvent::ConfigOptions(opts) => {
            offer.options = opts
                .into_iter()
                .map(|opt| (opt.id, opt.choices.into_iter().map(|c| c.value).collect()))
                .collect();
            None
        }
        AcpEvent::Connected { .. } => Some(Ok(())),
        AcpEvent::Error { text: why, .. } | AcpEvent::Disconnected(why) => Some(Err(why)),
        AcpEvent::SessionId(_)
        | AcpEvent::AgentChunk { .. }
        | AcpEvent::ThoughtChunk(_)
        | AcpEvent::UserChunk(_)
        | AcpEvent::Interrupted
        | AcpEvent::ToolCall(_)
        | AcpEvent::ToolUpdate(_)
        | AcpEvent::Plan(_)
        | AcpEvent::Usage(_)
        | AcpEvent::Background(_)
        | AcpEvent::SubagentSpawned { .. }
        | AcpEvent::SubagentEnded { .. }
        | AcpEvent::InChild { .. }
        | AcpEvent::StopRefused { .. }
        | AcpEvent::Permission(_)
        | AcpEvent::Elicitation(_)
        | AcpEvent::AvailableCommands(_)
        | AcpEvent::ModeChanged(_)
        | AcpEvent::PickConfirmed { .. }
        | AcpEvent::PickRefused { .. }
        | AcpEvent::TerminalOutput { .. }
        | AcpEvent::TerminalExit { .. }
        | AcpEvent::TurnEnded { .. }
        | AcpEvent::Notice(_)
        | AcpEvent::Echo(_)
        | AcpEvent::At(_)
        // The refusal it comes ahead of ends the check, in words.
        | AcpEvent::LoginRequired { .. } => None,
    }
}

/// What a check whose agent closed before it came up says.
pub const CLOSED_EARLY: &str = "the agent closed before it came up";
#[cfg(test)]
mod tests;
