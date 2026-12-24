//! A project as onehand keeps it: an id and a name of its own, the folder it
//! was added from, and the worktrees cut from that folder's repository.
//!
//! ```text
//! <data root>/projects/<id>/project.toml
//! ```
//!
//! **The id is the project, not the folder.** A project used to be its folder:
//! its name was the folder's, and every fact about it was kept under the
//! folder's path in each workspace that held it. Renaming one then meant
//! renaming the folder, a folder in two workspaces was two projects, and a
//! worktree split off one was a stranger to it. Here the folder is one fact
//! about the project among others, and every workspace that holds the project
//! holds the same one.
//!
//! **Which worktrees exist is git's.** A project records the ones it knows
//! about (where they came from, who cut them); git is asked what is on disk.

use crate::workspace::{label_for, BuildHost, HostName, Offloaded, RoutedCommand};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub mod drive;
pub mod file;
pub mod in_place;
mod place;
pub mod split;
pub mod worktrees;
pub use drive::ProjectsDrive;
pub use place::{place_blocking, Placement};

/// A project's id: eight lowercase hex characters, minted once and never
/// derived from a path or a name, so neither a rename nor a move changes it.
#[derive(
    Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(transparent)]
pub struct ProjectId(String);

impl ProjectId {
    /// The id `seed` gives. Whoever mints one hands in the seed (a clock, a
    /// counter) and tries the next when the id is taken: nothing here reads a
    /// clock or the disk.
    pub fn mint(seed: u64) -> ProjectId {
        ProjectId(format!(
            "{:08x}",
            crate::workspace::fnv1a(&seed.to_le_bytes())
        ))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The project whose folder of the store is named `name`, as the store
    /// names each folder by its project's id.
    pub(crate) fn of_folder(name: &str) -> ProjectId {
        ProjectId(name.to_string())
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Who cut a worktree, or that git listed it and it was adopted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MadeBy {
    /// Split off the project by a person.
    Split,
    /// Cut for a workflow's run, which keeps its own record of it.
    Run,
    /// Where a lead's worker was opened.
    Worker,
    /// A checkout of the repository onehand did not cut, taken in.
    Added,
}

/// Where one folder of a project builds, in place of the project's pick.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "to", rename_all = "kebab-case")]
pub enum BuildPin {
    ThisMachine,
    Host {
        host: HostName,
        /// The host left the project's build hosts: its builds are refused
        /// until another is picked, even once it is added back.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        removed: bool,
    },
}

/// A further checkout of the project folder's repository, as the project
/// records it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Worktree {
    /// The folder sessions run in: the checkout's own top, or the same
    /// sub-folder of it that the project folder is of its repository.
    pub path: PathBuf,
    pub branch: String,
    /// The issue `branch` was cut for, by the project's own number for it:
    /// a word on that branch alone, not on who works there or on another
    /// branch found checked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<u64>,
    /// The branch or commit it was cut from, when that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// The commit `branch` started at, when onehand cut it: what is on the
    /// branch and not under it is the work done there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    pub made_by: MadeBy,
    /// Where this folder's sessions run while it is offloaded: each folder
    /// of a project is offloaded on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offload: Option<Offloaded>,
    /// Where its routed commands build; none to follow the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_pin: Option<BuildPin>,
}

/// One project. Everything but the id, the name and the folder is left out
/// of its file while it holds its default, so a hand-read file says only what
/// was chosen.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    /// The host the project folder lives on; none for this machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<HostName>,
    /// The folder the project was added from.
    pub path: PathBuf,
    /// Where the project folder's sessions run while it is offloaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offload: Option<Offloaded>,
    /// The command a workflow's work must pass before it goes further.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// The hosts it builds on, and what comes back from each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub builds: Vec<BuildHost>,
    /// The commands an agent's build runs on the build host.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RoutedCommand>,
    /// The host the routed commands run on, among `builds`; none for this
    /// machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builds_on: Option<HostName>,
    /// `builds_on` left the project's build hosts: its builds are refused
    /// until another is picked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub builds_on_removed: bool,
    /// Where the project folder's own routed commands build; none to follow
    /// `builds_on`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_pin: Option<BuildPin>,
    /// The folder new worktrees go in; none for beside the repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_parent: Option<PathBuf>,
    /// The branch new work starts from; none for the remote's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<crate::base::Base>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub worktrees: Vec<Worktree>,
    /// What a session the person sends from the project's page answers of
    /// its cards by itself, until it is changed there.
    #[serde(default, skip_serializing_if = "is_manual")]
    pub permissions: crate::chat::Permissions,
}

/// Which way an issue moves in a board's To do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toward {
    Up,
    Down,
}

/// Which of a project's folders a path is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Folder {
    /// The project folder.
    Home,
    /// The worktree at this index of [`Project::worktrees`].
    Worktree(usize),
}

fn is_manual(level: &crate::chat::Permissions) -> bool {
    *level == crate::chat::Permissions::Manual
}

impl Project {
    /// A project on `path`, named after its folder.
    pub fn new(id: ProjectId, host: Option<HostName>, path: PathBuf) -> Project {
        Project {
            id,
            name: label_for(&path),
            host,
            path,
            offload: None,
            check: None,
            builds: Vec::new(),
            routes: Vec::new(),
            builds_on: None,
            builds_on_removed: false,
            build_pin: None,
            worktree_parent: None,
            base: None,
            worktrees: Vec::new(),
            permissions: crate::chat::Permissions::Manual,
        }
    }

