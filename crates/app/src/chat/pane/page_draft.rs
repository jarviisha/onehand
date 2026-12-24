//! What is being written on a project's page, set aside per project as a
//! session's draft is: the words, the agent picked, where the session is to
//! run, and the branch a new worktree is to be cut on. Drawn here too: the
//! heading, the card and the strip under it.

use super::{Carried, ChatPane, ChatPaneEvent, StartIn};
use crate::chat::composer::Draft;
use crate::controls::text_input;
use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, Window, div,
};
use onehand_core::base::{Choices, StartFrom};
use onehand_core::project::split::{Wanted, WayOn};
use onehand_ui::Layout;
use onehand_ui::Locked as _;
use onehand_ui::Overlays as _;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::ShortIcon as _;
use onehand_ui::wait::Said;
use std::path::{Path, PathBuf};

/// A page's project files and folders for `@`, scanned off the UI loop.
#[derive(Clone, Default)]
pub(super) struct PageFiles {
    files: std::rc::Rc<Vec<String>>,
    folders: std::rc::Rc<Vec<(String, usize)>>,
    scanned: bool,
    /// The latest scan asked for: an older one landing after it is dropped.
    asked: u64,
}

/// How many files a page offers `@`, as a session does.
const PAGE_MENTION_FILES: usize = crate::chat::session::MAX_MENTION_FILES;

/// How wide the new worktree's branch field stands beside its start chip.
const BRANCH_FIELD_W: gpui::Rems = gpui::rems(16.);

/// A picker of the page's composer: its words cut, rather than run past the
/// card or the pane, when its row runs short, as it does in a narrow pane at
/// a large zoom, and said whole, `whole`, in its tooltip.
///
/// A picker inside the card (`above`) opens its menu above its chip, as the
/// session composer's menus open; below, it stood over the chips under the
/// card. One under the card opens below, over the page.
pub(super) fn page_menu(
    id: impl Into<gpui::ElementId>,
    trigger: onehand_ui::Action,
    whole: impl Into<SharedString>,
    above: bool,
    build: impl Fn(onehand_ui::Menu, &mut Window, &mut onehand_ui::MenuCx) -> onehand_ui::Menu + 'static,
) -> onehand_ui::MenuBelow {
    let id = id.into();
    let marked = id.to_string();
    let trigger = trigger
        .tooltip(whole)
        .debug_selector(move || marked)
        .flex_shrink_1()
        .min_w_0();
    onehand_ui::menu_below(id, trigger, build)
        .trigger_style(gpui::StyleRefinement::default().min_w_0())
        .when(above, |menu| menu.anchor(gpui::Anchor::BottomLeft))
}

/// The button calling off the fetch `root`'s send waits on.
fn stop_fetch(root: &Path, cx: &mut Context<ChatPane>) -> onehand_ui::Action {
    let root = root.to_path_buf();
    crate::controls::action("page-stop-fetch")
        .short()
        .secondary()
        .label("Cancel")
        .debug_selector(|| "page-stop-fetch".into())
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(ChatPaneEvent::StopPageFetch(root.clone()));
        }))
}

/// Why a page takes no change while its session starts.
const SENDING: &str = "This page is starting a session: change it once that is up";

/// A project page's draft, kept while the person is elsewhere.
#[derive(Default)]
pub(super) struct PageDraft {
    text: Draft,
    agent: Option<SharedString>,
    /// What is picked of the agent's offer, by config option id.
    picks: Vec<(String, String)>,
    pub(super) start: StartIn,
    branch: String,
    /// What the person picked for a new branch to start from; none for what
    /// the project says.
    from: Option<StartFrom>,
    /// What it may start from, once the repository was read.
    bases: Option<Choices>,
    /// The read of it under way: another lets this one go.
    reading: Option<gpui::Task<()>>,
    /// What its send is doing.
    pub(super) busy: Option<Busy>,
    /// Why the last send did not start a session.
    pub(super) failure: Option<Failure>,
    /// What the session starts from besides the words.
    pub(super) carried: Option<Carried>,
    /// The branch last suggested, which another suggestion may replace.
    pub(super) suggested: String,
    /// Whether the session plans before it changes anything.
    plan: bool,
}

/// What a page's send is doing.
#[derive(Clone)]
pub(super) struct Busy {
    pub(super) said: String,
    /// It can be called off.
    stops: bool,
}

