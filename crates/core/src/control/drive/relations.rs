//! A lead's relation with its workers, as the person's view and the lead's
//! calls read it: which lead each worker has, what the lead last sent it,
//! and whether the person holds it. Written by the open once its first
//! prompt went, moved on by each turn the lead hands over, and given back
//! by the person.
//!
//! **What a lead holds is kept beside its conversation.** Every change of
//! it answers [`Effect::Keep`] with all of it, so a lead whose conversation
//! is opened again after a restart takes its workers back, and the handles
//! of those that ended still read closed.
//!
//! **The person's hold is kept as such.** A worker's prompts sent count
//! from nothing again on a resume, so the count alone would lose it: the
//! person prompting a worker marks it held ([`Input::Conversation`]), and
//! only the lead's own accepted turn or the person giving it back clears
//! the mark.

use super::super::kept::{Kept, KeptClosed, KeptWorker};
use super::super::open::{parse_handle, Handle};
use super::super::state::Held;
use super::super::turns::Last;
use super::super::workers::Cut;
use super::super::workers::{offered, whose, Whose};
use super::super::workers::{Relation, Target};
use super::{
    Begun, CloseAsks, Closed, ControlDrive, Effect, Found, Open, Pending, Phase, ResumeRefused,
    Worker, KEPT_CLOSED,
};
use crate::chat::drive::{Closing, Intake, Refusal};
use std::path::PathBuf;

impl ControlDrive {
    /// The worktree onehand cut for worker `uid`, while it is one.
    pub fn cut_of(&self, uid: u64) -> Option<&Cut> {
        self.workers
            .get(&uid)
            .and_then(|relation| relation.cut.as_ref())
    }

    /// The lead of session `uid`, while that is a worker: from the moment its
    /// session starts, not only once its relation is written.
    pub fn lead_of(&self, uid: u64) -> Option<u64> {
        self.workers
            .get(&uid)
            .map(|relation| relation.lead)
            .filter(|lead| !self.is_released(*lead))
            .or_else(|| self.requests.lead_opening(uid))
    }

    /// Lead `lead`'s workers, opening or open, oldest first: in the order
    /// they opened, and those that came back in the order kept, never by
    /// uid, which a coming back takes in whatever order its reads land.
    pub fn workers_of(&self, lead: u64) -> Vec<Worker> {
        let open = self
            .workers
            .iter()
            .filter(|(_, relation)| relation.lead == lead)
            .map(|(&uid, relation)| {
                let worker = Worker {
                    uid,
                    turn: relation.turn,
                    sent: Some(relation.sent),
                    person: relation.person,
                };
                (relation.seq, worker)
            });
        let opening = self
            .requests
            .opening_of(lead)
            .into_iter()
            .filter(|uid| !self.workers.contains_key(uid))
            .map(|uid| {
                let seq = self
                    .key_of(uid)
                    .and_then(|key| self.pending.get(&key))
                    .map_or(u64::MAX, |pending| pending.token);
                let worker = Worker {
                    uid,
                    turn: None,
                    sent: None,
                    person: false,
                };
                (seq, worker)
            });
        let mut workers: Vec<(u64, Worker)> = open.chain(opening).collect();
        workers.sort_by_key(|(seq, _)| *seq);
        workers.into_iter().map(|(_, worker)| worker).collect()
    }

    /// What closing session `uid` asks first, `chat` being what its own
    /// chat asks.
    pub fn close_asks(&self, uid: u64, chat: Closing) -> CloseAsks {
        let workers: Vec<u64> = self.workers_of(uid).iter().map(|w| w.uid).collect();
        match (workers.is_empty(), chat) {
            (false, _) => CloseAsks::Workers(workers),
            (true, Closing::Ask) => CloseAsks::Turn,
            (true, Closing::Now) => CloseAsks::Now,
        }
    }

    /// What closing lead `lead` with its workers closes, in order: its
    /// workers first, while it is still there to be shown in place of one on
    /// screen, then itself.
    /// A worker's own workers close before it, the deepest first.
    pub fn close_all(&self, lead: u64) -> Vec<u64> {
        let mut uids: Vec<u64> = (self.workers_of(lead).iter())
            .flat_map(|worker| self.close_all(worker.uid))
            .collect();
        uids.push(lead);
        uids
    }

