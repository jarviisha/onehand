//! What a project's page sending a prompt comes to: whether a send is taken,
//! what the page says while it is under way, and what follows once the new
//! session's agent is up or never comes up. The front end carries the
//! effects out; it decides none of this.

use crate::chat::Link;
use crate::project::split::{Unsettled, WayOn};
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The sends under way from the pages of one window.
#[derive(Debug, Default)]
pub struct PageStarts {
    /// The projects whose page is starting a session, by folder, with what
    /// each send has made so far.
    starting: HashMap<PathBuf, Made>,
    /// The sessions started off screen for a page, waiting on their agent,
    /// with the page's project.
    waits: HashMap<u64, PathBuf>,
}

/// What a send has made, should it come to nothing.
#[derive(Debug, Default)]
struct Made {
    /// The issue it works is taken for it.
    taken: bool,
    /// The worktree cut for it.
    cut: Option<PathBuf>,
    /// Given back, the issue may be started by its project's board.
    on_board: bool,
}

/// Said where an issue is let go that its project's board waits to start.
pub const BOARD_MAY_START: &str = "The board may start it next";

impl Made {
    /// `why` the send came to nothing, and what may take its issue next.
    fn said(&self, why: String) -> String {
        match self.on_board {
            true => format!("{}. {BOARD_MAY_START}", why.trim_end_matches('.')),
            false => why,
        }
    }
}

/// What the front end carries out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Say `said` on `root`'s page, its words locked, with the way to call it
    /// off while it `stops`; none: done.
    Busy {
        root: PathBuf,
        said: Option<String>,
        stops: bool,
    },
    /// Say on `root`'s page why its send started nothing, with the `way` on
    /// there is; its words stay.
    Failed {
        root: PathBuf,
        why: String,
        way: Option<WayOn>,
    },
    /// `root`'s send started its session: what was written there goes.
    Sent { root: PathBuf },
    /// Show session `uid`.
    Show { uid: u64 },
    /// Close session `uid`, which never came up.
    Close { uid: u64 },
    /// Give back the issue `root`'s send took: no session came of it.
    GiveBack { root: PathBuf },
    /// `root`'s page starts in `folder` next: the worktree its send cut
    /// stands, and cutting it again would be refused.
    StartIn { root: PathBuf, folder: PathBuf },
}

impl PageStarts {
    /// Whether a send from `root`'s page is taken: only while that page is
    /// the one `on_screen`, and one at a time, so a second press never cuts a
    /// worktree twice. Taken, it is under way until it ends.
    pub fn take(&mut self, root: &Path, on_screen: Option<&Path>) -> bool {
        if on_screen != Some(root) {
            return false;
        }
        match self.starting.entry(root.to_path_buf()) {
            Entry::Occupied(_) => false,
            Entry::Vacant(free) => {
                free.insert(Made::default());
                true
            }
        }
    }

    /// The issue `named` is being taken for `root`'s send.
    pub fn taking(&self, root: &Path, named: &str) -> Vec<Effect> {
        busy(root, format!("Taking {named}…"))
    }

    /// `root`'s send holds its issue: given back if no session comes of it,
    /// which `on_board` says its project's board may then start.
    pub fn issue_taken(&mut self, root: &Path, on_board: bool) {
        if let Some(made) = self.starting.get_mut(root) {
            made.taken = true;
            made.on_board = on_board;
        }
    }

    /// The worktree of `root`'s send stands at `folder`.
    pub fn cut(&mut self, root: &Path, folder: &Path) {
        if let Some(made) = self.starting.get_mut(root) {
            made.cut = Some(folder.to_path_buf());
        }
    }

    /// The branch `name`, which the worktree of `root`'s send starts from, is
    /// being fetched: the one wait of a send that can be called off.
    pub fn fetching(&self, root: &Path, name: &str) -> Vec<Effect> {
        vec![Effect::Busy {
            root: root.to_path_buf(),
            said: Some(format!("Fetching {name}…")),
            stops: true,
        }]
    }

    /// The worktree of `root`'s send is not cut. Called off, the page is as
    /// it was before the send, unless its board may take the issue next.
    pub fn unsettled(&mut self, root: &Path, why: Unsettled) -> Vec<Effect> {
        let made = self.starting.remove(root).unwrap_or_default();
        match why {
            Unsettled::Refused { why, way } => came_to_nothing(root, made, why, way),
            Unsettled::CalledOff if made.on_board => {
                came_to_nothing(root, made, "Called off".to_string(), None)
            }
            Unsettled::CalledOff => {
                let root = root.to_path_buf();
                let back = (made.taken).then(|| Effect::GiveBack { root: root.clone() });
                back.into_iter().chain([done(root)]).collect()
            }
        }
    }

