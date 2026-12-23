//! The marks a task pins at each step visit's start and end: the refs they
//! are kept under, and what a retry makes of how the work stands against one.
//! Pinning and reading them is git's.
//!
//! Each is kept at `refs/onehand/tasks/<task>/<run>/<visit>/<start|end>`. The
//! visit id is in the ref, so a step visited twice keeps both pairs. The refs
//! go when their task falls out of the history.

use crate::git::snapshot::{drop_under_blocking, Against};
use crate::workflow::Run;
use std::path::Path;

/// The ref a visit's mark is kept under.
pub(crate) fn ref_name(task: &str, run: &str, visit: u32, end: bool) -> String {
    let at = if end { "end" } else { "start" };
    format!("refs/onehand/tasks/{task}/{run}/{visit}/{at}")
}

/// The refs of every boundary of `run`, a run of task `task`, from the
/// `from`th on: the ones a drive that pinned `from` of them has still to pin.
pub fn refs_from(task: &str, run: &Run, from: usize) -> Vec<String> {
    run.boundaries()
        .into_iter()
        .skip(from)
        .map(|(visit, end)| ref_name(task, &run.id, visit, end))
        .collect()
}

/// Delete every mark task `task` pinned in the repository at `dir`.
/// Blocking.
pub fn drop_blocking(dir: &Path, task: &str) -> Result<(), String> {
    drop_under_blocking(dir, &format!("refs/onehand/tasks/{task}/"))
}

/// Why a retry is refused on work standing `against` its last mark: a last
/// run that worked on another branch is retried only once that branch is
/// checked out again, since marks and outputs read against another would be
/// wrong.
pub fn refuses_retry(against: &Against) -> Option<String> {
    match against {
        Against::OtherBranch(branch) => Some(format!(
            "Check out {branch} again to retry: the last run worked on it"
        )),
        Against::Same | Against::Changed => None,
    }
}