    /// Whether a lead's `close_worker` may close worker `uid` alone: never
    /// while it leads workers of its own, which would be left with no lead.
    pub fn closes_alone(&self, uid: u64) -> Result<(), String> {
        match self.leads_workers(uid) {
            true => Err("it leads workers still open; close them first".to_string()),
            false => Ok(()),
        }
    }

    /// How many leads stand above session `uid`: none for a session no
    /// lead opened, one for a lead's worker, two for that worker's own.
    pub(super) fn depth_of(&self, uid: u64) -> usize {
        std::iter::successors(self.lead_of(uid), |lead| self.lead_of(*lead))
            .take(super::DEPTH_CAP + 1)
            .count()
    }

    /// Whether session `uid`, `busy` saying whether a turn runs there and
    /// `run` whether a workflow run works in it, may leave its conversation
    /// for another or a fresh one: never while it leads workers, which would
    /// be left with no lead, or merged past the cap with the ones the other
    /// conversation brings back; never while a run works there, which would
    /// read its session as closed and end; and never mid turn, which leaving
    /// would throw away.
    pub fn may_leave_conversation(
        &self,
        uid: u64,
        busy: bool,
        run: bool,
    ) -> Result<(), ResumeRefused> {
        match (self.leads_workers(uid), run, busy) {
            (true, _, _) => Err(ResumeRefused::LeadsWorkers),
            (false, true, _) => Err(ResumeRefused::RunWorks),
            (false, false, true) => Err(ResumeRefused::TurnRunning),
            (false, false, false) => Ok(()),
        }
    }

    /// Whether the conversation with session id `id` may be resumed, `open`
    /// being the ids of every conversation a session of any window has
    /// open: one conversation runs in one session, or each would write it
    /// back holding only what came after.
    pub fn may_resume(&self, id: &str, open: &[String]) -> Result<(), ResumeRefused> {
        match open.iter().any(|open| open == id) {
            true => Err(ResumeRefused::AlreadyOpen),
            false => Ok(()),
        }
    }

    /// Whether session `uid` leads workers, open or opening.
    pub(super) fn leads_workers(&self, uid: u64) -> bool {
        self.workers.values().any(|relation| relation.lead == uid)
            || self.pending.keys().any(|(lead, _)| *lead == uid)
    }

    /// Whether *Give back to the lead* is offered for worker `uid`, which has
    /// sent `prompts_sent` prompts, `lead_open` saying its lead is still a
    /// session of some window.
    pub fn give_back_offered(&self, uid: u64, prompts_sent: usize, lead_open: bool) -> bool {
        let relation = self.workers.get(&uid);
        let on = relation.is_some_and(|relation| self.on.contains(&relation.lead));
        offered(relation, prompts_sent, on, lead_open)
    }

    /// Give worker `uid` back to its lead: what the person sent so far counts
    /// as the lead's. `None` when it is no longer offered.
    #[must_use = "its effects are to be carried"]
    pub fn give_back(
        &mut self,
        uid: u64,
        prompts_sent: usize,
        lead_open: bool,
    ) -> Option<Vec<Effect>> {
        if !self.give_back_offered(uid, prompts_sent, lead_open) {
            return None;
        }
        let relation = self.workers.get_mut(&uid)?;
        relation.sent = prompts_sent;
        relation.person = false;
        let lead = relation.lead;
        Some(self.keep(lead).into_iter().collect())
    }

    // A lead's calls on its workers.

    /// The session `handle` names while it is open.
    pub(super) fn uid_of(&self, handle: &str) -> Option<u64> {
        self.handles.get(handle).copied()
    }

    /// The handle of worker `uid`, from the moment its session starts.
    pub(super) fn handle_of(&self, uid: u64) -> Option<String> {
        self.handles
            .iter()
            .find(|(_, worker)| **worker == uid)
            .map(|(handle, _)| handle.clone())
    }

    /// The caller's worker `handle` names, `open` saying whether a window
    /// holds a session; anything that is not the caller's own worker, open
    /// or closed, gets the same refusal.
    pub fn find(
        &self,
        caller: u64,
        handle: &str,
        open: impl Fn(u64) -> bool,
    ) -> Result<Found, String> {
        let Handle::Stable(stable) = parse_handle(handle)?;
        let (uid, whose) = match self.uid_of(&stable) {
            Some(uid) => (uid, whose(self.workers.get(&uid), None, caller, open(uid))),
            None => {
                let closed = self.closed_workers.get(&stable).map(|closed| closed.lead);
                (0, whose(None, closed, caller, false))
            }
        };
        match whose {
            Whose::Mine => Ok(Found::Open { uid }),
            Whose::Closed => Ok(Found::Closed),
            Whose::NotYours => Err(format!("{} is not a worker you opened", handle.trim())),
        }
    }

