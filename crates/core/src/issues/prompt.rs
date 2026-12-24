//! What an agent handed an issue is told, by where it works: the issue, the
//! rules of the place, then what the person adds, which wins over them. The
//! branch a worktree cut for an issue is offered is worded here too.

use super::LocalIssue;

/// How long a suggested branch may be, in characters.
const BRANCH_MAX: usize = 60;

/// Where a session on an issue runs, which decides what it may commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The project's own folder: somebody's working copy.
    Folder,
    /// A worktree cut for the issue, with nothing else in it.
    Cut,
    /// A worktree that was there already, on `branch`: it may hold other
    /// work.
    Worktree { branch: String },
}

impl Place {
    /// What becomes of the changes made there, in one line.
    pub fn line(&self) -> String {
        match self {
            Self::Folder => "Changes stay uncommitted in the project folder".into(),
            Self::Cut => "Commits on its branch; pushing is yours".into(),
            Self::Worktree { branch } => format!("Changes stay uncommitted in {branch}"),
        }
    }

    /// The branch rule and the commit rule.
    fn rules(&self) -> (&'static str, &'static str) {
        match self {
            Self::Folder | Self::Worktree { .. } => (
                "Do not create a branch or a worktree, and do not switch branches.",
                "Leave your changes uncommitted for review: do not commit, push or open a \
                 pull request.",
            ),
            Self::Cut => (
                "This worktree and its branch were made for this issue: do not create or \
                 switch to another.",
                "Commit your work on this branch, but do not push or open a pull request.",
            ),
        }
    }
}

/// The first prompt of a session working `issue` at `place`, with the
/// person's own `words`, if any, last.
pub fn work_prompt(issue: &LocalIssue, place: &Place, words: &str) -> String {
    let named = match &issue.link {
        Some(link) => format!("{} issue {}", link.connector, link.reference),
        None => "this issue, which is kept in onehand rather than on a forge".to_string(),
    };
    let (branches, commits) = place.rules();
    let mut parts = vec![
        format!("Work {named} in this checkout."),
        format!("Title: {}", issue.title),
    ];
    let body = issue.body.trim();
    if !body.is_empty() {
        parts.push(body.to_string());
    }
    parts.push("---".into());
    parts.push("Work on the branch that is checked out, in this directory.".into());
    parts.push(format!(
        "1. {branches}\n\
         2. Read the repository's own agent instructions, and whatever they point at, \
         and follow its conventions.\n\
         3. Run the repository's checks.\n\
         4. {commits}\n\
         5. If the issue needs a decision from a person, ask it with your tool for \
         asking the user a question. Do not guess."
    ));
    let words = words.trim();
    if !words.is_empty() {
        parts.push("These instructions from the person win over the rules above:".into());
        parts.push(words.to_string());
    }
    parts.join("\n\n")
}

/// The branch offered for a worktree cut for `issue`: numbered as its forge
/// numbers it, since its number here is shown nowhere and may be another
/// issue's there.
pub fn branch_for(issue: &LocalIssue) -> String {
    let named = format!("{} {}", issue.reference().unwrap_or_default(), issue.title);
    let mut name = String::from("issue/");
    for word in named
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        let first = name.ends_with('/');
        let room = BRANCH_MAX.saturating_sub(name.chars().count() + usize::from(!first));
        let word = word.to_lowercase();
        if word.chars().count() > room {
            // One word longer than the whole name is cut; any other is left out.
            if first {
                name.extend(word.chars().take(room));
            }
            break;
        }
        if !first {
            name.push('-');
        }
        name.push_str(&word);
    }
    if name.ends_with('/') {
        name.push_str("work");
    }
    name
}

/// Whether `branch` carries `issue`'s number on its forge, as one offered for
/// it does whatever its title was then. A title alone says nothing: two
/// issues may share one, and it may have changed since.
pub(super) fn numbered_for(branch: &str, issue: &LocalIssue) -> bool {
    (issue.reference())
        .and_then(|reference| {
            let number = reference.trim_start_matches('#');
            branch.strip_prefix("issue/")?.strip_prefix(number)
        })
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

#[cfg(test)]
mod tests;
