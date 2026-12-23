//! What a run is asked to do, where it works, and the points it measures
//! itself from.

use crate::workflow::Mark;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// What a run is asked to do: a title, a body, and what the person starting
/// it asked of every step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Brief {
    pub title: String,
    pub body: String,
    pub instructions: Option<String>,
    /// What the work closes on the run's forge, as the forge names it
    /// (`#409`): the issue the brief was made from, when it is kept in step
    /// with one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closes: Option<String>,
}

/// How many of a branch's commits its pull request lists, the rest counted.
const PR_COMMITS_LISTED: usize = 20;

impl Brief {
    /// The title and body of the pull request a run of this brief opens,
    /// from the `commits` its branch adds, oldest first: one commit is the
    /// pull request, title and body, as a squash merge will keep it; several
    /// are the brief's title and a line each. Closing the issue is said once.
    pub fn pull_request_text(&self, commits: &[crate::git::branch::Commit]) -> (String, String) {
        let (title, mut body) = match commits {
            [one] => (one.subject.clone(), one.body.clone()),
            [] => (self.title.clone(), String::new()),
            many => {
                let mut lines: Vec<String> = many
                    .iter()
                    .take(PR_COMMITS_LISTED)
                    .map(|commit| format!("- {}", commit.subject))
                    .collect();
                if many.len() > PR_COMMITS_LISTED {
                    lines.push(format!("- and {} more", many.len() - PR_COMMITS_LISTED));
                }
                (self.title.clone(), lines.join("\n"))
            }
        };
        if let Some(closes) = &self.closes {
            let line = format!("Closes {closes}");
            if !body.contains(&line) {
                if !body.is_empty() {
                    body.push_str("\n\n");
                }
                body.push_str(&line);
            }
        }
        (title, body)
    }
}

/// Where a run works and with what, as chosen when it started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setup {
    /// The project it was started from.
    pub repo: PathBuf,
    /// Where its work is: the project itself, or the worktree made for it.
    pub dir: PathBuf,
    /// The branch made for it, on a worktree.
    pub branch: Option<String>,
    /// The configured agent it runs, by name; the default one when unset.
    pub agent: Option<String>,
    /// The project's check command, for a command step that names none.
    pub check: Option<String>,
    /// What the agent may do without asking; *Manual* when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<crate::chat::Permissions>,
    /// Whether the agent plans before it changes anything; off when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<bool>,
    /// An agent mode id the agent is put in before the first prompt, as
    /// written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The connector the branch goes to, by name; `None` where no forge
    /// serves the project, and then a step on the forge passes at once, the
    /// branch being the result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forge: Option<String>,
    /// The branch its pull request goes into: the one it was cut from, or
    /// the forge's default when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
}

impl Setup {
    /// The level and plan the run's agent works at: the ones named, else
    /// *Manual* without a plan.
    pub fn level(&self) -> (crate::chat::Permissions, bool) {
        (
            self.permissions.unwrap_or_default(),
            self.plan.unwrap_or(false),
        )
    }

    /// The agent mode id put in force as written.
    pub fn raw_mode(&self) -> Option<&str> {
        self.mode.as_deref()
    }
}

/// The points in the work a run measures from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    /// Where the current agent step's work is measured from.
    pub step_from: Option<Mark>,
    /// The commit a command last passed on.
    pub verified_at: Option<String>,
}