    /// A worktree on `branch` is being cut for `root`'s send.
    pub fn cutting(&self, root: &Path, branch: &str) -> Vec<Effect> {
        busy(root, format!("Making worktree {branch}…"))
    }

    /// The conversation `title` is being written out for `root`'s send.
    pub fn writing(&self, root: &Path, title: &str) -> Vec<Effect> {
        busy(root, format!("Writing out “{title}”…"))
    }

    /// Session `uid`, running `agent`, was started off screen for `root`'s
    /// send, and waits on its agent.
    pub fn started(&mut self, root: &Path, uid: u64, agent: &str) -> Vec<Effect> {
        self.waits.insert(uid, root.to_path_buf());
        busy(root, format!("Starting {agent}…"))
    }

    /// `root`'s send started nothing, for `why`.
    pub fn gave_up(&mut self, root: &Path, why: String) -> Vec<Effect> {
        let made = self.starting.remove(root).unwrap_or_default();
        came_to_nothing(root, made, why, None)
    }

    /// Session `uid`'s link stands at `link`; `why` it was lost, if it was,
    /// and whether the person still `stands` on the page it was sent from.
    /// Up, the session is the person's and its page's words go, shown if the
    /// person still stands there; never up, it goes and the page says why.
    pub fn link(&mut self, uid: u64, link: Link, why: Option<String>, stands: bool) -> Vec<Effect> {
        if link == Link::Connecting {
            return Vec::new();
        }
        let Some(root) = self.waits.remove(&uid) else {
            return Vec::new();
        };
        let made = self.starting.remove(&root).unwrap_or_default();
        match link {
            Link::Connected => {
                let mut fx = vec![done(root.clone()), Effect::Sent { root }];
                if stands {
                    fx.push(Effect::Show { uid });
                }
                fx
            }
            Link::Lost | Link::Connecting => {
                let mut fx = vec![Effect::Close { uid }];
                // Given back here, not by the close: a person looking at the
                // session keeps it on screen.
                let why = why.unwrap_or_else(|| "The agent did not start".to_string());
                fx.extend(came_to_nothing(&root, made, why, None));
                fx
            }
        }
    }

    /// Session `uid` was closed: if a page waited on it, that page's send is
    /// over, and it takes words again. The session's end gives its issue back.
    pub fn closed(&mut self, uid: u64) -> Vec<Effect> {
        let Some(root) = self.waits.remove(&uid) else {
            return Vec::new();
        };
        let made = self.starting.remove(&root).unwrap_or_default();
        let mut fx: Vec<Effect> = start_in(&root, made).into_iter().collect();
        fx.push(done(root));
        fx
    }

    /// Whether session `uid` waits on its agent for a page.
    pub fn waits_on(&self, uid: u64) -> bool {
        self.waits.contains_key(&uid)
    }

    /// The project whose page started session `uid`, while it waits.
    pub fn page_of(&self, uid: u64) -> Option<&Path> {
        self.waits.get(&uid).map(PathBuf::as_path)
    }
}

/// `root`'s send, which had `made` that much, started nothing, for `why`,
/// with the `way` on there is.
fn came_to_nothing(root: &Path, made: Made, why: String, way: Option<WayOn>) -> Vec<Effect> {
    let why = made.said(why);
    let root = root.to_path_buf();
    let back = (made.taken).then(|| Effect::GiveBack { root: root.clone() });
    (back.into_iter())
        .chain(start_in(&root, made))
        .chain([Effect::Failed { root, why, way }])
        .collect()
}

/// Where `root`'s page starts next, after a send that `made` a worktree and
/// came to nothing.
fn start_in(root: &Path, made: Made) -> Option<Effect> {
    made.cut.map(|folder| Effect::StartIn {
        root: root.to_path_buf(),
        folder,
    })
}

fn busy(root: &Path, said: String) -> Vec<Effect> {
    vec![Effect::Busy {
        root: root.to_path_buf(),
        said: Some(said),
        stops: false,
    }]
}

/// Nothing is under way on `root`'s page any more.
fn done(root: PathBuf) -> Effect {
    Effect::Busy {
        root,
        said: None,
        stops: false,
    }
}

#[cfg(test)]
mod tests;
