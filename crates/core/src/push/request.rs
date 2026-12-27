//! The pull request of a branch being pushed: the one open from it, or a
//! draft to open once the push has landed.
//!
//! **One is looked for before each is opened**, and again where opening it
//! got no answer: a call cut off may have made it all the same.

use super::Plan;
use crate::base::{self, ORIGIN};
use crate::connector::{Connector, PullRequest};
use crate::git::branch::branch_commits_blocking;
use crate::workflow::Brief;
use std::path::Path;

/// Where the pull request of a branch stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// None is this branch's to have: no forge serves the project, it is the
    /// branch work goes into, or it adds nothing to it.
    NotOffered,
    /// None is open: a draft can be, begun from these words.
    None { title: String, body: String },
    /// This one is, and a push brings it up to date.
    Open {
        number: u64,
        title: String,
        url: String,
    },
    /// More than one is, so which it updates is not said.
    Several(usize),
    /// The forge could not be read, and why.
    Unread(String),
}

/// Where the pull request of the branch in `plan` stands. Blocking, on the
/// network.
pub fn look_blocking(
    folder: &Path,
    plan: &Plan,
    connectors: &[&'static dyn Connector],
) -> Standing {
    if plan.base {
        return Standing::NotOffered;
    }
    let Some(forge) = base::forge_for(ORIGIN, folder, connectors) else {
        return Standing::NotOffered;
    };
    match forge.open_pull_requests_blocking(folder, &plan.branch) {
        Err(why) => return Standing::Unread(why),
        Ok(open) => match &open[..] {
            [] => {}
            [one] => {
                return Standing::Open {
                    number: one.number,
                    title: one.title.clone(),
                    url: one.url.clone(),
                }
            }
            more => return Standing::Several(more.len()),
        },
    }
    let commits = match branch_commits_blocking(folder, &plan.commit, &plan.branch) {
        Ok(commits) => commits,
        Err(why) => return Standing::Unread(why),
    };
    // Of several commits, the first says best what the work set out to do.
    let Some(first) = commits.first() else {
        return Standing::NotOffered;
    };
    let brief = Brief {
        title: first.subject.clone(),
        body: String::new(),
        instructions: None,
        closes: None,
    };
    let (title, body) = brief.pull_request_text(&commits);
    Standing::None { title, body }
}

/// Open a draft saying `title` and `body` from the branch in `plan`, which is
/// on `origin`, or find the one open already: its number. Blocking, on the
/// network.
pub fn open_blocking(
    folder: &Path,
    plan: &Plan,
    (title, body): (&str, &str),
    connectors: &[&'static dyn Connector],
) -> Result<u64, String> {
    let forge = base::forge_for(ORIGIN, folder, connectors)
        .ok_or("No forge onehand knows serves this project")?;
    let open = || -> Result<Option<PullRequest>, String> {
        Ok(forge
            .open_pull_requests_blocking(folder, &plan.branch)?
            .into_iter()
            .next())
    };
    if let Some(one) = open()? {
        return Ok(one.number);
    }
    let into = plan.chosen.as_deref();
    let made = forge.open_pull_request_blocking(folder, &plan.branch, into, title, body);
    match (open(), made) {
        (Ok(Some(one)), _) => Ok(one.number),
        (_, Err(why)) => Err(why),
        (Ok(None), Ok(())) => Err("it was opened and is not listed yet".to_string()),
        (Err(why), Ok(())) => Err(format!("it was opened, and could not be read back: {why}")),
    }
}

#[cfg(test)]
pub(crate) mod tests;
