//! `wait_worker`: a lead waiting a bounded time for its worker's turn to
//! end, rather than calling `session_state` again and again. One wait per
//! worker; it is answered once, on the turn ending or the agent lost, or
//! when its time runs out, whichever comes first, and the other is dropped.
//! Kept for the run only.

use super::{ControlDrive, Effect};
use std::time::Duration;

impl ControlDrive {
    /// Wait up to `seconds` for worker `uid`'s turn to end, its turn running
    /// now: the wait's deadline, armed.
    #[must_use = "its effects are to be carried"]
    pub fn wait(&mut self, uid: u64, seconds: u64) -> Result<Vec<Effect>, String> {
        if !self.workers.contains_key(&uid) {
            return Err("it is closed".to_string());
        }
        if self.waits.contains_key(&uid) {
            return Err("a wait for it is running already".to_string());
        }
        self.minted += 1;
        let token = self.minted;
        self.waits.insert(uid, (token, seconds));
        Ok(vec![Effect::Arm {
            token,
            wait: Duration::from_secs(seconds),
        }])
    }

    /// Worker `uid`'s turn ended or its agent was lost: its wait, if any,
    /// is answered with what it said.
    pub(super) fn wait_over(&mut self, uid: u64) -> Option<Effect> {
        self.waits.remove(&uid).map(|_| Effect::WaitAnswer {
            uid,
            timed_out: None,
        })
    }

    /// The wait armed with `token` ran out, if it is a wait's: answered as
    /// still running.
    pub(super) fn wait_elapsed(&mut self, token: u64) -> Option<Vec<Effect>> {
        let (&uid, &(_, seconds)) = self.waits.iter().find(|(_, (t, _))| *t == token)?;
        self.waits.remove(&uid);
        Some(vec![Effect::WaitAnswer {
            uid,
            timed_out: Some(seconds),
        }])
    }
}
