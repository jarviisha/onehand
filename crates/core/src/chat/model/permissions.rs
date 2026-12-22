//! How much of what a session's agent asks it answers by itself: *Permissions*.
//!
//! **One level drives both layers.** On an agent a preset describes, the
//! level puts the agent in its own mode for it ([`crate::config::Native`])
//! and onehand answers the cards that mode still sends at the level, so a
//! guard the mode lacks (git's folder, an agent's settings) still waits for
//! the person. A level the agent has no mode for puts it in its asking mode,
//! never a looser one. An agent no preset describes is left in its own mode,
//! and the level decides only the cards it sends.

use super::items::ChatItem;
use super::Chat;
use crate::acp::types::{PermissionWeight, BYPASS_ANSWER};
use crate::acp::{AcpRequest, PermissionRequest, ToolKind};
use crate::config::{Native, PlanSwitch};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};

/// What a session answers by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permissions {
    /// Every card waits for the person.
    #[default]
    Manual,
    /// A permission to read or edit files is allowed; the rest waits.
    AllowEdits,
    /// The agent's own reviewer decides what it may do, asking when unsure;
    /// onehand answers no card by itself.
    Auto,
    /// Every card is answered, as a host answers them while nobody watches.
    Bypass,
}

impl Permissions {
    pub const ALL: [Self; 4] = [Self::Manual, Self::AllowEdits, Self::Auto, Self::Bypass];

    /// Where the level stands in [`Self::ALL`], lowest first: onehand's own
    /// order, not a claim that every agent's modes nest the same way.
    pub fn rank(self) -> usize {
        Self::ALL.iter().position(|l| *l == self).unwrap_or(0)
    }

    /// The level, held at `cap` at most.
    pub fn capped(self, cap: Option<Self>) -> Self {
        match cap {
            Some(cap) if self.rank() > cap.rank() => cap,
            _ => self,
        }
    }

    /// What a host offers: its switch is on or off for a folder, so the
    /// folder's cards all wait or are all answered.
    pub const ON_A_HOST: [Self; 2] = [Self::Manual, Self::Bypass];

    /// A host's switch for a folder, `on`, as a level.
    pub fn of_host_switch(on: bool) -> Self {
        match on {
            true => Self::Bypass,
            false => Self::Manual,
        }
    }

    /// The level a new conversation in a session a person has open starts at:
    /// `kept`, the one of the conversation it leaves, or its project's own
    /// where it leaves none. *Manual* in a `worker`'s, which its lead's level
    /// bounds, and `on_host`, where the host answers.
    pub fn of_new_conversation(kept: Self, worker: bool, on_host: bool) -> Self {
        match worker || on_host {
            true => Self::Manual,
            false => kept,
        }
    }

    /// The level's id, as a file and a picker's choice spell it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::AllowEdits => "allow-edits",
            Self::Auto => "auto",
            Self::Bypass => "bypass",
        }
    }

    /// The level spelled `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.id() == id)
    }

    /// The level a key steps to from this one, wrapping before *Bypass*:
    /// that one answers all that waits, so it is only ever picked by name.
    pub fn next(self) -> Self {
        match self {
            Self::Manual => Self::AllowEdits,
            Self::AllowEdits => Self::Auto,
            Self::Auto | Self::Bypass => Self::Manual,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::AllowEdits => "Allow edits",
            Self::Auto => "Auto",
            Self::Bypass => "Bypass",
        }
    }

    /// What the level does, in a line.
    pub fn about(self) -> &'static str {
        match self {
            Self::Manual => "Every card waits for you",
            Self::AllowEdits => "Edits in this folder, not git or agent settings",
            Self::Auto => "The agent's own reviewer decides",
            Self::Bypass => "Every card is answered without you",
        }
    }

    /// What the level means on an agent whose modes are `native`, in a line:
    /// that agent's own behaviour, or onehand's part alone where no preset
    /// describes the agent.
    pub fn means(self, native: Option<&Native>) -> &'static str {
        native.map_or(self.about(), |native| native.meaning(self))
    }

    /// The grant this level gives `req`, asked in a session working in
    /// `root`, by itself; none where the level leaves it to the person. A
    /// level that allows edits grants once only: a grant for always would
    /// let later work past the check of where it lands.
    fn grants(self, req: &PermissionRequest, root: &Path) -> Option<String> {
        match self {
            Self::Manual | Self::Auto => None,
            Self::AllowEdits => (matches!(req.kind, ToolKind::Read | ToolKind::Edit)
                && inside(&req.locations, root))
            .then(|| req.keyed(PermissionWeight::AllowOnce))
            .flatten()
            .map(|option| option.id.clone()),
            Self::Bypass => match req.bypass_answer()? {
                AcpRequest::PermissionResponse { option_id, .. } => option_id,
                _ => None,
            },
        }
    }
}

