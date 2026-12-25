//! What happens next for one view of a checkout's changes: when they are
//! read, which answer still counts, and what is said when a read fails.
//!
//! **A read is made as the view is drawn.** Being drawn is what says somebody
//! is looking, so nothing is read for a view that is not: the front end says
//! each time it draws ([`ChangesDrive::drawn`]), and the clock ringing only
//! asks it to draw.
//!
//! **One clock, slower than the reading.** The next read comes a while after
//! the last one *ended*, longer with the window not in front, and never
//! sooner than several times what that one took, so a slow repository is not
//! read without pause. A turn ending, a press and a view coming to show read
//! at once.
//!
//! **One read at a time for one question.** Another folder or comparison is
//! another question: the answer to the one before is dropped.
//!
//! The drive reads no clock: how long a read took is told it.

use super::{Ask, Comparison, Listing, Miss, Reading, Refusal, Text};
use crate::base::StartFrom;
use crate::git::start::Began;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// How long after a read ended the next one starts, the window in front.
const PAUSE: Duration = Duration::from_secs(2);
/// The same while another window is in front.
const PAUSE_BEHIND: Duration = Duration::from_secs(10);
/// How many times as long as a read took the pause after it is at least.
const PAUSE_SHARE: u32 = 10;
/// How many reads in a row fail before it is said: a file taken away while
/// git looks fails one, and the next is well.
const FAILURES_SAID: usize = 3;
/// How long a read takes at least for its failure to be said at once: that
/// is no file taken away, and the pause after it is long.
const SLOW: Duration = Duration::from_secs(5);

/// What the front end carries out.
#[derive(Debug)]
pub enum Effect {
    /// Read ([`super::read_blocking`]) off the UI loop, and report
    /// [`Input::Read`] with `token`. A late answer is **dropped** by its
    /// token: another question superseded it, and it left nothing behind.
    Read { token: u64, ask: Box<Ask> },
    /// Report [`Input::Elapsed`] with `token` after `after`. A late one is
    /// **dropped** by its token: a read was made meanwhile.
    Arm { token: u64, after: Duration },
    /// What is shown changed: draw it.
    Redraw,
}

/// What the front end reports back.
#[derive(Debug)]
pub enum Input {
    /// What read `token` found, and how long it took.
    Read {
        token: u64,
        found: Result<Reading, Miss>,
        took: Duration,
    },
    /// The pause `token` is over.
    Elapsed { token: u64 },
}

/// Where the reading stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// None is on its way; the clock may be running.
    Rest,
    /// One is, keeping nothing of what was found before when `afresh`.
    Reading { afresh: bool },
}

/// One view's drive. See the module header.
#[derive(Debug)]
pub struct ChangesDrive {
    root: Option<PathBuf>,
    /// Where the project's new work starts, as last told.
    base: StartFrom,
    /// When the session on screen began, as last told.
    session: Option<Began>,
    comparison: Comparison,
    listing: Option<Arc<Listing>>,
    /// The default branch of `origin`, as the last listing knew it: kept
    /// over a change of comparison or of base, neither of which moves it.
    default: Option<String>,
    refused: Option<Refusal>,
    /// The lines held of each open file.
    texts: HashMap<PathBuf, Text>,
    /// The files whose lines are shown, those on screen first.
    open: Vec<PathBuf>,
    /// Whether the window is in front.
    front: bool,
    /// A read is to be made the next time the view is drawn.
    due: bool,
    stage: Stage,
    /// The newest read's, or the pause's after it.
    token: u64,
    /// The next read keeps nothing of what was found before.
    afresh: bool,
    /// How many reads in a row failed, and why the last did.
    failures: usize,
    failed: Option<String>,
}

impl Default for ChangesDrive {
    fn default() -> Self {
        Self {
            root: None,
            base: StartFrom::Default,
            session: None,
            comparison: Comparison::default(),
            listing: None,
            default: None,
            refused: None,
            texts: HashMap::new(),
            open: Vec::new(),
            front: true,
            due: false,
            stage: Stage::Rest,
            token: 0,
            afresh: false,
            failures: 0,
            failed: None,
        }
    }
}

impl ChangesDrive {
    /// The folder whose checkout is looked at.
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn comparison(&self) -> Comparison {
        self.comparison
    }

    /// The files found; none until a read lands.
    pub fn listing(&self) -> Option<&Arc<Listing>> {
        self.listing.as_ref()
    }

    /// Why there is nothing to compare.
    pub fn refused(&self) -> Option<&Refusal> {
        self.refused.as_ref()
    }

    /// The lines held of the open file `path`; none until they are read.
    pub fn text(&self, path: &Path) -> Option<&Text> {
        self.texts.get(path)
    }

    /// The base branch's name, where one is known.
    pub fn base(&self) -> Option<String> {
        match &self.base {
            StartFrom::Branch(base) => Some(base.to_string()),
            StartFrom::Default | StartFrom::Current | StartFrom::Kept(_) => self.default.clone(),
        }
    }

    /// Whether what the person asked to be read again is on its way.
    pub fn refreshing(&self) -> bool {
        match self.stage {
            Stage::Reading { afresh } => afresh,
            Stage::Rest => self.afresh && self.due,
        }
    }

    /// Why the reads fail, once enough of them did for it to be worth
    /// saying, or at once where there is nothing else to show.
    pub fn failed(&self) -> Option<&str> {
        let said = self.failures >= FAILURES_SAID
            || (self.failures > 0 && (self.afresh || self.listing.is_none()));
        self.failed.as_deref().filter(|_| said)
    }

    /// Whether the first answer is still on its way.
    pub fn waiting(&self) -> bool {
        self.root.is_some()
            && self.listing.is_none()
            && self.refused.is_none()
            && self.failed().is_none()
    }

