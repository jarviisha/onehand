//! The workspace page, the overview: what waits on the user and what is
//! working, every project, the newest past conversations and every
//! project's open issues. An entity of the window's, drawn by the chat pane.

use crate::chat::pane::{ChatPane, SessionSignal};
use crate::page_parts::PageProject;
use crate::page_parts::{count_of, page_card, page_head, page_top, pair, ruled};
use crate::tokens::PAGE_WIDE;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, EventEmitter, InteractiveElement, IntoElement, ParentElement, Rems, Render,
    SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div, rems,
};
use onehand_core::chat::ConvMeta;
use onehand_core::rel_time;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How many rows each of the workspace page's two activity groups draws: the
/// sessions and runs waiting on the user, and those working. Each holds an
/// agent open, so these are few by construction and this is a backstop rather
/// than an editorial cut.
const PAGE_ACTIVE: usize = 8;

/// How many projects the workspace page lists, one row each.
const PAGE_PROJECTS: usize = 20;

/// How many past conversations the workspace page offers to pick back up:
/// the newest few across every project, for "where was I".
const PAGE_RECENT: usize = 5;

/// How many open issues the workspace page lists. Enough to read down, not so
/// many that a workspace of busy projects builds a thousand rows nobody reaches.
const PAGE_ISSUES: usize = 100;

/// The width a project tile starts from.
const PAGE_TILE: Rems = rems(14.);

/// The widest a project tile grows into its row, so a short last row does not
/// stretch one tile across the page.
const PAGE_TILE_MAX: Rems = rems(21.);

/// A tile's first line, which the folder beside it is centred on.
const PAGE_TITLE_LINE: Rems = rems(1.25);

/// The page shown in place of a conversation when the user asks what the whole
/// workspace needs: the runs waiting on them, the runs working, and every
/// project's open issues.
pub(crate) struct WorkspacePage {
    /// The pane that draws this, read for what only it knows: each session's
    /// signal and title, and which conversations are open. Weak, since the
    /// pane holds this page's view.
    pane: WeakEntity<ChatPane>,
    /// Every project in rail order.
    projects: Vec<PageProject>,
    /// The project the issue list is narrowed to, or `None` for all of them.
    /// Kept while the page is away, for its next showing.
    filter: Option<PathBuf>,
    /// Every project's issues as last read. `None` while the first read is
    /// out, which is a wait rather than an answer.
    read: Option<Vec<(PathBuf, onehand_core::issues::Issues)>>,
    /// The files that could not be read, and why.
    failed: Vec<String>,
    /// What the list draws: `read` narrowed to the filter.
    shown: onehand_core::issues::Across,
    /// Every project's past conversations, newest first, with the project each
    /// belongs to. `None` while the read is out.
    recent: Option<Vec<(PathBuf, ConvMeta)>>,
    /// A tab stop for each row the page draws: one per session, and one
    /// per row up to the recent list's and the issue list's caps.
    keys: RowKeys,
    /// The read in flight, held so that a newer one drops it.
    _load: Option<gpui::Task<()>>,
}

/// The focus handles the page's rows are tab stops on, kept across frames.
#[derive(Default)]
struct RowKeys {
    sessions: HashMap<u64, gpui::FocusHandle>,
    recent: Vec<gpui::FocusHandle>,
    issues: Vec<gpui::FocusHandle>,
}

/// What the workspace page asks of the window.
pub(crate) enum WorkspacePageEvent {
    /// Open issue `number` of the project at `root`. Selecting a project and
    /// opening the Workbench are both the shell's.
    OpenIssue { root: PathBuf, number: u64 },
    /// Show session `uid`, in the window holding it.
    ShowSession {
        uid: u64,
        window: gpui::AnyWindowHandle,
    },
    /// Select the project at this root, on this host or here.
    ShowProject(Option<onehand_core::workspace::HostName>, PathBuf),
    /// Resume `archive` on `agent` in the project at `root`: the
    /// conversation `session`, which ran in `ran_in`.
    ResumeIn {
        root: PathBuf,
        agent: SharedString,
        archive: PathBuf,
        ran_in: PathBuf,
        session: String,
    },
}

impl EventEmitter<WorkspacePageEvent> for WorkspacePage {}