/// What decides what runs or what an agent may do: git's hooks and
/// settings, the agents' own, the servers they start, and an editor's tasks.
/// Work there is never allowed by a level that allows edits. Names, whatever
/// their case, since a disk may not tell cases apart.
const GUARDED: [&str; 8] = [
    ".git",
    ".claude",
    ".codex",
    ".gemini",
    ".copilot",
    ".mcp.json",
    ".husky",
    ".vscode",
];

/// A guarded folder inside one that is not: its parent's name, then its own.
const GUARDED_IN: [(&str, &str); 1] = [(".github", "hooks")];

/// Whether `paths` are all work a level that allows edits may allow: named,
/// absolute, inside `root` with no step out of it, and in none of the
/// guarded places. Nothing named is nothing allowed.
fn inside(paths: &[std::path::PathBuf], root: &Path) -> bool {
    // Where the folder really is, links resolved: a path spelled inside it
    // through a link that leads out lands out of it.
    let Ok(real_root) = root.canonicalize() else {
        return false;
    };
    !paths.is_empty()
        && paths.iter().all(|path| {
            path.is_absolute()
                && within(path, root)
                && landing(path).is_some_and(|real| within(&real, &real_root))
        })
}

/// Whether `path` is under `root` with no step out of it and in none of the
/// guarded places, as it is spelled.
fn within(path: &Path, root: &Path) -> bool {
    let Ok(rest) = path.strip_prefix(root) else {
        return false;
    };
    let mut parent: Option<&std::ffi::OsStr> = None;
    rest.components().all(|part| match part {
        Component::Normal(name) => {
            let guarded = GUARDED.iter().any(|g| name.eq_ignore_ascii_case(g))
                || GUARDED_IN.iter().any(|(outer, inner)| {
                    name.eq_ignore_ascii_case(inner)
                        && parent.is_some_and(|parent| parent.eq_ignore_ascii_case(outer))
                });
            parent = Some(name);
            !guarded
        }
        Component::CurDir => true,
        Component::ParentDir | Component::RootDir | Component::Prefix(_) => false,
    })
}

/// Where work at `path` lands: its nearest folder that is there, links
/// resolved, then the rest of it as written, which is yet to be made.
/// Blocking: a stat per step, a handful for one card.
fn landing(path: &Path) -> Option<std::path::PathBuf> {
    let mut there = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = there.canonicalize() {
            return Some(rest.iter().rev().fold(real, |at, part| at.join(part)));
        }
        // Not there, or a link to something not there: a link leads wherever
        // it points once that is made, so where it lands cannot be told.
        if there
            .symlink_metadata()
            .is_ok_and(|meta| meta.file_type().is_symlink())
        {
            return None;
        }
        rest.push(there.file_name()?.to_os_string());
        there = there.parent()?;
    }
}

impl Chat {
    /// The level this session answers its cards at.
    pub fn permissions(&self) -> Permissions {
        self.permissions
    }

    /// Whether the agent plans before it changes anything.
    pub fn plan(&self) -> bool {
        self.plan
    }

    /// Whether the agent has a plan to switch: a preset that says how.
    pub fn has_plan(&self) -> bool {
        self.native.is_some()
    }

    /// The agent's own modes the levels map to, once known.
    pub fn set_native(&mut self, native: Option<&'static Native>) {
        self.native = native;
    }

    /// Whether onehand answers this session's cards; a host's session has its
    /// host answer them.
    pub fn set_answers_cards(&mut self, answers: bool) {
        self.host_answers = !answers;
    }

    /// Hold this session at `cap` at most, and keep its questions for a
    /// person when `questions_wait`: what a board's session runs under. A
    /// level above a lowered cap comes down at once, its mode sent and what
    /// waits judged again at the lower level, so a lowering never answers
    /// more than before.
    pub fn set_board(&mut self, cap: Option<Permissions>, questions_wait: bool) {
        self.questions_wait = questions_wait;
        let lowered = cap.is_some_and(|cap| self.permissions.rank() > cap.rank());
        self.cap = cap;
        if lowered {
            let level = self.permissions.capped(cap);
            self.items.push(ChatItem::notice(format!(
                "The board now allows {}: this session runs at it",
                level.label()
            )));
            self.set_permissions(level);
            self.lowering = (self.pick_waiting(super::MODE_SELECTOR)).then_some(level);
        }
        self.hold_options();
    }

