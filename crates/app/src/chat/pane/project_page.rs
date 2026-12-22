use super::header::Archives;
use super::{ChatPane, ChatPaneEvent, ProjectFacts, build_chip, rel_time};
use crate::controls::Short as _;
use crate::page_parts::{count_of, page_head};
use crate::tokens::PAGE_PROSE;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};
use onehand_core::chat::ConvMeta;
use onehand_ui::Layout;
use std::path::{Path, PathBuf};
use std::rc::Rc;

mod host;
mod no_agent;
pub(super) use host::focus_rows as host_rows;
mod offload_box;

#[cfg(test)]
mod tests;

/// How many past conversations the project page lists at first, and how many
/// more each time its scroll nears the last of them.
///
/// Every conversation is reached by scrolling on, and a project worked in for
/// months draws no more rows than were scrolled to. What is not listed yet is
/// counted under the list.
// ponytail: every row scrolled to stays drawn; draw only those in view if a
// page scrolled through thousands turns slow.
const HOME_ROWS: usize = 20;

/// How many of them show at once, the rest scrolled to in place.
const HOME_VIEW: usize = 10;

/// How much faster than the part beside it a part of a line that gives way
/// first shrinks. Flex shares a shortfall by each part's shrink factor times
/// its width, so a factor this large makes it give way all but whole before
/// the other starts to.
const GIVES_FIRST: f32 = 1e3;

/// What leads the line naming what a conversation continued.
const CONTINUED_WORDS: &str = "Continued from";

/// The project the pane is standing in while no conversation is showing.
///
/// Pushed by the shell rather than looked up: the workspace tree is the
/// shell's, and a copy of it here would be one more thing to keep in step.
pub(super) struct EmptyProject {
    /// What the project is called, for the page's own title.
    pub(super) label: SharedString,
    /// Where it is, which is what its archived conversations are keyed by --
    /// and what tells one scan's answer from another's.
    pub(super) path: PathBuf,
    /// The host the folder's sessions run on; `None` for one whose sessions
    /// run here.
    pub(super) host: Option<onehand_core::workspace::HostName>,
    /// The mirror an offloaded project's sessions run in on `host`; `None`
    /// for a host's own folder, whose sessions run in `path`.
    pub(super) mirror: Option<PathBuf>,
    /// Its past conversations, across every agent. `None` while the scan is
    /// still running, which is a different thing from a project that has none:
    /// one is a wait and the other is an answer.
    pub(super) history: Option<Vec<ConvMeta>>,
    /// What the host said about its sessions in the folder, for one on a
    /// host; `None` until it has answered.
    pub(super) listed: host::Listed,
    /// Whether an ask of the host is under way.
    pub(super) listing: bool,
    /// The newest ask of the host, so an older answer landing late is dropped.
    pub(super) asked: u64,
    /// Whether the host answers the folder's cards by itself, as it last
    /// said; `None` until it has, which draws no switch.
    pub(super) bypass: Option<bool>,
    /// What the page's own menu needs to know about the project and cannot
    /// work out: they live in the workspace tree and in a `git status` sweep,
    /// and both are the shell's. Pushed rather than asked for, like everything
    /// else the pane knows about the window, and pushed again whenever one
    /// changes — a menu still offering *Pin to top* on a project pinned a
    /// second ago is worse than one that does not offer it at all.
    pub(super) facts: ProjectFacts,
    /// The project's worktrees on disk, by folder and branch, as the shell
    /// last told them: what *In <branch>* lists.
    pub(super) on_disk: Vec<(PathBuf, String)>,
    /// One focus handle per past conversation the page lists so far, by place,
    /// so their number is how many it lists ([`ChatPane::list_more`]): each
    /// row is a tab stop, so the keyboard reaches its *Delete…* as the pointer
    /// does.
    pub(super) rows: Vec<FocusHandle>,
    /// The page's scroll and that of its conversations' own view, moved to
    /// keep the row the keyboard goes to in view.
    pub(super) scroll: gpui::ScrollHandle,
    pub(super) list_scroll: gpui::ScrollHandle,
    /// The conversation the keyboard was on as the page was last drawn.
    pub(super) focused: std::cell::Cell<Option<usize>>,
    /// One focus handle per session of its host the page lists, by place, so
    /// the keyboard opens one with `Enter` as the pointer does; none on a
    /// page with no host.
    pub(super) host_rows: Vec<FocusHandle>,
}

