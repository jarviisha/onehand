//! Keeping a project's own issues in step with a forge's, both ways.
//!
//! **A three-way merge, per field, against what both sides last agreed on.**
//! Each linked issue remembers the [`Snapshot`] its last settled sync ended on,
//! and a sync compares both sides to it: a field only one side changed takes
//! that side's value, one both sides changed to the same thing is settled, and
//! one both changed differently is a **conflict** — nothing about that issue
//! moves either way until a person picks a side. Labels are a set and merge
//! without conflict: what either side added is added, what either removed is
//! removed. Whole-issue "last writer wins" was the alternative, and it loses a
//! change silently whenever two people touch different fields of one issue.
//!
//! **What comes in and what goes out are not symmetric, by decision.** Every
//! open issue on the forge is imported. An issue written here is never sent
//! anywhere until somebody publishes it: what is written in onehand is private
//! until a person says otherwise, and an app that published notes on its own
//! schedule would be one nobody could write drafts in.

use super::{Issues, Link, LocalIssue, Note, OpenAs, Snapshot, State};
use crate::connector::{Connector, RemoteIssue, SyncListing};
use std::collections::HashSet;
use std::path::Path;

/// How many open issues a sync imports. A repository with more open issues
/// than this is imported up to it, and the report says so.
pub const SYNC_CAP: usize = 500;

/// What a sync did, for the line that says so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub imported: usize,
    pub pulled: usize,
    pub pushed: usize,
    /// Issues left waiting for a person, this sync's and earlier ones'.
    pub conflicts: usize,
    /// Whether the forge had more open issues than [`SYNC_CAP`], so some were
    /// not brought in.
    pub cut: bool,
    /// What could not be done, one line per issue. A failure on one issue
    /// never stops the rest.
    pub failures: Vec<String>,
}

/// A field of an issue two sides can disagree about. Labels are not one: they
/// merge as a set and never conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Description,
    State,
}

impl Field {
    /// Set this field of `into` to what `from` says.
    pub(crate) fn take(self, into: &mut Snapshot, from: &Snapshot) {
        match self {
            Self::Title => into.title = from.title.clone(),
            Self::Description => into.body = from.body.clone(),
            Self::State => into.open = from.open,
        }
    }
}

impl LocalIssue {
    /// Take what `from` says of this issue, noting a change of state, since
    /// one made on the forge is as much a part of its history as one made here.
    ///
    /// **A changed title or body takes back its acceptance.** An unheld issue
    /// at *Ready*, or at *In progress* after a start that failed, goes back to
    /// *New*: what a person accepted to run is not what it says now. Labels
    /// never do.
    pub(super) fn apply(&mut self, said: &Snapshot, from: &str, now: u64) {
        if self.open != said.open {
            self.landed(said.open, from, now);
        }
        let text = |s: &Snapshot| {
            let s = s.clone().normalized();
            (s.title, s.body)
        };
        let changed = text(&self.snapshot()) != text(said);
        self.title = said.title.clone();
        self.body = said.body.clone();
        self.labels = said.labels.clone();
        let accepted = matches!(
            self.state(),
            State::Open(OpenAs::Ready | OpenAs::InProgress)
        );
        if changed && accepted && self.held.is_none() {
            let text = format!("Changed on {from} {}", super::state::UNACCEPTED);
            self.mark(State::Open(OpenAs::New), text, now);
        }
    }
}

/// The result of merging one issue's two sides against their common ancestor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merge {
    /// Every field both sides agree on or only one side changed, and this
    /// side's value for the fields in conflict.
    pub(crate) merged: Snapshot,
    /// The fields both sides changed differently.
    pub conflicts: Vec<Field>,
}

/// Merge `ours` and `theirs` against `base`, field by field.
pub fn merge(base: &Snapshot, ours: &Snapshot, theirs: &Snapshot) -> Merge {
    let mut conflicts = Vec::new();
    let title = field(
        &base.title,
        &ours.title,
        &theirs.title,
        Field::Title,
        &mut conflicts,
    );
    let body = field(
        &base.body,
        &ours.body,
        &theirs.body,
        Field::Description,
        &mut conflicts,
    );
    let open = field(
        &base.open,
        &ours.open,
        &theirs.open,
        Field::State,
        &mut conflicts,
    );
    Merge {
        merged: Snapshot {
            title,
            body,
            open,
            labels: labels(&base.labels, &ours.labels, &theirs.labels),
        },
        conflicts,
    }
}

