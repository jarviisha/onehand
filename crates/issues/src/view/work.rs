//! The work on the selected issue, as the view holds it: which task is in
//! hand, and the one read of that task's pull request.
//!
//! What the work waits on is core's to say; this keeps the answer the forge
//! gave and asks for it again only when a different task or run is in hand,
//! or when a person presses *Refresh*.

use super::IssuesView;
use gpui::{App, Context};
use onehand_core::connector::PullRequest;
use onehand_core::issues::work::{ByNumber, OnIssue};
use onehand_core::task::work::{PrSeen, read_pull_request_blocking};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What the forge said of a pull request, and which task and run it was
/// asked for: an answer that arrives for another pair is not this one's.
#[derive(Clone)]
pub(super) struct PrRead {
    /// The task and its run.
    pub(super) key: (String, String),
    /// `None` while the read is on its way.
    pub(super) read: Option<Result<Option<PullRequest>, String>>,
}

impl PrRead {
    /// What core is told of the read.
    pub(super) fn seen(&self) -> PrSeen<'_> {
        match &self.read {
            None => PrSeen::Unread,
            Some(Ok(pr)) => PrSeen::Read(pr.as_ref()),
            Some(Err(why)) => PrSeen::Failed(why),
        }
    }
}

impl IssuesView {
    /// The work on issue `number` of `root` as the tasks stand, and the read
    /// of its pull request when one has been asked for, which this asks for
    /// if the task in hand is not the one it last asked about.
    pub(super) fn work_on(
        &mut self,
        root: &Path,
        number: u64,
        cx: &mut Context<Self>,
    ) -> (OnIssue, Option<PrRead>) {
        let mut by_number = match self.files.get(root) {
            Some(kept) => (self.work_of)(&kept.file, cx),
            None => Default::default(),
        };
        let work = by_number.remove(&number).unwrap_or(OnIssue {
            in_hand: None,
            earlier: Vec::new(),
            earlier_left_out: 0,
        });
        let Some(ask) = work.in_hand.as_ref().and_then(|w| w.pull_request.clone()) else {
            return (work, None);
        };
        let key = (ask.task.clone(), ask.run.clone());
        if self.pr.as_ref().is_none_or(|read| read.key != key) {
            self.pr = Some(PrRead {
                key: key.clone(),
                read: None,
            });
            let connectors = self.connectors;
            let key = key.clone();
            cx.spawn(async move |view, cx| {
                let read = cx
                    .background_executor()
                    .spawn(async move { read_pull_request_blocking(connectors, &ask) })
                    .await;
                let _ = view.update(cx, |view: &mut Self, cx| view.landed(&key, read, cx));
            })
            .detach();
        }
        let pr = self.pr.clone().filter(|read| read.key == key);
        (work, pr)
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
        if let Some(held) = self.pr.as_mut().filter(|held| held.key == *key) {
            held.read = Some(read);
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

    /// Read the pull request again, the next time the issue is drawn.
    pub(super) fn refresh_pr(&mut self, cx: &mut Context<Self>) {
        self.pr = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