    /// Why the worker `handle` names did not come back, when that is what
    /// ended it.
    pub fn why_closed(&self, handle: &str) -> Option<String> {
        self.closed_workers.get(handle.trim())?.why.clone()
    }

    /// What the lead last sent worker `uid`, for `turns`' rules.
    pub fn last(&self, uid: u64) -> Option<Last> {
        self.workers.get(&uid).map(|relation| Last {
            turn: relation.turn,
            text: relation.text.clone(),
            sent: relation.sent,
            person: relation.person,
        })
    }

    /// What `session_state` reads of worker `uid`'s relation.
    pub fn held(&self, uid: u64) -> Option<Held> {
        self.workers.get(&uid).map(|relation| Held {
            turn: relation.turn,
            sent: relation.sent,
            dirs: relation.dirs.clone(),
            person: relation.person,
            unended: relation.unended,
        })
    }

    /// The lead's turn `turn`, `text`, was handed to worker `uid` and came
    /// to `went`, its prompt's intake and the worker's prompts sent since,
    /// `None` when its session was gone: the turn's call is answered. Only a
    /// prompt the agent took moves the relation on.
    ///
    /// It clears the person's hold: a turn goes only while the lead holds
    /// the worker, and its own prompt, counted before this, may have been
    /// read as the person's meanwhile.
    pub(super) fn turn_sent(
        &mut self,
        uid: u64,
        turn: u64,
        text: &str,
        went: Option<(Intake, usize)>,
    ) -> Vec<Effect> {
        let answer = |outcome| Effect::TurnAnswer { uid, outcome };
        let refused = match &went {
            None => Some("the session was closed before the turn went".to_string()),
            Some((Intake::Sent, _)) => None,
            // Where the agent is and what stands in the way, which the lead
            // cannot see for itself.
            Some((Intake::Refused(why @ (Refusal::Looser { .. } | Refusal::Blocked(_))), _)) => {
                Some(why.hint())
            }
            Some(_) => Some("the prompt was not accepted".to_string()),
        };
        let mut fx = self.queued_went(uid, turn, refused.as_deref());
        let Some((intake, sent)) = went else {
            fx.push(answer(super::turning::gone()));
            return fx;
        };
        if let Some(why) = refused.filter(|_| intake != Intake::Sent) {
            fx.push(answer(Err(why)));
            return fx;
        }
        if let Some(relation) = self.workers.get_mut(&uid) {
            relation.turn = Some(turn);
            relation.text = Some(text.to_string());
            relation.sent = sent;
            relation.person = false;
            relation.unended = true;
            relation.running = false;
            let lead = relation.lead;
            fx.extend(self.keep(lead));
        }
        fx.push(answer(Ok(format!("turn {turn} accepted"))));
        fx
    }

    // What is kept beside a lead's conversation.

