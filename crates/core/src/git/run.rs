//! Starting git: the two ways core makes a command, how long one may take,
//! and git's own words made fit to show.
//!
//! **[`look`] reads and [`act`] changes**, and there is no third, so the call
//! itself says which one it is. Both stay inside this crate: a front end or a
//! connector asks for what it wants done, never for a git command.

use crate::process::output_within;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// How long a question git answers from the repository alone may take.
pub(crate) const LOCAL_LIMIT: Duration = Duration::from_secs(30);

/// How long a fetch may take. A large repository over a slow link is a
/// legitimate few minutes; an hour is a network that has gone away.
pub(crate) const FETCH_LIMIT: Duration = Duration::from_secs(300);

/// How long the code of a whole project may take to go to a host or come
/// back: its history over a slow link is a legitimate many minutes, and one
/// stopped short would start over and never arrive.
pub(crate) const COPY_LIMIT: Duration = Duration::from_secs(60 * 60);

/// How long a clone may take: a big repository over a slow link takes
/// minutes, and one stuck asking for credentials must still end.
pub const CLONE_LIMIT: Duration = Duration::from_secs(15 * 60);

/// `git -C <dir>` for what only reads: it never asks a person for anything,
/// and it takes no lock it can do without, so any number may run at once,
/// beside an agent's own git.
pub(crate) fn look(dir: &Path) -> Command {
    let mut cmd = act(dir);
    // Refreshing the index would write it back under `index.lock`, and an
    // agent's commit at that moment fails on the lock it finds.
    cmd.env("GIT_OPTIONAL_LOCKS", "0");
    cmd
}

/// `git -C <dir>` for what changes refs, an index, files or a remote. It
/// never asks a person for anything.
pub(crate) fn act(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

/// What a look, `git -C <dir> <args>`, printed, trimmed.
pub(crate) fn read_blocking(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out =
        output_within(look(dir).args(args), LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// git's complaint, as a line to put in front of someone.
///
/// `fatal:` and `error:` are stripped: they are the severity of a process that
/// has already been and gone, and the line is being shown in a place that is
/// already saying something failed. `hint:` lines are dropped whole — they
/// advise a shell user about their next command, which is not what the reader
/// of a dialog has in front of them. The sign-in an address carries is left
/// out, as [`without_sign_in`] says.
pub fn git_message(stderr: &[u8]) -> String {
    let text = without_sign_in(&String::from_utf8_lossy(stderr));
    let out = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("hint:"))
        .map(|line| {
            line.strip_prefix("fatal:")
                .or_else(|| line.strip_prefix("error:"))
                .unwrap_or(line)
                .trim()
        })
        .collect::<Vec<_>>()
        .join(" ");
    if out.is_empty() {
        "git refused, and said nothing about why.".to_string()
    } else {
        out
    }
}

/// `text` with the user part taken out of each web address in it: a token is
/// kept there by some, and git's words are shown, logged and kept. An ssh
/// address names a user there and no secret, so it stays as it is.
pub(crate) fn without_sign_in(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        out.push_str(before);
        let web = before.ends_with("https://") || before.ends_with("http://");
        let host = after
            .find(|c: char| c.is_whitespace() || "/?#'\"".contains(c))
            .unwrap_or(after.len());
        rest = match after[..host].rfind('@') {
            Some(user) if web => &after[user + 1..],
            _ => after,
        };
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_look_goes_without_optional_locks_and_neither_asks() {
        let set = |cmd: Command, name: &str| {
            cmd.get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        let dir = Path::new("/");
        assert_eq!(set(look(dir), "GIT_OPTIONAL_LOCKS").as_deref(), Some("0"));
        assert_eq!(set(act(dir), "GIT_OPTIONAL_LOCKS"), None);
        for cmd in [look(dir), act(dir)] {
            assert_eq!(set(cmd, "GIT_TERMINAL_PROMPT").as_deref(), Some("0"));
        }
    }

    #[test]
    fn the_sign_in_in_an_address_is_never_said() {
        assert_eq!(
            git_message(
                b"fatal: unable to access 'https://me:s3cret@forge.com/a/b.git/': no route"
            ),
            "unable to access 'https://forge.com/a/b.git/': no route"
        );
        assert_eq!(
            without_sign_in("http://tok@a.b https://x:p@ss@c.d/e@f then g@h"),
            "http://a.b https://c.d/e@f then g@h"
        );
        for kept in ["ssh://git@a.b/c", "git@a.b:c", "https://a.b/c@d", "://", ""] {
            assert_eq!(without_sign_in(kept), kept);
        }
    }

    /// A git stopped at its limit takes its lock with it: one left behind
    /// would refuse every later command in the checkout.
    #[cfg(unix)]
    #[test]
    fn a_git_stopped_at_its_limit_leaves_no_index_lock() {
        use crate::project::testing::{git, repo_with_worktree};
        use std::os::unix::fs::PermissionsExt as _;
        let (main, _) = repo_with_worktree("stopped-git");
        let (hook, began) = (main.join(".git/hooks/pre-commit"), main.join("began"));
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        let script = format!("#!/bin/sh\ntouch '{}'\nsleep 30\n", began.display());
        std::fs::write(&hook, script).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(main.join("sub/a.txt"), "changed").unwrap();
        let out = output_within(
            act(&main).args(["commit", "-qam", "two"]),
            Duration::from_secs(2),
        );
        assert!(matches!(out, Err(crate::process::Failure::TimedOut(_))));
        assert!(began.exists(), "the commit was under way");
        assert!(!main.join(".git/index.lock").exists());
        std::fs::remove_file(&hook).unwrap();
        git(&main, &["commit", "-qam", "two"]);
        let _ = std::fs::remove_dir_all(main.parent().unwrap());
    }

    #[test]
    fn git_complaints_are_trimmed_to_the_sentence() {
        assert_eq!(
            git_message(b"fatal: '/a/b' already exists\nhint: use --force\n"),
            "'/a/b' already exists"
        );
        // Two callers now, so the fallback cannot name one of the two things
        // git was asked to do.
        assert_eq!(git_message(b""), "git refused, and said nothing about why.");
    }
}