/// Why a page's send started nothing, and the one way on there is.
#[derive(Clone)]
pub(super) struct Failure {
    why: String,
    way: Option<WayOn>,
}

impl ChatPane {
    /// The project whose page is on screen, by its folder.
    pub(crate) fn page_root(&self) -> Option<PathBuf> {
        (self.active.is_none() && self.page.is_none())
            .then(|| self.empty.as_ref().map(|project| project.path.clone()))
            .flatten()
    }

    /// Whether the page on screen starts its session planning first.
    pub(crate) fn page_plan(&self) -> bool {
        self.page_root()
            .and_then(|root| self.page_drafts.get(&root))
            .is_some_and(|kept| kept.plan)
    }

    /// Switch planning first on or off for the page on screen.
    pub(crate) fn set_page_plan(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(root) = self.page_root() else {
            return;
        };
        self.page_drafts.entry(root).or_default().plan = on;
        cx.notify();
    }

    /// Set aside what the composer holds, `draft`, for the page on screen.
    pub(super) fn stash_page_draft(&mut self, draft: Draft, cx: &App) {
        let Some(root) = self.page_root() else {
            return;
        };
        let branch = self.page_branch.value(cx).to_string();
        let kept = self.page_drafts.entry(root).or_default();
        kept.text = draft;
        kept.branch = branch;
    }

