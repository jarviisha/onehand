//! What the agent is set to: the mode, its config options and the picks a
//! run puts in force, and the work it runs beside its turns.
//!
//! Each goes to the agent and shows at once: the agent confirms in its reply
//! rather than as an update, so waiting for an echo would leave the picker on
//! the old value. A refusal comes back as an event, and the model puts the
//! choice back.

use super::{Effect, SessionDrive};
use crate::workflow::Pick;

impl SessionDrive {
    /// Put the agent in mode `id`.
    pub fn set_mode(&mut self, id: &str) -> Vec<Effect> {
        self.chat.set_mode(id);
        self.sent(Vec::new())
    }

    /// Step to the next permission level, wrapping at the end: the level
    /// now set.
    pub fn cycle_permissions(&mut self) -> (crate::chat::Permissions, Vec<Effect>) {
        let now = self.chat.cycle_permissions();
        let saved = self.save_meta();
        (now, self.sent(saved))
    }

    /// Whether onehand answers this session's cards; a host's session has its
    /// host answer them.
    pub fn set_answers_cards(&mut self, answers: bool) {
        self.chat.set_answers_cards(answers);
    }

    /// Hold this session under a board's `cap`, its questions always left
    /// for a person while `questions_wait`: a level above the cap is lowered
    /// to it at once, and the lower mode sent.
    pub fn set_board(
        &mut self,
        cap: Option<crate::chat::Permissions>,
        questions_wait: bool,
    ) -> Vec<Effect> {
        let before = self.chat.permissions();
        self.chat.set_board(cap, questions_wait);
        // Written once lowered: a resume must not bring back the level above.
        let saved = match self.chat.permissions() == before {
            true => Vec::new(),
            false => self.save_meta(),
        };
        self.sent(saved)
    }

    /// Put the agent in the modes the permission levels map to.
    pub fn set_native(&mut self, native: Option<&'static crate::config::Native>) {
        self.chat.set_native(native);
    }

    /// Switch the agent's plan on or off.
    pub fn set_plan(&mut self, on: bool) -> Vec<Effect> {
        self.chat.set_plan(on);
        let saved = self.save_meta();
        self.sent(saved)
    }

    /// Answer this session's cards at `level` from now on, and what waits
    /// that it answers.
    pub fn set_permissions(&mut self, level: crate::chat::Permissions) -> Vec<Effect> {
        self.chat.set_permissions(level);
        // Written at once: a resume must not bring back the level replaced.
        let saved = self.save_meta();
        self.sent(saved)
    }

    /// Record that this conversation continues the one called `title`.
    pub fn continues(&mut self, title: String) {
        self.chat.continues(title);
    }

    /// Start this fresh session on `kept`: its picks once the agent is up
    /// and before a held prompt goes, its plan and its level at once.
    pub fn start_on(&mut self, kept: crate::chat::KeptSettings) -> Vec<Effect> {
        self.chat.arm_start_picks(kept.picks);
        let mut fx = self.set_plan(kept.plan);
        fx.extend(self.set_permissions(kept.permissions));
        fx
    }

    /// Set the agent's config option `id` (a model, an effort) to `value`.
    pub fn set_config_option(&mut self, id: &str, value: &str) -> Vec<Effect> {
        self.chat.set_config_option(id, value);
        self.sent(Vec::new())
    }

    /// Send one setting pick, as a run's step or onehand's tools put it in
    /// force.
    pub fn pick(&mut self, pick: &Pick) -> Vec<Effect> {
        self.chat.pick(pick);
        self.sent(Vec::new())
    }

    /// Choose `choice` of picker `group`, by position, as the remote bridge's
    /// buttons do: what was chosen, in the picker's words, or `None` when the
    /// group or the choice has moved since the buttons were drawn.
    pub fn choose(&mut self, group: &str, choice: usize) -> (Option<String>, Vec<Effect>) {
        let chosen = self.chat.choose(group, choice);
        (chosen, self.sent(Vec::new()))
    }

    /// Ask the agent to stop background item `id`. The list follows the
    /// agent's report that it ended, not this request.
    pub fn stop_background(&mut self, id: &str) -> Vec<Effect> {
        self.chat.stop_background(id);
        self.sent(Vec::new())
    }
}
