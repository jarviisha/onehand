//! Where new work starts: the branch a new one is cut from, and the commit
//! that branch stands at once it was fetched.
//!
//! **The base is chosen, never assumed**: what a person picked for this work,
//! else the project's own base branch, else the default branch of `origin`.
//! With none of them there is nowhere to start, and that is said; the
//! checkout's own `HEAD`, which may stand on anybody's work, is a pick like
//! any other and never what is left when the rest has failed.
//!
//! **What was fetched is what is cut.** The answer is a commit, so nothing
//! that moves the branch meanwhile moves the work, and a fetch that failed
//! offers the last copy as the commit it was when it was offered.

use crate::connector::Connector;
use crate::git::{branch, remote};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Said where new work has no base branch to start from.
pub const NO_BASE: &str = "No base branch: choose one in Settings ▸ Projects";

/// The remote a pull request goes to, and whose default branch is the base
/// nobody chose.
pub(crate) const ORIGIN: &str = "origin";

/// A branch new work starts from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Base {
    /// The remote it is a branch of; none for a branch of the repository's
    /// own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    pub branch: String,
}

impl Base {
    pub(crate) fn origin(branch: String) -> Self {
        Self {
            remote: Some(ORIGIN.to_string()),
            branch,
        }
    }
}

impl std::fmt::Display for Base {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.remote {
            Some(remote) => write!(f, "{remote}/{}", self.branch),
            None => f.write_str(&self.branch),
        }
    }
}

/// What new work is asked to start from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum StartFrom {
    /// The default branch of `origin`, which nobody had to choose.
    #[default]
    Default,
    /// This branch: a person's pick, or the project's own base.
    Branch(Base),
    /// What the checkout stands on, as a person picked.
    Current,
    /// The copy a failed fetch offered, as a person picked.
    Kept(Kept),
}

/// The last copy of a base there is here, offered when it cannot be fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    point: Point,
    /// The commit as a person reads it: its short name and its age.
    pub said: String,
}

impl Kept {
    #[cfg(test)]
    pub(crate) fn of(point: Point, said: &str) -> Self {
        let said = said.to_string();
        Self { point, said }
    }

    /// The branch it is a copy of, as a person names it.
    pub fn name(&self) -> &str {
        &self.point.name
    }

    /// What the button starting from it says.
    pub fn way_on(&self) -> String {
        format!("Start from the last copy ({})", self.said)
    }
}

/// Where new work starts: settled, fetched and named as a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    /// The branch it is, as a person names it, or the commit for a detached
    /// checkout.
    pub name: String,
    pub commit: String,
    /// The branch of `origin` somebody chose, which its pull request goes
    /// back into. None for the default, which the forge knows itself and, on
    /// a fork, better: it is then the default of the repository forked.
    pub into: Option<String>,
}

/// Why there is nowhere to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Nobody chose a base, and `origin` is not there to have one.
    NoBase,
    /// The branch `name` could not be fetched, for `why`; the last copy of it
    /// here, when there is one, is a person's to take.
    NotFetched {
        name: String,
        why: String,
        kept: Option<Box<Kept>>,
    },
    /// It was called off.
    CalledOff,
    Other(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoBase => f.write_str(NO_BASE),
            Self::NotFetched { name, why, .. } => write!(f, "{name} could not be fetched: {why}"),
            Self::CalledOff => f.write_str("It was called off"),
            Self::Other(why) => f.write_str(why),
        }
    }
}

