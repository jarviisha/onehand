//! What happens next as a person pulls: whether the checkout is free is asked,
//! then `origin`, then the branch is moved, and how it went is said, as there
//! is no form to say it on.
//!
//! **Stopped by a second press, silently**, until the branch is being moved,
//! which runs to its end. One stopped is over at once: whatever of it still
//! answers is dropped.

use super::Coming;
use crate::base::Stop;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// What the front end carries out, each off the UI loop, for the pull `stop`
/// is of. A late answer to any is **dropped** by it: that pull was stopped.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Find whether the checkout could be taken now ([`super::ready_blocking`],
    /// nobody at work there), and report [`Input::Free`].
    Look {
        folder: PathBuf,
        stop: Stop,
    },
    /// Ask `origin` ([`super::ask_blocking`]) until `stop`, and report
    /// [`Input::Asked`].
    Ask {
        folder: PathBuf,
        stop: Stop,
    },
    /// Move the branch ([`super::take_blocking`]) with the checkout held, and
    /// report [`Input::Taken`].
    Take {
        folder: PathBuf,
        stop: Stop,
        coming: Coming,
    },
    /// Report [`Input::Slow`] once it has gone on long enough to be said.
    Wait {
        folder: PathBuf,
        stop: Stop,
    },
    Say(Say),
}

/// What is said to the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Say {
    /// It is still going on.
    Going(&'static str),
    Done(String),
    /// Pulling failed, and why.
    Failed(String),
}

/// What the front end reports back, for the pull `stop` is of.
#[derive(Debug)]
pub enum Input {
    Free(Result<(), String>),
    Asked(Result<Option<Coming>, String>),
    Taken(Result<(), String>),
    Slow,
}

/// How far a pull has come.
#[derive(Debug)]
enum Stage {
    Looking,
    Asking,
    Moving(Coming),
}

/// Every pull under way, by the folder it is in.
#[derive(Debug, Default)]
pub struct PullDrive(HashMap<PathBuf, (Stop, Stage)>);

impl PullDrive {
    /// Whether a press in `folder` stops one rather than begins it.
    pub fn stoppable(&self, folder: &Path) -> bool {
        match self.0.get(folder) {
            Some((_, Stage::Looking | Stage::Asking)) => true,
            Some((_, Stage::Moving(_))) | None => false,
        }
    }

    /// Whether one is under way in `folder`.
    pub fn under_way(&self, folder: &Path) -> bool {
        self.0.contains_key(folder)
    }

    /// The person pressed *Pull*, or what it reads meanwhile.
    #[must_use = "its effects are to be carried"]
    pub fn press(&mut self, folder: &Path) -> Vec<Effect> {
        if self.stoppable(folder) {
            if let Some((stop, _)) = self.0.remove(folder) {
                stop.store(true, Ordering::SeqCst);
            }
            return Vec::new();
        }
        if self.under_way(folder) {
            return vec![Effect::Say(Say::Going(
                "The commits are being put in place",
            ))];
        }
        let (stop, at) = (Stop::default(), folder.to_path_buf());
        self.0.insert(at.clone(), (stop.clone(), Stage::Looking));
        vec![
            Effect::Look {
                folder: at.clone(),
                stop: stop.clone(),
            },
            Effect::Wait { folder: at, stop },
        ]
    }

    /// What the world reports back of the pull `stop` is of, in `folder`.
    #[must_use = "its effects are to be carried"]
    pub fn handle(&mut self, folder: &Path, stop: &Stop, input: Input) -> Vec<Effect> {
        let Some((_, stage)) = self.0.get_mut(folder).filter(|(of, _)| of == stop) else {
            return Vec::new();
        };
        let (at, stop) = (folder.to_path_buf(), stop.clone());
        let said = match (input, &*stage) {
            (Input::Slow, _) => return vec![Effect::Say(Say::Going("Pulling from origin"))],
            (Input::Free(Ok(())), Stage::Looking) => {
                *stage = Stage::Asking;
                return vec![Effect::Ask { folder: at, stop }];
            }
            (Input::Asked(Ok(Some(coming))), Stage::Asking) => {
                *stage = Stage::Moving(coming.clone());
                return vec![Effect::Take {
                    folder: at,
                    stop,
                    coming,
                }];
            }
            (Input::Asked(Ok(None)), Stage::Asking) => {
                Say::Done("Already up to date with origin".to_string())
            }
            (Input::Taken(Ok(())), Stage::Moving(coming)) => Say::Done(coming.said()),
            (Input::Free(Err(why)), Stage::Looking)
            | (Input::Asked(Err(why)), Stage::Asking)
            | (Input::Taken(Err(why)), Stage::Moving(_)) => Say::Failed(why),
            (Input::Free(_) | Input::Asked(_) | Input::Taken(_), _) => return Vec::new(),
        };
        self.0.remove(folder);
        vec![Effect::Say(said)]
    }
}

#[cfg(test)]
mod tests;
