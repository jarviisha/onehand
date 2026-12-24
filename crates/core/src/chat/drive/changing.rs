//! A session whose checkout onehand is changing, as a branch is renamed: no
//! prompt goes to its agent until that is over, whoever sends it.
//!
//! A prompt a person or a tool sends meanwhile is refused with the reason, a
//! person's words staying in the composer. What onehand sends by itself, a
//! first prompt held for the agent and the notes to a lead, is kept and goes
//! once the change is over. No run's session is ever told: its task holds the
//! place, which no change is let into.

use super::{Effect, SessionDrive};
use crate::Now;

impl SessionDrive {
    /// onehand is doing `what` to the checkout this session works in, or with
    /// none, has done: what was kept meanwhile goes.
    pub fn checkout_changing(&mut self, what: Option<&str>, now: Now) -> Vec<Effect> {
        self.chat.tell_time(now);
        self.chat.changing = what.map(str::to_string);
        if self.chat.changing.is_some() {
            return Vec::new();
        }
        let mut fx = self.held_goes(now);
        fx.extend(self.send_notes());
        self.sent(fx)
    }
}
