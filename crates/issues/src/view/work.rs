//! The work on the selected issue, as the view holds it: which task is in
//! hand, and the one read of that task's pull request.
//!
//! What the work waits on is core's to say; this keeps the answer the forge
//! gave and asks for it again only when a different task or run is in hand,
//! when the issue is opened again after another, or when a person presses
//! *Refresh*.

use super::IssuesView;
use crate::IssuesEvent;
use gpui::{App, Context, Window};
use onehand_core::connector::PullRequest;
use onehand_core::issues::work::{ByNumber, OnIssue};
use onehand_core::task::work::{Held, read_pull_request_blocking};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The read of a pull request, held with the task and run it was asked
/// for; whether an answer still stands is core's to say.
pub(super) use onehand_core::task::PrRead;

impl IssuesView {
    /// The work on issue `number` of `root` as the tasks stand, and the read
    /// of its pull request when one has been asked for, which this asks for
    /// if the task in hand is not the one it last asked about, or once
    /// another issue was opened in between.
    pub(super) fn work_on(
        &mut self,
        root: &Path,
        number: u64,
        cx: &mut Context<Self>,
    ) -> (OnIssue, Option<PrRead>) {
        if !self.pr_is_of(root, number) {
            self.pr = None;
            self.pr_issue = Some((root.to_path_buf(), number));
        }
        let mut by_number = match self.files.get(root) {
            Some(kept) => (self.work_of)(&kept.file, cx),
            None => Default::default(),
        };
        let work = by_number.remove(&number).unwrap_or_default();
        // What a free issue stands on is read by its address, for every view.
        let stands = (self.issues_of(root, cx))
            .and_then(|issues| issues.get(number)?.stands_on_pull())
            .is_some();
        let ask = (work.in_hand.as_ref()).and_then(|w| w.pull_request.clone());
        let Some(ask) = ask.filter(|_| !stands) else {
            return (work, None);
        };
        if self.pr.as_ref().is_none_or(|read| !read.stands_for(&ask)) {
            let read = PrRead::asked(&ask);
            let key = read.key.clone();
            self.pr = Some(read);
            let connectors = self.connectors;
            cx.spawn(async move |view, cx| {
                let read = cx
                    .background_executor()
                    .spawn(async move { read_pull_request_blocking(connectors, &ask) })
                    .await;
                let _ = view.update(cx, |view: &mut Self, cx| view.landed(&key, read, cx));
            })
            .detach();
        }
        (work, self.pr.clone())
    }

    /// Whether issue `number` of `root` is the one last drawn in full.
    pub(super) fn pr_is_of(&self, root: &Path, number: u64) -> bool {
        (self.pr_issue.as_ref()).is_some_and(|(at, n)| at == root && *n == number)
    }

    /// The forge's answer for the pull request of `key`: kept only if that
    /// is still the one in hand, since another selection may have replaced
    /// it while the read was on its way.
    pub(super) fn landed(
        &mut self,
        key: &(String, String),
        read: Result<Option<PullRequest>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.pr.as_mut().is_some_and(|held| held.land(key, read)) {
            cx.notify();
        }
    }

    /// The work on each issue of the project the tab shows, asked once for
    /// the whole list rather than once a row.
    pub(super) fn work_of_tab(&self, cx: &App) -> ByNumber {
        self.root
            .as_ref()
            .and_then(|root| self.files.get(root))
            .map(|kept| (self.work_of)(&kept.file, cx))
            .unwrap_or_default()
    }

    /// The work on each issue of each of `files`, asked once a file.
    pub(super) fn work_of_files<'a>(
        &self,
        files: impl Iterator<Item = &'a PathBuf>,
        cx: &App,
    ) -> HashMap<PathBuf, ByNumber> {
        let mut by_file = HashMap::new();
        for file in files {
            if !by_file.contains_key(file) {
                by_file.insert(file.clone(), (self.work_of)(file, cx));
            }
        }
        by_file
    }

    /// What holds issue `number` of `root`, as its file and the tasks say.
    pub(super) fn held(&self, root: &Path, number: u64, cx: &App) -> Held {
        let Some(kept) = self.files.get(root) else {
            return Held::Free;
        };
        let issues = self.issues_of(root, cx);
        let hold = issues.and_then(|issues| issues.get(number)?.held());
        let work = (self.work_of)(&kept.file, cx).remove(&number);
        work.unwrap_or_default().held(hold, &self.live)
    }

    /// Read the pull request again: the one the issue stands on, at `url`,
    /// now, any other the next time the issue is drawn.
    pub(super) fn refresh_pr(
        &mut self,
        url: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(url) = url {
            return self.tell_later(window, cx, move |_| IssuesEvent::ReadPull { url });
        }
        self.pr = None;
        cx.notify();
    }
}

#[cfg(test)]
pub(super) mod tests;
