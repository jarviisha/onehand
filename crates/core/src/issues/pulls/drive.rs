//! What happens next for the pull requests delivered work names: when each is
//! read, what a merge comes to, and what is known of each meanwhile.
//!
//! **One for the whole process**, by address: a pull request an issue's
//! result and a task both name is read once.
//!
//! **One a person opens is read at once**, a task's or an issue's
//! ([`PullsDrive::show`]): by the address its run recorded, else once by its
//! branch, which only finds the address. The last [`SHOWN_KEPT`] opened are
//! read each turn too, so what a view left open says is what every other says.
//!
//! **A turn comes round every [`TURN`]** from the end of the last, reading at
//! most [`TURN_READS`], least recently read first. One found merged is never
//! read again: a merge is not taken back. In between, a look reads only what
//! was never read, or what a person asked for again.
//!
//! **A read that fails changes no fact**: what was last read stands, with
//! when, and nothing is taken for merged or closed.
//!
//! **Kept nowhere**: a restart reads again. A merge is acted on at every
//! turn while its issue still stands on it, so a write or a sync that failed
//! is tried again.

use super::super::drive::Change;
use super::super::work::OnPull;
use super::super::{Holder, Issues, PullRef};
use super::Lookup;
use crate::connector::{Connector, PrState, PullRequest};
use crate::project::ProjectId;
use crate::task::PrAsk;
use crate::Now;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::time::Duration;

/// How long after one turn ends the next comes round.
pub(crate) const TURN: Duration = Duration::from_secs(120);

/// How many pull requests one turn reads.
pub(crate) const TURN_READS: usize = 50;

/// How many pull requests a person opened are kept read.
// ponytail: a view left open while this many others are opened reads as
// unread at the next look; tell the drive what is on screen if that bites.
pub(crate) const SHOWN_KEPT: usize = 20;

/// What an open, free issue stands on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub issue: u64,
    pub by: Holder,
    pub pull: PullRef,
    /// Its merge is to close the issue.
    pub asks: bool,
    /// Its forge closes the issue, not onehand.
    pub linked: bool,
}

/// What one project a window holds has delivered.
pub struct Project {
    pub id: ProjectId,
    pub root: PathBuf,
    /// The forge serving it: with none, nothing of it is read.
    pub forge: Option<&'static dyn Connector>,
    pub deliveries: Vec<Delivery>,
    /// The pull requests delivered by its tasks that work no issue
    /// ([`crate::task::Task::delivered_pull`]).
    pub tasks: Vec<PullRef>,
}

/// The deliveries of `issues`: of each open, free issue whose result names a
/// pull request.
pub fn deliveries(issues: &Issues) -> Vec<Delivery> {
    (issues.issues.iter())
        .filter(|issue| issue.open && issue.held.is_none())
        .filter_map(|issue| {
            let finished = issue.finished.as_ref()?;
            Some(Delivery {
                issue: issue.number,
                by: finished.by.clone(),
                pull: finished.pull.clone()?,
                asks: finished.close_on_merge,
                linked: issues.forge_closes(issue.number, issues.synced_with()),
            })
        })
        .collect()
}

/// What is known of one pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// As last read, and when, in seconds since the epoch.
    pub last: Option<(PullRequest, u64)>,
    /// Why the newest read failed, when it did.
    pub failed: Option<String>,
    /// When it was last asked for, answered or not: what turns go round by,
    /// so one that always fails keeps no other from its turn.
    pub tried: u64,
    /// A sync landed after it was found merged, so an issue it delivered that
    /// is open still is open on its forge too.
    pub synced: bool,
    /// Looked for by a branch, which has none.
    pub none: bool,
}

impl Known {
    fn state(&self) -> Option<PrState> {
        self.last.as_ref().map(|(pr, _)| pr.state)
    }
}

/// How well the pull requests tasks delivered are known: with all of it zero
/// and false, everything was read and nothing failed since.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reads {
    /// A project's issues, or a pull request, was never tried and is to be.
    pub reading: bool,
    /// Projects whose issues could not be read: what is known of them, if
    /// anything, is from before.
    pub projects: usize,
    /// Pull requests never read, the tries having failed or no forge there to
    /// ask.
    pub never: usize,
    /// Pull requests standing as last read, the reads since having failed or no
    /// forge left to ask.
    pub stale: usize,
}

/// A pull request a person opened.
struct Shown {
    /// Its address filled in once the branch found it.
    ask: PrAsk,
    /// None where the forge the task named is not set up here.
    forge: Option<&'static dyn Connector>,
    /// What came of it while there is no address to know it by.
    missed: Option<Known>,
}

