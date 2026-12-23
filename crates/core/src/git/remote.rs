//! A repository's remotes: the address of `origin`, and what is pushed.

use super::run::{act, git_message, look, without_sign_in, FETCH_LIMIT};
use crate::process::output_within;
use std::path::Path;
use std::time::Duration;

/// How long reading an address from the repository's own settings may take.
const ADDRESS_LIMIT: Duration = Duration::from_secs(10);

/// The address of `root`'s `origin`, read from its settings; `None` when git
/// names none. Blocking.
pub fn origin_url_blocking(root: &Path) -> Result<Option<String>, String> {
    let out = output_within(
        look(root).args(["remote", "get-url", "origin"]),
        ADDRESS_LIMIT,
    )
    .map_err(|err| format!("git {err}"))?;
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(out.status.success().then_some(url))
}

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

/// Put `commit` on the repository at `url` as `branch`, never by force,
/// signed in by the credential helper `helper` and no other. A refusal is
/// git's words as it wrote them, but for a sign-in, for the caller's own sentence. Blocking.
pub fn push_to_blocking(
    root: &Path,
    (url, helper): (&str, &str),
    commit: &str,
    branch: &str,
) -> Result<(), String> {
    let mut cmd = act(root);
    // The empty helper first clears every one the person's settings name.
    cmd.args(["-c", "credential.helper=", "-c"])
        .arg(format!("credential.helper={helper}"))
        .args(["push", "--quiet", url])
        .arg(format!("{commit}:refs/heads/{branch}"));
    let out = output_within(&mut cmd, FETCH_LIMIT).map_err(|err| format!("git push {err}"))?;
    match out.status.success() {
        true => Ok(()),
        false => Err(without_sign_in(String::from_utf8_lossy(&out.stderr).trim())),
    }
}

/// Run git's `args` against `origin` at `root`, as `git <verb>` says when it
/// cannot be run at all.
fn with_origin_blocking(root: &Path, args: &[&str], verb: &str) -> Result<(), String> {
    let mut cmd = act(root);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::testing::{git, repo_with_worktree};

    #[test]
    fn a_push_to_an_address_lands_the_commit_named_and_never_by_force() {
        let (main, linked) = repo_with_worktree("push-to");
        let bare = main.with_file_name("bare.git");
        git(&main, &["init", "-q", "--bare", bare.to_str().unwrap()]);
        assert_eq!(origin_url_blocking(&main), Ok(None));
        let url = bare.to_str().unwrap();
        git(&main, &["remote", "add", "origin", url]);
        assert_eq!(origin_url_blocking(&linked), Ok(Some(url.to_string())));

        let head = |dir: &Path| crate::git::branch::head_blocking(dir).unwrap();
        let first = head(&main);
        git(&main, &["commit", "-q", "--allow-empty", "-m", "two"]);
        // The commit named goes, not the newer one checked out.
        push_to_blocking(&main, (url, ""), &first, "x").unwrap();
        let landed =
            || crate::git::run::read_blocking(&bare, &["rev-parse", "refs/heads/x"]).unwrap();
        assert_eq!(landed(), first);
        push_to_blocking(&main, (url, ""), &head(&main), "x").unwrap();
        let second = landed();
        assert_eq!(second, head(&main));
        // Back to the older one would drop a commit: refused.
        assert!(push_to_blocking(&main, (url, ""), &first, "x").is_err());
        assert_eq!(landed(), second);
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }
}
