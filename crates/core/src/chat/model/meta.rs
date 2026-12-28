use super::items::ChatItem;
use super::Chat;
use crate::acp::AcpRequest;
use crate::chat::store::{ConfigPick, Prefs};
use crate::workflow::{Offer, Pick, Settings};

/// Session titles are compact task labels, not first-message previews.
///
/// **Sized for the widest place the name is shown, not the narrowest.** These
/// were cut for a sidebar row, and every surface took the loss: the
/// conversation's header is as wide as the agent pane and is the one place the
/// name is a heading rather than an entry in a list, so it had a paragraph's
/// worth of room and stopped mid-phrase for the sake of a column two hundred
/// pixels away. Every narrower reader already cuts what it cannot fit *at its
/// own edge* — the rail's rows, a menu row, the bridge's listing — with an
/// ellipsis and at the width it actually has, which is a cut that follows the
/// window instead of guessing at it.
///
/// What stays is that this is a **label**: a first prompt is a paragraph and a
/// conversation's name is not, so the sentence is still clipped at a word
/// boundary rather than left to run to whatever length somebody typed.
pub(super) const TITLE_MAX_CHARS: usize = 96;
const TITLE_MAX_WORDS: usize = 16;

/// Turn the first meaningful line of a prompt into a short, stable task label.
///
/// This deliberately stays local and deterministic: deriving a title must not
/// spend another model turn or delay sending the user's prompt. Request filler
/// is removed in the two languages commonly used in the app, then the label is
/// clipped at a word boundary. `None` is reserved for attachment-only turns so
/// callers can keep the agent-name fallback.
/// The title without the quote marks at its ends that close nothing: a pair
/// wrapping the whole of it, or a mark left over from a pair the sentence cut
/// in half. A pair that closes inside the title (``fix `foo` now``, cut
/// before *now*) keeps both its marks.
fn trim_quotes(mut title: &str) -> &str {
    for mark in ['`', '\'', '"'] {
        let wrapped = title.len() > 1
            && title.starts_with(mark)
            && title.ends_with(mark)
            && !title[1..title.len() - 1].contains(mark);
        if wrapped || title.matches(mark).count() % 2 == 1 {
            title = title.trim_matches(mark).trim();
        }
    }
    title
}

pub(crate) fn summarize_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut title = line
        .trim_start_matches(['#', '>', '-', '*', '•'])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // A title should describe the task, not the way it was requested. Re-run
    // because prefixes are often stacked ("Could you please help me …").
    const PREFIXES: &[&str] = &[
        "i'd like you to ",
        "i would like you to ",
        "i want you to ",
        "would you please ",
        "could you please ",
        "can you please ",
        "would you ",
        "could you ",
        "can you ",
        "help me ",
        "please ",
        "bạn có thể ",
        "có thể ",
        "vui lòng ",
        "làm ơn ",
        "giúp tôi ",
        "giúp mình ",
        "tôi muốn ",
        "mình muốn ",
        "hãy ",
    ];
    loop {
        let lower = title.to_lowercase();
        let Some(prefix) = PREFIXES.iter().find(|p| lower.starts_with(**p)) else {
            break;
        };
        title = title[prefix.len()..].trim_start().to_string();
    }

    // Keep only the first request sentence. A punctuation mark counts as a
    // boundary only when followed by whitespace, avoiding splits in paths and
    // identifiers such as `src/app.rs`.
    if let Some(end) = title.char_indices().find_map(|(i, c)| {
        matches!(c, '.' | '?' | '!' | ';')
            .then(|| i + c.len_utf8())
            .filter(|end| title[*end..].starts_with(char::is_whitespace))
    }) {
        title.truncate(end);
    }

    const SUFFIXES: &[&str] = &[
        " được không nhỉ",
        " được không",
        " không nhỉ",
        " nhé",
        " nha",
        " nhỉ",
        " please",
    ];
    loop {
        title = title
            .trim_end_matches(|c: char| {
                c.is_whitespace() || matches!(c, '.' | '?' | '!' | ';' | ':')
            })
            .to_string();
        let lower = title.to_lowercase();
        let Some(suffix) = SUFFIXES.iter().find(|s| lower.ends_with(**s)) else {
            break;
        };
        title.truncate(title.len() - suffix.len());
    }

    // Common "make X better" phrasing becomes the task-shaped "Improve X".
    // Besides reading more naturally, this handles the most frequent case where
    // removing request filler alone would still leave a sentence fragment.
    let lower = title.to_lowercase();
    let rewrites = [
        (
            "làm cho ",
            [" đẹp hơn", " tốt hơn", " hợp lý hơn"].as_slice(),
            "Cải thiện ",
        ),
        (
            "make ",
            [" better", " prettier", " nicer"].as_slice(),
            "Improve ",
        ),
    ];
    for (prefix, suffixes, replacement) in rewrites {
        if lower.starts_with(prefix) {
            if let Some(suffix) = suffixes.iter().find(|s| lower.ends_with(**s)) {
                let subject = title[prefix.len()..title.len() - suffix.len()].trim();
                title = format!("{replacement}{subject}");
                break;
            }
        }
    }

    let title = trim_quotes(
        title.trim_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '?' | '!' | ';' | ':')),
    );
    if title.is_empty() {
        return None;
    }

    let mut clipped = String::new();
    let mut truncated = false;
    for (index, word) in title.split_whitespace().enumerate() {
        let separator = usize::from(!clipped.is_empty());
        if index == TITLE_MAX_WORDS
            || clipped.chars().count() + separator + word.chars().count() > TITLE_MAX_CHARS
        {
            truncated = true;
            break;
        }
        if separator == 1 {
            clipped.push(' ');
        }
        clipped.push_str(word);
    }
    // A single long token (usually a path) still needs a useful label.
    if clipped.is_empty() {
        clipped = title.chars().take(TITLE_MAX_CHARS).collect();
        truncated = title.chars().count() > TITLE_MAX_CHARS;
    }
    if truncated {
        clipped.push('…');
    }

    let mut chars = clipped.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

