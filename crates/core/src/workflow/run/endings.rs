//! What happens when what the run waited on comes back: a turn ending, a
//! command finishing, the forge doing a step, a status checks reading, and
//! a person's approval or revision. Each is judged here against the step the
//! run is at, and answers the run's next [`Action`].

use super::review;
use super::{
    Action, ApprovalAt, Await, Failure, PrOpened, Run, COMMAND_FAILED, COMMAND_PASSED, FORGE_DONE,
};
use crate::chat::LastSaid;
use crate::workflow::facts::{self, CommandResult, Facts};
use crate::workflow::prompt;
use crate::workflow::status_checks::Seen;
use crate::workflow::template::{GateKind, Place, StepKind};

impl Run {
    /// A turn the run sent ended, leaving `facts` and coming to `said`.
    ///
    /// That it finished and that it answered are two facts. One that finished
    /// without an answer may have done all its work, so it is asked for the
    /// answer alone, in the same conversation: the step's own prompt never goes
    /// again and the run does not move back.
    pub(crate) fn turn_ended(
        &mut self,
        facts: &Facts,
        said: impl Into<LastSaid>,
        now: u64,
    ) -> Action {
        let said = said.into();
        if self.awaiting != Await::Turn {
            return Action::Idle;
        }
        let (Some(step), Some(from)) = (self.current().cloned(), self.marks.step_from.clone())
        else {
            return Action::Idle;
        };
        if step.is_review() {
            return self.reviewed(None, &said.text, now);
        }
        let Some((_, gates, keep_answer)) = review::prompted(&step.kind) else {
            return Action::Idle;
        };
        // The answer last, wherever the template lists it: asked for alone, it
        // is asked with every other gate held, so nothing is left to do.
        let missed = |gate: &GateKind| !facts::holds(*gate, facts, &from, !said.unanswered);
        let work = gates.iter().filter(|gate| **gate != GateKind::Answered);
        let answer = gates.iter().filter(|gate| **gate == GateKind::Answered);
        let failed = work.chain(answer).copied().find(missed);
        let Some(gate) = failed else {
            if keep_answer {
                let answer = said.text.trim().to_string();
                self.visit_output(answer.clone());
                self.outputs.insert(step.id.clone(), answer);
            }
            self.revise = None;
            self.revise_by = None;
            self.check_output = None;
            return self.enter(self.step + 1, "its gates held", now);
        };
        self.answer_owed = gate == GateKind::Answered;
        let why = format!("missed: {}", gate.label());
        if let Some(action) = self.miss_of(&why, self.answer_owed, now) {
            return action;
        }
        let place = self.template.place;
        let text = prompt::carry_on(gate, facts, place);
        let theirs = place == Place::Checkout
            && matches!(gate, GateKind::CodeUnchanged | GateKind::Uncommitted);
        if theirs {
            self.awaiting = Await::Mark(Some(text));
            Action::Measure
        } else {
            self.awaiting = Await::Turn;
            Action::Prompt(text)
        }
    }

    /// The step's command finished as `ran` says, kept on its visit.
    /// Whether it passed is its exit status alone.
    pub(crate) fn command_finished(&mut self, ran: CommandResult, now: u64) -> Action {
        if self.awaiting != Await::Command {
            return Action::Idle;
        }
        self.visit_command(ran.clone());
        match ran.passed {
            true => {
                self.marks.verified_at = ran.commit;
                self.check_output = None;
                self.enter(self.step + 1, COMMAND_PASSED, now)
            }
            false => self.send_back(ran.tail, COMMAND_FAILED, now),
        }
    }

    /// The push or the pull request the step asked for is done, with the
    /// pull request it opened or took up, or failed for the reason given. A
    /// failure ends the run: a retry starts at the step again.
    pub(crate) fn forge_done(
        &mut self,
        done: Result<Option<PrOpened>, String>,
        now: u64,
    ) -> Action {
        if self.awaiting != Await::Forge {
            return Action::Idle;
        }
        match done {
            Ok(opened) => {
                if let Some(opened) = opened {
                    self.pull_request = Some(PrOpened { at: now, ..opened });
                }
                self.enter(self.step + 1, FORGE_DONE, now)
            }
            Err(why) => self.fail(why, Failure::Forge, now),
        }
    }

    /// What a look at the pull request's status checks found.
    pub(crate) fn status_checks_seen(&mut self, seen: Seen, now: u64) -> Action {
        if self.awaiting != Await::StatusChecks {
            return Action::Idle;
        }
        match seen {
            Seen::Pending => Action::Idle,
            Seen::Passed => {
                self.check_output = None;
                self.enter(self.step + 1, "its status checks passed", now)
            }
            // Past every step: whatever was left is moot once it landed.
            Seen::Merged => self.enter(
                self.template.steps.len(),
                "its pull request was merged",
                now,
            ),
            Seen::Fail(why) => self.fail(why, Failure::Forge, now),
            Seen::Repair(out) => self.send_back(out, "its status checks failed", now),
        }
    }

    /// What the step checked failed, printing `out`: a miss, and back to the
    /// step it sends back to, carrying `out`.
    fn send_back(&mut self, out: String, why: &str, now: u64) -> Action {
        self.visit_output(out.clone());
        if let Some(action) = self.miss(why, now) {
            return action;
        }
        let back = self
            .current()
            .and_then(|step| step.kind.sends_back_to())
            .and_then(|id| self.template.index_of(id));
        let Some(back) = back else {
            return self.fail(why.to_string(), Failure::Other, now);
        };
        self.check_output = Some(out);
        self.enter(back, why, now)
    }

    /// What an approval press drawn from the run now names: the run, and the
    /// approval step's open visit. `None` while nothing waits for approval.
    pub fn approval_at(&self) -> Option<ApprovalAt> {
        if self.awaiting != Await::Approval {
            return None;
        }
        let visit = self.visits.last().filter(|v| v.ended_at.is_none())?;
        Some(ApprovalAt {
            run: self.id.clone(),
            visit: visit.id,
        })
    }

    /// A person approved what they read at `at`: go on, unless the run no
    /// longer waits there.
    pub(crate) fn approved(&mut self, at: &ApprovalAt, now: u64) -> Action {
        if self.approval_at().as_ref() != Some(at) {
            return Action::Idle;
        }
        self.enter(self.step + 1, "approved", now)
    }

    /// A person sent the answer they read at `at` back with `note`: the step
    /// it approves runs again, unless the run no longer waits there.
    pub(crate) fn revised(&mut self, at: &ApprovalAt, note: String, now: u64) -> Action {
        if self.approval_at().as_ref() != Some(at) {
            return Action::Idle;
        }
        let back = match self.current().map(|step| &step.kind) {
            Some(StepKind::Approval { of }) => self.template.index_of(of),
            _ => None,
        };
        let Some(back) = back else {
            return Action::Idle;
        };
        self.revise = Some(note);
        self.revise_by = None;
        self.enter(back, "sent back to be revised", now)
    }
}
