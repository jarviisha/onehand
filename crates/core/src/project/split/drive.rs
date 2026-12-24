//! The form asking for a new branch of a project, in a worktree of its own or,
//! *New branch here…*, in one at hand: when a press is taken, what can still
//! be called off, whose a late answer is, and what follows once git is done.
//! The app's shell carries it out (`shell/drafts.rs`).

use super::{Unsettled, Wanted, WayOn};
use crate::base::{Choices, Point, Press, StartFrom, Stop};
use crate::git::branch::validate_branch;
use crate::project::in_place::Made;
use crate::project::Worktree;
use std::path::{Path, PathBuf};

/// The form as it is written, and how its last press went.
#[derive(Debug)]
pub struct Form {
    /// The project it is about, by its folder: it outlives a change in the
    /// order of the projects.
    pub root: PathBuf,
    /// That project's label, for saying what is being split.
    pub label: String,
    /// The worktree the branch is checked out in, with the one it stands on:
    /// *New branch here…*. None for a worktree of its own.
    pub here: Option<(PathBuf, String)>,
    /// The repository the project sits in, which is what git checks out: a
    /// project may be a folder inside one. None until it was read, and for a
    /// folder in none.
    pub top: Option<PathBuf>,
    /// The folder the worktree goes in; none for beside its repository.
    pub parent: Option<PathBuf>,
    /// What the person picked to start from; none for what the project says.
    pub from: Option<StartFrom>,
    /// What it may start from; none until the repository was read.
    pub bases: Option<Choices>,
    /// Why the last press made nothing, until it is being answered.
    pub error: Option<String>,
    /// The one way on past [`Form::error`], gone with it.
    pub way: Option<WayOn>,
    /// How far the last press has come.
    pub press: Press,
    /// The branch that press asked for.
    branch: String,
}

impl Form {
    /// What the branch starts from: as picked, or as the project's `rule`
    /// says.
    pub fn start_from(&self, rule: StartFrom) -> StartFrom {
        self.from.clone().unwrap_or(rule)
    }

    /// The worktree at hand it is about, if it is about one.
    fn folder(&self) -> Option<&Path> {
        self.here.as_ref().map(|(folder, _)| folder.as_path())
    }

    /// What was refused is being answered.
    fn answered(&mut self) {
        self.error = None;
        self.way = None;
    }

    fn refuse(&mut self, why: String) {
        self.press.over();
        self.error = Some(why);
    }

    /// Make its branch: a new one at `start`, or with none the one there is.
    fn make(&self, start: Option<Point>) -> Option<Effect> {
        let branch = self.branch.clone();
        match (&self.here, start) {
            (None, start) => Some(Effect::Cut {
                root: self.root.clone(),
                branch,
                parent: self.parent.clone(),
                start,
            }),
            (Some((folder, _)), Some(start)) => Some(Effect::Switch {
                folder: folder.clone(),
                branch,
                start,
            }),
            // One that stands is only ever offered for a worktree of its own.
            (Some(_), None) => None,
        }
    }
}

/// What the front end carries out.
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// Settle where `branch`, for a worktree of `root` going in `parent`,
    /// starts, asked to start `from`; answered by [`SplitDrive::settled`]
    /// with `stop`. A late answer is dropped.
    Settle {
        root: PathBuf,
        branch: String,
        parent: Option<PathBuf>,
        from: StartFrom,
        stop: Stop,
    },
    /// The same for the worktree at `folder`, once it can be taken.
    SettleHere {
        folder: PathBuf,
        branch: String,
        from: StartFrom,
        stop: Stop,
    },
    /// Cut a worktree of `root`; answered by [`SplitDrive::cut`]. It stands
    /// whatever became of the form, so a late answer is recorded.
    Cut {
        root: PathBuf,
        branch: String,
        parent: Option<PathBuf>,
        start: Option<Point>,
    },
    /// Check a new `branch` out in the worktree at `folder`, recording it as
    /// it is made; answered by [`SplitDrive::switched`], which a late answer
    /// is told all the same.
    Switch {
        folder: PathBuf,
        branch: String,
        start: Point,
    },
    /// Record `worktree` in the project of `root`, no row opened on it.
    Keep { root: PathBuf, worktree: Worktree },
    /// Record `worktree` in the project of `root`, open it ready to work in,
    /// and say so.
    Open { root: PathBuf, worktree: Worktree },
    /// Say what was made in the worktree at hand.
    Switched(Made),
}

/// The form of one window, while it is up.
#[derive(Debug, Default)]
pub struct SplitDrive {
    up: Option<Form>,
}

impl SplitDrive {
    pub fn form(&self) -> Option<&Form> {
        self.up.as_ref()
    }

    /// Put the form up for a branch of the project at `root`, called `label`:
    /// in a worktree of its own going in `parent`, or in the one of `here`.
    pub fn open(
        &mut self,
        root: PathBuf,
        label: String,
        parent: Option<PathBuf>,
        here: Option<(PathBuf, String)>,
    ) {
        self.up = Some(Form {
            root,
            label,
            here,
            top: None,
            parent,
            from: None,
            bases: None,
            error: None,
            way: None,
            press: Press::default(),
            branch: String::new(),
        });
    }