fn field<T: PartialEq + Clone>(
    base: &T,
    ours: &T,
    theirs: &T,
    name: Field,
    conflicts: &mut Vec<Field>,
) -> T {
    if ours == base || ours == theirs {
        theirs.clone()
    } else if theirs == base {
        ours.clone()
    } else {
        conflicts.push(name);
        ours.clone()
    }
}

/// Labels as a set: what either side added is in, what either side removed is
/// out. In this side's order, then whatever the forge added.
fn labels(base: &[String], ours: &[String], theirs: &[String]) -> Vec<String> {
    let removed: HashSet<&String> = base
        .iter()
        .filter(|l| !ours.contains(l) || !theirs.contains(l))
        .collect();
    let mut out: Vec<String> = Vec::new();
    for label in ours.iter().chain(theirs) {
        if !removed.contains(label) && !out.contains(label) {
            out.push(label.clone());
        }
    }
    out
}

/// Keep the issues in `file` in step with `connector`'s, for the project at
/// `root`. Blocking — it asks the forge — and done under the issue file's
/// lock, so nothing else can write the file while a sync is between reading it
/// and writing it back.
// ponytail: the lock is held across the forge's calls, so an edit made during
// a sync waits for it; per-issue locking if a sync ever takes long enough to
// be felt.
pub fn sync_blocking(
    file: &Path,
    root: &Path,
    connector: &dyn Connector,
    now: u64,
) -> Result<(Issues, Report), String> {
    super::update_blocking(file, |issues| {
        let since = (issues.last_synced > 0).then_some(issues.last_synced);
        let SyncListing {
            mut open,
            mut changed,
        } = connector.issues_for_sync_blocking(root, since, SYNC_CAP + 1)?;
        let cut = open.len() > SYNC_CAP;
        open.truncate(SYNC_CAP);
        // Everything that changed is known only from a sync point, and only if
        // that list was not cut; otherwise each closed issue is asked about.
        let complete = since.is_some() && changed.len() <= SYNC_CAP;
        changed.truncate(SYNC_CAP);
        let mut seen = HashSet::new();
        let remote: Vec<RemoteIssue> = changed
            .into_iter()
            .chain(open)
            .filter(|r| seen.insert(r.key.clone()))
            .collect();
        let (mut report, unasked) = reconcile(issues, root, connector, &remote, complete, now);
        report.cut = cut;
        // Every linked issue was listed or asked about, so the point can move
        // on — unless one could not be asked, which the next sync must ask
        // about again rather than read as unchanged. A push that failed does
        // not hold it: that issue's `base` is held instead, and it is retried
        // from there.
        if !unasked {
            issues.last_synced = now;
        }
        Ok(report)
    })
}

/// The sync itself, over what the forge listed: every open issue, and every
/// issue changed since the last sync whatever its state.
fn reconcile(
    issues: &mut Issues,
    root: &Path,
    connector: &dyn Connector,
    remote: &[RemoteIssue],
    complete: bool,
    now: u64,
) -> (Report, bool) {
    let name = connector.name();
    let mut report = Report::default();
    let mut unasked = false;
    for issue in issues.issues.iter_mut() {
        let Some(link) = issue.link_on(name) else {
            continue;
        };
        let listed = remote.iter().find(|r| r.key == link.key);
        let theirs = match listed {
            Some(r) => r.snapshot.clone(),
            // Not listed, closed on both sides at the last look, and the forge
            // listed everything changed since then: its side is still what was
            // agreed, and only a change made here has anywhere to go.
            None if complete && !issue.open && !link.base.open => link.base.clone(),
            // Otherwise it changed there, closed, or went, or the listing
            // cannot say — and only asking does.
            None => match connector.issue_blocking(root, &link.key) {
                Ok(Some(r)) => r.snapshot,
                Ok(None) => {
                    let reference = link.reference.clone();
                    issue.link = None;
                    issue.notes.push(Note {
                        at: now,
                        text: format!(
                            "{reference} is no longer on {name}; this issue is kept here, \
                             no longer in step with it."
                        ),
                        session: None,
                    });
                    continue;
                }
                Err(why) => {
                    report.failures.push(format!("{}: {why}", link.reference));
                    unasked = true;
                    continue;
                }
            },
        };
        step(
            issue,
            root,
            connector,
            theirs.normalized(),
            now,
            &mut report,
        );
    }

    let linked: HashSet<String> = issues
        .issues
        .iter()
        .filter_map(|i| i.link_on(name))
        .map(|l| l.key.clone())
        .collect();
    // Only open issues are brought in: a closed one was listed because it
    // changed, and it is followed only if it was already linked.
    for r in remote
        .iter()
        .filter(|r| r.snapshot.open && !linked.contains(&r.key))
    {
        import(issues, name, r, now);
        report.imported += 1;
    }
    report.conflicts = issues
        .issues
        .iter()
        .filter(|i| i.link.as_ref().is_some_and(|l| l.conflict.is_some()))
        .count();
    (report, unasked)
}