    /// Session `uid`'s conversation is `session_id`, it has sent
    /// `prompts_sent` prompts, and `turn` says whether its turn is over and
    /// whether one runs: a worker's is kept, a prompt of the person's since
    /// the lead's last turn marks it held, and a turn seen running at the
    /// last report and over now ends the lead's; a lead's conversation
    /// moving takes what it keeps with it.
    ///
    /// Only that sequence ends it. A chat that came back, or a restart of
    /// its agent, is idle and over with nothing seen running: it says
    /// nothing of the turn kept unended, which only a new turn ends.
    pub(super) fn conversation(
        &mut self,
        uid: u64,
        session_id: String,
        prompts_sent: usize,
        said: super::Said,
        dir: Option<PathBuf>,
    ) -> Vec<Effect> {
        let super::Said {
            turn_over,
            busy,
            waiting,
            lost,
            asking,
            tail,
        } = said;
        match dir {
            Some(dir) => self.kept_in.insert(uid, dir),
            None => self.kept_in.remove(&uid),
        };
        let before = self.conversations.insert(uid, session_id.clone());
        let moved = before.as_ref() != Some(&session_id);
        let mut fx = Vec::new();
        if let Some(relation) = self.workers.get_mut(&uid) {
            let mut changed = false;
            if relation.conversation.as_ref() != Some(&session_id) {
                // Another conversation counts its prompts on its own, from
                // where it stands now: the lead's count in the one before
                // would hide the person's first prompts here. Only the first
                // conversation keeps what the lead's turn already counted.
                if relation.conversation.is_some() {
                    relation.sent = prompts_sent;
                }
                relation.conversation = Some(session_id);
                changed = true;
            }
            if !relation.person && prompts_sent > relation.sent {
                relation.person = true;
                changed = true;
            }
            let ended = relation.unended && turn_over && relation.running;
            if ended {
                relation.unended = false;
                changed = true;
            }
            relation.running = busy;
            let lead = relation.lead;
            let (was_waiting, was_lost) =
                self.told.insert(uid, (waiting, lost)).unwrap_or_default();
            // The lead is told only of a worker it holds, while its tools are
            // on: one the person holds is theirs to follow.
            let relation = &self.workers[&uid];
            if !relation.person && self.on.contains(&lead) {
                let who = super::queued::who(relation);
                let notes = [
                    ended.then(|| {
                        let turn = relation.turn.map_or(String::new(), |t| format!(" {t}"));
                        match &tail {
                            Some(tail) => {
                                let quoted: Vec<String> =
                                    tail.lines().map(|line| format!("> {line}")).collect();
                                format!(
                                    "{who} ended turn{turn}:\n{}\nRead all of it with read_worker.",
                                    quoted.join("\n")
                                )
                            }
                            None => format!("{who} ended turn{turn} with no reply."),
                        }
                    }),
                    (waiting && !was_waiting).then(|| match &asking {
                        Some(asks) => format!("{who} {asks}"),
                        None => format!("{who} waits on a person: a card only they answer."),
                    }),
                    (lost && !was_lost).then(|| format!("{who} lost its agent.")),
                ];
                fx.extend(notes.into_iter().flatten().map(|text| Effect::Note {
                    lead,
                    text: format!("onehand: {text}"),
                }));
            }
            if ended || (lost && !was_lost) {
                fx.extend(self.wait_over(uid));
            }
            fx.extend(self.queued_on_report(uid, turn_over, lost));
            if changed {
                fx.extend(self.keep(lead));
            }
        }
        if moved && self.keeps(uid) {
            match before.is_some() && !self.leads_workers(uid) {
                // Another conversation in this session: what ended stays in
                // the file of the one it ended in, which is not written again.
                true => {
                    self.closed_workers.retain(|_, closed| closed.lead != uid);
                    self.written.remove(&uid);
                }
                false => fx.extend(self.keep(uid)),
            }
        }
        fx
    }

    /// Worker `handle` of `lead` ended, `why` saying why when it did not come
    /// back; only the newest of a lead's ends are kept.
    pub(super) fn close_record(&mut self, handle: String, lead: u64, why: Option<String>) {
        self.minted += 1;
        let seq = self.minted;
        self.closed_workers
            .insert(handle, Closed { lead, why, seq });
        let mut of_lead: Vec<u64> = self
            .closed_workers
            .values()
            .filter(|closed| closed.lead == lead)
            .map(|closed| closed.seq)
            .collect();
        if of_lead.len() > KEPT_CLOSED {
            of_lead.sort_unstable();
            let oldest_kept = of_lead[of_lead.len() - KEPT_CLOSED];
            self.closed_workers
                .retain(|_, closed| closed.lead != lead || closed.seq >= oldest_kept);
        }
    }

    /// Whether `lead` keeps anything: a worker, or a worker's end.
    pub(super) fn keeps(&self, lead: u64) -> bool {
        self.workers.values().any(|relation| relation.lead == lead)
            || self
                .closed_workers
                .values()
                .any(|closed| closed.lead == lead)
    }

    /// Everything `lead` keeps, to be written in its conversation's folder:
    /// its workers whose conversation is known, in the order they opened,
    /// those still coming back as they were kept, and the handles of those
    /// that ended. Nothing while it has no folder yet: its conversation,
    /// once said, writes it all. A conversation that moved has the file in
    /// the folder last written emptied first.
    pub(super) fn keep(&mut self, lead: u64) -> Option<Effect> {
        self.keep_as(lead, false)
    }