impl Shown {
    fn is(&self, ask: &PrAsk) -> bool {
        self.ask.task == ask.task && self.ask.run == ask.run
    }
}

/// One read to make.
#[derive(Clone)]
pub struct Ask {
    pub url: String,
    pub root: PathBuf,
    pub forge: &'static dyn Connector,
}

/// What the front end carries out.
pub enum Effect {
    /// Read the issues of every project a window holds and what its tasks
    /// opened, and report [`Input::Gathered`]. A late answer is **recorded**:
    /// one turn runs at a time.
    Gather,
    /// Read each of these by its address, one after the other, off the UI
    /// loop, reporting [`Input::Answered`] as each lands, then
    /// [`Input::TurnRead`]. A late answer is **recorded**.
    Read(Vec<Ask>),
    /// Read what `ask` names on `forge` now, beside any turn, and report
    /// [`Input::Shown`]. A late answer is **recorded**.
    Show {
        ask: PrAsk,
        forge: &'static dyn Connector,
    },
    /// Report [`Input::Elapsed`] with `token` after `after`. A late answer is
    /// **dropped** by its token.
    Arm { token: u64, after: Duration },
    /// Write `change` into project `id`'s issues. It is judged again under
    /// the file's lock, so a late one changes nothing.
    Write { id: ProjectId, change: Change },
    /// Keep project `id`'s issues in step with their forge now, and report
    /// [`Input::Synced`]. A late answer is **recorded**.
    Sync { id: ProjectId },
    /// What is known changed: draw it again wherever it shows.
    Changed,
}

/// What the front end reports back.
pub enum Input {
    /// What was read, and the projects held whose issues could not be: what
    /// is known of those stands.
    Gathered {
        read: Vec<Project>,
        unread: Vec<(ProjectId, PathBuf)>,
    },
    Answered {
        url: String,
        read: Result<Option<PullRequest>, String>,
        now: Now,
    },
    /// What [`Effect::Show`] read.
    Shown {
        ask: PrAsk,
        read: Result<Option<PullRequest>, String>,
        now: Now,
    },
    /// Every read of the turn was answered.
    TurnRead,
    /// The sync of project `id` landed, or failed.
    Synced {
        id: ProjectId,
        landed: bool,
    },
    Elapsed {
        token: u64,
    },
    /// The lookup made for issue `issue` of project `id`, finished by `by`.
    LookedUp {
        id: ProjectId,
        issue: u64,
        by: Holder,
        found: Lookup,
    },
}

/// The pull requests' drive. See the module header.
#[derive(Default)]
pub struct PullsDrive {
    known: HashMap<String, Known>,
    projects: Vec<Project>,
    /// What a person opened, the newest last.
    shown: Vec<Shown>,
    /// Where the projects are whose issues the newest look could not read.
    unread: Vec<PathBuf>,
    /// Whether the turn under way reads everything, or only what was never
    /// read or is asked for.
    all: bool,
    /// A turn is under way.
    turning: bool,
    /// Something asked for a look while a turn was under way.
    again: bool,
    /// What a person asked to be read again.
    asked: BTreeSet<String>,
    armed: u64,
    /// The wait for the next turn is armed.
    waiting: bool,
    /// The pull requests being closed, by their address.
    closing: BTreeSet<String>,
    /// The syncs under way, each with the merges it was asked for.
    syncing: BTreeMap<ProjectId, Vec<String>>,
    /// What a lookup left for a person, by the issue and the result it was
    /// made for.
    looked: HashMap<(ProjectId, u64), (Holder, Lookup)>,
}

impl PullsDrive {
    /// What is known of the pull request at `url`.
    pub fn known(&self, url: &str) -> Option<&Known> {
        self.known.get(url)
    }

    /// What is known of the pull request `ask` names, by the address its run
    /// recorded or its branch found.
    pub fn known_of(&self, ask: &PrAsk) -> Option<&Known> {
        let shown = self.shown.iter().find(|shown| shown.is(ask));
        let found = shown.and_then(|shown| shown.ask.url.as_ref());
        (ask.url.as_ref().or(found))
            .and_then(|url| self.known(url))
            .or_else(|| shown?.missed.as_ref())
    }

    /// Whether the pull request at `url` was read, and is open.
    pub fn open(&self, url: &str) -> bool {
        self.known(url).and_then(Known::state) == Some(PrState::Open)
    }