/// Bring one linked issue into step with what the forge says of it.
fn step(
    issue: &mut LocalIssue,
    root: &Path,
    connector: &dyn Connector,
    theirs: Snapshot,
    now: u64,
    report: &mut Report,
) {
    let Some(link) = issue.link.as_ref() else {
        return;
    };
    let (key, base, reference) = (link.key.clone(), link.base.clone(), link.reference.clone());
    let ours = issue.snapshot();
    let merge = merge(&base, &ours, &theirs);
    if !merge.conflicts.is_empty() {
        // What merged cleanly still lands here; the fields in conflict keep
        // this side's value, and the forge's side is kept to decide against.
        if !merge.merged.same_as(&ours) {
            issue.apply(&merge.merged, connector.name(), now);
            issue.updated = now;
        }
        if let Some(link) = issue.link.as_mut() {
            link.conflict = Some(theirs);
        }
        return;
    }
    if !merge.merged.same_as(&ours) {
        issue.apply(&merge.merged, connector.name(), now);
        issue.updated = now;
        report.pulled += 1;
    }
    if !merge.merged.same_as(&theirs) {
        if let Err(why) = connector.update_issue_blocking(root, &key, &theirs, &merge.merged) {
            // The ancestor is left where it was, so the next sync sees this
            // side's change as still to be sent and tries again.
            report.failures.push(format!("{reference}: {why}"));
            if let Some(link) = issue.link.as_mut() {
                link.conflict = None;
            }
            return;
        }
        report.pushed += 1;
    }
    if let Some(link) = issue.link.as_mut() {
        link.base = merge.merged;
        link.conflict = None;
    }
}

/// Take a forge's issue in as a new local one, linked to it.
fn import(issues: &mut Issues, connector: &str, remote: &RemoteIssue, now: u64) {
    let said = remote.snapshot.clone().normalized();
    let number = issues.take_number();
    issues.issues.push(LocalIssue {
        number,
        title: said.title.clone(),
        body: said.body.clone(),
        open: said.open,
        open_as: None,
        closed_as: None,
        labels: said.labels.clone(),
        created: now,
        updated: now,
        notes: Vec::new(),
        link: Some(Link {
            connector: connector.to_string(),
            key: remote.key.clone(),
            reference: remote.reference.clone(),
            base: said,
            conflict: None,
        }),
        imported_from: Some(connector.to_string()),
        held: None,
    });
}

/// Send issue `number` to `connector` as a new issue there, and link the two.
/// What is written here stays here until this is asked for.
pub fn publish_blocking(
    file: &Path,
    root: &Path,
    connector: &dyn Connector,
    number: u64,
) -> Result<String, String> {
    super::update_blocking(file, |issues| {
        let issue = issues.find_mut(number)?;
        if let Some(link) = &issue.link {
            return Err(format!(
                "#{number} is already {} on {}.",
                link.reference, link.connector
            ));
        }
        let made = connector.create_issue_blocking(root, &issue.snapshot())?;
        let reference = made.reference.clone();
        issue.link = Some(Link {
            connector: connector.name().to_string(),
            key: made.key,
            reference: made.reference,
            base: made.snapshot.normalized(),
            conflict: None,
        });
        Ok(reference)
    })
    .map(|(_, reference)| reference)
}

#[cfg(test)]
mod tests;