/// Where work asked to start `from` starts, in the repository `root` sits in,
/// its base fetched first, by the first of `connectors` serving it when it is
/// a branch of `origin`. Blocking, on the network, until `cancel` is set.
pub fn settle_blocking(
    root: &Path,
    from: &StartFrom,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<Point, Refusal> {
    let refused = |why: String| match cancel.load(Ordering::SeqCst) {
        true => Refusal::CalledOff,
        false => Refusal::Other(why),
    };
    let base = match from {
        StartFrom::Kept(kept) => return Ok(kept.point.clone()),
        StartFrom::Current => {
            let (commit, _, _) = branch::commit_blocking(root, "HEAD")
                .map_err(|_| refused("There is no commit here to start from".to_string()))?;
            let name = branch::current_branch_blocking(root).unwrap_or_else(|_| commit.clone());
            return Ok(Point {
                name,
                commit,
                into: None,
            });
        }
        StartFrom::Branch(base) => base.clone(),
        StartFrom::Default => remote::default_branch_blocking(root, cancel)
            // The forge has its own way in, as it has for the fetch.
            .or_else(|why| match forge_for(ORIGIN, root, connectors) {
                Some(forge) if !cancel.load(Ordering::SeqCst) => forge
                    .default_branch_blocking(root)
                    .map(Some)
                    .map_err(|_| why),
                Some(_) | None => Err(why),
            })
            .map_err(|why| {
                refused(format!(
                    "The default branch of origin could not be read: {why}"
                ))
            })?
            .map(Base::origin)
            .ok_or(Refusal::NoBase)?,
    };
    let point = |commit: String| Point {
        name: base.to_string(),
        commit,
        into: match (from, base.remote.as_deref()) {
            (StartFrom::Branch(_), Some(ORIGIN)) => Some(base.branch.clone()),
            (_, _) => None,
        },
    };
    let Some(of) = &base.remote else {
        let (commit, _, _) = branch::commit_blocking(root, &format!("refs/heads/{}", base.branch))
            .map_err(|_| refused(format!("There is no branch {base} here")))?;
        return Ok(point(commit));
    };
    let fetched = fetch_blocking((of, &base.branch), root, connectors, cancel);
    let here = branch::commit_blocking(root, &format!("refs/remotes/{of}/{}", base.branch));
    match fetched {
        Ok(()) => {
            let (commit, _, _) = here.map_err(refused)?;
            Ok(point(commit))
        }
        Err(_) if cancel.load(Ordering::SeqCst) => Err(Refusal::CalledOff),
        Err(why) => Err(Refusal::NotFetched {
            // Work on a branch `origin` no longer has could go back nowhere.
            kept: (here.ok().filter(|_| !remote::is_gone(&why))).map(|(commit, short, made)| {
                let age = crate::rel_time(crate::Now::read().secs, made);
                Box::new(Kept {
                    point: point(commit),
                    said: format!("{short}, {age}"),
                })
            }),
            name: base.to_string(),
            why,
        }),
    }
}

/// Bring `branch` of the remote `of` to its copy in the repository at `root`,
/// by the forge serving it where one does. Blocking, on the network, until
/// `cancel` is set.
pub(crate) fn fetch_blocking(
    (of, branch): (&str, &str),
    root: &Path,
    connectors: &[&'static dyn Connector],
    cancel: &AtomicBool,
) -> Result<(), String> {
    match forge_for(of, root, connectors) {
        Some(forge) => forge.fetch_blocking(root, branch, cancel),
        None => remote::fetch_blocking(root, of, branch, cancel),
    }
}

/// The forge a branch of the remote `of` is fetched by: the one serving the
/// project, which knows another way in than git's own, for `origin` alone.
pub(crate) fn forge_for(
    of: &str,
    root: &Path,
    connectors: &[&'static dyn Connector],
) -> Option<&'static dyn Connector> {
    let at = (of == ORIGIN).then(|| crate::connector::serving(connectors, root).ok())??;
    Some(connectors[at])
}

/// What new work of a project may start from, as the repository keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices {
    /// The default branch of `origin`, as last known here.
    pub default: Option<Base>,
    /// The branch the checkout stands on; none when detached.
    pub current: Option<String>,
    /// The branches of its remotes, or its own with no remote, latest first.
    pub branches: Vec<Base>,
    /// It has an `origin`, whose default branch can be asked for.
    pub origin: bool,
}

impl Choices {
    /// Before the repository was read, when nothing says its remote is
    /// missing.
    pub fn unread() -> Self {
        Self {
            origin: true,
            ..Self::default()
        }
    }

    /// Whether work nobody chose a base for has nowhere to start.
    pub fn lacks_default(&self) -> bool {
        self.default.is_none() && !self.origin
    }

    /// The branch fetched before work starts `from` it, as a person names it;
    /// none for what is here already.
    pub fn fetched(&self, from: &StartFrom) -> Option<String> {
        match from {
            StartFrom::Default => (!self.lacks_default()).then(|| {
                (self.default.as_ref()).map_or_else(
                    || "the default branch of origin".to_string(),
                    Base::to_string,
                )
            }),
            StartFrom::Branch(base) => base.remote.is_some().then(|| base.to_string()),
            StartFrom::Current | StartFrom::Kept(_) => None,
        }
    }
}

/// What the repository `root` sits in offers to start from, asking no remote;
/// nothing where git gives no answer. Blocking.
pub fn choices_blocking(root: &Path) -> Choices {
    Choices {
        default: remote::kept_default_blocking(root).map(Base::origin),
        current: branch::current_branch_blocking(root).ok(),
        branches: branch::branches_blocking(root)
            .unwrap_or_default()
            .into_iter()
            .map(|(remote, branch)| Base { remote, branch })
            .collect(),
        // Not read is not known to be missing.
        origin: !matches!(remote::origin_url_blocking(root), Ok(None)),
    }
}

/// What stops a settling, set once: the flag [`settle_blocking`] reads, and
/// what tells the answer to one press from the answer to another.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl PartialEq for Stop {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for Stop {
    type Target = AtomicBool;

    fn deref(&self) -> &AtomicBool {
        &self.0
    }
}

