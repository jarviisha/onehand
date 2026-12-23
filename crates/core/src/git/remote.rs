//! What goes to `origin`.

use super::run::{git, git_message, FETCH_LIMIT};
use crate::process::output_within;
use std::path::Path;

/// Put `commit` on `origin` as `branch`, and never by force: a branch that
/// moved on the forge is refused rather than written over.
///
/// The remote is `origin` by assumption, which is what a forge's own tools
/// assume of a clone they did not make. It never waits on a person: a push
/// that needs a password, a passphrase or a host key nobody is there to
/// accept fails rather than asks.
pub fn push_blocking(root: &Path, commit: &str, branch: &str) -> Result<(), String> {
    let refspec = format!("{commit}:refs/heads/{branch}");
    with_origin_blocking(root, &["push", "--quiet", "origin", &refspec], "push")
}

/// Run git's `args` against `origin` at `root`, as `git <verb>` says when it
/// cannot be run at all.
fn with_origin_blocking(root: &Path, args: &[&str], verb: &str) -> Result<(), String> {
    let mut cmd = git(root);
    cmd.args(args);
    // Only when nothing chose an ssh command already: overriding one would
    // throw away whatever the user configured it to do.
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        cmd.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    let out = output_within(&mut cmd, FETCH_LIMIT).map_err(|err| format!("git {verb} {err}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(git_message(&out.stderr))
    }
}
