//! A lead's turn, from its `send_prompt` to its answer. A turn checked
//! by `turns::send` goes at once, or, when it names its worker's model,
//! once that model is in force. A worker whose agent went looser than its
//! level is put back at it the same way first, model or none. The model is picked as the composer picks
//! it, and the turn goes only once that model is in force:
//! an agent that offers no such model, or refuses the pick, refuses the
//! turn, and nothing is sent. The pick stays in force for the worker's next
//! turns, since it is the session's own setting.
//!
//! Asked only once `turns::send` let the turn go, so a turn already sent
//! picks nothing; and checked again as it goes, since the person may have
//! taken the worker, or a turn begun, while the model was picked.

use super::super::open::{self, Step};
use super::super::turns::{self, When};
use super::{ControlDrive, Effect, Sending, OPEN_DEADLINE};
use crate::chat::{Chat, PERMISSIONS_SELECTOR};

impl Turning {
    /// What it waits on, as its lead is told.
    fn waits_on(&self) -> &'static str {
        let last = self.picked.last().map(String::as_str);
        match self.model {
            Some(_) if last != Some(PERMISSIONS_SELECTOR) => "model pick",
            Some(_) | None => "permissions pick",
        }
    }
}

/// A turn waiting on its picks.
pub(super) struct Turning {
    turn: u64,
    text: String,
    /// The model it names, if it does.
    model: Option<String>,
    /// The deadline's wait.
    token: u64,
    /// The groups already picked.
    picked: Vec<String>,
}

impl ControlDrive {
    /// The lead's `send_prompt` of turn `turn`, `text`, to worker `uid`,
    /// which the lead names `session`, as `when` asks, on `model` when one
    /// is named, the worker's chat being `chat` (`None` while it has none
    /// yet, still connecting).
    #[must_use = "its effects are to be carried"]
    pub fn send_prompt(
        &mut self,
        uid: u64,
        session: &str,
        (turn, when): (u64, When),
        text: &str,
        model: Option<String>,
        chat: Option<&Chat>,
    ) -> (Sending, Vec<Effect>) {
        let said = |said| (Sending::Said(said), Vec::new());
        // A turn still waiting on its model goes first, or not at all.
        if let Some(waiting) = self.turn_waiting(uid, turn, text) {
            return said(waiting);
        }
        let Some(last) = self.last(uid) else {
            return said(Err(format!("{session} is closed")));
        };
        // A chat still connecting refuses the turn in the composer's words.
        let connecting = Chat::default();
        let send = match turns::send_when(chat.unwrap_or(&connecting), &last, turn, text, when) {
            Ok(send) => send,
            Err(why) => return said(Err(why)),
        };
        if chat.is_none() {
            return said(Err(format!("{session} is still connecting")));
        }
        match (send, model) {
            (turns::Send::AlreadySent(turn), _) => said(Ok(format!("turn {turn} already sent"))),
            (turns::Send::Queue, model) => self.queue(uid, turn, text, model, when, last.turn),
            (turns::Send::Go, None) if chat.is_none_or(|chat| chat.looser().is_none()) => (
                Sending::Later,
                vec![Effect::Send {
                    uid,
                    turn,
                    text: text.to_string(),
                }],
            ),
            (turns::Send::Go, model) => (
                Sending::Later,
                self.turn_with_picks(uid, turn, text.to_string(), model),
            ),
        }
    }

    /// Give worker `uid` turn `turn`, `text`, once its level, and `model`
    /// when it names one, are in force.
    /// A turn waiting already for that worker is replaced.
    pub(super) fn turn_with_picks(
        &mut self,
        uid: u64,
        turn: u64,
        text: String,
        model: Option<String>,
    ) -> Vec<Effect> {
        self.minted += 1;
        let token = self.minted;
        let turning = Turning {
            turn,
            text,
            model,
            token,
            picked: Vec::new(),
        };
        self.turning.insert(uid, turning);
        vec![
            Effect::Watch(uid),
            Effect::Arm {
                token,
                wait: OPEN_DEADLINE,
            },
        ]
    }