/// The id [`Chat::selectors`] gives the session mode.
///
/// A name and not an index, so a caller can hold it across a change in what the
/// agent offers — the config groups come and go, and a position among them is
/// not a thing worth writing down anywhere.
pub const MODE_SELECTOR: &str = "mode";

/// The id [`Chat::selectors`] gives the permission level.
pub const PERMISSIONS_SELECTOR: &str = "permissions";

/// The id [`Chat::selectors`] gives the plan switch.
pub const PLAN_SELECTOR: &str = "plan";

/// One picker the agent offers, mode and config options alike.
///
/// Flattened out of the two shapes the protocol keeps apart, for callers that
/// have to describe the pickers rather than draw them. See [`Chat::selectors`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    /// `mode`, or the config group's own id.
    pub id: String,
    /// What to call it to a human.
    pub name: String,
    /// The value in force, matching one of `choices`.
    pub current: Option<String>,
    pub choices: Vec<SelectorChoice>,
}

/// One value a [`Selector`] can take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectorChoice {
    /// What goes on the wire.
    pub value: String,
    /// What to call it to a human.
    pub label: String,
}

/// What a session is set to, kept as a new conversation starts in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptSettings {
    /// What is picked of the agent's offer, by group.
    pub picks: Vec<(String, String)>,
    pub permissions: super::Permissions,
    pub plan: bool,
}

impl Chat {
    /// The adapter's event stream is over: no turn runs and the link is
    /// lost.
    ///
    /// `connect` emits `Disconnected` before its stream ends, so this changes
    /// nothing then. It is for the one place that knows the stream is *over*:
    /// a turn left mid-flight would otherwise show Stop for ever, and a rail
    /// dot that waits on an event goes missing the day it is not emitted.
    pub(crate) fn stream_ended(&mut self) {
        self.busy = false;
        self.link = super::Link::Lost;
        self.settle_lost_link();
        self.forget_activity();
    }

    /// The first thing the user said, capped — what names a conversation in the
    /// picker when nobody has renamed it.
    ///
    /// Kept in the metadata so listing never has to open a transcript to find
    /// it, which is what listing used to do to every conversation in the store.
    pub(super) fn first_prompt(&self) -> String {
        const PREVIEW_MAX: usize = 200;
        // Not the first one loaded, which is another with every page read.
        if let Some(unread) = self.unread.as_ref().filter(|unread| unread.items > 0) {
            return unread.preview.clone();
        }
        self.history
            .iter()
            .chain(self.items.iter())
            .find_map(|it| match it {
                ChatItem::User(u) => Some(u.text.clone()),
                _ => None,
            })
            .map(|text| match text.char_indices().nth(PREVIEW_MAX) {
                Some((cut, _)) => text[..cut].to_string(),
                None => text,
            })
            .unwrap_or_default()
    }