    /// The repository of `root`, or of the worktree at hand `folder`, was
    /// read: its `top` and what it offers to start from. Dropped by a form
    /// about another.
    pub fn read(
        &mut self,
        root: &Path,
        folder: Option<&Path>,
        top: Option<PathBuf>,
        bases: Choices,
    ) {
        let asked = |form: &&mut Form| form.root == root && form.folder() == folder;
        if let Some(form) = self.up.as_mut().filter(asked) {
            if let (Some((_, was)), Some(now)) = (&mut form.here, &bases.current) {
                was.clone_from(now);
            }
            form.top = top;
            form.bases = Some(bases);
        }
    }

    /// The branch's name is being written.
    pub fn typed(&mut self) {
        if let Some(form) = &mut self.up {
            form.answered();
        }
    }

    /// Put the worktree in `parent`.
    pub fn pick_parent(&mut self, parent: PathBuf) {
        if let Some(form) = self.idle() {
            form.parent = Some(parent);
            form.answered();
        }
    }

    /// Start the branch `from` there.
    pub fn pick_base(&mut self, from: StartFrom) {
        if let Some(form) = self.idle() {
            form.from = Some(from);
            form.answered();
        }
    }

    /// The form, while nothing it asked for is being done: what is under way
    /// was asked for as the form then stood.
    fn idle(&mut self) -> Option<&mut Form> {
        self.up.as_mut().filter(|form| !form.press.under_way())
    }

    /// Make `branch`, new, from what the form says, `rule` what its project
    /// does.
    pub fn commit(&mut self, branch: String, rule: StartFrom) -> Option<Effect> {
        let from = self.up.as_ref()?.start_from(rule);
        self.ask(branch, Wanted::New(from))
    }

    /// Take the way on the form offers past what `branch` was refused.
    pub fn take_way(&mut self, branch: String) -> Option<Effect> {
        let wanted = self.up.as_mut()?.way.take()?.wanted();
        // *From* says what it is made from.
        if let Wanted::New(from) = &wanted {
            self.pick_base(from.clone());
        }
        self.ask(branch, wanted)
    }

    fn ask(&mut self, branch: String, wanted: Wanted) -> Option<Effect> {
        let form = self.idle()?;
        form.answered();
        // Said at once, with nothing to wait for.
        if let Err(why) = validate_branch(&branch) {
            form.refuse(why.to_string());
            return None;
        }
        form.branch = branch.clone();
        let from = match wanted {
            Wanted::New(from) => from,
            Wanted::Standing => {
                let make = form.make(None)?;
                form.press.make();
                return Some(make);
            }
        };
        let stop = form.press.settle();
        Some(match form.folder() {
            Some(folder) => Effect::SettleHere {
                folder: folder.to_path_buf(),
                branch,
                from,
                stop,
            },
            None => Effect::Settle {
                root: form.root.clone(),
                branch,
                parent: form.parent.clone(),
                from,
                stop,
            },
        })
    }

    /// Where the branch starts came to `settled`.
    pub fn settled(&mut self, stop: &Stop, settled: Result<Point, Unsettled>) -> Option<Effect> {
        let form = self.up.as_mut()?;
        match form.press.settled(stop, settled)? {
            Ok(start) => form.make(Some(start)),
            Err(Unsettled::Refused { why, way }) => {
                form.refuse(why);
                form.way = way;
                None
            }
            Err(Unsettled::CalledOff) => None,
        }
    }

    /// Close the form, or call its fetch off, the form staying as it was
    /// written. Refused while git makes the branch: that cannot be called
    /// back, and what it made would have nowhere to be said.
    pub fn cancel(&mut self) {
        if let Some(form) = &mut self.up {
            if !form.press.call_off() && !form.press.making() {
                self.up = None;
            }
        }
    }

    /// The project at `root` left the window: a form about it goes, or it
    /// would run git on a folder that is no project here.
    pub fn forget(&mut self, root: &Path) {
        self.up.take_if(|form| form.root == root);
    }

    /// The worktree of `root` was cut, or why not. A session is started
    /// there only while the project is still `open` in the window.
    pub fn cut(
        &mut self,
        root: &Path,
        cut: Result<Worktree, String>,
        open: bool,
    ) -> Option<Effect> {
        let mine = |form: &Form| form.root == root && form.here.is_none() && form.press.making();
        let worktree = self.landed(mine, cut)?;
        let root = root.to_path_buf();
        Some(match open {
            true => Effect::Open { root, worktree },
            false => Effect::Keep { root, worktree },
        })
    }

    /// The branch was checked out in the worktree at `folder`, or why not.
    pub fn switched(&mut self, folder: &Path, made: Result<Made, String>) -> Option<Effect> {
        let mine = |form: &Form| form.folder() == Some(folder) && form.press.making();
        self.landed(mine, made).map(Effect::Switched)
    }

    /// What git `made`: the form it was asked in, while it is still up and
    /// `mine` says it is that one, closes on it, or says why there is none.
    fn landed<T>(&mut self, mine: impl Fn(&Form) -> bool, made: Result<T, String>) -> Option<T> {
        let form = self.up.as_mut().filter(|form| mine(form));
        match made {
            Ok(made) => {
                if form.is_some() {
                    self.up = None;
                }
                Some(made)
            }
            Err(why) => {
                if let Some(form) = form {
                    form.refuse(why);
                }
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
