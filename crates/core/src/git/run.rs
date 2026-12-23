//! Starting git: the one command builder core uses, how long a command may
//! take, and git's own words made fit to show.

use crate::process::output_within;
use std::path::Path;
use std::time::Duration;

/// How long a question git answers from the repository alone may take.
pub(crate) const LOCAL_LIMIT: Duration = Duration::from_secs(30);

/// How long a fetch may take. A large repository over a slow link is a
/// legitimate few minutes; an hour is a network that has gone away.
pub const FETCH_LIMIT: Duration = Duration::from_secs(300);

/// `git -C <root>`, with every way git has of asking a person for something
/// switched off.
pub(crate) fn git(root: &Path) -> std::process::Command {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("-C").arg(root).env("GIT_TERMINAL_PROMPT", "0");
    cmd
}

/// `git -C <dir> <args>`, answering with what it printed, trimmed.
pub(crate) fn read_blocking(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out =
        output_within(git(dir).args(args), LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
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