    /// The level a board's lowered ceiling brought this session down to,
    /// until the agent answers the mode sent for it: the lower level is not
    /// sure to hold before then.
    pub fn lowering(&self) -> Option<Permissions> {
        self.lowering
            .filter(|_| self.pick_waiting(super::MODE_SELECTOR))
    }

    /// Under a ceiling below the top, the value the option `id` is held at in
    /// place of `value`: a permissions switch stays off.
    pub(super) fn option_held(&self, id: &str, value: &str) -> Option<String> {
        if self.takes_raw_modes() {
            return None;
        }
        let off = self
            .config_options
            .iter()
            .find(|o| o.id == id)?
            .permissions_off()?;
        (off != value).then_some(off)
    }

    /// Put each permissions switch that stands on under the ceiling back off.
    pub(super) fn hold_options(&mut self) {
        let held: Vec<(String, String, String)> = self
            .config_options
            .iter()
            .filter(|o| !self.pick_waiting(&o.id))
            .filter_map(|o| {
                let off = self.option_held(&o.id, o.current.as_deref()?)?;
                Some((o.id.clone(), o.name.clone(), off))
            })
            .collect();
        for (id, name, off) in held {
            self.items.push(ChatItem::notice(format!(
                "{name} is off: this board allows no more"
            )));
            self.set_config_option(&id, &off);
        }
    }

    /// The highest level this session may run at, if it has a ceiling.
    pub fn cap(&self) -> Option<Permissions> {
        self.cap
    }

    /// Whether a raw mode of the agent's own may be put in force: only with
    /// no ceiling below the top, since onehand cannot rank a mode it does not
    /// map to a level.
    pub fn takes_raw_modes(&self) -> bool {
        self.cap.is_none_or(|cap| cap == Permissions::Bypass)
    }

    /// Set the level, never above the ceiling, put the agent in its mode, and
    /// answer what already waits that it answers. A mode refused before is
    /// asked for again: the level was picked anew.
    pub(crate) fn set_permissions(&mut self, level: Permissions) {
        self.permissions = level.capped(self.cap);
        self.refused_modes.clear();
        self.send_native();
        for idx in 0..self.items.len() {
            self.answer_alone(idx);
        }
    }

    /// Switch the agent's plan on or off; off puts back the level's mode.
    pub(crate) fn set_plan(&mut self, on: bool) {
        self.plan = on;
        self.send_native();
    }

    /// Step to the next level a key reaches, wrapping: the level now set.
    pub(crate) fn cycle_permissions(&mut self) -> Permissions {
        let next = self.permissions.next();
        // Past a board's ceiling the chip wraps to the start.
        let next = match next.capped(self.cap) == next {
            true => next,
            false => Permissions::Manual,
        };
        self.set_permissions(next);
        self.permissions
    }

    /// The looser level the agent is in, by the mode it last confirmed, while
    /// this session is set to a lower one: a lowering it has not taken yet or
    /// refused, or a mode it went to by itself.
    pub fn looser(&self) -> Option<Permissions> {
        self.looser_than(self.permissions)
    }

    /// The level the agent is in, by the mode it last confirmed, where that
    /// is looser than `level`.
    pub fn looser_than(&self, level: Permissions) -> Option<Permissions> {
        self.tx.as_ref()?;
        let mode = self.confirmed.get(super::MODE_SELECTOR)?;
        self.native?
            .level_of(mode)
            .filter(|at| at.rank() > level.rank())
    }

    /// Why the agent is not held at `level`, asked for and answered: it
    /// stayed looser.
    pub fn not_taken(&self, level: Permissions) -> Option<String> {
        let at = self.looser_than(level)?;
        Some(format!(
            "the agent did not take permissions {}: it is still at {}",
            level.label(),
            at.label()
        ))
    }

    /// The level set and, where the agent is looser, what its chip says of
    /// it: for whoever has no chip to read.
    pub fn level_in_full(&self) -> String {
        match self.looser() {
            Some(_) => format!("{} · {}", self.permissions.label(), self.level_said()),
            None => self.level_said(),
        }
    }

    /// The level in a word or two, as its chip shows it: never one the agent
    /// is looser than as if it held.
    pub fn level_said(&self) -> String {
        match self.looser() {
            Some(_) if self.pick_waiting(super::MODE_SELECTOR) => "Lowering…".to_string(),
            Some(at) => format!("Agent at {}", at.label()),
            None => self.permissions.label().to_string(),
        }
    }