    /// Look at the checkout `root` is in.
    pub fn set_root(&mut self, root: &Path) {
        if self.root.as_deref() != Some(root) {
            self.root = Some(root.to_path_buf());
            self.default = None;
            self.ask_anew();
        }
    }

    /// `root` has left the workspace.
    pub fn forget_root(&mut self, root: &Path) {
        if self.root.as_deref() == Some(root) {
            self.root = None;
            self.default = None;
            self.ask_anew();
        }
    }

    /// Compare from `comparison`.
    pub fn compare(&mut self, comparison: Comparison) {
        if self.comparison != comparison {
            self.comparison = comparison;
            self.ask_anew();
        }
    }

    /// Something may have changed the files (a turn ended, the window came
    /// forward, the view came to show): read them the next time it is drawn.
    pub fn look_again(&mut self) {
        self.due = true;
    }

    /// Read everything again, whatever is held, as the person asked. One
    /// asked for already is on its way.
    pub fn refresh(&mut self) {
        if self.refreshing() {
            return;
        }
        self.due = true;
        self.afresh = true;
    }

    /// Another question: what was found was about the one before, and so is
    /// an answer on its way.
    fn ask_anew(&mut self) {
        self.listing = None;
        self.refused = None;
        self.texts.clear();
        self.open.clear();
        self.failures = 0;
        self.failed = None;
        self.afresh = false;
        self.stage = Stage::Rest;
        self.token += 1;
        self.due = true;
    }

    /// The view is drawn: `front` says whether its window is in front,
    /// `base` where the project's new work starts, `session` when the session
    /// on screen began, `open` the files whose lines it shows, those on
    /// screen first. A read is made if one is due.
    #[must_use = "its effects are to be carried"]
    pub fn drawn(
        &mut self,
        front: bool,
        base: StartFrom,
        session: Option<Began>,
        open: Vec<PathBuf>,
    ) -> Vec<Effect> {
        self.front = front;
        let moved = match self.comparison {
            Comparison::Uncommitted => false,
            Comparison::Base => self.base != base,
            Comparison::Session => self.session != session,
        };
        (self.base, self.session) = (base, session);
        if moved {
            self.ask_anew();
        }
        // One just opened is read now rather than at the clock.
        self.due |= open.iter().any(|path| !self.open.contains(path));
        self.texts.retain(|path, _| open.contains(path));
        self.open = open;
        let Some(root) = self.root.clone().filter(|_| self.due) else {
            return Vec::new();
        };
        match self.stage {
            Stage::Reading { .. } => return Vec::new(),
            Stage::Rest => {}
        }
        self.due = false;
        self.stage = Stage::Reading {
            afresh: self.afresh,
        };
        self.token += 1;
        let held = |path: &PathBuf| {
            let text = self.texts.get(path).filter(|_| !self.afresh)?;
            text.settled.then(|| text.version.clone())
        };
        let ask = Ask {
            root,
            comparison: self.comparison,
            base: self.base.clone(),
            session: self.session.clone(),
            before: self.listing.clone().filter(|_| !self.afresh),
            open: self
                .open
                .iter()
                .map(|path| (path.clone(), held(path)))
                .collect(),
        };
        vec![Effect::Read {
            token: self.token,
            ask: Box::new(ask),
        }]
    }

    /// What the world reports back.
    #[must_use = "its effects are to be carried"]
    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Read { token, found, took } => {
                if token != self.token {
                    return Vec::new();
                }
                let afresh = match self.stage {
                    Stage::Reading { afresh } => afresh,
                    Stage::Rest => false,
                };
                self.stage = Stage::Rest;
                let mut effects = Vec::new();
                if self.landed(found, afresh, took) || self.due {
                    effects.push(Effect::Redraw);
                }
                let pause = match self.front {
                    true => PAUSE,
                    false => PAUSE_BEHIND,
                };
                effects.push(Effect::Arm {
                    token,
                    after: pause.max(took * PAUSE_SHARE),
                });
                effects
            }
            Input::Elapsed { token } => {
                if token != self.token {
                    return Vec::new();
                }
                self.due = true;
                vec![Effect::Redraw]
            }
        }
    }

    /// Take what a read found, made `afresh` or not; whether anything shown
    /// changed. One asked for afresh while another was out is still to come.
    fn landed(&mut self, found: Result<Reading, Miss>, afresh: bool, took: Duration) -> bool {
        let said = (self.failed().map(str::to_string), self.refused.clone());
        let mut changed = false;
        match found {
            Ok(reading) => {
                (self.failures, self.failed, self.refused) = (0, None, None);
                self.afresh &= !afresh;
                if let Some(listing) = reading.listing {
                    changed |= self.listing.as_ref().is_none_or(|held| {
                        held.files != listing.files
                            || held.totals != listing.totals
                            || held.base != listing.base
                    });
                    self.default = listing.place.default.as_ref().map(ToString::to_string);
                    self.listing = Some(listing);
                }
                for (path, text) in reading.texts {
                    changed |= self
                        .texts
                        .get(&path)
                        .is_none_or(|held| held.rows != text.rows);
                    self.texts.insert(path, text);
                }
            }
            Err(Miss::Refused(why)) => {
                (self.failures, self.failed, self.refused) = (0, None, Some(why));
                self.afresh &= !afresh;
                self.listing = None;
                self.texts.clear();
            }
            Err(Miss::Failed(why)) => {
                self.failures += match took >= SLOW {
                    true => FAILURES_SAID,
                    false => 1,
                };
                self.failed = Some(why);
            }
        }
        changed || said != (self.failed().map(str::to_string), self.refused.clone())
    }
}

#[cfg(test)]
mod tests;
