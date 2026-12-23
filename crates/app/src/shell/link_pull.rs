//! *Link pull request…* on an issue: the dialog that names what its work
//! delivered, and the link it makes once the forge has shown that pull
//! request to be of the project's own repository.

use super::Shell;
use gpui::{Context, Subscription, Window};
use onehand_core::connector::{Connector, PullRequest};
use onehand_core::issues::drive::{Applied, Change};
use onehand_core::issues::pulls::Typed;
use onehand_core::issues::{Holder, PullRef};
use std::path::PathBuf;

/// The result a pull request is linked to: what `by` delivered on issue
/// `number` of the project at `root`.
pub(crate) struct Linked {
    pub(crate) root: PathBuf,
    pub(crate) number: u64,
    /// The issue's title, which the dialog names it by.
    pub(crate) title: String,
    pub(crate) by: Holder,
    /// The pull request it names now, which the dialog opens on.
    pub(crate) current: Option<PullRef>,
    /// Whether a merge closes the issue now.
    pub(crate) closes: bool,
    /// A forge closes the issue, so no merge asks to.
    pub(crate) closes_itself: bool,
}

/// The dialog's fields.
pub(crate) struct LinkPullDraft {
    pub(crate) on: Linked,
    /// The pull request's number or address.
    pub(crate) typed: onehand_ui::TextBox,
    /// Those the lookup found, to pick from.
    pub(crate) found: Vec<PullRequest>,
    /// *Close issue when merged* is ticked: as it stands until a person turns it.
    pub(crate) closes: bool,
    /// The forge is being asked, or the link written.
    pub(crate) linking: bool,
    /// The forges to find it on; a test puts its own.
    pub(crate) connectors: &'static [&'static dyn Connector],
    /// What refused the last try, until what is typed changes.
    pub(crate) error: Option<String>,
    _typing: Subscription,
}

impl Shell {
    pub(crate) fn link_pull_draft(&self) -> Option<&LinkPullDraft> {
        self.link_pull_draft.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn link_pull_draft_mut(&mut self) -> Option<&mut LinkPullDraft> {
        self.link_pull_draft.as_mut()
    }

    /// Open the dialog on `on`, those `found` offered.
    pub(crate) fn open_link_pull(
        &mut self,
        on: Linked,
        found: Vec<PullRequest>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.link_pull_draft.is_some() {
            return;
        }
        self.remember_focus(window, cx);
        let typed = onehand_ui::TextBox::new(window, cx, |b| b.placeholder("81 or its address"));
        if let Some(current) = &on.current {
            typed.set_value(current.number.to_string(), window, cx);
        }
        let typing = onehand_ui::on_typed_in(&typed, window, cx, |shell: &mut Self, _, _, cx| {
            if let Some(draft) = shell.link_pull_draft.as_mut() {
                draft.error = None;
            }
            cx.notify();
        });
        typed.focus_handle(cx).focus(window, cx);
        self.link_pull_draft = Some(LinkPullDraft {
            closes: on.closes,
            on,
            typed,
            found,
            linking: false,
            connectors: crate::features::connectors(),
            error: None,
            _typing: typing,
        });
        cx.notify();
    }

    /// One of those found, picked.
    pub(crate) fn pick_link_pull(
        &mut self,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(draft) = self.link_pull_draft.as_mut().filter(|d| !d.linking) {
            draft.error = None;
            draft.typed.set_value(number.to_string(), window, cx);
            cx.notify();
        }
    }

    /// The dialog's *Close issue when merged* is ticked when `on`.
    pub(crate) fn tick_link_closes(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(draft) = self.link_pull_draft.as_mut().filter(|d| !d.linking) {
            draft.closes = on;
            cx.notify();
        }
    }

    /// Close the dialog, refused while its link is on its way: the answer is
    /// said on it, so it stays until that answer lands.
    pub(crate) fn cancel_link_pull(&mut self, cx: &mut Context<Self>) {
        if self.link_pull_draft.as_ref().is_some_and(|d| d.linking) {
            return;
        }
        if self.link_pull_draft.take().is_some() {
            cx.notify();
        }
    }

    /// *Link*: find what is typed on the forge, then name it as what the
    /// work delivered. What refuses it is said on the dialog, which stays.
    pub(crate) fn commit_link_pull(&mut self, cx: &mut Context<Self>) {
        let file = (self.link_pull_draft.as_ref())
            .and_then(|draft| self.issues_file(&draft.on.root, cx))
            .map(|kept| kept.file.clone());
        let Some(draft) = self.link_pull_draft.as_mut().filter(|d| !d.linking) else {
            return;
        };
        let ready = Typed::read(&draft.typed.value(cx))
            .and_then(|typed| Ok((typed, file.ok_or("Its project is not kept here")?)));
        let (typed, file) = match ready {
            Ok(ready) => ready,
            Err(why) => {
                draft.error = Some(why);
                return cx.notify();
            }
        };
        draft.linking = true;
        draft.error = None;
        let (root, number, by) = (draft.on.root.clone(), draft.on.number, draft.on.by.clone());
        let closes = draft.closes && !draft.on.closes_itself;
        let connectors = draft.connectors;
        cx.spawn(async move |shell, cx| {
            let at = root.clone();
            let found = cx
                .background_executor()
                .spawn(async move { typed.find_blocking(connectors, &at) })
                .await;
            let linked = match found {
                Ok(pull) => {
                    let change = Change::LinkPull {
                        number,
                        by,
                        pull,
                        closes: Some(closes),
                    };
                    crate::holds::write_told(&root, file, change, cx).await
                }
                Err(why) => Err(why),
            };
            let _ = shell.update(cx, |shell: &mut Self, cx| {
                let refused = match linked {
                    Ok(Applied::Stale(_)) => Some(
                        "The issue moved on meanwhile: close this and look at it again".to_string(),
                    ),
                    Ok(_) => None,
                    Err(why) => Some(why),
                };
                match (refused, shell.link_pull_draft.as_mut()) {
                    (Some(why), Some(draft)) => {
                        draft.linking = false;
                        draft.error = Some(why);
                    }
                    (Some(_), None) => {}
                    (None, _) => {
                        shell.link_pull_draft = None;
                        // One merged already closes its issue now.
                        cx.defer(crate::pulls::look);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
