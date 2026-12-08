//! A lead's turn kept for its worker until the turn running there ends:
//! `send_prompt` with `when = "queue"`, or `"steer"`, which stops that turn
//! first. One per worker; the lead is answered at once, and told in a note
//! when the turn it was promised cannot go after all.
//!
//! **What goes is checked as any turn is.** The turn running ending sends
//! it as `Effect::Send`, and its answer goes nowhere: the lead's call was
//! answered when it queued. So a refusal there is a note, and so is a worker
//! the person took or whose agent was lost meanwhile, after which it is
//! dropped. Kept for the run only: a restart drops it, unsaid.

use super::super::turns::When;
use super::super::workers::Relation;
use super::{ControlDrive, Effect, Sending};

impl ControlDrive {
    /// Keep turn `turn`, `text`, for worker `uid` until its running turn
    /// ends, as `when` asks; `last` is the lead's last turn sent.
    pub(super) fn queue(
        &mut self,
        uid: u64,
        turn: u64,
        text: &str,
        model: Option<String>,
        when: When,
        last: Option<u64>,
    ) -> (Sending, Vec<Effect>) {
        let said = |said| (Sending::Said(said), Vec::new());
        if model.is_some() {
            return said(Err(
                "a queued turn names no model: send it once the turn ends".to_string(),
            ));
        }
        let queued = format!("turn {turn} queued");
        match self.queued.get(&uid) {
            Some((q, t)) if *q == turn && t == text => return said(Ok(queued)),
            Some((q, _)) => return said(Err(format!("turn {q} is queued already"))),
            None => {}
        }
        self.queued.insert(uid, (turn, text.to_string()));
        match when {
            When::Steer => {
                let running = last.map_or(String::new(), |t| format!(" {t}"));
                let said = format!("{queued}; turn{running} is being stopped");
                (Sending::Said(Ok(said)), vec![Effect::Cancel { uid }])
            }
            When::Now | When::Queue => said(Ok(queued)),
        }
    }

    /// The person stopped `lead`'s turn: each worker it holds drops the turn
    /// queued for it, unsaid, and one whose turn runs with no card waiting
    /// on a person is stopped too, and so on down through the workers each
    /// holds. A card is the person's to answer, so its turn stays.
    pub(super) fn lead_stopped(&mut self, lead: u64) -> Vec<Effect> {
        let mut held: Vec<u64> = (self.workers.iter())
            .filter(|(_, relation)| relation.lead == lead && !relation.person)
            .map(|(uid, _)| *uid)
            .collect();
        held.sort_unstable();
        let mut fx = Vec::new();
        for uid in held {
            self.queued.remove(&uid);
            let waiting = self.told.get(&uid).is_some_and(|(waiting, _)| *waiting);
            if self.workers[&uid].running && !waiting {
                fx.push(Effect::Cancel { uid });
            }
            fx.extend(self.lead_stopped(uid));
        }
        fx
    }

    /// Worker `uid` reported: the person holding it or its agent lost drops
    /// its queued turn, told to its lead when listening; its turn over sends
    /// it.
    pub(super) fn queued_on_report(
        &mut self,
        uid: u64,
        turn_over: bool,
        lost: bool,
    ) -> Vec<Effect> {
        let Some(relation) = self.workers.get(&uid) else {
            return Vec::new();
        };
        let why = match (relation.person, lost) {
            (true, _) => "the person holds it now",
            (false, true) => "its agent was lost",
            (false, false) => {
                return match turn_over.then(|| self.queued.remove(&uid)).flatten() {
                    Some((turn, text)) => {
                        self.queued_going.insert(uid);
                        vec![Effect::Send { uid, turn, text }]
                    }
                    None => Vec::new(),
                };
            }
        };
        match self.queued.remove(&uid) {
            Some((turn, _)) => self.queued_note(uid, turn, why),
            None => Vec::new(),
        }
    }

    /// Worker `uid`'s queued turn `turn` went as `refused` says: a refusal is
    /// told, since no call waits on it.
    pub(super) fn queued_went(
        &mut self,
        uid: u64,
        turn: u64,
        refused: Option<&str>,
    ) -> Vec<Effect> {
        match (self.queued_going.remove(&uid), refused) {
            (true, Some(why)) => self.queued_note(uid, turn, why),
            (true, None) | (false, _) => Vec::new(),
        }
    }

    /// Worker `uid` closed: its queued turn goes with it, unsaid.
    pub(super) fn queued_forgotten(&mut self, uid: u64) {
        self.queued.remove(&uid);
        self.queued_going.remove(&uid);
    }

    fn queued_note(&self, uid: u64, turn: u64, why: &str) -> Vec<Effect> {
        let Some(relation) = self.workers.get(&uid) else {
            return Vec::new();
        };
        let lead = relation.lead;
        match self.on.contains(&lead) {
            true => vec![Effect::Note {
                lead,
                text: format!(
                    "onehand: {}: queued turn {turn} was not sent: {why}.",
                    who(relation)
                ),
            }],
            false => Vec::new(),
        }
    }
}

/// A worker as its lead's notes name it.
pub(super) fn who(relation: &Relation) -> String {
    match &relation.name {
        Some(name) => format!("worker {name} ({})", relation.handle),
        None => format!("worker {}", relation.handle),
    }
}
