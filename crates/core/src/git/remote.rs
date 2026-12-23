//! A repository's remotes: the address of `origin`, its default branch, one
//! branch fetched, and what is pushed.

use super::run::{
    act, git_message, look, read_blocking, without_sign_in, FETCH_LIMIT, LOCAL_LIMIT,
};
use crate::process::{output_until, output_within};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// How long reading an address from the repository's own settings may take.
const ADDRESS_LIMIT: Duration = Duration::from_secs(10);

/// The address of `root`'s `origin`, read from its settings; `None` when git
/// names none. Blocking.
pub fn origin_url_blocking(root: &Path) -> Result<Option<String>, String> {
    let mut asked = look(root);
    // Its words are read below, so they are not translated.
    asked
        .args(["remote", "get-url", "origin"])
        .env("LC_ALL", "C");
    let out = output_within(&mut asked, ADDRESS_LIMIT).map_err(|err| format!("git {err}"))?;
    if out.status.success() {
        let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Ok(Some(url));
    }
    // Told apart by its words: an older git gives every failure one code.
    match git_message(&out.stderr) {
        why if why.contains("No such remote") => Ok(None),
        why => Err(why),
    }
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

/// The default branch of `root`'s `origin`: as the repository keeps it, else
/// as `origin` says now. `None` when there is no `origin`, or it names none.
/// Blocking, on the network when the repository does not keep it, until
/// `cancel` is set.
// ponytail: a default renamed on the remote is not noticed while the
// repository keeps the old one; the project's own base branch is the way out.
pub fn default_branch_blocking(root: &Path, cancel: &AtomicBool) -> Result<Option<String>, String> {
    if let Some(kept) = kept_default_blocking(root) {
        return Ok(Some(kept));
    }
    if origin_url_blocking(root)?.is_none() {
        return Ok(None);
    }
    let mut cmd = act(root);
    cmd.args(["ls-remote", "--symref", "origin", "HEAD"]);
    asks_nobody(&mut cmd, root);
    let out = output_until(&mut cmd, Some(LOCAL_LIMIT), cancel)
        .map_err(|err| format!("git ls-remote {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|line| line.strip_prefix("ref: refs/heads/")?.split('\t').next())
        .map(str::to_string))
}

/// The default branch of `origin` as the repository at `root` keeps it,
/// asking nobody. Blocking.
pub(crate) fn kept_default_blocking(root: &Path) -> Option<String> {
    let kept = read_blocking(root, &["symbolic-ref", "-q", "refs/remotes/origin/HEAD"]).ok()?;
    Some(kept.strip_prefix("refs/remotes/origin/")?.to_string())
}

/// Bring `branch` of `remote` to its remote-tracking branch here, and nothing
/// else: no tag, no other branch, no file. It never waits on a person.
/// Blocking, until `cancel` is set.
pub fn fetch_blocking(
    root: &Path,
    remote: &str,
    branch: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    fetch(root, &[], remote, (remote, branch), cancel)
}

/// Bring `branch` of `origin` as [`fetch_blocking`] does, from the repository
/// at `url`, signed in by the credential helper `helper` and no other.
/// Blocking, until `cancel` is set.
pub fn fetch_from_blocking(
    root: &Path,
    (url, helper): (&str, &str),
    branch: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let helper = format!("credential.helper={helper}");
    // The empty helper first clears every one the person's settings name.
    let signed_in = ["-c", "credential.helper=", "-c", &helper];
    fetch(root, &signed_in, url, ("origin", branch), cancel)
}

fn fetch(
    root: &Path,
    settings: &[&str],
    source: &str,
    (remote, branch): (&str, &str),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let refspec = format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}");
    let once = || {
        let mut cmd = act(root);
        cmd.args(settings).args([
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-recurse-submodules",
            // An agent's `git pull` here reads that file between its own
            // fetch and its merge.
            "--no-write-fetch-head",
            source,
            &refspec,
        ]);
        asks_nobody(&mut cmd, root);
        // Its words are read below, so they are not translated.
        cmd.env("LC_ALL", "C");
        let out = output_until(&mut cmd, Some(FETCH_LIMIT), cancel)
            .map_err(|err| format!("git fetch {err}"))?;
        match out.status.success() {
            true => Ok(()),
            false => Err(git_message(&out.stderr)),
        }
    };
    // Two fetches of one branch at once: git lets one move the ref and fails
    // the other, which then finds it where it wants it.
    once().or_else(|why| match why.contains("cannot lock ref") {
        true => once(),
        false => Err(why),
    })
}

/// Whether git's complaint about a fetch is that the remote has no such
/// branch, rather than never being reached.
pub fn is_gone(said: &str) -> bool {
    said.contains("couldn't find remote ref")
}

/// Have ssh fail rather than ask or wait on a host that is not answering, unless something chose an ssh command
/// already: overriding one would throw away what it was configured to do.
fn asks_nobody(cmd: &mut Command, root: &Path) {
    let chosen = std::env::var_os("GIT_SSH_COMMAND").is_some()
        || read_blocking(root, &["config", "--get", "core.sshCommand"]).is_ok();
    if !chosen {
        cmd.env(
            "GIT_SSH_COMMAND",
            "ssh -o BatchMode=yes -o ConnectTimeout=15",
        );
    }
}

/// Run git's `args` against `origin` at `root`, as `git <verb>` says when it
/// cannot be run at all.
fn with_origin_blocking(root: &Path, args: &[&str], verb: &str) -> Result<(), String> {
    let mut cmd = act(root);
    cmd.args(args);
    asks_nobody(&mut cmd, root);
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