    /// The pull request `task` delivered, while it is open and waits for a
    /// review: its own, or for a task on an issue the one that issue, open
    /// and free, stands on by that task, which a later run or a person's link
    /// may have named. A task whose last run did not end done asks for more
    /// than a review.
    pub fn to_review(&self, task: &crate::task::Task) -> Option<PullRef> {
        let done = task.outcome() == Some(crate::workflow::Outcome::Done);
        let pull = match task.issue().filter(|_| done && !task.dismissed) {
            Some(issue) => (self.projects.iter().filter(|p| p.id == issue.project))
                .flat_map(|p| &p.deliveries)
                .find(|d| {
                    let by = matches!(&d.by, Holder::Task { task: by, .. } if by == task.id());
                    d.issue == issue.number && by
                })
                .map(|d| d.pull.clone()),
            None => task.delivered_pull(),
        };
        pull.filter(|pull| self.open(&pull.url))
    }

    /// How well what the tasks of the projects at `roots` delivered is known,
    /// `delivered` being what those on no issue have by now, each with its
    /// project's folder: one delivered since the last look is still to read.
    pub fn reads(&self, roots: &[PathBuf], delivered: &[(PathBuf, PullRef)]) -> Reads {
        let by_task = |d: &&Delivery| matches!(d.by, Holder::Task { .. });
        let pulls: BTreeMap<&str, &Project> = (self.projects.iter())
            .filter(|project| roots.contains(&project.root))
            .flat_map(|project| {
                let on_issues = project.deliveries.iter().filter(by_task);
                let on_none = delivered.iter().filter(|(root, _)| *root == project.root);
                (on_issues.map(|d| &d.pull))
                    .chain(on_none.map(|(_, pull)| pull))
                    .map(move |pull| (pull.url.as_str(), project))
            })
            .collect();
        let mut reads = Reads::default();
        for (url, project) in pulls {
            // With no forge to ask, or its project not looked at, nothing is
            // on its way.
            let asks = project.forge.is_some();
            match self.known(url) {
                None if self.unread.contains(&project.root) => {}
                None if asks => reads.reading = true,
                None => reads.never += 1,
                Some(known) if known.last.is_none() => reads.never += 1,
                Some(known) if known.state() == Some(PrState::Merged) => {}
                Some(known) if known.failed.is_some() || !asks => reads.stale += 1,
                Some(_) => {}
            }
        }
        let gathered = |root: &PathBuf| {
            self.unread.contains(root) || self.projects.iter().any(|p| p.root == *root)
        };
        reads.reading |= !roots.iter().all(gathered);
        reads.projects = roots.iter().filter(|r| self.unread.contains(r)).count();
        reads
    }

    /// What the lookup for issue `issue` of project `id`, finished by `by`,
    /// left for a person.
    pub fn looked(&self, id: &ProjectId, issue: u64, by: &Holder) -> Option<&Lookup> {
        let (of, found) = self.looked.get(&(id.clone(), issue))?;
        (of == by).then_some(found)
    }

    /// What is known around what each open issue of `issues`, project `id`'s,
    /// stands on.
    pub fn on(&self, id: &ProjectId, issues: &Issues) -> Vec<(u64, OnPull)> {
        let forge = (self.projects.iter().find(|p| p.id == *id))
            .and_then(|p| Some(p.forge?.name().to_string()));
        (issues.issues.iter())
            .filter(|issue| issue.open)
            .filter_map(|issue| {
                let finished = issue.finished.as_ref()?;
                let known = (finished.pull.as_ref()).and_then(|pull| self.known(&pull.url));
                Some((
                    issue.number,
                    OnPull {
                        known: known.cloned(),
                        looked: self.looked(id, issue.number, &finished.by).cloned(),
                        forge: forge.clone(),
                        linked: issues.forge_closes(issue.number, issues.synced_with()),
                    },
                ))
            })
            .collect()
    }

    /// Look now at what was delivered since the last turn.
    #[must_use = "its effects are to be carried"]
    pub fn look(&mut self) -> Vec<Effect> {
        if self.turning {
            self.again = true;
            return Vec::new();
        }
        self.turning = true;
        vec![Effect::Gather]
    }

    /// Read the pull request at `url` again, asked for by a person or by an
    /// issue being opened on it.
    #[must_use = "its effects are to be carried"]
    pub fn refresh(&mut self, url: &str) -> Vec<Effect> {
        self.asked.insert(url.to_string());
        self.look()
    }

    /// A person has the pull request at `url` closed: false when that is under
    /// way already.
    pub fn close(&mut self, url: &str) -> bool {
        self.closing.insert(url.to_string())
    }