impl WorkspacePage {
    pub(crate) fn new(pane: WeakEntity<ChatPane>) -> Self {
        Self {
            pane,
            projects: Vec::new(),
            filter: None,
            read: None,
            failed: Vec::new(),
            shown: Default::default(),
            recent: None,
            keys: RowKeys::default(),
            _load: None,
        }
    }

    /// A handle for every session listed and every row up to the caps, made
    /// before the frame that draws them; a session gone lets its handle go.
    fn keep_row_keys(&mut self, cx: &mut Context<Self>) {
        let uids: HashSet<u64> = self
            .projects
            .iter()
            .flat_map(|project| project.sessions.iter().map(|(uid, _)| *uid))
            .collect();
        let keys = &mut self.keys;
        keys.sessions.retain(|uid, _| uids.contains(uid));
        for uid in uids {
            keys.sessions
                .entry(uid)
                .or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
        for (list, cap) in [
            (&mut keys.recent, PAGE_RECENT),
            (&mut keys.issues, PAGE_ISSUES),
        ] {
            while list.len() < cap {
                list.push(cx.focus_handle().tab_stop(true));
            }
        }
    }

    /// The titles of the open issues the page lists, as last read.
    #[cfg(test)]
    pub(crate) fn open_titles(&self) -> Vec<String> {
        self.shown
            .rows
            .iter()
            .map(|row| row.title.clone())
            .collect()
    }

    /// Narrow what was read to the filter. Run when either changes, not per
    /// frame, since it copies every open issue it keeps.
    fn refilter(&mut self) {
        let Some(read) = &self.read else {
            return;
        };
        // A filter on a folder whose project's file another row lists stands
        // for that row.
        let under = onehand_core::issues::listed_under(&self.issue_folders());
        let only = self
            .filter
            .as_ref()
            .map(|only| under.get(only).unwrap_or(only));
        let kept = read
            .iter()
            .filter(|(root, _)| only.is_none_or(|only| only == root))
            .cloned()
            .collect();
        self.shown = onehand_core::issues::open_across(kept, PAGE_ISSUES);
    }

    /// The recent conversations listed, by row and session id, for a test.
    #[cfg(test)]
    pub(crate) fn recent_keys(&self) -> Vec<(PathBuf, String)> {
        self.recent
            .iter()
            .flatten()
            .map(|(root, conv)| (root.clone(), conv.session_id.clone()))
            .collect()
    }

    /// Each row that keeps issues, with the file its project keeps them in,
    /// in rail order.
    fn issue_folders(&self) -> Vec<(PathBuf, PathBuf)> {
        self.projects
            .iter()
            .filter_map(|p| Some((p.root.clone(), p.issues.clone()?)))
            .collect()
    }

    /// What `root`, a folder on this machine, is called here, or its
    /// folder's name for a project this window does not hold — a run's
    /// project can be in another window. Never a host's project of the same
    /// path: every caller names a run, a conversation or an issue file here.
    fn label_of(&self, root: &Path) -> String {
        self.projects
            .iter()
            .find(|project| project.host.is_none() && project.root == root)
            .map(|project| project.label.to_string())
            .or_else(|| {
                root.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .unwrap_or_default()
    }
}

impl WorkspacePage {
    /// Come on screen over `projects`, every project in rail order with the
    /// file its issues are kept in, and read them afresh.
    pub(crate) fn show(&mut self, projects: Vec<PageProject>, cx: &mut Context<Self>) {
        // A filter survives the page being shown again, while its project does.
        self.filter = self
            .filter
            .take()
            .filter(|only| filter_options(&projects).any(|(_, root)| &root == only));
        self.projects = projects;
        self.read = None;
        self.failed = Vec::new();
        self.shown = Default::default();
        self.recent = None;
        self.reload(cx);
        cx.notify();
    }

    /// Read every project's issues and past conversations again. What is on
    /// screen stays until the new read lands, so a reload does not blank a
    /// list that already had something in it.
    pub(crate) fn reload(&mut self, cx: &mut Context<Self>) {
        // Each file once, under the first row of it: the folders of one
        // project share their issues.
        let folders = self.issue_folders();
        let under = onehand_core::issues::listed_under(&folders);
        let files: Vec<(PathBuf, PathBuf)> = folders
            .into_iter()
            .filter(|(root, _)| under.get(root) == Some(root))
            .collect();
        // A host's conversations are not kept here; what is filed under its
        // path is a folder of the same path here.
        // Each row's conversations, each conversation on one row.
        let roots: Vec<onehand_core::chat::Scope> = self
            .projects
            .iter()
            .filter(|p| p.host.is_none())
            .map(|p| crate::projects::scope_of(&p.root, cx))
            .collect();
        self._load = Some(cx.spawn(async move |page, cx| {
            let (read, failed, recent) = cx
                .background_executor()
                .spawn(async move {
                    let (mut read, mut failed) = (Vec::new(), Vec::new());
                    for (root, file) in files {
                        match onehand_core::issues::load_blocking(&file) {
                            Ok(issues) => read.push((root, issues)),
                            Err(why) => failed.push(why),
                        }
                    }
                    let recent = onehand_core::chat::list_across(
                        &onehand_core::chat::conversations_dir(),
                        &roots,
                    );
                    (read, failed, recent)
                })
                .await;
            let _ = page.update(cx, |page: &mut Self, cx| {
                page.read = Some(read);
                page.failed = failed;
                page.recent = Some(recent);
                page.refilter();
                cx.notify();
            });
        }));
    }

    /// Replace the page's projects with a fresher listing, keeping
    /// everything it has read. A filter on a project no longer listed goes.
    pub(crate) fn set_projects(&mut self, projects: Vec<PageProject>, cx: &mut Context<Self>) {
        if let Some(only) = &self.filter
            && !filter_options(&projects).any(|(_, root)| &root == only)
        {
            self.filter = None;
            self.refilter();
        }
        self.projects = projects;
        cx.notify();
    }

    /// Narrow the workspace page's issue list to one project, or `None` for all.
    fn filter_workspace(&mut self, only: Option<PathBuf>, cx: &mut Context<Self>) {
        self.filter = only;
        self.refilter();
        cx.notify();
    }

    /// The workspace page: what waits on the user and what is working among
    /// the sessions, then every project in a row, the
    /// newest past conversations, and every project's open issues.
    ///
    /// Sessions are read here, per frame, rather than held: a session's
    /// signal is the same query the rail draws its dots from.
    fn page(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let page = self;
        // What the pane alone knows, read once for the frame: each session's
        // signal and title, and the conversations open in one.
        let (sessions, open) = self
            .pane
            .read_with(cx, |pane, cx| {
                let sessions: HashMap<u64, _> = page
                    .projects
                    .iter()
                    .flat_map(|project| &project.sessions)
                    .map(|(uid, _)| (*uid, (pane.signal(*uid, cx), pane.title_for(*uid, cx))))
                    .collect();
                (sessions, pane.open_conversations(cx))
            })
            .unwrap_or_default();
        let signal = |uid: u64| sessions.get(&uid).and_then(|(signal, _)| *signal);
        let muted = cx.palette().muted_foreground;
        let warning = crate::theme::status_ink(cx).warning;
        let here = window.window_handle();
        let now = onehand_core::chat::now_secs();

        // The two activity cards gather the sessions that are doing something
        // or wait on the person.
        let (mut waiting, mut working) = (Vec::new(), Vec::new());
        // A session's row leads with the rail's mark, so the same dot means the
        // same thing in both places, and names the state in words at the end.
        // An idle session that has been read carries no signal and no row.
        for project in &page.projects {
            for (uid, fallback) in &project.sessions {
                let uid = *uid;
                let Some(signal) = signal(uid) else {
                    continue;
                };
                let title = sessions
                    .get(&uid)
                    .and_then(|(_, title)| title.clone())
                    .unwrap_or_else(|| fallback.to_string());
                let Some(focus) = page.keys.sessions.get(&uid) else {
                    continue;
                };
                let row = onehand_ui::lead_row(format!("workspace-session-{uid}"), focus, title)
                    .lead(onehand_ui::mark_slot(crate::rail::signal_mark(signal, cx)))
                    .facts(format!("{} · {}", project.label, signal.word()))
                    .opens(Rc::new(cx.listener(move |_: &mut Self, _, _, cx| {
                        cx.emit(WorkspacePageEvent::ShowSession { uid, window: here });
                    })))
                    .into_any_element();
                match signal {
                    // Moves on by itself, as a running one does.
                    SessionSignal::Busy | SessionSignal::HostWait | SessionSignal::HostLost => {
                        working.push(row)
                    }
                    SessionSignal::Lost
                    | SessionSignal::Failed
                    | SessionSignal::AwaitingUser
                    | SessionSignal::UnseenTurn => waiting.push(row),
                }
            }
        }
        // A list card says what it holds when it holds nothing, rather than
        // leaving a gap: the activity cards stay put whether or not anything is
        // running, so the page keeps one shape from one look to the next.
        // `total` is how many there are, of which `rows` may hold fewer.
        let list = |title: &'static str,
                    rows: Vec<gpui::AnyElement>,
                    total: usize,
                    cap: usize,
                    cut: fn(usize) -> onehand_ui::Cut,
                    empty: &'static str| {
            onehand_ui::list_box(title)
                .rows(rows.into_iter().take(cap))
                .empty(empty)
                .cut(cut(total.saturating_sub(cap)))
        };
        let (waiting_n, working_n) = (waiting.len(), working.len());
        let waiting = list(
            "Waiting on you",
            waiting,
            waiting_n,
            PAGE_ACTIVE,
            onehand_ui::Cut::more,
            "Nothing is waiting on you",
        )
        .count(waiting_n);
        let working = list(
            "Working",
            working,
            working_n,
            PAGE_ACTIVE,
            onehand_ui::Cut::more,
            "Nothing is running",
        )
        .count(working_n);

        // A tile per project: its name and the most urgent mark its sessions
        // carry, as on its rail row, then its branch, then what it holds. On a
        // row's surface inside the section's box, so the box alone draws the
        // group and a tile shows only where the pointer is.
        let tiles: Vec<gpui::AnyElement> = page
            .projects
            .iter()
            .take(PAGE_PROJECTS)
            .enumerate()
            .map(|(i, project)| {
                let holds = holds(project, page.read.as_deref());
                let place = match (&project.host, &project.git) {
                    (Some(host), Some(git)) => format!("On {host} · {git}"),
                    (Some(host), None) => format!("On {host}"),
                    (None, Some(git)) => git.clone(),
                    (None, None) => "Not a git repository".to_string(),
                };
                // The tile's hover says every line of it whole, so the lines
                // the tooltip lies over are still read.
                let said = [
                    project.label.clone(),
                    place.clone().into(),
                    holds.clone().into(),
                ];
                let rollup = SessionSignal::most_urgent(
                    project.sessions.iter().filter_map(|(uid, _)| signal(*uid)),
                );
                let (root, host) = (project.root.clone(), project.host.clone());
                // The folder in a column of its own, so the name and the
                // lines under it start on one edge.
                onehand_ui::row_parts::surface(false, cx)
                    .id(("workspace-project", i))
                    .flex_grow_1()
                    .flex_basis(PAGE_TILE)
                    .max_w(PAGE_TILE_MAX)
                    .py_2()
                    .h_flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div()
                            .flex_none()
                            .h(PAGE_TITLE_LINE)
                            .h_flex()
                            .items_center()
                            .child(
                                onehand_ui::glyph(Icon::Folder)
                                    .beside_chrome()
                                    .text_color(muted),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .font_medium()
                                            .child(project.label.clone()),
                                    )
                                    .children(
                                        rollup.map(|signal| crate::rail::signal_mark(signal, cx)),
                                    ),
                            )
                            .child(onehand_ui::meta_line(place, cx))
                            .child(onehand_ui::meta_line(holds, cx)),
                    )
                    .tooltip(onehand_ui::tip(move |window, cx| {
                        let said = said.clone();
                        onehand_ui::Tip::element(move |_, _| {
                            div().v_flex().gap_0p5().children(said.iter().cloned())
                        })
                        .build(window, cx)
                    }))
                    .on_click(cx.listener(move |_: &mut Self, _, _, cx| {
                        cx.emit(WorkspacePageEvent::ShowProject(host.clone(), root.clone()));
                    }))
                    .into_any_element()
            })
            .collect();
        let hidden_projects = page.projects.len().saturating_sub(PAGE_PROJECTS);
        let projects = (!tiles.is_empty()).then(|| {
            page_card("Projects", Some(page.projects.len()), None, cx)
                .w_full()
                .child(div().h_flex().flex_wrap().gap_2().w_full().children(tiles))
                .children(onehand_ui::cut_line(
                    &onehand_ui::Cut::more(hidden_projects),
                    cx,
                ))
        });

        // The past conversations to pick back up. One already open in a session
        // is left out: it is on the rail, and resuming it again would put the
        // same conversation in two sessions.
        let open: &HashSet<String> = &open;
        let resumable = || {
            page.recent
                .iter()
                .flatten()
                .filter(|(_, meta)| !open.contains(&meta.session_id))
        };
        let recent_total = resumable().count();
        let recent: Vec<gpui::AnyElement> = resumable()
            .zip(&page.keys.recent)
            .enumerate()
            .map(|(i, ((root, meta), focus))| {
                let (root, agent, archive) = (
                    root.clone(),
                    SharedString::from(meta.agent.clone()),
                    meta.dir.clone(),
                );
                let (ran_in, session) = (meta.root.clone(), meta.session_id.clone());
                onehand_ui::lead_row(format!("workspace-recent-{i}"), focus, meta.title.clone())
                    .lead_words(rel_time(now, meta.updated))
                    .facts(format!("{} · {}", page.label_of(&root), meta.agent))
                    .opens(Rc::new(cx.listener(move |_: &mut Self, _, _, cx| {
                        cx.emit(WorkspacePageEvent::ResumeIn {
                            root: root.clone(),
                            agent: agent.clone(),
                            archive: archive.clone(),
                            ran_in: ran_in.clone(),
                            session: session.clone(),
                        });
                    })))
                    .into_any_element()
            })
            .collect();
        // A section, not a box: a list read down the page, which the boxes
        // above set apart from the rest.
        let recent_n = page.recent.is_some().then_some(recent_total);
        let held = onehand_ui::wait::hold(
            gpui::SharedString::from(format!("{}-workspace-recent", cx.entity_id())),
            page.recent.is_none(),
            cx,
            || onehand_ui::waiting_line("Reading past conversations…", cx),
        );
        let recent = list(
            "Recent conversations",
            recent,
            recent_total,
            PAGE_RECENT,
            onehand_ui::Cut::earlier,
            "No past conversations to pick up",
        )
        .when_some(recent_n, |card, n| card.count(n))
        .map(|card| match (held, &page.recent) {
            (Some(line), _) => card.waiting(line),
            (None, None) => {
                card.waiting(onehand_ui::waiting_line("Reading past conversations…", cx))
            }
            (None, Some(_)) => card,
        });

        let unbound = keeps_no_issues(&page.projects);
        let this = cx.entity();
        let filter = crate::page_parts::project_filter(
            "workspace-filter",
            page.filter
                .as_deref()
                .map(|root| page.label_of(root).into()),
            filter_options(&page.projects),
            page.filter.clone(),
            onehand_ui::ControlSize::Short,
            move |only, cx| {
                this.update(cx, |page: &mut Self, cx| page.filter_workspace(only, cx));
            },
            cx,
        );
        let wait = onehand_ui::wait::line(
            gpui::SharedString::from(format!("{}-workspace-issues", cx.entity_id())),
            !unbound && page.read.is_none(),
            cx,
        );
        let held = wait == onehand_ui::wait::Line::Shows;
        let note = match &page.read {
            _ if unbound => Some("Issues are kept for the projects on this machine".to_string()),
            _ if held => Some("Looking for open issues…".to_string()),
            None => None,
            Some(_) if page.shown.rows.is_empty() => Some("No open issues".to_string()),
            Some(_) => None,
        };
        let rows: Vec<gpui::AnyElement> = page
            .shown
            .rows
            .iter()
            .filter(|_| !held)
            .zip(&page.keys.issues)
            .enumerate()
            .map(|(i, (row, focus))| {
                let (root, number) = (row.root.clone(), row.number);
                let trailing = page.label_of(&row.root);
                onehand_ui::lead_row(format!("workspace-issue-{i}"), focus, row.title.clone())
                    .lead_words(row.reference.clone().unwrap_or_else(|| "Draft".to_string()))
                    .badges(
                        row.labels
                            .iter()
                            .take(3)
                            .map(|label| onehand_ui::label_badge(label.clone(), cx)),
                    )
                    .facts(trailing)
                    .opens(Rc::new(cx.listener(move |_: &mut Self, _, _, cx| {
                        cx.emit(WorkspacePageEvent::OpenIssue {
                            root: root.clone(),
                            number,
                        });
                    })))
                    .into_any_element()
            })
            .collect();
        let (closed, left_out) = (page.shown.closed, page.shown.left_out);

        let issues = page_card(
            "Open issues",
            page.read.as_ref().map(|_| page.shown.rows.len() + left_out),
            (!unbound).then(|| filter.into_any_element()),
            cx,
        )
        .children(
            page.failed
                .iter()
                .map(|why| div().text_xs().text_color(warning).child(why.clone())),
        )
        .children(note.map(|note| onehand_ui::meta_line(note, cx)))
        // The page scrolls as one; the list is capped, not boxed in a scroll
        // of its own.
        .children((!rows.is_empty()).then(|| ruled(rows, cx)))
        // Said, not hidden: a list cut silently reads as the whole of it.
        .children(onehand_ui::cut_line(&onehand_ui::Cut::more(left_out), cx))
        .children((closed > 0 && !unbound).then(|| {
            onehand_ui::meta_line(
                match closed {
                    1 => "1 closed issue is not listed".to_string(),
                    n => format!("{n} closed issues are not listed"),
                },
                cx,
            )
        }));
        div()
            .size_full()
            .v_flex()
            // The head stays put over a line, as every page's does.
            .child(page_top(
                Some(PAGE_WIDE),
                [page_head(
                    "Overview",
                    Some("What runs in this workspace, and what waits on you".into_any_element()),
                    Vec::new(),
                    cx,
                )
                .into_any_element()],
            ))
            .child(
                // **The cards scroll as one, from the top.** Cards that fill
                // in as their reads land would move a centred page every time
                // one arrived, and a single scroll keeps every card reachable
                // however tall the page grows.
                div()
                    .id("workspace-page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_8()
                    .py_6()
                    .child(
                        div().h_flex().w_full().justify_center().child(
                            div()
                                .v_flex()
                                .gap_6()
                                .w_full()
                                .max_w(PAGE_WIDE)
                                .text_size(crate::tokens::CHROME_TEXT)
                                .child(pair(waiting, working))
                                .children(projects)
                                .child(pair(recent, issues)),
                        ),
                    ),
            )
            .into_any_element()
    }
}

impl Render for WorkspacePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep_row_keys(cx);
        self.page(window, cx)
    }
}

