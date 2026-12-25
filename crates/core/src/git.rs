//! Everything onehand does with git, by running the person's own `git`: what
//! a repository and a checkout are, their status, branches and worktrees,
//! work pinned as a commit, and the push to `origin`.
//!
//! **It knows none of the layers above it**: no project, task, issue,
//! workspace or forge. A caller decides when a command runs and what may not
//! run beside it; a function here runs it and says what git said. Every one
//! that starts a process is `*_blocking` and never belongs on a UI loop.

pub mod branch;
pub(crate) mod compare;
pub mod remote;
pub mod repo;
pub mod run;
pub mod snapshot;
pub mod start;
pub mod status;
pub mod worktree;