    /// The mode and config picks this conversation is currently on.
    pub(super) fn prefs(&self) -> Prefs {
        Prefs {
            config: self
                .config_options
                .iter()
                .filter_map(|o| {
                    o.current.clone().map(|value| ConfigPick {
                        id: o.id.clone(),
                        value,
                    })
                })
                .collect(),
            permissions: self.permissions,
            plan: self.plan,
            continued: self.continued.clone(),
        }
    }

    /// What this session is set to, for the next conversation in it: each
    /// model, effort and fast pick, with its level and its plan. One still
    /// armed for an agent not up yet stands over what the agent came up on.
    /// Any other group of the agent's own is left out: one may be a
    /// permissions switch, which the level alone sets.
    pub fn settings_kept(&self) -> KeptSettings {
        let mut picks: Vec<(String, String)> = (self.config_options.iter())
            .filter(|o| o.role().is_some())
            .filter_map(|o| Some((o.id.clone(), o.current.clone()?)))
            .collect();
        for (group, value) in self.pending_config.iter().chain(&self.start_picks) {
            // Not offered yet, a group is known by its id alone.
            let named = || crate::acp::ConfigOption {
                id: group.clone(),
                name: group.clone(),
                category: None,
                current: None,
                choices: Vec::new(),
            };
            let offered = self.config_options.iter().find(|o| &o.id == group);
            if offered
                .map_or_else(|| named().role(), |o| o.role())
                .is_some()
            {
                picks.retain(|(held, _)| held != group);
                picks.push((group.clone(), value.clone()));
            }
        }
        KeptSettings {
            picks,
            permissions: self.permissions,
            plan: self.plan,
        }
    }

    /// Record that this conversation continues the one called `title`.
    pub(crate) fn continues(&mut self, title: String) {
        self.continued = Some(title);
    }

    /// Take the level a saved conversation answered its cards at, held
    /// under the session's ceiling.
    pub(super) fn take_prefs_permissions(&mut self, prefs: &Prefs) {
        self.permissions = prefs.permissions.capped(self.cap);
        self.plan = prefs.plan;
        self.continued = prefs.continued.clone();
    }

    /// A title derived from the conversation's **first user prompt** — its first
    /// non-empty line, trimmed and length-capped — so each session reads
    /// distinctly in the rail row / pane header instead of all showing the
    /// agent name. Looks through resumed `history` then live `items`. `None`
    /// until a prompt exists (callers fall back to the agent name).
    pub(crate) fn derived_title(&self) -> Option<String> {
        if let Some(unread) = self.unread.as_ref().filter(|unread| unread.items > 0) {
            return summarize_title(&unread.preview);
        }
        self.history
            .iter()
            .chain(self.items.iter())
            .find_map(|item| match item {
                ChatItem::User(u) => Some(u.text.as_str()),
                _ => None,
            })
            .and_then(summarize_title)
    }

    /// The title shown throughout the UI: an explicit rename wins, then the
    /// stand-in, otherwise the compact task label derived from the first
    /// prompt.
    pub fn conversation_title(&self) -> Option<String> {
        self.custom_title
            .clone()
            .or_else(|| self.stand_in_title.clone())
            .or_else(|| self.derived_title())
    }

    /// Commit a user-entered title. Whitespace is normalized so a value pasted
    /// from multiple lines still behaves like a single-line header label.
    /// Blank input is ignored; Reset is an explicit separate action.
    pub(crate) fn rename(&mut self, title: &str) -> bool {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() {
            return false;
        }
        self.custom_title = Some(title);
        true
    }

    /// Take over the titles of the chat this one restarts: a restart builds
    /// the chat anew, and a name not yet written down, or a stand-in that
    /// never is, would otherwise give way to the prompt's.
    pub(crate) fn carry_titles(&mut self, custom: Option<String>, stand_in: Option<String>) {
        self.custom_title = self.custom_title.take().or(custom);
        self.stand_in_title = stand_in;
    }

