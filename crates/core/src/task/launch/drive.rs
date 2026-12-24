//! The launcher's *Run*: what a press waits on, what of it can be called
//! off, and when the run it describes starts. What is written in the launcher
//! is the front end's, which describes it here as it stands; the app's shell
//! carries it out (`shell/workflows.rs`).

use super::{IssueRef, Launch, Worktree};
use crate::base::{Kept, Point, Press, Refusal, StartFrom, Stop};
use std::path::PathBuf;

/// The launcher of one window: how its last press went, and what its new
/// branch was picked to start from.
#[derive(Debug, Default)]
pub struct LaunchDrive {
    /// The project it runs on.
    root: PathBuf,
    /// Why the last press started nothing.
    error: Option<String>,
    /// What the person picked to start from; none for what the project says.
    from: Option<StartFrom>,
    /// The last copy of the branch that could not be fetched, to start from
    /// when the person says so.
    kept: Option<Kept>,
    press: Press,
}

/// What the front end carries out.
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// Settle where a new branch of `root` starts, asked to start `from`;
    /// answered by [`LaunchDrive::settled`] with `stop`. A late answer is
    /// dropped.
    Settle {
        root: PathBuf,
        from: StartFrom,
        stop: Stop,
    },
    /// Cut the worktree of `launch`, of `root`, at `start`; answered by
    /// [`LaunchDrive::cut`], whatever became of the launcher.
    Cut {
        root: PathBuf,
        launch: Box<Launch>,
        start: Point,
    },
    /// Put the launcher away.
    Close,
    /// Record `cut`, made for `issue`, in the project of `root`.
    Keep {
        root: PathBuf,
        cut: Worktree,
        issue: Option<IssueRef>,
    },
    /// Start the run `launch` describes.
    Start(Box<Launch>),
    /// Say the worktree could not be made, for `why`.
    NotCut(String),
}

impl LaunchDrive {
    /// The launcher is put up for the project at `root`.
    pub fn open(&mut self, root: PathBuf) {
        *self = Self {
            root,
            ..Self::default()
        };
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn from(&self) -> Option<&StartFrom> {
        self.from.as_ref()
    }

    pub fn kept(&self) -> Option<&Kept> {
        self.kept.as_ref()
    }

    pub fn press(&self) -> &Press {
        &self.press
    }

    /// Another workflow is picked, or may be: none is while one starts. What
    /// the last was refused is not said of it.
    pub fn picks_workflow(&mut self) -> bool {
        let takes = !self.press.under_way();
        if takes {
            self.answered();
        }
        takes
    }

    /// Start the new branch `from` there, for this run alone. What is fetched
    /// for a start is what it was asked for, so none is taken meanwhile.
    pub fn pick_base(&mut self, from: StartFrom) {
        if !self.press.under_way() {
            self.from = Some(from);
            self.answered();
        }
    }

    /// Start from the last copy a failed fetch offered; whether there is one.
    pub fn take_kept(&mut self) -> bool {
        let kept = self.kept.take();
        let taken = kept.is_some();
        if let Some(kept) = kept {
            self.pick_base(StartFrom::Kept(kept));
        }
        taken
    }

    fn answered(&mut self) {
        self.error = None;
        self.kept = None;
    }

    /// *Run* is pressed on the run `described`, or on one that cannot go;
    /// `rule` is what its project says a branch starts from.
    pub fn commit(&mut self, described: Result<Launch, String>, rule: StartFrom) -> Vec<Effect> {
        let launch = match described {
            Ok(launch) => launch,
            Err(why) => {
                self.error = Some(why);
                return Vec::new();
            }
        };
        if self.press.under_way() {
            return Vec::new();
        }
        if !launch.cuts() {
            return vec![Effect::Close, Effect::Start(Box::new(launch))];
        }
        self.answered();
        vec![Effect::Settle {
            root: self.root.clone(),
            from: self.from.clone().unwrap_or(rule),
            stop: self.press.settle(),
        }]
    }

    /// Where the branch starts came to `settled`. What was written while it
    /// was fetched is what runs: the run is `described` again.
    pub fn settled(
        &mut self,
        stop: &Stop,
        settled: Result<Point, Refusal>,
        described: Result<Launch, String>,
    ) -> Vec<Effect> {
        let settled = match settled {
            Ok(start) => match described {
                Ok(launch) => Ok((launch, start)),
                Err(why) => Err((why, None)),
            },
            Err(refusal) => {
                let why = refusal.to_string();
                Err(match refusal {
                    Refusal::NotFetched { kept, .. } => (why, kept),
                    Refusal::NoBase | Refusal::CalledOff | Refusal::Other(_) => (why, None),
                })
            }
        };
        match self.press.settled(stop, settled) {
            None => Vec::new(),
            Some(Ok((launch, start))) => {
                self.answered();
                vec![Effect::Cut {
                    root: self.root.clone(),
                    launch: Box::new(launch),
                    start,
                }]
            }
            Some(Err((why, kept))) => {
                self.error = Some(why);
                self.kept = kept.map(|kept| *kept);
                Vec::new()
            }
        }
    }

    /// The worktree of `launch`, of `root`, was cut, or why not: the launcher
    /// then stays up with what was written in it.
    pub fn cut(
        &mut self,
        root: PathBuf,
        launch: Launch,
        cut: Result<Worktree, String>,
    ) -> Vec<Effect> {
        self.press.over();
        match cut {
            Ok(cut) => vec![
                Effect::Close,
                Effect::Keep {
                    root,
                    cut: cut.clone(),
                    issue: launch.issue().cloned(),
                },
                Effect::Start(Box::new(launch.on_worktree(cut))),
            ],
            Err(why) => vec![Effect::NotCut(why)],
        }
    }

    /// Put the launcher away. While its branch is fetched that is called off
    /// and the launcher stays, as it was written; while its worktree is made
    /// nothing is: that cannot be called back, and a run with nowhere to
    /// report would be a folder made for nothing.
    pub fn cancel(&mut self) -> Vec<Effect> {
        match self.press.call_off() || self.press.making() {
            true => Vec::new(),
            false => vec![Effect::Close],
        }
    }
}

#[cfg(test)]
mod tests;