    /// Worker `uid`'s session changed, or is gone: what its turn waiting on
    /// a model does next, or `None` when no turn waits.
    pub(super) fn turn_woke(&mut self, uid: u64, chat: Option<&Chat>) -> Option<Vec<Effect>> {
        let turning = self.turning.get_mut(&uid)?;
        let Some(chat) = chat else {
            return Some(self.turn_over(uid, gone()));
        };
        Some(
            match open::step(chat, None, turning.model.as_deref(), &turning.picked) {
                Step::Wait => Vec::new(),
                Step::Pick(pick) => {
                    turning.picked.push(pick.group().to_string());
                    vec![Effect::Pick { uid, pick }]
                }
                Step::Refused(why) => self.turn_over(uid, Err(why)),
                Step::Ready => {
                    let turning = self.turning.remove(&uid)?;
                    let mut fx = vec![Effect::Unwatch(uid)];
                    fx.push(self.go(uid, chat, turning.turn, turning.text));
                    fx
                }
            },
        )
    }

    /// The wait armed with `token` ran out: the turn it timed is refused,
    /// or `None` when it timed none.
    pub(super) fn turn_elapsed(&mut self, token: u64) -> Option<Vec<Effect>> {
        let (uid, waits_on) = self
            .turning
            .iter()
            .find(|(_, turning)| turning.token == token)
            .map(|(uid, turning)| (*uid, turning.waits_on()))?;
        let why = format!("the agent did not answer the {waits_on} in time");
        Some(self.turn_over(uid, Err(why)))
    }

    /// What a `send_prompt` of turn `turn`, `text`, to worker `uid` comes
    /// to while a turn of its waits on its model: the same turn again is
    /// told so and sends nothing, any other is refused. `None` when none
    /// waits.
    pub(super) fn turn_waiting(
        &self,
        uid: u64,
        turn: u64,
        text: &str,
    ) -> Option<Result<String, String>> {
        let waiting = self.turning.get(&uid)?;
        let said = format!(
            "turn {} is waiting on its {}",
            waiting.turn,
            waiting.waits_on()
        );
        Some(match waiting.turn == turn && waiting.text == text {
            true => Ok(said),
            false => Err(said),
        })
    }

    /// Every turn waiting on a model for `lead`'s workers is refused with
    /// `why`, and every turn queued for them dropped: its lead went, or its
    /// tools did.
    pub(super) fn turns_of_lead_ended(&mut self, lead: u64, why: &str) -> Vec<Effect> {
        // A turn it queued goes nowhere either, unsaid: nobody listens.
        let workers = &self.workers;
        self.queued
            .retain(|uid, _| workers.get(uid).is_none_or(|r| r.lead != lead));
        let uids: Vec<u64> = self
            .turning
            .keys()
            .copied()
            .filter(|uid| {
                self.workers
                    .get(uid)
                    .is_some_and(|relation| relation.lead == lead)
            })
            .collect();
        uids.into_iter()
            .flat_map(|uid| self.turn_over(uid, Err(why.to_string())))
            .collect()
    }

    /// Worker `uid` closed: a turn of its waiting on a model is refused.
    pub(super) fn turn_forgotten(&mut self, uid: u64) -> Vec<Effect> {
        match self.turning.contains_key(&uid) {
            true => self.turn_over(uid, gone()),
            false => Vec::new(),
        }
    }

    /// Turn `turn`, `text`, its model now in force, checked again against
    /// worker `uid`'s `chat` as the call was: sent, or answered.
    fn go(&self, uid: u64, chat: &Chat, turn: u64, text: String) -> Effect {
        let answer = |outcome| Effect::TurnAnswer { uid, outcome };
        let Some(last) = self.last(uid) else {
            return answer(gone());
        };
        match turns::send(chat, &last, turn, &text) {
            Ok(turns::Send::Go) => Effect::Send { uid, turn, text },
            Ok(turns::Send::AlreadySent(turn)) => answer(Ok(format!("turn {turn} already sent"))),
            // Sent now, as it was asked, never queued: a turn runs.
            Ok(turns::Send::Queue) => answer(Err("a turn is running".to_string())),
            Err(why) => answer(Err(why)),
        }
    }

    fn turn_over(&mut self, uid: u64, outcome: Result<String, String>) -> Vec<Effect> {
        self.turning.remove(&uid);
        vec![Effect::Unwatch(uid), Effect::TurnAnswer { uid, outcome }]
    }
}

pub(super) fn gone() -> Result<String, String> {
    Err("the session was closed before the turn went".to_string())
}
