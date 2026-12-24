//! A change of onehand's own to a checkout, such as renaming its branch, and
//! the agents that may be working there: neither starts while the other is
//! under way.
//!
//! **Both ask in one step on the front end's UI thread**, before anything
//! goes to the background, so one of the two always sees the other. git is
//! never run in that step: which checkout each folder is in is found first
//! and handed in, and a folder nobody looked up yet is asked for.

use super::{Effect, TasksDrive};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A session as it stands when a change asks.
#[derive(Debug, Clone)]
pub struct Seat {
    /// What its row calls it.
    pub name: String,
    /// The folder it runs in, and each other its agent was given.
    pub folders: Vec<PathBuf>,
    /// Its agent is at work, or about to be.
    pub works: bool,
}

/// What came of asking to change a checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Begun {
    /// It is the change's until [`TasksDrive::end_change`].
    Marked,
    /// Find which checkouts these folders are in, and ask again.
    LookUp(Vec<PathBuf>),
    /// Somebody is there, as said.
    Refused(String),
}

impl<W: Copy> TasksDrive<W> {
    /// Ask to change the checkout `folder` is in, `what` being what is done,
    /// as a sentence with no period. `seats` is every session on this machine
    /// and `places` the checkouts looked up so far, by folder.
    pub fn begin_change(
        &mut self,
        folder: &Path,
        what: &str,
        seats: &[Seat],
        places: &HashMap<PathBuf, PathBuf>,
    ) -> Begun {
        let unknown: HashSet<&Path> = (seats.iter().flat_map(|seat| &seat.folders))
            .map(PathBuf::as_path)
            .chain([folder])
            .filter(|folder| !places.contains_key(*folder))
            .collect();
        let Some(place) = places.get(folder).filter(|_| unknown.is_empty()) else {
            return Begun::LookUp(unknown.into_iter().map(Path::to_path_buf).collect());
        };
        if let Some(what) = self.queue.changing_at(place) {
            return Begun::Refused(format!("Wait a moment: {what}"));
        }
        // A task's own session works for it, so the task alone is named.
        if let Some(holder) = self.queue.holder_at(place) {
            let title = self.task(holder).map_or("", |task| &task.brief.title);
            return Begun::Refused(format!(
                "Task “{title}” is still working here. Try again once it has finished"
            ));
        }
        let mut working = (seats.iter())
            .filter(|seat| seat.works)
            .filter(|seat| (seat.folders.iter()).any(|at| places.get(at) == Some(place)))
            .map(|seat| seat.name.as_str());
        if let Some(first) = working.next() {
            return Begun::Refused(match working.count() {
                0 => format!(
                    "Session “{first}” is still working here. Try again once it has finished"
                ),
                more => format!(
                    "Session “{first}” and {more} more are still working here. \
                     Try again once they have finished"
                ),
            });
        }
        let elsewhere = (places.iter())
            .filter(|(_, at)| *at != place)
            .map(|(folder, _)| folder.clone())
            .collect();
        self.queue
            .change(place.clone(), what.to_string(), elsewhere);
        Begun::Marked
    }

    /// The change to the checkout at `place` is over, whatever came of it.
    pub fn end_change(&mut self, place: &Path) -> Vec<Effect<W>> {
        let mut fx = vec![Effect::Refresh];
        let next = self.queue.changed(place);
        self.start_next(next, &mut fx);
        fx
    }

    /// What is being done to the checkout a session in `folder` works in,
    /// while something is. Never where a task that holds its place works,
    /// which no change was let into.
    pub fn changing(&self, folder: &Path) -> Option<&str> {
        let what = self.queue.changing(folder)?;
        let a_run_is_there =
            (self.tasks.iter()).any(|task| task.setup.dir == folder && self.queue.holds(&task.id));
        (!a_run_is_there).then_some(what)
    }
}
