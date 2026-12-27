//! A repository's remotes: the address of `origin`, its default branch, one
//! branch fetched, and what is pushed.

use super::run::{act, git_message, look, read_blocking, FETCH_LIMIT, LOCAL_LIMIT};
use crate::process::{output_until, output_within, Failure};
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

/// How long a push made for a run may take.
pub const RUN_PUSH_LIMIT: Duration = FETCH_LIMIT;

/// How long a push a person watches may take: a hook of theirs that tests
/// before it lets one go is part of it, and they can stop it.
pub(crate) const PUSH_LIMIT: Duration = Duration::from_secs(15 * 60);

/// Why a push is not known to have landed, each with git's own words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotPushed {
    /// The branch there has commits the one pushed does not build on.
    Behind(String),
    /// It was reached, and turned the commit down by a rule of its own.
    TurnedDown(String),
    /// The remote was not reached: no network, or no sign-in. Another way in
    /// may do. A line lost midway reads the same, so it may have landed.
    Unreached(String),
    /// No answer for the branch, and another way in would do no better: a
    /// hook here said no, or the remote broke off, so it may have landed.
    Unsent(String),
    /// Out of time, so it may have landed.
    OutOfTime(String),
    /// Called off, so it may have landed.
    CalledOff,
}

impl std::fmt::Display for NotPushed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Behind(why)
            | Self::TurnedDown(why)
            | Self::Unreached(why)
            | Self::Unsent(why)
            | Self::OutOfTime(why) => f.write_str(why),
            Self::CalledOff => f.write_str("git push was called off"),
        }
    }
}

