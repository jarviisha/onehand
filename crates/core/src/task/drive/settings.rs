//! A step visit's settings. Before a visit's first prompt, the step's mode
//! and options (each one it does not name taken from the run's start) are
//! put in force one pick at a time, each answered by the agent before the
//! next is planned, since an answer can change what the agent offers. The
//! prompt waits until they all are; a setting the step names not offered,
//! or any pick refused, fails the run at that step. A level refused falls
//! back to the agent's asking mode, and fails the run only where the agent
//! stays looser than it. One the step only takes from the start and the
//! agent no longer offers is left as the agent has it.

use super::{Asked, Effect, Lane, RunDrive};
use crate::chat::{Chat, MODE_SELECTOR};
use crate::preflight::{found_late, About};
use crate::workflow::{next, Next, Pick, Settings};
use crate::Now;

/// A visit's picks under way, and the prompt they hold back.
#[derive(Debug)]
pub(super) struct Picking {
    text: String,
    /// The groups picked this visit, answered or in flight.
    picked: Vec<String>,
    /// The pick in flight, to name it when the agent refuses it.
    sent: Option<Pick>,
}

/// The id of the run's open visit.
fn open_visit(d: &RunDrive) -> Option<u32> {
    d.run
        .visits()
        .last()
        .filter(|v| v.ended_at.is_none())
        .map(|v| v.id)
}

/// What the open visit runs with: its step's own settings over its lane's
/// starting ones, and the groups the step names itself.
fn wanted(d: &RunDrive) -> (Settings, Vec<String>) {
    let start = match d.current_lane() {
        Lane::Run => d.run.started_with.clone(),
        Lane::Step(_) => d.here.baseline.clone(),
    };
    let start = start.unwrap_or_default();
    d.run
        .current()
        .map(|step| {
            (
                Settings::for_step(&step.kind, &start),
                Settings::named_by(&step.kind),
            )
        })
        .unwrap_or_default()
}

/// Why a raw `mode` cannot run under the session's ceiling: onehand cannot
/// rank a mode of the agent's own against a board's policy below the top.
pub(super) fn raw_mode_refused(mode: &str, chat: &Chat) -> String {
    let cap = chat.cap().unwrap_or_default();
    format!(
        "the step names the agent's own mode `{mode}`, which this board's policy ({}) cannot judge",
        cap.label()
    )
}

/// Fail the run on a setting, `why`.
fn fail(d: &mut RunDrive, why: String, chat: &Chat, now: Now, fx: &mut Vec<Effect>) {
    d.advance(Some(chat), now, fx, move |run| {
        run.failed(why, found_late(About::Settings), now.secs)
    });
}

/// The prompt `text`, given back when it may go now: the open visit's
/// settings are in force. Otherwise it is held until they are, or the run
/// has failed on one.
pub(super) fn settle(
    d: &mut RunDrive,
    text: String,
    chat: &Chat,
    now: Now,
    fx: &mut Vec<Effect>,
) -> Option<String> {
    if d.here.settled == open_visit(d) {
        return Some(text);
    }
    let picking = Picking {
        text,
        picked: Vec::new(),
        sent: None,
    };
    plan(d, picking, chat, now, fx)
}

/// The session answered something while picks are under way: once every
/// pick is answered, plan the next, and send the held prompt when there is
/// none. Run after everything the same answer emitted, so a refusal has
/// already failed the run and left nothing to plan.
pub(super) fn answered(d: &mut RunDrive, chat: &Chat, now: Now, fx: &mut Vec<Effect>) {
    // The run's own mode answered and not refused: nothing more of it.
    if !chat.pick_waiting(MODE_SELECTOR) {
        d.here.mode_out = None;
    }
    // The visit's own pick answered while another group's is still out (a
    // person's in the composer): a refusal of that one is not the run's.
    let sent = d
        .here
        .picking
        .as_ref()
        .and_then(|picking| Some(picking.sent.as_ref()?.group().to_string()));
    if sent.is_some_and(|group| !chat.pick_waiting(&group)) {
        if let Some(picking) = d.here.picking.as_mut() {
            picking.sent = None;
        }
    }
    if chat.picks_waiting() {
        return;
    }
    let Some(picking) = d.here.picking.take() else {
        return;
    };
    if let Some(text) = plan(d, picking, chat, now, fx) {
        d.send(text, chat, now, fx);
    }
}

