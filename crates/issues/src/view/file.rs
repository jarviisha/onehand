//! Writing a project's issues file: every change goes through one
//! read-change-write off the UI loop, and the file shared by every view of
//! it takes what was written and syncs it.

use super::IssuesView;
use crate::IssuesEvent;
use gpui::{AnyWindowHandle, Context, Window};
use onehand_core::issues::drive::{Change, Signal, moves_selection};
use std::path::{Path, PathBuf};

impl IssuesView {
    /// Keep the active project in step with its forge, if it is kept in step
    /// with one. `now` for a sync something asked for.
    pub(super) fn sync(&mut self, now: bool, cx: &mut Context<Self>) {
        if let Some(file) = self.state_mut().map(|state| state.file.clone()) {
            file.update(cx, |file, cx| file.sync(now, cx));
        }
    }

    /// Start or stop keeping the active project in step with its forge.
    pub(super) fn set_syncing(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(forge) = self.forge(cx) else {
            return;
        };
        self.change_now(Change::SyncWith(on.then(|| forge.name().to_string())), cx);
    }

    /// Send issue `number` to the forge, which is the only way anything written
    /// here reaches it.
    pub(super) fn publish(&mut self, number: u64, cx: &mut Context<Self>) {
        let Some((root, _)) = self.file() else {
            return;
        };
        let Some(file) = self.state_mut().map(|state| state.file.clone()) else {
            return;
        };
        self.publish_asked = Some((root, number));
        file.update(cx, |file, cx| file.publish(number, cx));
    }

    /// Settle issue `number`'s conflict one way or the other, then sync so the
    /// decision reaches the forge.
    pub(super) fn resolve(&mut self, number: u64, keep_mine: bool, cx: &mut Context<Self>) {
        self.change_now(Change::Resolve { number, keep_mine }, cx);
    }

    /// Make a change to the active project's issues, show it at once and
    /// write it after; a write that fails is said once, and the newest one
    /// failing puts back what is on disk.
    pub(super) fn change_now(&mut self, change: Change, cx: &mut Context<Self>) {
        self.show(&change, cx);
        self.write(change, false, cx);
    }

    fn show(&mut self, change: &Change, cx: &mut Context<Self>) {
        if let Some(file) = self.state_mut().map(|state| state.file.clone()) {
            file.update(cx, |file, cx| file.show(change, cx));
        }
    }

    /// [`Self::change_now`], and once it is written tell the shell `event`
    /// of the project's root, from `window`.
    pub(super) fn change_told(
        &mut self,
        change: Change,
        event: impl FnOnce(PathBuf) -> IssuesEvent,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.show(&change, cx);
        let key = self.write(change, false, cx);
        if let Some((root, of)) = key
            && let Some(asked) = self.asked.get_mut(&(root.clone(), of))
        {
            asked.then = Some((event(root), window.window_handle()));
        }
    }

    /// Make a change to the active project's issues and write it, then show
    /// what is now kept — selecting the issue the change names, if any. The
    /// project's form waits on its *Save* meanwhile. With `queue`, the issue
    /// it names is then queued to run as its title and body say, asked in
    /// the window given, once the write lands.
    pub(super) fn change_then(
        &mut self,
        change: Change,
        queue: Option<((String, String), AnyWindowHandle)>,
        cx: &mut Context<Self>,
    ) {
        if let Some(state) = self.state_mut() {
            state.writing = true;
        }
        cx.notify();
        let key = self.write(change, true, cx);
        if let Some(asked) = key.and_then(|key| self.asked.get_mut(&key)) {
            asked.queue = queue;
        }
    }

    /// The whole read-change-write happens off the UI loop in one call, after
    /// every change made before it, so it is made against what is on disk
    /// rather than against the copy on screen; on a project kept in step with
    /// its forge it is then synced straight away. What it came to is heard in
    /// [`Self::heard`].
    fn write(
        &mut self,
        change: Change,
        waited: bool,
        cx: &mut Context<Self>,
    ) -> Option<(PathBuf, u64)> {
        let (root, _) = self.file()?;
        let (file, picked) = self
            .state_mut()
            .map(|state| (state.file.clone(), state.selected))?;
        let of = file.update(cx, |file, cx| file.write(change, cx));
        let asked = Asked {
            waited,
            picked,
            queue: None,
            then: None,
        };
        self.asked.insert((root.clone(), of), asked);
        Some((root, of))
    }

    /// What `root`'s file said.
    ///
    /// Only the newest change's write moves the selection to the issue it
    /// names, and only while the person has picked nothing else since it was
    /// made and no draft is open: an older one landing would take them back.
    /// A refused change keeps the form open with what was typed in it: a
    /// refusal is something to correct, not a reason to start again.
    pub(super) fn heard(&mut self, root: &Path, signal: &Signal, cx: &mut Context<Self>) {
        match signal {
            Signal::Wrote { of, done } => {
                let Some(asked) = self.asked.remove(&(root.to_path_buf(), *of)) else {
                    return;
                };
                let Some(state) = self.roots.get_mut(root) else {
                    return;
                };
                let newest = state.file.read(cx).newest(*of);
                if asked.waited {
                    state.writing = false;
                }
                match done {
                    Ok(number) => {
                        if asked.waited {
                            state.form = None;
                        }
                        let open = state.form.is_some();
                        if let Some(to) = moves_selection(
                            newest,
                            number.issue(),
                            asked.picked,
                            state.selected,
                            open,
                        ) {
                            state.selected = Some(to);
                        }
                        self.status = None;
                        if let Some((event, window)) = asked.then.filter(|_| number.wrote()) {
                            let tell = self.tell.clone();
                            cx.defer(move |cx| {
                                let _ = window.update(cx, |_, window, cx| tell(event, window, cx));
                            });
                        }
                        if let (Some((seen, window)), Some(number)) = (asked.queue, number.issue())
                        {
                            let (tell, root) = (self.tell.clone(), root.to_path_buf());
                            let event = IssuesEvent::Queue {
                                root,
                                number,
                                seen,
                                saved: true,
                            };
                            // Told once this view is no longer being updated:
                            // the shell reaches back into it.
                            cx.defer(move |cx| {
                                let _ = window.update(cx, |_, window, cx| tell(event, window, cx));
                            });
                        }
                    }
                    Err(why) => self.failed = Some(("Saving the issue", why.clone())),
                }
            }
            Signal::PublishFailed { number, why } => {
                if self.publish_asked.as_ref() == Some(&(root.to_path_buf(), *number)) {
                    self.failed = Some(("Publishing the issue", why.clone()));
                }
            }
        }
        cx.notify();
    }
}

/// A change this view made, waiting for its write: whether its form waits on
/// it, and what was selected when it was made.
pub(super) struct Asked {
    waited: bool,
    picked: Option<u64>,
    /// What to queue the issue it names as, and the window that asked.
    queue: Option<((String, String), AnyWindowHandle)>,
    /// What to tell the shell once it is written, and the window to say it
    /// from.
    then: Option<(IssuesEvent, AnyWindowHandle)>,
}

#[cfg(test)]
mod tests;