    /// Whether the pull request at `url` is being closed.
    pub fn closing(&self, url: &str) -> bool {
        self.closing.contains(url)
    }

    /// The close of the pull request at `url` is over, whatever came of it:
    /// what it is now is read.
    #[must_use = "its effects are to be carried"]
    pub fn close_over(&mut self, url: &str) -> Vec<Effect> {
        self.closing.remove(url);
        self.refresh(url)
    }

    /// A person opened a task or an issue on the pull request `ask` names, or
    /// asked for it again: read it now, `forge` being the one the task named
    /// when it is set up here.
    #[must_use = "its effects are to be carried"]
    pub fn show(&mut self, mut ask: PrAsk, forge: Option<&'static dyn Connector>) -> Vec<Effect> {
        let before = self.shown.iter().position(|shown| shown.is(&ask));
        let before = before.map(|at| self.shown.remove(at));
        ask.url = ask.url.or_else(|| before?.ask.url);
        let missed = forge.is_none().then(|| Known {
            failed: Some(format!("{} is not set up here", ask.forge)),
            ..Known::default()
        });
        self.shown.push(Shown {
            ask: ask.clone(),
            forge,
            missed,
        });
        let over = self.shown.len().saturating_sub(SHOWN_KEPT);
        self.shown.drain(..over);
        let merged = self.known_of(&ask).and_then(Known::state) == Some(PrState::Merged);
        match forge {
            Some(forge) if !merged => vec![Effect::Show { ask, forge }],
            Some(_) | None => vec![Effect::Changed],
        }
    }