    /// Return to the title that stands when nobody named the conversation.
    pub(crate) fn reset_title(&mut self) {
        self.custom_title = None;
    }
    /// Every picker the agent offers, mode and config options alike, as one
    /// list.
    ///
    /// The two are separate in the protocol and separate on the composer, which
    /// is right there — mode is a first-class field of `session/new` while the
    /// rest arrive as a config-option group, and the composer draws them as the
    /// distinct controls they are. **Anything that has to name one from outside
    /// the app wants them flattened**, because from there they are one question:
    /// what can I change, and to what. Written once here rather than at each
    /// such caller, so a second one cannot come to a different answer about
    /// which pickers exist.
    ///
    /// Mode leads, and takes the id `mode`. That cannot collide with a config
    /// group of the same name because the parser drops the agent's `mode` group
    /// on the way in — the session's own `modes` field is the one that is
    /// honoured.
    pub fn selectors(&self) -> Vec<Selector> {
        let level = Selector {
            id: PERMISSIONS_SELECTOR.to_string(),
            name: "Permissions".to_string(),
            current: Some(self.permissions().id().to_string()),
            choices: super::Permissions::ALL
                .iter()
                .map(|level| SelectorChoice {
                    value: level.id().to_string(),
                    label: level.label().to_string(),
                })
                .collect(),
        };
        let plan = self.has_plan().then(|| Selector {
            id: PLAN_SELECTOR.to_string(),
            name: "Plan".to_string(),
            current: Some(if self.plan() { "on" } else { "off" }.to_string()),
            choices: [("off", "Off"), ("on", "On")]
                .map(|(value, label)| SelectorChoice {
                    value: value.to_string(),
                    label: label.to_string(),
                })
                .to_vec(),
        });
        std::iter::once(level)
            .chain(plan)
            .chain(
                self.config_options
                    .iter()
                    .filter(|option| Some(option.id.as_str()) != self.plan_option())
                    .map(|option| Selector {
                        id: option.id.clone(),
                        name: option.name.clone(),
                        current: option.current.clone(),
                        choices: option
                            .choices
                            .iter()
                            .map(|choice| SelectorChoice {
                                value: choice.value.clone(),
                                label: choice.name.clone(),
                            })
                            .collect(),
                    }),
            )
            .collect()
    }

    /// What the agent offers, as a project's page keeps it for the agent's
    /// next session: its modes, its config groups as they stand, its `/`
    /// commands.
    pub fn facts(&self) -> crate::config::AgentFacts {
        crate::config::AgentFacts {
            modes: self.modes.clone(),
            current_mode: self.current_mode.clone(),
            options: self.config_options.clone(),
            commands: self.commands.clone(),
        }
    }

    /// What the agent offers right now: its modes, and each config option's
    /// choice values, by id.
    ///
    /// For a workflow step planning its next pick against what the session
    /// actually advertises -- the protocol-shaped [`Chat::modes`] /
    /// [`Chat::config_options`] are no use to a caller outside the chat that
    /// just wants the ids.
    pub fn offer(&self) -> Offer {
        Offer {
            modes: self.modes.iter().map(|m| m.id.clone()).collect(),
            options: self
                .config_options
                .iter()
                .map(|o| {
                    (
                        o.id.clone(),
                        o.choices.iter().map(|c| c.value.clone()).collect(),
                    )
                })
                .collect(),
        }
    }

    /// The mode and config option values actually in force now.
    ///
    /// An option's `current` can be an alias the choices never listed (an
    /// adapter-side default like `opus[1m]` against the offered `opus`), and
    /// that is left out rather than reported as a value nothing offers --
    /// a caller diffing this against what it wants must not see a value it
    /// could never have asked for.
    pub fn in_force(&self) -> Settings {
        Settings {
            mode: self.current_mode.clone(),
            permissions: Some(self.permissions()),
            plan: Some(self.plan()),
            options: self
                .config_options
                .iter()
                .filter_map(|o| {
                    let current = o.current.clone()?;
                    o.choices
                        .iter()
                        .any(|c| c.value == current)
                        .then(|| (o.id.clone(), current))
                })
                .collect(),
        }
    }

    /// The mode and every config option's value as the agent reports it,
    /// aliases its choices never listed included: what a record of a turn's
    /// settings keeps, unlike [`Chat::in_force`], which plans against it.
    pub fn held(&self) -> Settings {
        Settings {
            mode: self.current_mode.clone(),
            permissions: Some(self.permissions()),
            plan: Some(self.plan()),
            options: self
                .config_options
                .iter()
                .filter_map(|o| Some((o.id.clone(), o.current.clone()?)))
                .collect(),
        }
    }