impl EmptyProject {
    /// The folder its sessions run in on its host: the mirror of an
    /// offloaded project, else its own path.
    pub(super) fn cwd(&self) -> &std::path::Path {
        self.mirror.as_deref().unwrap_or(&self.path)
    }

    /// Whether its folder is on this machine, its sessions running here or
    /// offloaded: what has worktrees.
    pub(super) fn here(&self) -> bool {
        self.host.is_none() || self.mirror.is_some()
    }

    /// Its host and that folder, when its sessions run on one.
    pub(super) fn on_host(&self) -> Option<(&onehand_core::workspace::HostName, &std::path::Path)> {
        Some((self.host.as_ref()?, self.cwd()))
    }
}

/// The focus handles for one more run of the page's listed conversations.
pub(super) fn home_rows(cx: &mut App) -> Vec<FocusHandle> {
    (0..HOME_ROWS)
        .map(|_| cx.focus_handle().tab_stop(true))
        .collect()
}

/// What resuming the past conversation `meta`, listed for the folder
/// `folder`, asks: a session on that folder when it ran there; else (it ran in
/// a folder its project no longer holds) the conversation by its id, which
/// resumes it where it ran and refuses a folder that is gone. Never a session
/// in `folder`: its agent would load the wrong place, and its record of where
/// it ran would be written over.
pub(super) fn resume_of(folder: &Path, meta: &onehand_core::chat::ConvMeta) -> Resume {
    match meta.root == folder {
        true => Resume::Here(SharedString::from(meta.agent.clone()), meta.dir.clone()),
        false => Resume::WhereItRan(meta.session_id.clone()),
    }
}

/// How a past conversation is resumed: see [`resume_of`].
#[derive(Clone)]
pub(super) enum Resume {
    /// On the row's folder, by `agent`, from the archive.
    Here(SharedString, PathBuf),
    /// By its id, where it ran.
    WhereItRan(String),
}

impl Resume {
    pub(super) fn event(&self) -> ChatPaneEvent {
        match self {
            Resume::Here(agent, archive) => ChatPaneEvent::StartSession {
                agent: Some(agent.clone()),
                resume: Some(archive.clone()),
            },
            Resume::WhereItRan(session) => ChatPaneEvent::OpenConversation(session.clone()),
        }
    }
}

impl ChatPane {
    /// Point the header's menu at `root`, reading its conversations if it is not
    /// already the one being held.
    pub(super) fn follow_archives(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.archives.as_ref().is_some_and(|held| held.root == root) {
            return;
        }
        self.archives = Some(Archives {
            root: root.to_path_buf(),
            found: None,
        });
        self.scan_archives(cx);
    }

    /// Read the held project's conversations again.
    ///
    /// Called at the two moments the listing on disk actually changes under a
    /// running window: a turn ending, which is when a conversation is written —
    /// so a session's first turn is when it appears here at all — and a session
    /// closing, which is the moment somebody is most likely to want it back.
    /// Neither re-reads the *directory* on the UI thread; both go the same way
    /// the first read did.
    pub(super) fn refresh_archives(&mut self, cx: &mut Context<Self>) {
        if self.archives.is_some() {
            self.scan_archives(cx);
        }
    }