    /// [`Self::keep`], the last for `lead`, which is gone.
    pub(super) fn keep_last(&mut self, lead: u64) -> Option<Effect> {
        self.keep_as(lead, true)
    }

    fn keep_as(&mut self, lead: u64, last: bool) -> Option<Effect> {
        let dir = self.kept_in.get(&lead)?.clone();
        let moved_from = self
            .written
            .insert(lead, dir.clone())
            .filter(|before| *before != dir);
        let mut held: Vec<_> = self
            .workers
            .values()
            .filter(|relation| relation.lead == lead)
            .filter_map(|relation| Some((relation.seq, kept_worker(relation)?)))
            .collect();
        // Not yet back, but not let go either: a write meanwhile must not
        // drop them.
        held.extend(self.coming_back_of(lead).iter().filter_map(|key| {
            let pending = &self.pending[key];
            Some((pending.token, pending.open.back.clone()?))
        }));
        held.extend(self.parked_of(lead));
        held.sort_by_key(|(seq, _)| *seq);
        let mut closed: Vec<(u64, KeptClosed)> = self
            .closed_workers
            .iter()
            .filter(|(_, closed)| closed.lead == lead)
            .map(|(handle, closed)| {
                let kept = KeptClosed {
                    handle: handle.clone(),
                    why: closed.why.clone(),
                };
                (closed.seq, kept)
            })
            .collect();
        closed.sort_by_key(|(seq, _)| *seq);
        let closed = closed.into_iter().map(|(_, closed)| closed).collect();
        Some(Effect::Keep {
            lead,
            kept: Kept {
                workers: held.into_iter().map(|(_, worker)| worker).collect(),
                closed,
            },
            dir,
            moved_from,
            last,
        })
    }

    /// Lead `lead`'s conversation was opened again, keeping `kept`, the
    /// window's projects being `projects`: the handles of the workers that
    /// ended read closed to it from now on, and each worker it still held
    /// comes back, in the order kept, through the checks an open runs. One
    /// that cannot ends, its handle reading closed with why.
    pub fn back(
        &mut self,
        lead: u64,
        kept: Kept,
        projects: &[crate::control::Named],
    ) -> Vec<Begun> {
        // Oldest first, as kept, so the newest stay.
        for closed in kept.closed {
            self.close_record(closed.handle, lead, closed.why);
        }
        // Taken back already, open as it is.
        let open: Vec<bool> = kept
            .workers
            .iter()
            .map(|back| self.taken_back(lead, &back.handle))
            .collect();
        kept.workers
            .into_iter()
            .zip(open)
            .filter(|(_, open)| !open)
            .map(|(back, _)| {
                let named = back.folder.display().to_string();
                let target = match super::super::pick_project(projects, &named) {
                    Ok(dir) => Target::Project(dir.to_path_buf()),
                    Err(_) => Target::Worktree(back.folder.clone()),
                };
                self.minted += 1;
                let token = self.minted;
                let key = (lead, back.handle.clone());
                let open = Open {
                    lead,
                    project: named,
                    agent: back.agent.clone(),
                    prompt: None,
                    // Checked again as kept; what it may write is not
                    // read again.
                    dirs: Vec::new(),
                    request: back.handle.clone(),
                    turn: None,
                    model: None,
                    name: back.name.clone(),
                    isolation: super::super::workers::Isolation::Folder,
                    permissions: None,
                    back: Some(back),
                };
                // Coming back answers no call: no project is named.
                let pending = Pending {
                    open,
                    project: None,
                    permissions: crate::chat::Permissions::AllowEdits,
                    phase: Phase::Resolving,
                    token,
                    cut: None,
                };
                self.pending.insert(key.clone(), pending);
                Begun::Resolve {
                    key,
                    target,
                    fx: Vec::new(),
                }
            })
            .collect()
    }
}

/// What is kept of `relation`, once its conversation is known.
pub(super) fn kept_worker(relation: &Relation) -> Option<KeptWorker> {
    Some(KeptWorker {
        handle: relation.handle.clone(),
        conversation: relation.conversation.clone()?,
        agent: relation.agent.clone(),
        folder: relation.folder.clone(),
        dirs: relation.dirs.clone(),
        name: relation.name.clone(),
        turn: relation.turn,
        text: relation.text.clone(),
        person: relation.person,
        unended: relation.unended,
        cut: relation.cut.clone(),
    })
}