    /// Whether any pick sent to the agent is still unanswered.
    pub fn picks_waiting(&self) -> bool {
        !self.picks_out.is_empty()
    }

    /// Whether a pick sent for `group` is still unanswered.
    pub fn pick_waiting(&self, group: &str) -> bool {
        self.picks_out.contains_key(group)
    }

    /// Send one setting pick to the agent.
    pub(crate) fn pick(&mut self, pick: &Pick) {
        match pick {
            Pick::Level { permissions, plan } => {
                self.plan = *plan;
                self.set_permissions(*permissions);
            }
            Pick::Mode(id) => self.set_mode(id),
            Pick::Option { id, value } => self.set_config_option(id, value),
        }
    }

    /// Pick the `choice`-th value of the picker `group`, and say what was set.
    ///
    /// `None` for a group or a choice that is not there. **Which is a real
    /// answer and not a slip to paper over**: what the agent offers is live and
    /// can be re-advertised mid-session, so a caller holding a place in a list —
    /// a button in a chat, a number somebody typed — can be pointing at
    /// something that has moved. Guessing at the nearest one would change a
    /// model or a mode nobody asked for, quietly.
    ///
    /// The sentence it returns is read from the picker itself rather than from
    /// what the caller thought it was choosing, so a reply built from it is
    /// always true about what actually happened.
    pub(crate) fn choose(&mut self, group: &str, choice: usize) -> Option<String> {
        let selector = self.selectors().into_iter().find(|s| s.id == group)?;
        let picked = selector.choices.get(choice)?.clone();
        match group {
            PERMISSIONS_SELECTOR => {
                let asked = super::Permissions::from_id(&picked.value)?;
                self.set_permissions(asked);
                // A board's policy holds it lower: said as it is.
                if self.permissions != asked {
                    return Some(format!(
                        "{} → {}: this board allows no more",
                        selector.name,
                        self.permissions.label()
                    ));
                }
                return Some(format!("{} → {}", selector.name, self.level_in_full()));
            }
            PLAN_SELECTOR => self.set_plan(picked.value == "on"),
            _ if self.option_held(group, &picked.value).is_some() => {
                return Some(format!(
                    "{} stays off: this board allows no more",
                    selector.name
                ));
            }
            _ => self.set_config_option(group, &picked.value),
        }
        Some(format!("{} → {}", selector.name, picked.label))
    }

    /// Switch the session mode: tell the adapter, then reflect it locally.
    ///
    /// Optimistic on purpose — the adapter confirms a mode change in its reply
    /// rather than as a `session/update`, so waiting for an echo would leave
    /// the picker showing the old value until the next turn.
    pub(crate) fn set_mode(&mut self, mode_id: &str) {
        self.send_pick(
            super::MODE_SELECTOR,
            AcpRequest::SetMode(mode_id.to_string()),
        );
        self.current_mode = Some(mode_id.to_string());
    }

    /// Send a pick for `group` to the agent, counted until it answers.
    fn send_pick(&mut self, group: &str, request: AcpRequest) {
        let sent = self.tx.is_some();
        self.request(request);
        if sent {
            *self.picks_out.entry(group.to_string()).or_default() += 1;
        }
    }

    /// The agent answered a pick for `group`: whether it was the newest one,
    /// with no later pick still waiting for its own answer.
    pub(super) fn pick_answered(&mut self, group: &str) -> bool {
        match self.picks_out.get_mut(group) {
            Some(out) if *out > 1 => {
                *out -= 1;
                false
            }
            _ => {
                self.picks_out.remove(group);
                if group == super::MODE_SELECTOR {
                    self.lowering = None;
                }
                true
            }
        }
    }

    /// Pick a config option (model / effort / sub-agent), same contract as
    /// [`Self::set_mode`].
    /// A permissions switch a ceiling holds off is not turned on: said instead.
    pub(crate) fn set_config_option(&mut self, config_id: &str, value: &str) {
        if self.option_held(config_id, value).is_some() {
            let name = self
                .config_options
                .iter()
                .find(|o| o.id == config_id)
                .map_or(config_id, |o| o.name.as_str());
            let said = format!("{name} stays off: this board allows no more");
            self.items.push(ChatItem::notice(said));
            return;
        }
        // Picked anew, over what was armed for it.
        self.start_picks.retain(|(group, _)| group != config_id);
        self.send_pick(
            config_id,
            AcpRequest::SetConfigOption {
                config_id: config_id.to_string(),
                value: value.to_string(),
            },
        );
        self.set_config_current(config_id, value);
    }