    /// The read itself. Leaves whatever is held in place until the answer lands,
    /// so a refresh does not blank a menu that already had something in it.
    fn scan_archives(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.archives.as_ref().map(|held| held.root.clone()) else {
            return;
        };
        let scope = crate::projects::scope_of(&path, cx);
        cx.spawn(async move |pane, cx| {
            let past = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::chat::list_conversations(
                        &onehand_core::chat::conversations_dir(),
                        &scope,
                        None,
                    )
                })
                .await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                // Only for the project it was asked about: reading a directory
                // of archives takes long enough that the user can have moved to
                // another project twice over, and one project's conversations
                // are not an answer about another's.
                let Some(held) = pane.archives.as_mut().filter(|held| held.root == path) else {
                    return;
                };
                held.found = Some(past);
                cx.notify();
            });
        })
        .detach();
    }

    /// Read the project page's list of past conversations, off the UI loop.
    ///
    /// Across every agent, not just the configured default: what the user is
    /// looking for is a conversation they had in this project, and which agent
    /// ran it is a detail of that conversation rather than a filter on the
    /// question. The resume picker inside a session is the narrower one -- there
    /// the agent is already chosen, because the session it belongs to has one.
    pub(super) fn scan_project_history(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self
            .empty
            .as_ref()
            .filter(|project| project.host.is_none() || project.mirror.is_some())
            .map(|project| project.path.clone())
        else {
            return;
        };
        let scope = crate::projects::scope_of(&path, cx);
        cx.spawn(async move |pane, cx| {
            let past = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::chat::list_conversations(
                        &onehand_core::chat::conversations_dir(),
                        &scope,
                        None,
                    )
                })
                .await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                // Reading a directory of archives takes long enough that the
                // user can have moved on twice over. An answer about a project
                // the pane has left is not this page's list, and adopting it
                // would put one project's conversations under another's name.
                let Some(project) = pane.empty.as_mut().filter(|project| project.path == path)
                else {
                    return;
                };
                project.history = Some(past);
                cx.notify();
            });
        })
        .detach();
    }

    /// The folders of the project on screen its *Start in* offers, by branch,
    /// told by the shell.
    pub(crate) fn set_worktrees_on_disk(
        &mut self,
        on_disk: Vec<(PathBuf, String)>,
        cx: &mut Context<Self>,
    ) {
        if let Some(project) = self.empty.as_mut().filter(|p| p.on_disk != on_disk) {
            project.on_disk = on_disk;
            cx.notify();
        }
    }

    /// List the next past conversations on the project's page, unless it
    /// already lists more than the `listed` the ask was made over.
    fn list_more(&mut self, listed: usize, cx: &mut Context<Self>) {
        let more = home_rows(cx);
        if let Some(project) = self.empty.as_mut().filter(|p| p.rows.len() == listed) {
            project.rows.extend(more);
            cx.notify();
        }
    }

    /// Ask before deleting a conversation, and delete only on the answer.
    ///
    /// A modal rather than a control that arms on the first press and acts on
    /// the second. Arming reads as a control that did nothing: the press lands,
    /// the word changes, and a user who has looked away comes back to a row
    /// that is one accidental press from gone with no warning left on screen.
    /// This one names the conversation it is about, cannot be missed, and has
    /// to be answered before anything else in the window can be -- which is the
    /// weight the only irreversible thing this app does should carry.
    ///
    /// **The name is passed in rather than looked up.** The archive list is the
    /// page's, and by the time the answer comes back the page may have been
    /// replaced by another project's; the sentence the user is reading has to
    /// be about the row they pressed.
    fn confirm_delete(
        &mut self,
        dir: PathBuf,
        name: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::shell::confirm_on(
            cx.entity(),
            crate::shell::Confirm {
                id: "delete-conversation",
                title: format!("Delete “{name}”?").into(),
                description: "It will be removed from disk, with every message and image in it. \
                              This cannot be undone."
                    .into(),
                act: "Delete",
                ..Default::default()
            },
            window,
            cx,
            move |pane, _, cx| pane.delete_conversation(dir.clone(), cx),
        );
    }

    /// Delete an archived conversation, the question already answered.
    ///
    /// Offered on the project page and nowhere else. The page can show while
    /// the project's sessions run, so a conversation listed there may be open
    /// in one, here or in another window, and the check below refuses it: a
    /// live conversation deleted underneath its own session would not even
    /// stay deleted -- the session's next turn writes the file again, holding
    /// only what came after, because its mark says the rest is already on disk.
    fn delete_conversation(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let live = crate::chat::is_open(&self.open_everywhere(cx), &dir);
        if live {
            cx.emit(ChatPaneEvent::ConversationNotDeleted(
                "it is open in a session".to_string(),
            ));
            cx.notify();
            return;
        }

        let removing = dir.clone();
        cx.spawn(async move |pane, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { onehand_core::chat::delete(&removing) })
                .await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                match done {
                    // Taken off the page here rather than by scanning the
                    // directory again: the row is gone because the thing it
                    // named is gone, and a second read of the store to
                    // discover that is a read that can also answer late.
                    Ok(()) => {
                        if let Some(project) = pane.empty.as_mut()
                            && let Some(history) = project.history.as_mut()
                        {
                            history.retain(|conv| conv.dir != dir);
                        }
                    }
                    Err(e) => cx.emit(ChatPaneEvent::ConversationNotDeleted(e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The project page: what the centre of the window shows while the selected
    /// project has no conversation on screen, whether or not its sessions run.
    ///
    /// This is the state every freshly added project starts in, and the state a
    /// project returns to when its last session is closed -- so it is the first
    /// thing a new user sees, and it used to be one line of grey text saying
    /// *Start a session in X* with nothing to press. Everything a project can be
    /// entered by is here instead: the conversations already had in it, newest
    /// first and across every agent, and the button that starts a fresh one.
    ///
    /// The page's own surface carries its head: the
    /// project's name, where it is and what git says, and what it can start.
    /// Under it, one under another: the host's sessions in a box, the history
    /// on the page itself in a view of its own that scrolls, and the offloaded
    /// code in a box.
    pub(super) fn project_home(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        // Ahead of whether there is a project: with no agent nothing can be
        // started anywhere, and that is the first thing to put right.
        if crate::state::Shared::global(cx).settings.agents.is_empty() {
            return no_agent::no_agent(cx);
        }
        let Some(project) = self.empty.as_ref() else {
            // Not a project with nothing in it -- no project at all. Naming
            // what has to happen first beats an offer that cannot be taken:
            // every session belongs to a root, and there is no root to bind one
            // to.
            return onehand_ui::hint("Add a project to start a session", cx);
        };
        let now = onehand_core::chat::now_secs();
        // As many as were scrolled to, and how many are left is said below.
        let listed = project.rows.len();
        // The row the keyboard has just come to, brought into view, which
        // lists the next ones as a scroll there does.
        let focused = project.rows.iter().position(|row| row.is_focused(window));
        let arrived = focused
            .filter(|_| window.last_input_was_keyboard())
            .filter(|_| project.focused.get() != focused);
        project.focused.set(focused);
        let shown: Vec<ConvMeta> = project
            .history
            .iter()
            .flatten()
            .take(listed)
            .cloned()
            .collect();
        let hidden = project
            .history
            .as_ref()
            .map_or(0, |all| all.len().saturating_sub(listed));
        // `None` is the scan still running, `Some([])` is a project that has
        // never been prompted. Both draw a line, and they must not draw the
        // same one: telling a user with a hundred conversations that they have
        // none, for the half-second a directory read takes, is worse than
        // saying nothing.
        let says = onehand_ui::wait::waiting(
            gpui::SharedString::from(format!(
                "{}-project-history-{}",
                cx.entity_id(),
                project.path.display()
            )),
            project.history.is_none(),
            cx,
        );

        let root = project.path.clone();
        let checking = crate::task::checking(&root, cx);
        let on_host = project.host.is_some() && project.mirror.is_none();
        let path = host::place(
            project.host.as_ref().filter(|_| project.mirror.is_none()),
            &project.path,
            std::env::home_dir().as_deref(),
        );
        // The project as the store has it, for its worktrees: none for a
        // folder of no project, or one on a host, which has none. An
        // offloaded folder's worktrees run here or on their own.
        let kept = (project.here())
            .then(|| crate::projects::of(&project.path, cx))
            .flatten();
        // On one line: the path gives way first, and then what git says and
        // the way to its board. The path is cut from its start, so the
        // folder's own name is the last of it to go; one on a host from its
        // middle, so the host's name before it stays too. Cut, it is said
        // whole in its tooltip.
        let whole = SharedString::from(path.clone());
        let place = div()
            .h_flex()
            .min_w_0()
            .child(
                div()
                    .id("project-page-path")
                    .debug_selector(|| "project-page-path".into())
                    .flex_shrink(GIVES_FIRST)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .map(|path| match on_host {
                        true => path.text_ellipsis_middle(),
                        false => path.text_ellipsis_start(),
                    })
                    .child(path)
                    .tooltip(onehand_ui::tip(move |window, cx| {
                        onehand_ui::Tip::new(whole.clone()).build(window, cx)
                    })),
            )
            .children(self.git.as_ref().map(|git| {
                div()
                    .debug_selector(|| "project-page-git".into())
                    .min_w_0()
                    .truncate()
                    .child(format!(" · {git}"))
            }))
            .children(kept.as_ref().and_then(|kept| board_link(kept, cx)));
        // Where the session it starts runs: its own folder, a worktree on
        // disk, or a new one where git can cut it.
        // An offloaded project's sessions run in its mirror, so it offers its
        // own folder alone, as a host project does.
        let worktrees: &[_] = match project.host {
            None => &project.on_disk,
            Some(_) => &[],
        };
        let composer =
            self.page_composer(&project.path, worktrees, project.facts.is_repo, window, cx);
        // The head: the project named as every page is, over where it
        // is, and what it can start at the end.
        let head = page_head(
            project.label.clone(),
            Some(place.into_any_element()),
            kept.as_ref()
                .and_then(|kept| build_chip::build_chip(kept, cx))
                .into_iter()
                .chain(project.facts.check.then(|| {
                    crate::controls::action("project-run-check")
                        .short()
                        .secondary()
                        .label("Run check")
                        .loading(checking)
                        .tooltip("Run the project's check command")
                        .on_click(cx.listener(|_: &mut Self, _, _, cx| {
                            cx.emit(ChatPaneEvent::RunCheck);
                        }))
                        .into_any_element()
                }))
                .chain(
                    project
                        .host
                        .as_ref()
                        .map(|host| host::refresh(host, project.listing, cx)),
                )
                .collect(),
            cx,
        );

        let more = cx.entity().downgrade();
        let history = onehand_ui::list_box("Past conversations")
            .when_some(project.history.as_ref().map(Vec::len), |card, n| {
                card.count(n)
            })
            .when(project.history.is_some(), |card| {
                card.empty("No conversations in this project yet")
            })
            .when(project.history.is_none() && says, |card| {
                card.waiting(onehand_ui::waiting_line("Reading past conversations…", cx))
            })
            .rows(
                shown
                    .into_iter()
                    .zip(&project.rows)
                    .enumerate()
                    .map(|(i, (meta, focus))| {
                        let resumed = resume_of(&project.path, &meta);
                        let dir = meta.dir.clone();
                        let name = SharedString::from(meta.title.clone());
                        // Resuming is the row's own press; its ⋯ and a
                        // right-click offer it by name, and the removal.
                        let pane = cx.entity().downgrade();
                        let carry_pane = pane.clone();
                        let resume = {
                            let (pane, resumed) = (pane.clone(), resumed.clone());
                            Rc::new(move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                                let _ =
                                    pane.update(cx, |_: &mut Self, cx| cx.emit(resumed.event()));
                            })
                                as Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>
                        };
                        let delete = Rc::new(
                            move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                                let (dir, name) = (dir.clone(), name.clone());
                                let _ = pane.update(cx, |pane: &mut Self, cx| {
                                    pane.confirm_delete(dir, name, window, cx);
                                });
                            },
                        )
                            as Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>;
                        // Carried into a new session from the page's own
                        // composer, with whichever agent is picked there; a
                        // page whose sessions run on a host does not offer it.
                        let carry = project.host.is_none().then(|| {
                            let (pane, meta) = (carry_pane.clone(), meta.clone());
                            Rc::new(
                                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                                    let _ = pane.update(cx, |pane: &mut Self, cx| {
                                        pane.continue_on_page(&meta, window, cx);
                                    });
                                },
                            )
                                as Rc<dyn Fn(&gpui::ClickEvent, &mut Window, &mut App)>
                        });
                        let acts: Rc<[onehand_ui::RowAct]> =
                            std::iter::once(onehand_ui::RowAct::new("Resume", resume))
                                .chain(carry.map(|carry| {
                                    onehand_ui::RowAct::new("Continue in a new session…", carry)
                                }))
                                .chain([onehand_ui::RowAct::new("Delete…", delete).danger()])
                                .collect();
                        // What it continued, and its name whole, said on a
                        // hover: the row names it on one line, cut.
                        let tip = match &meta.continued {
                            Some(earlier) => {
                                format!("{}\n{CONTINUED_WORDS} {earlier}", meta.title)
                            }
                            None => meta.title.clone(),
                        };
                        // The agent *is* named here, unlike in a session's
                        // own picker: this list crosses every agent that has
                        // worked in the project, and resuming a row starts a
                        // session on the one that held it.
                        let row = onehand_ui::lead_row(
                            format!("home-row-{i}"),
                            focus,
                            meta.title.clone(),
                        )
                        .lead_words(rel_time(now, meta.updated))
                        .facts(format!(
                            "{} · {}",
                            count_of(meta.item_count, "item"),
                            meta.agent
                        ))
                        .tip(tip)
                        .opens(Rc::new(cx.listener(move |_: &mut Self, _, _, cx| {
                            cx.emit(resumed.event())
                        })))
                        .acts("Conversation actions", acts);
                        div()
                            .relative()
                            .child(row)
                            .children((arrived == Some(i)).then(|| {
                                let boxes = [&project.list_scroll, &project.scroll];
                                bring_into_view(boxes.map(Clone::clone), cx.entity_id())
                            }))
                            // On the last row while some are left.
                            .children(
                                (hidden > 0 && i + 1 == listed)
                                    .then(|| lists_more(more.clone(), listed)),
                            )
                            .into_any_element()
                    }),
            )
            .cut(onehand_ui::Cut::more(hidden))
            .unboxed()
            .scrolls(HOME_VIEW, &project.list_scroll);

        // One column at every width, so the page reads top to bottom however
        // wide the pane is.
        let body = div()
            .v_flex()
            .gap_4()
            .w_full()
            .children(
                project
                    .host
                    .as_ref()
                    .map(|host| host::host_sessions(host, project, cx)),
            )
            // An offloaded project's conversations from before it went stay
            // readable here, under the host's.
            .children((project.host.is_none() || project.mirror.is_some()).then_some(history))
            .children(
                project
                    .mirror
                    .is_some()
                    .then(|| offload_box::offload_box(&project.path, cx))
                    .flatten(),
            );

        div()
            .size_full()
            .v_flex()
            .child(self.header(cx))
            .child(
                div()
                    .id("project-page")
                    .debug_selector(|| "project-page".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&project.scroll)
                    .px_8()
                    .py_6()
                    .child(
                        div().h_flex().w_full().justify_center().child(
                            div()
                                .debug_selector(|| "project-page-column".into())
                                .v_flex()
                                .gap_6()
                                .w_full()
                                .max_w(PAGE_PROSE)
                                .text_size(crate::tokens::CHROME_TEXT)
                                .child(head)
                                .child(composer)
                                .child(body),
                        ),
                    ),
            )
            .into_any_element()
    }
}

