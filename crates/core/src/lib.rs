//! onehand-core — the GUI-free half of onehand.
//!
//! Everything here is pure logic: config parsing, the workspace tree, `@`/`/`
//! completion, `git status` parsing, the branch and folder rules behind
//! splitting a project into a worktree, and the bounded directory-tree
//! flatten. No module in this crate may depend on a GUI framework — that
//! invariant is what kept this half intact through a whole front-end rewrite,
//! and what would let it survive another.
//!
//! **Nothing here is `pub` unless something outside this crate names it.**
//! rustc's `dead_code` analysis stops at a `pub` item in a library, because
//! something outside the crate might use it — and nothing outside this
//! workspace ever will. While every item here was `pub`, one that had lost its
//! last caller looked exactly like a working feature to the compiler, and
//! seventeen functions accumulated that way. `pub(crate)` is what puts them
//! back in the compiler's reach, so widening one is a decision to be made
//! rather than the default.
//!
//! The lint below is the cheap half of that and catches nothing today: every
//! module is `pub` and the app names all of them, so no item here is
//! unreachable from the crate root. It earns its line the first time a module
//! is made private and something inside it is left `pub`.

#![warn(unreachable_pub)]

pub mod acp;
pub mod agent;
pub mod attachment;
pub mod base;
pub mod board;
pub mod changes;
pub mod chat;
pub mod claude_plugins;
pub mod completion;
pub mod config;
pub mod connector;
pub mod control;
pub mod cut;
pub mod diff;
pub mod disk;
pub mod editor;
pub mod git;
pub mod host;
pub mod instance;
pub mod issues;
pub mod merge;
pub mod preflight;
pub mod process;
pub mod project;
pub mod pull;
pub mod push;
pub mod remote;
pub mod saving;
pub mod schedule;
pub mod task;
pub mod tree;
pub mod workbench;
pub mod workflow;
pub mod workspace;

/// The time, as a front end read it and told a drive: the wall clock, in
/// seconds since the epoch, for what is written down, and an instant, for
/// how long something took. No drive and no model reads a clock of its own;
/// each is told this, so a replay of what it was told gives the same answer.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub secs: u64,
    pub at: std::time::Instant,
}

impl Now {
    /// The time now, read by a carrier for the drive it tells.
    pub fn read() -> Self {
        Self {
            secs: chat::now_secs(),
            at: std::time::Instant::now(),
        }
    }
}

/// Time passing, for a test: the wall clock and the instant move together.
#[cfg(test)]
impl std::ops::AddAssign<std::time::Duration> for Now {
    fn add_assign(&mut self, by: std::time::Duration) {
        self.secs += by.as_secs();
        self.at += by;
    }
}

/// `12s` / `1m 12s`: how long something took, at the coarseness it is read
/// at. Seconds alone up to a minute; past it, a bare count of seconds is a
/// number the reader has to divide before it means anything.
pub fn duration(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        _ => format!("{}m {}s", secs / 60, secs % 60),
    }
}

/// `3m ago` / `2h ago` / `5d ago`: how long before `now` the moment `then` was,
/// both in seconds since the epoch.
pub fn rel_time(now: u64, then: u64) -> String {
    match age(now, then).as_str() {
        "now" => "just now".to_string(),
        age => format!("{age} ago"),
    }
}

/// `now` / `3m` / `2h` / `5d`: [`rel_time`] without its *ago*, for a column
/// of rows that each end on one.
pub fn age(now: u64, then: u64) -> String {
    let secs = now.saturating_sub(then);
    match secs {
        0..=59 => "now".to_string(),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86_399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86_400),
    }
}

/// The folder's display label — its final path component, else the whole path.
pub fn label_for(path: &std::path::Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// FNV-1a — tiny, dependency-free, and stable across runs and Rust releases,
/// which is all any caller needs of it.
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_duration_reads_in_seconds_then_minutes() {
        assert_eq!(super::duration(0), "0s");
        assert_eq!(super::duration(12), "12s");
        assert_eq!(super::duration(59), "59s");
        assert_eq!(super::duration(60), "1m 0s");
        assert_eq!(super::duration(72), "1m 12s");
    }

    #[test]
    fn an_age_is_rel_time_without_its_ago() {
        assert_eq!(super::age(100, 90), "now");
        assert_eq!(super::age(23 * 3600, 0), "23h");
        assert_eq!(super::age(2 * 86_400 + 5, 0), "2d");
        assert_eq!(super::rel_time(100, 90), "just now");
        assert_eq!(super::rel_time(180, 0), "3m ago");
    }
}