/// Put `commit` on `origin` as `branch`, and never by force: a branch that
/// moved on the forge is refused rather than written over. Blocking, for
/// `limit` at most, until `cancel` is set.
///
/// The remote is `origin` by assumption, which is what a forge's own tools
/// assume of a clone they did not make. It never waits on a person: a push
/// that needs a password, a passphrase or a host key nobody is there to
/// accept fails rather than asks.
pub fn push_blocking(
    root: &Path,
    commit: &str,
    branch: &str,
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<(), NotPushed> {
    push(root, &[], "origin", (commit, branch), limit, cancel)
}

/// Put `commit` on the repository at `url` as [`push_blocking`] does, signed
/// in by the credential helper `helper` and no other.
pub fn push_to_blocking(
    root: &Path,
    (url, helper): (&str, &str),
    commit: &str,
    branch: &str,
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<(), NotPushed> {
    let helper = format!("credential.helper={helper}");
    // The empty helper first clears every one the person's settings name.
    let signed_in = ["-c", "credential.helper=", "-c", &helper];
    push(root, &signed_in, url, (commit, branch), limit, cancel)
}

fn push(
    root: &Path,
    settings: &[&str],
    target: &str,
    (commit, branch): (&str, &str),
    limit: Duration,
    cancel: &AtomicBool,
) -> Result<(), NotPushed> {
    let mut cmd = act(root);
    cmd.args(settings)
        // The branch alone goes, whatever tags the person's settings add.
        .args(["push", "--quiet", "--porcelain", "--no-follow-tags", target])
        .arg(format!("{commit}:refs/heads/{branch}"));
    asks_nobody(&mut cmd, root);
    let out = output_until(&mut cmd, Some(limit), cancel).map_err(|err| {
        let said = format!("git push {err}");
        match err {
            Failure::Cancelled => NotPushed::CalledOff,
            Failure::TimedOut(_) => NotPushed::OutOfTime(said),
            Failure::Missing | Failure::Unstarted(_) => NotPushed::Unsent(said),
        }
    })?;
    match out.status.success() {
        true => Ok(()),
        false => {
            let printed = String::from_utf8_lossy(&out.stdout);
            let lost = out.status.code() == Some(LOST);
            Err(refused(&printed, branch, lost, git_message(&out.stderr)))
        }
    }
}

/// What git exits with when it dies, as it does on a remote it cannot reach.
const LOST: i32 = 128;

/// What a push of `branch` that failed with git's words `why` came to:
/// `printed` holds a line for the branch once the remote answered, `!`, what
/// was asked and the answer between tabs, which git translates none of.
fn refused(printed: &str, branch: &str, lost: bool, why: String) -> NotPushed {
    let asked = format!(":refs/heads/{branch}");
    let answer = printed.lines().find_map(|line| {
        let (what, answer) = line.strip_prefix("!\t")?.split_once('\t')?;
        what.ends_with(&asked).then_some(answer)
    });
    match answer {
        Some(answer) if answer.starts_with("[rejected]") => {
            NotPushed::Behind(format!("{answer} {why}"))
        }
        Some(answer) if answer.starts_with("[remote rejected]") => {
            NotPushed::TurnedDown(format!("{answer} {why}"))
        }
        Some(answer) => NotPushed::Unsent(format!("{answer} {why}")),
        None if lost => NotPushed::Unreached(why),
        None => NotPushed::Unsent(why),
    }
}

/// Whether what `root` pushes to `origin` goes elsewhere than what it reads
/// there comes from: another repository, or several. Blocking.
pub(crate) fn pushes_elsewhere_blocking(root: &Path, read: &str) -> Result<bool, String> {
    let to = read_blocking(root, &["remote", "get-url", "--push", "--all", "origin"])?;
    Ok(place(&to) != place(read))
}

/// The host and path an address names, however it gets there: settings that
/// read over HTTPS and push over ssh name one repository twice.
fn place(url: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((_, rest)) => (true, rest),
        None => (false, url),
    };
    let host = rest.find('/').unwrap_or(rest.len());
    let rest = rest[..host].rfind('@').map_or(rest, |at| &rest[at + 1..]);
    let (host, path) = match rest.split_once(if scheme { '/' } else { ':' }) {
        Some((host, path)) => (host.split(':').next().unwrap_or(host), path),
        None => ("", rest),
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    format!("{host}/{}", path.trim_start_matches('/')).to_lowercase()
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
        let push = |commit: &str| {
            let never = AtomicBool::new(false);
            push_to_blocking(&main, (url, ""), commit, "x", PUSH_LIMIT, &never)
        };
        push(&first).unwrap();
        let landed =
            || crate::git::run::read_blocking(&bare, &["rev-parse", "refs/heads/x"]).unwrap();
        assert_eq!(landed(), first);
        push(&head(&main)).unwrap();
        let second = landed();
        assert_eq!(second, head(&main));
        // Back to the older one would drop a commit: refused.
        let refused = push(&first);
        assert!(
            matches!(&refused, Err(NotPushed::Behind(why)) if why.starts_with("[rejected]")),
            "{refused:?}"
        );
        assert_eq!(landed(), second);
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }

    /// Each way a push can fail to land is told apart, by what git prints for
    /// a program to read.
    #[cfg(unix)]
    #[test]
    fn a_push_that_does_not_land_says_why() {
        use std::os::unix::fs::PermissionsExt as _;
        let (main, _) = repo_with_worktree("push-why");
        let bare = main.with_file_name("bare.git");
        git(&main, &["init", "-q", "--bare", bare.to_str().unwrap()]);
        git(&main, &["remote", "add", "origin", bare.to_str().unwrap()]);
        let push = |cancel: bool, limit: Duration| {
            let cancel = AtomicBool::new(cancel);
            push_blocking(&main, "HEAD", "x", limit, &cancel)
        };
        assert_eq!(push(true, PUSH_LIMIT), Err(NotPushed::CalledOff));
        let hook = |repo: &Path, name: &str, says: &str| {
            let at = repo.join("hooks").join(name);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, format!("#!/bin/sh\n{says}\n")).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            at
        };
        let there = hook(&bare, "pre-receive", "echo protected; exit 1");
        let said = push(false, PUSH_LIMIT);
        assert!(
            matches!(&said, Err(NotPushed::TurnedDown(why)) if why.contains("protected")),
            "{said:?}"
        );
        std::fs::remove_file(there).unwrap();
        let here = main.join(".git");
        hook(&here, "pre-push", "echo untested >&2; exit 1");
        let said = push(false, PUSH_LIMIT);
        assert!(
            matches!(&said, Err(NotPushed::Unsent(why)) if why.contains("untested")),
            "{said:?}"
        );
        // Another way in is tried only where the remote was not reached.
        git(&main, &["remote", "set-url", "origin", "/nowhere/at/all"]);
        std::fs::remove_file(here.join("hooks/pre-push")).unwrap();
        let said = push(false, PUSH_LIMIT);
        assert!(matches!(&said, Err(NotPushed::Unreached(_))), "{said:?}");
        git(
            &main,
            &["remote", "set-url", "origin", bare.to_str().unwrap()],
        );
        hook(&here, "pre-push", "sleep 30");
        let said = push(false, Duration::from_millis(300));
        assert!(matches!(&said, Err(NotPushed::OutOfTime(_))), "{said:?}");
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }

    #[test]
    fn one_repository_is_known_by_either_of_its_addresses() {
        let same = place("https://github.com/o/r.git");
        for url in [
            "git@github.com:o/r",
            "ssh://git@github.com:22/o/r.git/",
            "https://token@GitHub.com/o/r",
        ] {
            assert_eq!(place(url), same, "{url}");
        }
        assert_ne!(place("git@github.com:me/r"), same);
        assert_ne!(place("/a/o.git"), place("/a/fork.git"));
    }

    /// The branch's own answer counts, not one about something else sent.
    #[test]
    fn only_the_branchs_own_line_is_its_answer() {
        let printed = "!\tv1:refs/tags/v1\t[remote rejected] (no)\n";
        let said = refused(printed, "x", false, "why".into());
        assert_eq!(said, NotPushed::Unsent("why".into()));
    }
}