    /// Optimistically reflect a config-option choice (the adapter answers the
    /// `set_config_option` in its reply, not as a `session/update`).
    pub(crate) fn set_config_current(&mut self, config_id: &str, value: &str) {
        if let Some(opt) = self.config_options.iter_mut().find(|o| o.id == config_id) {
            opt.current = Some(value.to_string());
        }
    }

    /// Arm the config picks to replay once this resumed session reconnects
    /// (`Connected { resumed: true }` → [`Self::reapply_prefs`]). Set right
    /// after [`Self::load_history`] from the archive's `prefs`.
    pub(crate) fn arm_prefs(&mut self, config: Vec<(String, String)>) {
        self.pending_config = config;
    }

    /// Arm `picks`, by group (`mode` for the mode), to be set once this
    /// session connects fresh: what a person picked before its agent was up.
    pub(crate) fn arm_start_picks(&mut self, picks: Vec<(String, String)>) {
        self.start_picks = picks;
    }

    /// Whether picks armed for a fresh session still wait to be set, the
    /// agent up.
    pub fn start_picks_wait(&self) -> bool {
        self.link == super::Link::Connected && !self.start_picks.is_empty()
    }

    /// Set the picks armed for a fresh session, the model first: what else
    /// the agent offers may follow it, so the rest wait for its answer and are
    /// judged by the offer that comes with it. One the agent no longer offers
    /// is not sent, and the session says so.
    pub(super) fn apply_start_picks(&mut self) {
        let models: Vec<String> = (self.config_options.iter())
            .filter(|o| o.role() == Some(crate::acp::Role::Model))
            .map(|o| o.id.clone())
            .collect();
        if models.iter().any(|model| self.pick_waiting(model)) {
            return;
        }
        let (first, rest) = std::mem::take(&mut self.start_picks)
            .into_iter()
            .partition::<Vec<_>, _>(|(group, _)| models.contains(group));
        self.set_start_picks(first);
        if models.iter().any(|model| self.pick_waiting(model)) {
            self.start_picks = rest;
            return;
        }
        self.set_start_picks(rest);
    }

    fn set_start_picks(&mut self, picks: Vec<(String, String)>) {
        for (group, value) in picks {
            let found = self.config_options.iter().find(|o| o.id == group);
            match found {
                Some(o) if o.choices.iter().any(|c| c.value == value) => {
                    if o.current.as_deref() != Some(value.as_str()) {
                        self.set_config_option(&group, &value);
                    }
                }
                Some(o) => {
                    let name = o.name.clone();
                    self.not_offered(&name, &value);
                }
                None => self.not_offered(&group, &value),
            }
        }
    }

    /// Say that `value` of the group `name` is not offered any more.
    fn not_offered(&mut self, name: &str, value: &str) {
        self.items.push(ChatItem::notice(format!(
            "{name} {value} is no longer offered; the session runs on the agent's default"
        )));
    }

    /// Replay the armed selector state onto a freshly-reconnected resumed
    /// session. Re-sends `set_mode` / `set_config_option` only where the
    /// adapter came up on a *different* value than the archive recorded, and
    /// only for options/modes the adapter still offers. **Model is skipped**:
    /// the SDK re-reads it from the transcript on resume, and re-pushing a
    /// picker alias (e.g. `opus` vs the live `opus[1m]`) can switch the context
    /// lane rather than describe it (see the adapter's `getAvailableModels`).
    pub(super) fn reapply_prefs(&mut self) {
        if self.tx.is_none() {
            return;
        }
        for (id, value) in std::mem::take(&mut self.pending_config) {
            if id.eq_ignore_ascii_case("model") {
                continue;
            }
            let restorable = self
                .config_options
                .iter()
                .find(|o| o.id == id)
                .is_some_and(|o| {
                    o.current.as_deref() != Some(value.as_str())
                        && o.choices.iter().any(|c| c.value == value)
                });
            if restorable {
                self.set_config_option(&id, &value);
            }
        }
    }
}