/// Laid over a row, moves each of `boxes`, the innermost first, to show the
/// row whole and draws `view` again; nothing where it is in view already.
fn bring_into_view(boxes: [gpui::ScrollHandle; 2], view: gpui::EntityId) -> impl IntoElement {
    gpui::canvas(
        move |mut row, _, cx| {
            let mut moved = false;
            for scroll in &boxes {
                let seen = scroll.bounds();
                let by = if row.top() < seen.top() {
                    seen.top() - row.top()
                } else if row.bottom() > seen.bottom() {
                    seen.bottom() - row.bottom()
                } else {
                    continue;
                };
                let mut offset = scroll.offset();
                offset.y += by;
                scroll.set_offset(offset);
                row.origin.y += by;
                moved = true;
            }
            if moved {
                cx.defer(move |cx| cx.notify(view));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// Laid over the last of the `listed` conversations, has the page list the
/// next once that row is within a view's height of being seen.
fn lists_more(pane: gpui::WeakEntity<ChatPane>, listed: usize) -> impl IntoElement {
    gpui::canvas(
        move |row, window, cx| {
            let view = window.content_mask().bounds;
            if row.bottom() < view.bottom() + view.size.height {
                cx.defer(move |cx| {
                    let _ = pane.update(cx, |pane, cx| pane.list_more(listed, cx));
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

/// What the board's link says: what works on it, what waits in its To do
/// and what waits on a person, each left out at none, so the link is no
/// longer than what there is.
fn board_label(running: usize, todo: usize, waiting: usize) -> String {
    let parts = [
        (running, "running"),
        (todo, "to do"),
        (waiting, "waiting for you"),
    ];
    std::iter::once("Board".to_string())
        .chain(
            (parts.iter())
                .filter(|(n, _)| *n > 0)
                .map(|(n, what)| format!("{n} {what}")),
        )
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The way to `project`'s board, ending the head's line of facts: what works
/// on it, what waits in its To do and what waits on a person; none for a
/// project with no board.
fn board_link(
    project: &onehand_core::project::Project,
    cx: &mut Context<ChatPane>,
) -> Option<gpui::AnyElement> {
    let board = (crate::state::Shared::global(cx).boards.board(&project.id))
        .filter(|_| project.host.is_none())?;
    let running = crate::task::board_running(&project.id, cx);
    let waiting = crate::board::waiting(&project.id, cx);
    let label = board_label(running, board.todo().len(), waiting);
    let id = project.id.clone();
    let tip = format!("{label}: show the project's board");
    Some(
        div()
            .h_flex()
            .min_w_0()
            .child(div().flex_none().child("\u{a0}·\u{a0}"))
            .child(
                crate::controls::action("project-board")
                    .link()
                    .beside_meta()
                    .debug_selector(|| "project-page-board".into())
                    .flex_shrink(1.)
                    .min_w_0()
                    .label(label)
                    .tooltip(tip)
                    .on_click(cx.listener(move |_: &mut ChatPane, _, _, cx| {
                        cx.emit(ChatPaneEvent::ShowBoard(id.clone()));
                    })),
            )
            .into_any_element(),
    )
}