    /// What the front end reports back.
    #[must_use = "its effects are to be carried"]
    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Elapsed { token } if token == self.armed => {
                self.waiting = false;
                self.all = true;
                self.look()
            }
            Input::Elapsed { .. } => Vec::new(),
            Input::Gathered { read, unread } => {
                (self.projects).retain(|project| unread.iter().any(|(id, _)| *id == project.id));
                self.projects.extend(read);
                self.unread = unread.into_iter().map(|(_, root)| root).collect();
                let shown = self.shown.iter().filter_map(|shown| shown.ask.url.as_ref());
                let named: BTreeSet<String> = (self.named().map(|(pull, _)| &pull.url))
                    .chain(shown)
                    .cloned()
                    .collect();
                self.known.retain(|url, _| named.contains(url));
                let mut fx = vec![Effect::Changed];
                fx.extend(self.merges(None));
                let asks = self.due();
                self.asked.clear();
                self.all = false;
                match asks.is_empty() {
                    true => fx.extend(self.turn_over()),
                    false => fx.push(Effect::Read(asks)),
                }
                fx
            }
            Input::Answered { url, read, now } => self.answered(url, read, now),
            Input::Shown { ask, read, now } => {
                if let Some(url) = ask.url {
                    return self.answered(url, read, now);
                }
                let Some(shown) = self.shown.iter_mut().find(|shown| shown.is(&ask)) else {
                    return Vec::new();
                };
                shown.missed = match read {
                    Ok(Some(pr)) => {
                        let url = pr.url.clone();
                        shown.ask.url = Some(url.clone());
                        shown.missed = None;
                        return self.answered(url, Ok(Some(pr)), now);
                    }
                    read => Some(Known {
                        none: read.is_ok(),
                        failed: read.err(),
                        ..Known::default()
                    }),
                };
                vec![Effect::Changed]
            }
            Input::TurnRead => self.turn_over(),
            Input::Synced { id, landed } => {
                let merged = self.syncing.remove(&id).unwrap_or_default();
                for url in merged.iter().filter(|_| landed) {
                    if let Some(known) = self.known.get_mut(url) {
                        known.synced = true;
                    }
                }
                vec![Effect::Changed]
            }
            Input::LookedUp {
                id,
                issue,
                by,
                found,
            } => match found {
                Lookup::One(pull) => vec![Effect::Write {
                    id,
                    change: Change::LinkPull {
                        number: issue,
                        by,
                        pull,
                        closes: None,
                    },
                }],
                Lookup::None => {
                    // An older lookup's word goes with it.
                    self.looked.remove(&(id, issue));
                    vec![Effect::Changed]
                }
                Lookup::Offered(_) | Lookup::Failed(_) => {
                    self.looked.insert((id, issue), (by, found));
                    vec![Effect::Changed]
                }
            },
        }
    }

    /// The forge answered for the pull request at `url`. Two reads of one may
    /// be under way, so an older answer landing last takes no merge back.
    fn answered(
        &mut self,
        url: String,
        read: Result<Option<PullRequest>, String>,
        now: Now,
    ) -> Vec<Effect> {
        let known = self.known.entry(url.clone()).or_default();
        known.tried = now.secs;
        let merged = known.state() == Some(PrState::Merged);
        match read {
            _ if merged => {}
            Ok(Some(pr)) => {
                known.last = Some((pr, now.secs));
                known.failed = None;
            }
            Ok(None) => known.failed = Some("the forge has none there".into()),
            Err(why) => known.failed = Some(why),
        }
        let mut fx = vec![Effect::Changed];
        fx.extend(self.merges(Some(&url)));
        fx
    }

    /// Every pull request delivered, with its project.
    fn named(&self) -> impl Iterator<Item = (&PullRef, &Project)> {
        self.projects.iter().flat_map(|project| {
            (project.deliveries.iter().map(|d| &d.pull))
                .chain(&project.tasks)
                .map(move |pull| (pull, project))
        })
    }

    /// What this turn reads: what a person asked for, then the least recently
    /// tried, one never tried first. One only shown was read as it was opened,
    /// so it waits for a turn that reads everything, or to be asked for.
    fn due(&self) -> Vec<Ask> {
        let delivered = (self.named())
            .map(|(pull, project)| (&pull.url, project.root.as_path(), project.forge));
        let shown = (self.shown.iter())
            .filter_map(|s| Some((s.ask.url.as_ref()?, s.ask.repo.as_path(), s.forge)))
            .filter(|(url, _, _)| self.all || self.asked.contains(*url));
        let mut due: BTreeMap<&str, (bool, u64, Ask)> = BTreeMap::new();
        for (url, root, forge) in shown.chain(delivered) {
            let Some(forge) = forge else {
                continue;
            };
            let known = self.known(url);
            let asked = self.asked.contains(url);
            let merged = known.and_then(Known::state) == Some(PrState::Merged);
            if merged || !(self.all || asked || known.is_none()) {
                continue;
            }
            let read = known.map_or(0, |k| k.tried);
            let ask = Ask {
                url: url.clone(),
                root: root.to_path_buf(),
                forge,
            };
            due.insert(url, (!asked, read, ask));
        }
        let mut due: Vec<_> = due.into_values().collect();
        due.sort_by_key(|(unasked, read, _)| (*unasked, *read));
        (due.into_iter().map(|(_, _, ask)| ask))
            .take(TURN_READS)
            .collect()
    }

    /// What the merges found come to, of `only` or of all: a local issue that
    /// asked for it closed, a linked one's file synced until one lands,
    /// and once a turn while it is open still.
    fn merges(&mut self, only: Option<&str>) -> Vec<Effect> {
        let mut fx = Vec::new();
        let mut syncs: BTreeMap<ProjectId, Vec<String>> = BTreeMap::new();
        for project in &self.projects {
            for of in &project.deliveries {
                let url = &of.pull.url;
                let known = (self.known.get(url))
                    .filter(|k| k.state() == Some(PrState::Merged))
                    .filter(|_| only.is_none_or(|only| only == url));
                let Some(known) = known else {
                    continue;
                };
                if of.linked {
                    // Open there still at the sync after, it may close since:
                    // each turn asks once more.
                    let turn = only.is_none() && self.all;
                    if (!known.synced || turn) && !self.syncing.contains_key(&project.id) {
                        let merged = syncs.entry(project.id.clone()).or_default();
                        merged.push(url.clone());
                    }
                } else if of.asks {
                    fx.push(Effect::Write {
                        id: project.id.clone(),
                        change: Change::Merged {
                            number: of.issue,
                            by: of.by.clone(),
                            pull: of.pull.clone(),
                        },
                    });
                }
            }
        }
        for (id, merged) in syncs {
            self.syncing.insert(id.clone(), merged);
            fx.push(Effect::Sync { id });
        }
        fx
    }

    /// The turn is over: another at once if something asked meanwhile, else
    /// when the next comes round.
    fn turn_over(&mut self) -> Vec<Effect> {
        self.turning = false;
        if std::mem::take(&mut self.again) {
            return self.look();
        }
        // A look in between leaves the wait as it is, however many there are.
        if std::mem::replace(&mut self.waiting, true) {
            return Vec::new();
        }
        self.armed += 1;
        vec![Effect::Arm {
            token: self.armed,
            after: TURN,
        }]
    }
}

#[cfg(test)]
mod tests;