/// The agent refused a pick, `why`: when it is the run's own mode, the run
/// fails on its mode; when it is the visit's own pick in flight, now
/// answered, on the step's setting. A refusal while the visit's pick is
/// still out, or of a pick the run did not send (a person's in the
/// composer, those restored on reconnecting), is not the run's.
pub(super) fn refused(d: &mut RunDrive, chat: &Chat, why: &str, now: Now, fx: &mut Vec<Effect>) {
    // The run's own mode, refused: what is to be fixed is the mode the run
    // was given, not the workflow's steps.
    if let Some(mode) = d
        .here
        .mode_out
        .clone()
        .filter(|_| !chat.pick_waiting(MODE_SELECTOR))
    {
        d.here.mode_out = None;
        d.here.picking = None;
        let why = format!("the agent refused mode `{mode}`: {why}");
        d.advance(Some(chat), now, fx, move |run| {
            run.failed(why, found_late(About::Mode), now.secs)
        });
        return;
    }
    let Some(pick) = d.here.picking.as_ref().and_then(|p| p.sent.clone()) else {
        return;
    };
    if chat.pick_waiting(pick.group()) {
        return;
    }
    d.here.picking = None;
    let said = match pick {
        // A level's native mode refused is the chat's to fall back from.
        Pick::Level { .. } => return,
        Pick::Mode(mode) => format!("the agent refused mode `{mode}`: {why}"),
        Pick::Option { id, value } => format!("the agent refused `{value}` for `{id}`: {why}"),
    };
    fail(d, said, chat, now, fx);
}

/// Send the visit's next pick and hold the prompt, or fail the run on a
/// setting not offered, or, with nothing left to pick, record what the
/// visit runs with and give the prompt back.
fn plan(
    d: &mut RunDrive,
    mut picking: Picking,
    chat: &Chat,
    now: Now,
    fx: &mut Vec<Effect>,
) -> Option<String> {
    let (mut want, named) = wanted(d);
    // Never past the session's ceiling: a board's policy holds a step that
    // names more, and the visit records the level it really runs at.
    want.permissions = want.permissions.map(|level| level.capped(chat.cap()));
    // Whatever was sent before has been answered.
    picking.sent = None;
    // A pick put in before this one (the run's mode, not yet answered or
    // not yet in the session, or one restored on reconnecting) is answered
    // first, so what is planned against holds.
    if chat.picks_waiting() || d.here.mode_out.is_some() {
        d.here.picking = Some(picking);
        return None;
    }
    let mut in_force = chat.in_force();
    // An agent looser than its session's level is not held at it: the level
    // is picked again. A raw mode of the run's own is meant to differ.
    if want.mode.is_none() && want.permissions.is_some() && chat.looser().is_some() {
        in_force.permissions = None;
    }
    let mut next_pick = next(&want, &named, &chat.offer(), &in_force, &picking.picked);
    // A level is the chat's to put in force, falling back where the agent
    // lacks its mode, and never refused: the rest is planned past it. What
    // it sends the agent is answered before the prompt goes, so no turn runs
    // in the mode it leaves.
    let mut level_sent = false;
    while let Next::Pick(pick @ Pick::Level { permissions, plan }) = next_pick {
        level_sent |= chat.level_sends(permissions, plan);
        d.picks.push(pick.clone());
        fx.push(Effect::SessionChanged);
        picking.picked.push(pick.group().to_string());
        (in_force.permissions, in_force.plan) = (Some(permissions), Some(plan));
        next_pick = next(&want, &named, &chat.offer(), &in_force, &picking.picked);
    }
    if level_sent && matches!(next_pick, Next::Done) {
        d.here.picking = Some(picking);
        return None;
    }
    // The level was picked and answered, and the agent stayed looser: nobody
    // may be there to see what it does, so no prompt goes. A raw mode of the
    // run's own is meant to differ.
    let stays = want
        .permissions
        .filter(|_| want.mode.is_none() && !level_sent)
        .and_then(|level| Some((level, chat.looser_than(level)?)));
    if let Some((level, at)) = stays {
        let (level, at) = (level.label(), at.label());
        let why = format!("the agent did not take permissions {level}: it is still at {at}");
        fail(d, why, chat, now, fx);
        return None;
    }
    match next_pick {
        // Made on the session through the link once this call returns; the
        // agent answers it before the next is planned.
        Next::Pick(Pick::Mode(mode)) if !chat.takes_raw_modes() => {
            fail(d, raw_mode_refused(&mode, chat), chat, now, fx);
            None
        }
        Next::Pick(pick) => {
            d.picks.push(pick.clone());
            fx.push(Effect::SessionChanged);
            picking.picked.push(pick.group().to_string());
            picking.sent = Some(pick);
            d.here.picking = Some(picking);
            None
        }
        Next::Refused(why) => {
            fail(d, why, chat, now, fx);
            None
        }
        Next::Done => {
            let mut held = chat.held();
            (held.permissions, held.plan) = (in_force.permissions, in_force.plan);
            let said = said(&want, &held);
            d.run.ran_with(held);
            d.here.settled = open_visit(d);
            if !picking.picked.is_empty() {
                d.asked.push(Asked::Note(said));
            }
            Some(picking.text)
        }
    }
}

/// What the visit runs with, as its note says it: what the session holds
/// of each setting the visit wanted.
fn said(want: &Settings, held: &Settings) -> String {
    let ran = Settings {
        mode: want.mode.as_ref().and(held.mode.clone()),
        permissions: want.permissions.and(held.permissions),
        plan: want.plan.and(held.plan),
        options: want
            .options
            .keys()
            .filter_map(|id| Some((id.clone(), held.options.get(id)?.clone())))
            .collect(),
    };
    format!("Settings: {}", ran.said())
}