    /// What `level` means in this session, in a line: what its agent does at
    /// it, unless the agent turns out not to offer the mode it stands for,
    /// when it asks and onehand answers at the level.
    pub fn level_means(&self, level: Permissions) -> &'static str {
        let missing = self
            .native
            .and_then(|native| native.mode(level))
            .is_some_and(|id| !self.modes.is_empty() && !self.offered(id));
        match (missing, level) {
            (true, Permissions::Auto) => "Not offered: works as Manual",
            (true, _) => level.about(),
            (false, _) => level.means(self.native),
        }
    }

    /// Mode `id` as the agent names it.
    fn mode_name(&self, id: &str) -> String {
        self.modes
            .iter()
            .find(|m| m.id == id)
            .map_or_else(|| id.to_string(), |m| m.name.clone())
    }

    /// What the level's chip says beside it, when the agent is not in the
    /// level's own mode: a level it has no mode for, or an agent left in its
    /// own.
    pub fn level_note(&self) -> Option<String> {
        let Some(native) = self.native else {
            let current = self.current_mode.as_deref()?;
            return Some(format!(
                "{} runs in its own mode: {}",
                self.agent,
                self.mode_name(current)
            ));
        };
        if let Some(at) = self.looser() {
            let (at, level) = (at.label(), self.permissions.label());
            return Some(match self.pick_waiting(super::MODE_SELECTOR) {
                true => format!("{} is at {at} until it takes {level}", self.agent),
                false => format!(
                    "{} is at {at}, not {level}. Pick {level} again to put it back",
                    self.agent
                ),
            });
        }
        // Not said before the agent has listed its modes, unless it never has one.
        let auto = (native.auto).is_some_and(|id| self.modes.is_empty() || self.offered(id));
        if self.permissions == Permissions::Auto && !auto {
            return Some(format!("Auto is not offered by {}: Manual", self.agent));
        }
        let current = self.current_mode.as_deref()?;
        let known = native.level_of(current).is_some()
            || matches!(native.plan, PlanSwitch::Mode(plan) if plan == current);
        (!known && !self.pick_waiting(super::MODE_SELECTOR))
            .then(|| format!("Agent's own mode: {}", self.mode_name(current)))
    }

    /// Whether the agent offers mode `id`, and has not refused it.
    fn offered(&self, id: &str) -> bool {
        self.modes.iter().any(|m| m.id == id) && !self.refused_modes.iter().any(|r| r == id)
    }

    /// The agent's own mode the level and the plan want: the plan's, the
    /// level's, else the asking one; none for an agent no preset describes
    /// or one offering none of them.
    fn native_mode_wanted(&self) -> Option<&'static str> {
        self.native_mode_for(self.permissions, self.plan, |id| self.offered(id))
    }

    /// The mode `level` and `plan` want of those `offered`, as
    /// [`Self::native_mode_wanted`].
    fn native_mode_for(
        &self,
        level: Permissions,
        plan: bool,
        offered: impl Fn(&str) -> bool,
    ) -> Option<&'static str> {
        let native = self.native?;
        if let (true, PlanSwitch::Mode(plan)) = (plan, &native.plan) {
            if offered(plan) {
                return Some(plan);
            }
        }
        native
            .mode(level)
            .filter(|id| offered(id))
            .or_else(|| Some(native.manual).filter(|id| offered(id)))
    }

    /// The plan option's value `plan` wants, where the agent's plan is an
    /// option it offers that value of and holds another.
    fn plan_option_for(&self, plan: bool) -> Option<(&'static str, &'static str)> {
        let Some(PlanSwitch::Option { id, on, off }) = self.native.map(|n| &n.plan) else {
            return None;
        };
        let value = if plan { *on } else { *off };
        self.config_options
            .iter()
            .find(|o| o.id == *id)
            .is_some_and(|o| {
                o.current.as_deref() != Some(value) && o.choices.iter().any(|c| c.value == value)
            })
            .then_some((*id, value))
    }

    /// The id of the config option that is the agent's plan switch, where
    /// its plan is one: shown as *Plan*, never as an option of its own.
    pub fn plan_option(&self) -> Option<&'static str> {
        match self.native.map(|n| &n.plan) {
            Some(PlanSwitch::Option { id, .. }) => Some(id),
            Some(PlanSwitch::Mode(_)) | None => None,
        }
    }

    /// The agent said where its plan option stands: once the session is up
    /// and no pick of it is out, *Plan* follows it.
    pub(super) fn plan_option_seen(&mut self) {
        let Some(PlanSwitch::Option { id, on, .. }) = self.native.map(|n| &n.plan) else {
            return;
        };
        if self.tx.is_none() || self.pick_waiting(id) {
            return;
        }
        if let Some(current) = self
            .config_options
            .iter()
            .find(|o| o.id == *id)
            .and_then(|o| o.current.as_deref())
        {
            self.plan = current == *on;
        }
    }

    /// Whether putting `level` and `plan` in force sends the agent anything,
    /// which it then answers. A mode refused before counts, as picking a
    /// level asks for it again.
    pub fn level_sends(&self, level: Permissions, plan: bool) -> bool {
        if self.tx.is_none() || self.modes.is_empty() {
            return false;
        }
        let mode = self.native_mode_for(level, plan, |id| self.modes.iter().any(|m| m.id == id));
        (mode.is_some() && self.current_mode.as_deref() != mode)
            || self.plan_option_for(plan).is_some()
    }

    /// Put the agent in the mode, and its plan option, the level and the
    /// plan want, where it is not there already. Nothing before the agent is
    /// up and has said its modes.
    pub(super) fn send_native(&mut self) {
        if self.tx.is_none() || self.modes.is_empty() {
            return;
        }
        if let Some(id) = self.native_mode_wanted() {
            if self.current_mode.as_deref() != Some(id) {
                self.set_mode(id);
                self.native_sent = Some(id.to_string());
            }
        }
        if let Some((id, value)) = self.plan_option_for(self.plan) {
            self.set_config_option(id, value);
        }
    }

    /// The agent refused the mode last sent for the level: never ask for it
    /// again until a level is picked anew, put it in the asking mode, and say
    /// where that leaves it.
    pub(super) fn native_refused(&mut self) {
        let Some(id) = self.native_sent.take() else {
            return;
        };
        self.refused_modes.push(id.clone());
        self.send_native();
        let asking = self.native.map(|native| native.manual);
        let left = match self.current_mode.as_deref() {
            mode if mode == asking && self.pick_waiting(super::MODE_SELECTOR) => {
                "trying the mode that asks".to_string()
            }
            mode if mode == asking => "it runs in the mode that asks".to_string(),
            Some(mode) => format!("it is still in {}", self.mode_name(mode)),
            None => "the mode it is in is not known".to_string(),
        };
        self.items.push(ChatItem::notice(format!(
            "The agent refused its mode {}; {left}",
            self.mode_name(&id)
        )));
    }

    /// The agent changed its own mode to `id`, which it was not in before if
    /// it `moved`: plan follows it, and so does the level down, never up,
    /// since only a person raises it. A looser mode is left, as a person's
    /// answer on a card may have asked for it, and said. Leaving its plan by
    /// itself puts the level's mode back.
    pub(super) fn native_changed(&mut self, id: &str, moved: bool) {
        let Some(native) = self.native else {
            return;
        };
        if self.pick_waiting(super::MODE_SELECTOR) {
            return;
        }
        if let PlanSwitch::Mode(plan) = native.plan {
            if plan == id {
                self.plan = true;
                return;
            }
            if self.plan {
                self.plan = false;
                self.send_native();
                return;
            }
        }
        match native.level_of(id) {
            Some(level) if level.rank() <= self.permissions.rank() => self.permissions = level,
            // Looser than the level, within the ceiling.
            Some(level) if level.capped(self.cap) == level => {
                if moved && self.tx.is_some() {
                    self.items.push(ChatItem::notice(format!(
                        "The agent went to {} by itself; onehand still answers cards at {}",
                        level.label(),
                        self.permissions.label()
                    )));
                }
            }
            // Past the ceiling, or a mode onehand cannot rank under one: the
            // level stays, and its mode is asked for again.
            Some(_) => self.send_native(),
            None if !self.takes_raw_modes() => self.send_native(),
            None => {}
        }
    }

    /// Answer the card at `idx` if the level answers it and the agent is up
    /// to hear it: whether it did.
    pub(crate) fn answer_alone(&mut self, idx: usize) -> bool {
        if self.tx.is_none() || self.host_answers {
            return false;
        }
        match self.items.get(idx) {
            Some(ChatItem::Permission(p)) if p.resolved.is_none() => {
                let Some(option) = self.permissions.grants(&p.req, &self.root) else {
                    return false;
                };
                self.answer_permission(idx, &option);
                true
            }
            Some(ChatItem::Ask(_))
                if self.permissions == Permissions::Bypass && !self.questions_wait =>
            {
                // Written into every box that takes words, as a host writes
                // it; a choice is never picked for the agent.
                let Some(ask) = self.ask_at_mut(idx) else {
                    return false;
                };
                for field in 0..ask.req.fields.len() {
                    if ask.has_custom(field) {
                        ask.set_custom(field, BYPASS_ANSWER.to_string());
                    }
                }
                let answered = ask.has_answer();
                self.answer_ask(idx, !answered);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