/// How far one press asking for new work on a branch has come: its base is
/// settled, which can be called off, then the branch is made, which cannot.
///
/// The one account of it for every form that asks, so each lets a second
/// press, a cancel and a late answer through at the same moments.
#[derive(Debug, Default)]
pub struct Press(Stage);

#[derive(Debug, Default)]
enum Stage {
    #[default]
    Rest,
    Settling(UnderWay),
    Making,
}

/// A settling under way, called off when this is let go: when the person
/// cancels, or what asked for it goes with its window.
#[derive(Debug, Default)]
pub(crate) struct UnderWay(pub(crate) Stop);

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl Press {
    /// Something of it is still being done.
    pub fn under_way(&self) -> bool {
        self.settling() || self.making()
    }

    /// Its base is being settled: the part that can be called off.
    pub fn settling(&self) -> bool {
        match &self.0 {
            Stage::Settling(_) => true,
            Stage::Rest | Stage::Making => false,
        }
    }

    /// Its branch is being made.
    pub fn making(&self) -> bool {
        match &self.0 {
            Stage::Making => true,
            Stage::Rest | Stage::Settling(_) => false,
        }
    }

    /// Its base is settled first: what stops that.
    pub(crate) fn settle(&mut self) -> Stop {
        let going = UnderWay::default();
        let stop = going.0.clone();
        self.0 = Stage::Settling(going);
        stop
    }

    /// It needs no base, so its branch is made at once.
    pub(crate) fn make(&mut self) {
        self.0 = Stage::Making;
    }

    /// The settling `stop` stops came to `settled`, which its branch is made
    /// from, or which ends it. None for a late answer, dropped: that press
    /// was called off, and one made since answers for itself.
    pub(crate) fn settled<T, E>(
        &mut self,
        stop: &Stop,
        settled: Result<T, E>,
    ) -> Option<Result<T, E>> {
        match &self.0 {
            Stage::Settling(going) if going.0 == *stop => {}
            Stage::Settling(_) | Stage::Rest | Stage::Making => return None,
        }
        self.0 = match &settled {
            Ok(_) => Stage::Making,
            Err(_) => Stage::Rest,
        };
        Some(settled)
    }

    /// Call it off, if it still can be; whether it was.
    pub(crate) fn call_off(&mut self) -> bool {
        let settling = self.settling();
        if settling {
            self.over();
        }
        settling
    }

    /// Its branch was made, or could not be.
    pub(crate) fn over(&mut self) {
        self.0 = Stage::Rest;
    }
}

#[cfg(test)]
mod tests;