/// What a project's tile says it holds: its sessions and open issues.
/// `read` is `None` while the issues are still being read, which is a wait and
/// not an answer of none. A host's project has no issue file here, and what is
/// read under its path is a folder of the same path here: it says its sessions
/// alone.
fn holds(
    project: &PageProject,
    read: Option<&[(PathBuf, onehand_core::issues::Issues)]>,
) -> String {
    let sessions = project.sessions.len();
    if project.host.is_some() {
        return match sessions {
            0 => "No sessions".to_string(),
            n => count_of(n, "session"),
        };
    }
    let open = read.map(|read| {
        read.iter()
            .find(|(root, _)| *root == project.root)
            .map_or(0, |(_, issues)| {
                issues.listed().iter().filter(|issue| issue.open()).count()
            })
    });
    let holds: Vec<String> = [
        (sessions > 0).then(|| count_of(sessions, "session")),
        open.filter(|n| *n > 0).map(|n| count_of(n, "open issue")),
    ]
    .into_iter()
    .flatten()
    .collect();
    match (holds.is_empty(), open) {
        (false, _) => holds.join(" · "),
        (true, None) => "Looking for open issues…".to_string(),
        (true, Some(_)) => "Nothing open".to_string(),
    }
}

/// Whether no project keeps an issue file: a workspace of host projects
/// alone, or of folders whose projects are still being found.
fn keeps_no_issues(projects: &[PageProject]) -> bool {
    !projects.is_empty() && projects.iter().all(|project| project.issues.is_none())
}

/// The projects the page can be narrowed to, as (name, root): those on this
/// machine. A host's project has no issues, runs or conversations here, and
/// its path would narrow the page to a folder of the same path here.
fn filter_options(
    projects: &[PageProject],
) -> impl Iterator<Item = (SharedString, PathBuf)> + use<'_> {
    projects
        .iter()
        .filter(|project| project.host.is_none())
        .map(|project| (project.label.clone(), project.root.clone()))
}

#[cfg(test)]
mod tests;
