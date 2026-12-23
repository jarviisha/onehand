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
/// of a dialog has in front of them.
pub fn git_message(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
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