    /// Which of this project's folders `path` on `host` is, if any.
    pub fn folder(&self, host: Option<&HostName>, path: &Path) -> Option<Folder> {
        if self.host.as_ref() != host {
            return None;
        }
        if self.path == path {
            return Some(Folder::Home);
        }
        self.worktrees
            .iter()
            .position(|worktree| worktree.path == path)
            .map(Folder::Worktree)
    }

    /// The worktree at `folder` when a new branch may be checked out in it: a
    /// person's own, made or taken in here, its sessions running here. A
    /// task's or a worker's goes with its branch, and the project's own
    /// folder keeps no record of what its branch was cut from.
    pub fn takes_new_branch(&self, folder: &Path) -> Option<&Worktree> {
        (self.worktrees.iter())
            .filter(|_| self.renames_branch(folder))
            .find(|worktree| worktree.path == folder)
    }

    /// Whether a person may rename the branch checked out in `folder`, one of
    /// the project's running here: not a task's or a worker's worktree, whose
    /// work is looked for by its branch's name.
    pub fn renames_branch(&self, folder: &Path) -> bool {
        match self.folder(None, folder) {
            Some(Folder::Home) => self.offload.is_none(),
            Some(Folder::Worktree(at)) => {
                let worktree = &self.worktrees[at];
                worktree.offload.is_none()
                    && match worktree.made_by {
                        MadeBy::Split | MadeBy::Added => true,
                        MadeBy::Run | MadeBy::Worker => false,
                    }
            }
            None => false,
        }
    }

    /// The build pin of `folder`, the project's own or a recorded
    /// worktree's: `None` when it is neither, `Some(None)` when it follows
    /// the project.
    pub fn pin_of(&self, folder: &Path) -> Option<Option<&BuildPin>> {
        if self.path == folder {
            return Some(self.build_pin.as_ref());
        }
        let worktree = self.worktrees.iter().find(|w| w.path == folder)?;
        Some(worktree.build_pin.as_ref())
    }

    /// Its own folder and each of its worktrees'.
    fn folders(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.path).chain(self.worktrees.iter().map(|w| &w.path))
    }

    /// Each folder pinned to `host` and not yet marked removed.
    pub(crate) fn folders_pinned_to(&self, host: &HostName) -> Vec<PathBuf> {
        let live = |pin: &Option<BuildPin>| matches!(pin, Some(BuildPin::Host { host: on, removed: false }) if on == host);
        std::iter::once((&self.path, &self.build_pin))
            .chain(self.worktrees.iter().map(|w| (&w.path, &w.build_pin)))
            .filter(|(_, pin)| live(pin))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Where `folder`'s sessions run while it is offloaded.
    pub fn offload_of(&self, folder: Folder) -> Option<&Offloaded> {
        match folder {
            Folder::Home => self.offload.as_ref(),
            Folder::Worktree(at) => self.worktrees.get(at)?.offload.as_ref(),
        }
    }

    /// What a row of `folder` is called: the project's name for its own
    /// folder, a worktree's folder name for a worktree, as one has always
    /// been labelled.
    pub fn label_of(&self, folder: Folder) -> String {
        match folder {
            Folder::Home => self.name.clone(),
            Folder::Worktree(at) => self
                .worktrees
                .get(at)
                .map_or_else(|| self.name.clone(), |worktree| label_for(&worktree.path)),
        }
    }
}

/// Every project this process has read, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Projects(BTreeMap<ProjectId, Project>);

impl Projects {
    pub fn get(&self, id: &ProjectId) -> Option<&Project> {
        self.0.get(id)
    }

    /// The project `path` on `host` is a folder of, and which folder.
    pub fn find(&self, host: Option<&HostName>, path: &Path) -> Option<(&Project, Folder)> {
        self.0
            .values()
            .find_map(|project| Some((project, project.folder(host, path)?)))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Project> {
        self.0.values()
    }

    /// Every folder a project here has, its own and its worktrees'.
    pub fn folders_here(&self) -> impl Iterator<Item = &PathBuf> {
        self.iter()
            .filter(|project| project.host.is_none())
            .flat_map(Project::folders)
    }

    /// The names of the projects here, but `except`, that have a folder, their
    /// own or a worktree's, inside the checkout at `top`: what keeps it from
    /// being removed for one of them alone.
    pub fn sharing(&self, top: &Path, except: Option<&ProjectId>) -> Vec<String> {
        self.iter()
            .filter(|project| Some(&project.id) != except && project.host.is_none())
            .filter(|project| project.folders().any(|path| path.starts_with(top)))
            .map(|project| project.name.clone())
            .collect()
    }

    /// Keep `project`, in place of the one with its id.
    pub(crate) fn put(&mut self, project: Project) {
        self.0.insert(project.id.clone(), project);
    }

    pub(crate) fn get_mut(&mut self, id: &ProjectId) -> Option<&mut Project> {
        self.0.get_mut(id)
    }
}

impl FromIterator<Project> for Projects {
    fn from_iter<I: IntoIterator<Item = Project>>(projects: I) -> Self {
        Projects(
            projects
                .into_iter()
                .map(|project| (project.id.clone(), project))
                .collect(),
        )
    }
}

#[cfg(test)]
pub(crate) mod testing;
#[cfg(test)]
mod tests;