    /// Scan `root`'s files for the page's `@` each time its page shows, off
    /// the UI loop, what was read before offered meanwhile; a folder on a
    /// host offers none, as a host session does not.
    fn scan_page_files(&mut self, root: &Path, cx: &mut Context<Self>) {
        let here = self
            .empty
            .as_ref()
            .is_some_and(|project| project.host.is_none());
        if !here {
            let none = PageFiles {
                scanned: true,
                ..PageFiles::default()
            };
            self.page_files.insert(root.to_path_buf(), none);
            return;
        }
        let kept = self.page_files.entry(root.to_path_buf()).or_default();
        kept.asked += 1;
        let asked = kept.asked;
        let at = root.to_path_buf();
        cx.spawn(async move |pane, cx| {
            let scan_root = at.clone();
            let files = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::completion::scan_files(&scan_root, PAGE_MENTION_FILES)
                })
                .await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                let Some(kept) = pane
                    .page_files
                    .get_mut(&at)
                    .filter(|kept| kept.asked == asked)
                else {
                    return;
                };
                kept.folders = std::rc::Rc::new(onehand_core::completion::folders(&files));
                kept.files = std::rc::Rc::new(files);
                kept.scanned = true;
                cx.notify();
            });
        })
        .detach();
    }

    /// What `root`'s page completes against for `agent`.
    fn page_lists(&self, root: &Path, agent: &str, cx: &App) -> crate::chat::composer::Lists {
        let files = self.page_files.get(root).cloned().unwrap_or_default();
        let commands = crate::state::Shared::global(cx)
            .settings
            .facts_of(agent)
            .map(|facts| facts.commands.clone())
            .unwrap_or_default();
        crate::chat::composer::Lists::Page(std::rc::Rc::new(crate::chat::composer::PageLists {
            files: files.files,
            folders: files.folders,
            scanned: files.scanned,
            commands,
        }))
    }

    /// What the page on screen completes against, if a page is on screen.
    pub(super) fn page_lists_on_screen(&self, cx: &App) -> Option<crate::chat::composer::Lists> {
        let root = self.page_root()?;
        let agent = self.page_agent(&root, cx).unwrap_or_default();
        Some(self.page_lists(&root, &agent, cx))
    }

    /// Give the page now on screen what it had written.
    pub(super) fn restore_page_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.page_root() else {
            return;
        };
        self.scan_page_files(&root, cx);
        let (text, branch) = match self.page_drafts.get_mut(&root) {
            Some(kept) => (std::mem::take(&mut kept.text), kept.branch.clone()),
            None => (Draft::default(), String::new()),
        };
        self.composer
            .update(cx, |composer, cx| composer.restore_draft(text, window, cx));
        self.page_branch.set_value(branch, window, cx);
        self.carried_changed(window, cx);
        self.read_page_bases(&root, cx);
    }

    /// Read what a new branch on `root`'s page may start from, while one is
    /// to be cut there. What was read before stays until the answer lands.
    fn read_page_bases(&mut self, root: &Path, cx: &mut Context<Self>) {
        let cuts =
            (self.page_drafts.get(root)).is_some_and(|kept| kept.start == StartIn::NewWorktree);
        if !cuts {
            return;
        }
        let at = root.to_path_buf();
        let read = cx.background_executor().spawn({
            let at = at.clone();
            async move { onehand_core::base::choices_blocking(&at) }
        });
        let reading = cx.spawn(async move |pane, cx| {
            let bases = read.await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                if let Some(kept) = pane.page_drafts.get_mut(&at) {
                    kept.bases = Some(bases);
                    cx.notify();
                }
            });
        });
        if let Some(kept) = self.page_drafts.get_mut(root) {
            kept.reading = Some(reading);
        }
    }

    /// What a new branch on `root`'s page starts from, as picked or as its
    /// project says.
    fn page_base(&self, root: &Path, cx: &App) -> StartFrom {
        (self.page_drafts.get(root))
            .and_then(|kept| kept.from.clone())
            .unwrap_or_else(|| crate::projects::start_from(root, cx))
    }

    /// Start the new branch of the page on screen from `from`.
    pub(crate) fn set_page_base(
        &mut self,
        from: StartFrom,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.page_to_change(window, cx) else {
            return;
        };
        let kept = self.page_drafts.entry(root).or_default();
        kept.from = Some(from);
        kept.failure = None;
        cx.notify();
    }

    /// The branch named on the page on screen changed: what was refused of
    /// the one before is answered.
    pub(super) fn page_branch_typed(&mut self, cx: &mut Context<Self>) {
        let named = self.page_branch.value(cx).to_string();
        if let Some(kept) = (self.page_root()).and_then(|root| self.page_drafts.get_mut(&root))
            && kept.branch != named
        {
            kept.branch = named;
            kept.failure = None;
        }
        cx.notify();
    }

    /// Take the way on the page on screen offers past what it was refused.
    pub(crate) fn take_page_way(&mut self, cx: &mut Context<Self>) {
        let kept = (self.page_root()).and_then(|root| self.page_drafts.get_mut(&root));
        let Some((kept, way)) = kept.and_then(|kept| {
            let way = kept.failure.as_ref()?.way.clone()?;
            Some((kept, way))
        }) else {
            return;
        };
        let wanted = way.wanted();
        // *From* says what is sent.
        if let Wanted::New(from) = &wanted {
            kept.from = Some(from.clone());
        }
        self.send_page(Some(wanted), cx);
    }

    /// Pick where the page on screen starts its session, and which agent
    /// runs it when one is named, then put the caret in its field.
    pub(crate) fn set_page_start(
        &mut self,
        start: StartIn,
        agent: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.page_to_change(window, cx) else {
            return;
        };
        let kept = self.page_drafts.entry(root.clone()).or_default();
        let cut = start == StartIn::NewWorktree;
        kept.start = start;
        // The way on past it was for where it was to start before.
        kept.failure = None;
        self.read_page_bases(&root, cx);
        let kept = self.page_drafts.entry(root).or_default();
        if agent.is_some() {
            kept.agent = agent;
        }
        // The branch is what a new worktree waits on; else the words.
        match cut {
            true => self.page_branch.focus_handle(cx).focus(window, cx),
            false => self
                .composer
                .read(cx)
                .state
                .focus_handle(cx)
                .focus(window, cx),
        }
        cx.notify();
    }

    /// Say what the send from `root`'s page is doing, and whether it can be
    /// called off, or that it is done.
    pub(crate) fn page_busy(
        &mut self,
        root: &Path,
        said: Option<String>,
        stops: bool,
        cx: &mut Context<Self>,
    ) {
        let kept = self.page_drafts.entry(root.to_path_buf()).or_default();
        kept.busy = said.map(|said| Busy { said, stops });
        cx.notify();
    }

    /// Say why the send from `root`'s page started nothing, with the `way` on
    /// there is; its words stay.
    pub(crate) fn page_failed(
        &mut self,
        root: &Path,
        why: String,
        way: Option<WayOn>,
        cx: &mut Context<Self>,
    ) {
        let kept = self.page_drafts.entry(root.to_path_buf()).or_default();
        kept.busy = None;
        kept.failure = Some(Failure { why, way });
        cx.notify();
    }

    /// The send from `root`'s page started its session: what was written
    /// there is gone with it.
    pub(crate) fn page_sent(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.page_drafts.remove(root);
        if self.page_root().as_deref() == Some(root) {
            self.composer
                .update(cx, |composer, cx| composer.clear(window, cx));
            self.page_branch.set_value("", window, cx);
            self.carried_changed(window, cx);
        }
        cx.notify();
    }

    /// Send what the page holds: ask the shell for its session.
    pub(super) fn submit_page(&mut self, cx: &mut Context<Self>) {
        self.send_page(None, cx);
    }

    /// Send it, its new worktree's branch as `wanted` where a way on says so
    /// rather than what *From* does.
    fn send_page(&mut self, wanted: Option<Wanted>, cx: &mut Context<Self>) {
        let Some(root) = self.page_root() else {
            return;
        };
        if self.page_refuses(cx).is_some() {
            return;
        }
        let text = self.composer.read(cx).text(cx);
        let staged = self.composer.read(cx).attachments.clone();
        let permissions = self.page_permissions(&root, cx);
        let branch = self.page_branch.value(cx).trim().to_string();
        let agent = self.page_agent(&root, cx);
        let wanted = wanted.unwrap_or_else(|| Wanted::New(self.page_base(&root, cx)));
        let kept = self.page_drafts.entry(root.clone()).or_default();
        kept.failure = None;
        let start = kept.start.clone();
        let plan = kept.plan;
        let carried = kept.carried.clone();
        // What the chips show is what the session gets.
        let picks = self.page_shown_picks(&root, agent.as_deref().unwrap_or_default(), cx);
        let fetches = match &wanted {
            Wanted::New(from) => self.page_bases(&root).fetched(from),
            Wanted::Standing => None,
        };
        let branch = (start == StartIn::NewWorktree).then_some((branch, wanted));
        cx.emit(ChatPaneEvent::StartFromPage(super::PageSend {
            root,
            text,
            agent,
            start,
            branch,
            fetches,
            picks,
            staged,
            permissions,
            plan,
            carried,
        }));
    }

    /// What a new branch on `root`'s page may start from, as last read.
    fn page_bases(&self, root: &Path) -> Choices {
        (self.page_drafts.get(root))
            .and_then(|kept| kept.bases.clone())
            .unwrap_or_else(Choices::unread)
    }

    /// Whether what `root`'s page holds is locked: a worktree is being cut
    /// for it, and the words sent are the words the session gets.
    pub(crate) fn page_locked(&self, root: &Path) -> bool {
        self.page_drafts
            .get(root)
            .is_some_and(|kept| kept.busy.is_some())
    }

    /// The page on screen, while what its session starts from may change:
    /// none while it sends, which is said.
    pub(super) fn page_to_change(&self, window: &mut Window, cx: &mut App) -> Option<PathBuf> {
        let root = self.page_root()?;
        if self.page_locked(&root) {
            window.toast(crate::toast::warning(SENDING), cx);
            return None;
        }
        Some(root)
    }

    /// Carry the past conversation `meta` into the session the page on screen
    /// sends: on its composer, its agent picked, the caret in its field.
    pub(super) fn continue_on_page(
        &mut self,
        meta: &onehand_core::chat::ConvMeta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.page_to_change(window, cx) else {
            return;
        };
        let kept = self.page_drafts.entry(root).or_default();
        if kept.agent.as_deref() != Some(meta.agent.as_str()) {
            kept.picks.clear();
        }
        kept.agent = Some(meta.agent.clone().into());
        kept.carried = Some(Carried::Conversation(super::Continuing {
            dir: meta.dir.clone(),
            title: meta.title.clone(),
            summarise: false,
        }));
        self.carried_changed(window, cx);
        self.composer
            .read(cx)
            .state
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// The chip over the page's card for the conversation it continues:
    /// its title, *Summarise first* and the way to drop it.
    fn continuing_chip(&self, root: &Path, cx: &mut Context<Self>) -> Option<AnyElement> {
        let carried = match self.page_drafts.get(root)?.carried.as_ref()? {
            Carried::Conversation(carried) => carried.clone(),
            Carried::Issue(_) => return None,
        };
        let (toggle_at, drop_at) = (root.to_path_buf(), root.to_path_buf());
        Some(
            div()
                .h_flex()
                .items_center()
                .gap_3()
                .w_full()
                .text_xs()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.palette().muted_foreground)
                        .child(format!("Continues “{}”", carried.title)),
                )
                .child(onehand_ui::labelled_toggle(
                    "page-summarise",
                    carried.summarise,
                    "Summarise first",
                    false,
                    cx.listener(move |pane: &mut Self, on: &bool, _, cx| {
                        let kept = pane.page_drafts.get_mut(&toggle_at);
                        match kept.and_then(|kept| kept.carried.as_mut()) {
                            Some(Carried::Conversation(carried)) => carried.summarise = *on,
                            Some(Carried::Issue(_)) | None => {}
                        }
                        cx.notify();
                    }),
                    cx,
                ))
                .child(
                    crate::controls::action("page-continuing-drop")
                        .short_icon()
                        .quiet(cx)
                        .icon(onehand_ui::glyph(onehand_ui::Icon::Close))
                        .tooltip("Start fresh instead")
                        .on_click(cx.listener(move |pane: &mut Self, _, _, cx| {
                            if let Some(kept) = pane.page_drafts.get_mut(&drop_at) {
                                kept.carried = None;
                            }
                            cx.notify();
                        })),
                )
                .into_any_element(),
        )
    }

    /// What is picked on `root`'s page of its agent's offer.
    pub(super) fn page_picks(&self, root: &Path) -> Vec<(String, String)> {
        self.page_drafts
            .get(root)
            .map(|kept| kept.picks.clone())
            .unwrap_or_default()
    }

    /// Pick `value` of group `group` on `root`'s page.
    pub(crate) fn pick_on_page(
        &mut self,
        root: &Path,
        group: &str,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let kept = self.page_drafts.entry(root.to_path_buf()).or_default();
        kept.picks.retain(|(g, _)| g != group);
        kept.picks.push((group.to_string(), value));
        cx.notify();
    }

    /// Why Send does nothing yet on the page on screen, if it does not.
    fn page_refuses(&self, cx: &App) -> Option<SharedString> {
        let root = self.page_root()?;
        let kept = self.page_drafts.get(&root);
        if let Some(busy) = kept.and_then(|kept| kept.busy.clone()) {
            return Some(busy.said.into());
        }
        let composer = self.composer.read(cx);
        let issue = self.page_issue(&root, cx).is_some();
        if let Some(block) =
            onehand_core::chat::draft_blocker(&composer.text(cx), &composer.attachments, issue)
        {
            return Some(block.hint().into());
        }
        if kept.is_some_and(|kept| kept.start == StartIn::NewWorktree) {
            let branch = self.page_branch.value(cx);
            if let Err(why) = onehand_core::git::branch::validate_branch(branch.trim()) {
                return Some(why.into());
            }
        }
        None
    }

    /// The agent the page on screen starts its session with: the one picked
    /// while it is configured, else the first.
    pub(super) fn page_agent(&self, root: &Path, cx: &App) -> Option<SharedString> {
        let agents = &crate::state::Shared::global(cx).settings.agents;
        let picked = self
            .page_drafts
            .get(root)
            .and_then(|kept| kept.agent.clone())
            .filter(|name| agents.iter().any(|spec| spec.name == name.as_ref()));
        picked.or_else(|| agents.first().map(|spec| spec.name.clone().into()))
    }

    /// The heading, the card and the strip under it, for the page of the
    /// project at `root`. `worktrees` are its folders on disk by branch;
    /// `splits` whether a new worktree can be cut from it.
    pub(super) fn page_composer(
        &self,
        root: &Path,
        worktrees: &[(PathBuf, String)],
        splits: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let refuses = self.page_refuses(cx);
        let locked = self.page_locked(root);
        let name = self.page_agent(root, cx).unwrap_or_default();
        // While nothing is known of the agent, its row holds the agent's
        // name and the muted "Agent's default": on one line that wraps, its
        // second line out of sight, so the words go whole where they do not
        // fit rather than as a stray ellipsis. Its chips, once known, are
        // controls and are cut instead.
        let known = crate::state::Shared::global(cx)
            .settings
            .facts_of(&name)
            .is_some();
        let agent = div()
            .debug_selector(|| "page-agent-row".into())
            .h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .when(!known, |row| {
                row.h(crate::tokens::CONTROL_H)
                    .flex_wrap()
                    .gap_y_0()
                    .overflow_hidden()
            })
            .child(self.agent_chip(root, cx))
            .children(self.page_options(root, &name, cx))
            .into_any_element();
        let lists = self.page_lists(root, &name, cx);
        // The `@` and `/` list floats over the card, out of the page's scroll,
        // with the room above the card to grow into.
        let rem = window.rem_size() * self.zoom.factor();
        let above = crate::tokens::CONTROL_H.to_pixels(rem) * 2.;
        let popup = self.composer.update(cx, |composer, cx| {
            composer.page_popup(&lists, above, rem, cx)
        });
        let card = self.composer.update(cx, |composer, cx| {
            composer.page_card(agent, refuses, locked, lists, cx)
        });
        let card = div()
            .w_full()
            // A press anywhere but the card or its list closes the list, as
            // on a session's.
            .on_mouse_down_out(cx.listener(
                |pane: &mut Self, event: &gpui::MouseDownEvent, _, cx| {
                    let composer = pane.composer.read(cx);
                    let on_list = composer
                        .menu_bounds
                        .get()
                        .is_some_and(|bounds| bounds.contains(&event.position));
                    if composer.overlay_open() && !on_list {
                        pane.composer
                            .update(cx, |composer, cx| composer.close_overlay(cx));
                    }
                },
            ))
            .child(card)
            .children(popup);
        let kept = self.page_drafts.get(root);
        let start = kept.map(|kept| kept.start.clone()).unwrap_or_default();
        let busy = kept.and_then(|kept| kept.busy.clone());
        // Its line keeps its place from the first, is read once it is due,
        // and once read stands long enough to be.
        let said = onehand_ui::wait::said(
            SharedString::from(format!("{}-{}-busy", cx.entity_id(), root.display())),
            (busy.as_ref()).map(|busy| SharedString::from(busy.said.clone())),
            cx,
        );
        let line = match (said, &busy) {
            (Said::Shows(words), _) => Some((words, true)),
            (Said::Due, Some(busy)) => Some((SharedString::from(busy.said.clone()), false)),
            (Said::Due, None) | (Said::Done, _) => None,
        };
        let stops = busy.is_some_and(|busy| busy.stops);
        // What becomes of the changes, while an issue is worked there.
        let place = self.page_issue(root, cx).map(|on| {
            let place = on.place(&start, |folder| {
                (worktrees.iter().find(|(at, _)| at == folder)).map_or_else(
                    || folder.display().to_string(),
                    |(_, branch)| branch.clone(),
                )
            });
            place.line()
        });
        // Never under a line saying the same work still runs.
        let failure = kept
            .and_then(|kept| kept.failure.clone())
            .filter(|_| line.is_none());
        let ink = crate::theme::status_ink(cx);
        let muted = cx.palette().muted_foreground;
        let branch = self.page_branch.value(cx).trim().to_string();
        let invalid = (start == StartIn::NewWorktree && !branch.is_empty())
            .then(|| onehand_core::git::branch::validate_branch(&branch).err())
            .flatten();
        // Short of room, the branch field goes onto a line of its own
        // rather than squeeze the chips beside it to nothing; without it the
        // strip keeps one line and its chips are cut.
        let strip = div()
            .h_flex()
            .when(start == StartIn::NewWorktree, |strip| strip.flex_wrap())
            .items_center()
            .gap_2()
            .w_full()
            .child(self.start_chip(&start, worktrees, splits, cx))
            .when(start == StartIn::NewWorktree, |strip| {
                strip
                    .child(
                        div()
                            .debug_selector(|| "page-branch".into())
                            .w(BRANCH_FIELD_W)
                            .min_w_0()
                            .child(text_input(&self.page_branch, cx).locked(locked)),
                    )
                    .child(self.base_chip(root, locked, cx))
            });
        let strip = strip
            .children(self.page_plan_chip(root, cx))
            .children(self.page_permissions_chip(root, cx));
        div()
            .v_flex()
            .gap_2()
            .w_full()
            .child(
                div()
                    .w_full()
                    .text_center()
                    .text_xl()
                    .font_weight(crate::tokens::TITLE_WEIGHT)
                    .child(super::greeting::GREETING),
            )
            .children(self.continuing_chip(root, cx))
            .children(self.issue_chip(root, cx))
            // What is staged rests over the card, as on a session's.
            .children(
                self.composer
                    .update(cx, |composer, cx| composer.page_tray(locked, cx)),
            )
            .child(card)
            .child(strip)
            .children(place.map(|line| {
                div()
                    .debug_selector(|| "page-place".into())
                    .text_xs()
                    .text_color(muted)
                    .child(line)
            }))
            .children(invalid.map(|why| div().text_xs().text_color(ink.danger).child(why)))
            .children(line.map(|(words, shows)| {
                div()
                    .debug_selector(|| "page-busy".into())
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .w_full()
                    // As tall with its button as without.
                    .min_h(crate::tokens::CONTROL_H)
                    .text_xs()
                    .text_color(muted)
                    .when(!shows, |line| line.invisible())
                    .child(div().min_w_0().child(words))
                    .children(stops.then(|| stop_fetch(root, cx)))
            }))
            .children(failure.map(|failure| {
                div()
                    .v_flex()
                    .items_start()
                    .gap_2()
                    .w_full()
                    .child(div().text_xs().text_color(ink.danger).child(failure.why))
                    .children(
                        (failure.way)
                            .map(|way| div().h_flex().w_full().child(self.way_on(&way, cx))),
                    )
            }))
            .into_any_element()
    }

    /// The chip picking the agent the session runs.
    fn agent_chip(&self, root: &Path, cx: &mut Context<Self>) -> AnyElement {
        let names: Vec<SharedString> = crate::state::Shared::global(cx)
            .settings
            .agents
            .iter()
            .map(|spec| spec.name.clone().into())
            .collect();
        let picked = self.page_agent(root, cx).unwrap_or_default();
        let pane = cx.entity().downgrade();
        let at = root.to_path_buf();
        page_menu(
            "page-agent",
            onehand_ui::picker(
                "page-agent-trigger",
                picked.clone(),
                false,
                onehand_ui::ControlSize::Short,
                cx,
            ),
            picked.clone(),
            true,
            move |mut menu, _, _| {
                menu = menu.item(crate::controls::menu_label("Agent"));
                for name in &names {
                    let (pane, at, name) = (pane.clone(), at.clone(), name.clone());
                    menu = menu.item(
                        crate::controls::menu_item(name.clone())
                            .checked(name == picked)
                            .on_click(move |_, _, cx: &mut App| {
                                let _ = pane.update(cx, |pane: &mut Self, cx| {
                                    let kept = pane.page_drafts.entry(at.clone()).or_default();
                                    // Another agent offers its own choices.
                                    if kept.agent.as_ref() != Some(&name) {
                                        kept.picks.clear();
                                    }
                                    kept.agent = Some(name.clone());
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            },
        )
        .into_any_element()
    }

    /// The chip picking what the new worktree's branch starts from.
    fn base_chip(&self, root: &Path, locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let pane = cx.entity().downgrade();
        crate::base_picker::base_picker(
            "page-from",
            crate::base_picker::Stands::InStrip,
            &self.page_bases(root),
            &crate::projects::start_from(root, cx),
            &self.page_base(root, cx),
            true,
            locked.then_some(SENDING),
            cx,
            move |from, window, cx| {
                let _ = pane.update(cx, |pane, cx| pane.set_page_base(from.clone(), window, cx));
            },
        )
    }

    /// The one way on past what the page's send was refused, which sends it
    /// again; refused itself while the page has nothing to send.
    fn way_on(&self, way: &WayOn, cx: &mut Context<Self>) -> onehand_ui::Action {
        use crate::controls::Refuses as _;
        crate::controls::action("page-way-on")
            .short()
            .secondary()
            .label(way.label())
            // Cut in a narrow pane at a large zoom, and then said whole.
            .tooltip(way.label())
            .flex_shrink_1()
            .min_w_0()
            .debug_selector(|| "page-way-on".into())
            .refuses(self.page_refuses(cx))
            .on_click(cx.listener(|pane: &mut Self, _, _, cx| pane.take_page_way(cx)))
    }

    /// The chip picking where the session runs: the project's folder, one of
    /// its worktrees, or a new one.
    fn start_chip(
        &self,
        start: &StartIn,
        worktrees: &[(PathBuf, String)],
        splits: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = match start {
            StartIn::Project => "Project folder".to_string(),
            StartIn::Folder(folder) => worktrees.iter().find(|(at, _)| at == folder).map_or_else(
                || folder.display().to_string(),
                |(_, branch)| branch.clone(),
            ),
            StartIn::NewWorktree => "New worktree".to_string(),
        };
        let pane = cx.entity().downgrade();
        let picks: Vec<(StartIn, String)> =
            std::iter::once((StartIn::Project, "Project folder".into()))
                .chain(
                    worktrees
                        .iter()
                        .take(crate::projects::WORKTREES_SHOWN)
                        .map(|(folder, branch)| (StartIn::Folder(folder.clone()), branch.clone())),
                )
                .collect();
        let more = crate::projects::worktrees_cut(worktrees.len());
        let current = start.clone();
        page_menu(
            "page-start-in",
            onehand_ui::picker(
                "page-start-in-trigger",
                label.clone(),
                false,
                onehand_ui::ControlSize::Short,
                cx,
            ),
            label,
            false,
            move |mut menu, _, _| {
                menu = menu.item(crate::controls::menu_label("Start in"));
                let pick = |start: StartIn| {
                    let pane = pane.clone();
                    move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        let _ = pane.update(cx, |pane: &mut Self, cx| {
                            pane.set_page_start(start.clone(), None, window, cx);
                        });
                    }
                };
                for (start, label) in &picks {
                    menu = menu.item(
                        crate::controls::menu_item(label.clone())
                            .checked(*start == current)
                            .on_click(pick(start.clone())),
                    );
                }
                menu = menu.cut(&more);
                if splits {
                    menu = menu.separator().item(
                        crate::controls::menu_item("New worktree…")
                            .checked(current == StartIn::NewWorktree)
                            .on_click(pick(StartIn::NewWorktree)),
                    );
                }
                menu
            },
        )
        .into_any_element()
    }
}

#[cfg(test)]
impl ChatPane {
    /// Write `text` into the composer, as typing would.
    pub(crate) fn type_in_composer(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer
            .update(cx, |composer, cx| composer.typed(text, window, cx));
    }

    /// What the composer holds.
    pub(crate) fn composer_text(&self, cx: &App) -> String {
        self.composer.read(cx).text(cx)
    }

    /// Press Send.
    pub(crate) fn press_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.submit(window, cx);
    }
}

#[cfg(test)]
impl ChatPane {
    /// The page's default base was read.
    pub(crate) fn page_bases_read(&self, root: &Path) -> bool {
        self.page_bases(root).default.is_some()
    }

    /// Write `branch` into the page's branch field.
    pub(crate) fn type_branch(
        &mut self,
        branch: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page_branch.set_value(branch.to_string(), window, cx);
    }

    /// Why the last send from `root`'s page started nothing.
    pub(crate) fn page_failure(&self, root: &Path) -> Option<String> {
        Some(self.page_drafts.get(root)?.failure.clone()?.why)
    }
}

#[cfg(test)]
impl ChatPane {
    /// Where `root`'s page starts its session.
    pub(crate) fn page_start_of(&self, root: &Path) -> StartIn {
        self.page_drafts
            .get(root)
            .map(|kept| kept.start.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
impl ChatPane {
    /// Stage `path` on what the composer holds.
    pub(crate) fn stage_on_page(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |composer, cx| composer.stage_picked(path, cx));
    }
}

#[cfg(test)]
impl ChatPane {
    /// The labels the page's open list offers.
    pub(crate) fn page_matches(&self, cx: &App) -> Vec<String> {
        let Some(lists) = self.page_lists_on_screen(cx) else {
            return Vec::new();
        };
        self.composer.read(cx).match_labels(&lists, cx)
    }
}

#[cfg(test)]
impl ChatPane {
    /// Press Enter in the composer.
    pub(crate) fn press_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.enter(window, cx);
    }
}

#[cfg(test)]
impl ChatPane {
    /// Carry `meta` onto the page, as its row's *Continue* does.
    pub(crate) fn press_continue(
        &mut self,
        meta: &onehand_core::chat::ConvMeta,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.continue_on_page(meta, window, cx);
    }
}
