//! The header's history menu: the past conversations of the project on
//! screen, and going back to choosing one.

use super::{ChatPane, ChatPaneEvent, rel_time};
use crate::chat::conversation::{Conversation, Held, SessionPhase};
use crate::controls::Named as _;
use gpui::{App, Context, IntoElement, ParentElement, SharedString, Styled, div};
use onehand_core::chat::{Chat, KeptSettings, Permissions};
use onehand_core::control::drive::ResumeRefused;
use onehand_ui::Icon;
use onehand_ui::Paint;
use std::path::Path;

/// The title and the key of the conversation `chat` is on, before it is left,
/// and what the session is set to.
fn left_behind(chat: &Chat) -> (Option<String>, Option<String>, KeptSettings) {
    let key = chat.conversation_key().map(str::to_string);
    (chat.conversation_title(), key, chat.settings_kept())
}

impl ChatPane {
    /// Go back to choosing which past conversation this session should run.
    ///
    /// The live one has its name and settings written on the way out: the
    /// transcript is written at the end of every turn, so an idle conversation
    /// is already on disk, but the title and the selector picks are metadata
    /// and leaving without writing them would lose them.
    ///
    /// The adapter stays up until a choice is made. Dropping it here would gain
    /// nothing -- the choice is what decides which conversation to connect to,
    /// and `connect` drops it before spawning the replacement anyway.
    pub(super) fn show_history(&mut self, cx: &mut Context<Self>) {
        let Some(uid) = self.active else {
            return;
        };
        let Some(conv) = self.conversations.get(&uid) else {
            return;
        };
        let busy = conv.session().is_some_and(|s| s.read(cx).chat().busy);
        let run = crate::task::works_in(uid, cx);
        if let Err(why) = crate::control::drive().may_leave_conversation(uid, busy, run) {
            cx.emit(ChatPaneEvent::SwitchRefused(resume_refused(why)));
            return;
        }
        // Its name and settings, written alone: this can come mid-turn, when
        // a line written would be a step not yet finished.
        let live = conv.session().cloned();
        if let Some(session) = &live {
            session.update(cx, |session, cx| session.save_meta(cx));
        }
        let live = live.map(|session| session.entity_id());
        // Its own folder's alone: a conversation resumed in this session
        // runs in this session's folder.
        let (scope, agent) = (
            onehand_core::chat::Scope::folder(conv.root.clone()),
            conv.spec.name.clone(),
        );
        cx.spawn(async move |pane, cx| {
            let past = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::chat::list_conversations(
                        &onehand_core::chat::conversations_dir(),
                        &scope,
                        Some(&agent),
                    )
                })
                .await;
            let _ = pane.update(cx, |pane: &mut Self, cx| {
                // An empty list is not a picker with nothing in it -- it is a
                // session that has never been anywhere else, and putting up a
                // page whose only option is the one already on screen would be
                // a dead end.
                //
                // Only onto the session it was asked on: one restarted or
                // closed meanwhile is not taken off its conversation by a list
                // read for the one before.
                if !past.is_empty() {
                    pane.choose_history(uid, live, past);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Leave `uid`'s conversation on disk and start a fresh one in the same
    /// session, answering whether it started.
    ///
    /// The picker's *Start a new conversation*, without the picker: the same
    /// refusals *Resume in this session…* has, and the name and settings of
    /// the conversation left written on the way out. The fresh one starts on
    /// those settings.
    ///
    /// **The live session is taken apart first.** Connecting over a live
    /// session carries its names into the replacement, which is right for a
    /// restart and wrong here: a fresh conversation named for the last one
    /// reads as the last one still running.
    pub(super) fn new_conversation(&mut self, uid: u64, cx: &mut Context<Self>) -> bool {
        let Some(session) = self.session_of(uid).cloned() else {
            return false;
        };
        let busy = session.read(cx).chat().busy;
        let run = crate::task::works_in(uid, cx);
        if let Err(why) = crate::control::drive().may_leave_conversation(uid, busy, run) {
            cx.emit(ChatPaneEvent::SwitchRefused(resume_refused(why)));
            return false;
        }
        session.update(cx, |session, cx| session.save_meta(cx));
        let (label, conversation, kept) = left_behind(session.read(cx).chat());
        drop(session);
        if let Some(conv) = self.conversations.get_mut(&uid) {
            conv.disconnect();
        }
        self.start(uid, None, cx);
        self.start_on(uid, Some(kept), cx);
        cx.emit(ChatPaneEvent::LeftConversation {
            uid,
            label,
            conversation,
        });
        cx.notify();
        true
    }

    /// Set the conversation just started fresh in `uid` to `kept`, what the
    /// one it left was set to, or to its project's level where it left none,
    /// before its agent is up to be asked anything.
    fn start_on(&mut self, uid: u64, kept: Option<KeptSettings>, cx: &mut Context<Self>) {
        let Some(session) = self.session_of(uid).cloned() else {
            return;
        };
        let (root, on_host) = {
            let session = session.read(cx);
            (session.chat().root.clone(), session.on_host)
        };
        let mut kept = kept.unwrap_or_else(|| KeptSettings {
            permissions: crate::projects::of(&root, cx)
                .map(|project| project.permissions)
                .unwrap_or_default(),
            ..KeptSettings::default()
        });
        let worker = crate::control::lead_of(uid).is_some();
        kept.permissions = Permissions::of_new_conversation(kept.permissions, worker, on_host);
        session.update(cx, |session, cx| {
            session.drive(cx, |chat, _| ((), chat.start_on(kept)))
        });
    }

    /// [`Self::new_conversation`] on the session on screen.
    pub(crate) fn new_conversation_on_screen(&mut self, cx: &mut Context<Self>) {
        if let Some(uid) = self.active {
            self.new_conversation(uid, cx);
        }
    }

    /// The picker's *Start a new conversation* on `uid`, answering whether it
    /// left a conversation that was live.
    ///
    /// Leaving one held live is leaving it as *New conversation* does, and on
    /// a host the session it watched there is ended the same way. A picker
    /// put up as a session first opens left nothing, and a host session it
    /// was opened to watch is not ended for it.
    pub(super) fn start_fresh(&mut self, uid: u64, cx: &mut Context<Self>) -> bool {
        let left = (self.conversations.get(&uid))
            .and_then(|conv| conv.held())
            .map(|held| left_behind(held.read(cx).chat()));
        if !self.start(uid, None, cx) {
            return false;
        }
        let leaves = left.is_some();
        let kept = left.as_ref().map(|(_, _, kept)| kept.clone());
        self.start_on(uid, kept, cx);
        if let Some((label, conversation, _)) = left {
            cx.emit(ChatPaneEvent::LeftConversation {
                uid,
                label,
                conversation,
            });
        }
        leaves
    }

    /// Put `uid` on choosing from `past`, holding the session live on it if
    /// it is still the one `live` names.
    pub(super) fn choose_history(
        &mut self,
        uid: u64,
        live: Option<gpui::EntityId>,
        past: Vec<onehand_core::chat::ConvMeta>,
    ) {
        let Some(conv) = self.conversations.get_mut(&uid) else {
            return;
        };
        if conv.session().map(|session| session.entity_id()) != live {
            return;
        }
        let held = match std::mem::replace(&mut conv.phase, SessionPhase::Opening) {
            SessionPhase::Live { session, _watch } => Some(Held { session, _watch }),
            SessionPhase::Opening | SessionPhase::ChoosingHistory { .. } => None,
        };
        conv.phase = SessionPhase::ChoosingHistory { past, _held: held };
    }

    /// The way back to a conversation this project has already had — as a
    /// session of its own, beside the one on screen.
    ///
    /// **The gap it fills.** Every other route to an archive costs the session
    /// in front of the user. The project page lists them and mints a session on
    /// the one picked, but it is what the centre of the window shows *instead
    /// of* a conversation, so reaching it meant closing every session in the
    /// project first; and the title menu's own picker leaves nothing running —
    /// it takes the session on screen off its conversation to ask the question.
    /// So this is the one that opens an old conversation and keeps the current
    /// one where it is, as a second row in the rail.
    ///
    /// **A menu on a header button rather than a dialog**, because it is a
    /// short list of one project's own conversations and the header is already
    /// where the things about this pane are. A modal over the conversation to
    /// pick a conversation is a heavier gesture than the choice deserves.
    ///
    /// **Every agent's**, as the project page's list is and for the same reason:
    /// the question is which conversation, and which agent had it is a property
    /// of the answer rather than a filter on the question. The title menu's
    /// picker is the narrow one, because there the agent is already decided.
    ///
    /// **A conversation already open is listed and refused, not hidden.** Two
    /// sessions on one archive both believe the transcript so far is on disk, so
    /// the second one's first turn writes the file back holding only what came
    /// after it. Dropping the row instead would leave the one conversation the
    /// user is most likely to look for missing from the list with nothing said.
    pub(super) fn history_control(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // Owned rather than borrowed out of the sessions: the menu is built
        // later, from a closure that outlives this borrow of the pane.
        let open = self.open_everywhere(cx);
        let now = onehand_core::chat::now_secs();
        let folder = self
            .archives
            .as_ref()
            .map(|held| held.root.clone())
            .unwrap_or_default();
        let held = self.archives.as_ref().and_then(|held| held.found.as_ref());
        let rows: Vec<HistoryRow> = held
            .into_iter()
            .flatten()
            .take(HISTORY_ROWS)
            .map(|meta| HistoryRow {
                title: SharedString::from(meta.title.clone()),
                // The age, and the agent only where it is not the one running
                // this session — on a machine with one agent configured, naming
                // it on every row is a column of the same word.
                aside: SharedString::from(format!(
                    "{} · {}",
                    rel_time(now, meta.updated),
                    meta.agent
                )),
                open: open.iter().any(|id| id == &meta.session_id),
                resume: super::project_page::resume_of(&folder, meta),
            })
            .collect();
        let hidden = held.map_or(0, |all| all.len().saturating_sub(HISTORY_ROWS));
        // `None` is the read still out and `Some([])` is a project that has
        // never been prompted. One is a wait and the other is an answer, and a
        // menu that gives the second while the first is true tells somebody with
        // a hundred conversations that they have none.
        // The read is said once it has run a moment; a quick one says
        // nothing till it answers.
        let says = onehand_ui::wait::waiting(
            SharedString::from(format!(
                "{}-history-reading-{}",
                cx.entity_id(),
                folder.display()
            )),
            held.is_none(),
            cx,
        );
        let standing = match held {
            None if says => Some(SharedString::from("Reading past conversations…")),
            None => None,
            Some(all) if all.is_empty() => {
                Some(SharedString::from("No conversations in this project yet"))
            }
            Some(_) => None,
        };
        let this = cx.entity();

        onehand_ui::strip_control("history", Icon::GalleryVerticalEnd, false, cx)
            .named("Open a past conversation in a new session")
            // Anchored to its own right-hand corner: this button sits at the end
            // of the header, and a menu hanging rightwards from it opens off the
            // edge of the window.
            .menu(gpui::Anchor::TopRight, move |menu, _, cx| {
                let muted = cx.palette().muted_foreground;
                // A project is worked in for months and every conversation had
                // in it is a row here, so the list is longer than a menu's
                // height by design. Without this the rows past the bottom are
                // built and drawn with no way to reach them.
                let menu = menu.scrollable(true);
                let menu = match standing.clone() {
                    Some(line) => menu.item(crate::controls::menu_still(move |_, _| {
                        div().text_color(muted).child(line.clone())
                    })),
                    None => menu,
                };
                let menu = rows.iter().enumerate().fold(menu, |menu, (i, row)| {
                    let entry = onehand_ui::menu_entry(("past-conversation", i), row.title.clone())
                        .aside(match row.open {
                            true => SharedString::from("already open"),
                            false => row.aside.clone(),
                        });
                    match row.open {
                        // Already open keeps the arrow with its refusal, so the
                        // pointer stays a promise a row can keep.
                        true => menu.item(entry.still()),
                        false => {
                            let (start, resume) = (this.clone(), row.resume.clone());
                            menu.item(entry.acts().on_click(move |_, _, cx: &mut App| {
                                start.update(cx, |_: &mut Self, cx| {
                                    cx.emit(resume.event());
                                });
                            }))
                        }
                    }
                });
                // Said out loud rather than left as a list that simply stops: a
                // cut nobody is told about reads as archives that were lost.
                match hidden {
                    0 => menu,
                    n => menu.separator().cut(&onehand_ui::Cut::earlier(n)),
                }
            })
    }
}

/// How many past conversations the header's menu offers before it stops and
/// says so.
///
/// **High enough that it is not the thing deciding what the list shows.** The
/// menu scrolls, so what a reader can reach is not bounded by what fits; this
/// bounds the *work*, because a menu builds every row it holds the moment it
/// opens. It sits far past what anybody scrolls a menu for — the menu's own
/// height shows on the order of a dozen rows at a time — so it is a backstop
/// against a store nothing ever prunes rather than an editorial cut, and the one
/// time it bites it says so.
const HISTORY_ROWS: usize = 200;

/// One row of that menu, prepared before the menu builder runs.
///
/// The builder is an `Fn` that outlives the borrow of the pane these came from,
/// so everything it needs is copied out here rather than read through a handle
/// at the moment it draws.
struct HistoryRow {
    title: SharedString,
    /// How long ago, and which agent had it.
    aside: SharedString,
    /// Whether a session in this window is already on this conversation.
    open: bool,
    /// What pressing it asks: a session here, or the conversation where it
    /// ran.
    resume: super::project_page::Resume,
}

impl ChatPane {
    /// The conversations this pane's sessions have open, by their ids: a
    /// session added to resume one counts before it has connected.
    pub(crate) fn open_ids(&self, cx: &App) -> Vec<String> {
        let live = self
            .conversations
            .values()
            .filter_map(Conversation::session)
            .filter_map(|session| session.read(cx).chat().conversation_key().map(String::from));
        let resuming = self.not_up().map(|(_, id)| id.to_string());
        live.chain(resuming).collect()
    }

    /// Each session added to resume a conversation and not up yet, with the
    /// id of that conversation.
    pub(super) fn not_up(&self) -> impl Iterator<Item = (u64, &str)> {
        (self.resuming.iter())
            .filter(|(uid, _)| self.session_of(**uid).is_none())
            .map(|(uid, id)| (*uid, id.as_str()))
    }

    /// The session of this pane that has the conversation kept in `dir` open.
    pub(crate) fn holding(&self, dir: &Path, cx: &App) -> Option<u64> {
        let open: Vec<(u64, String)> = self
            .conversations
            .iter()
            .filter_map(|(uid, conv)| {
                let id = conv
                    .session()?
                    .read(cx)
                    .chat()
                    .conversation_key()?
                    .to_string();
                Some((*uid, id))
            })
            .chain(self.not_up().map(|(uid, id)| (uid, id.to_string())))
            .collect();
        held_by(&open, dir)
    }

    /// The conversations a session of any window has open, by their ids.
    pub(super) fn open_everywhere(&self, cx: &Context<Self>) -> Vec<String> {
        self.open_ids(cx)
            .into_iter()
            .chain(open_elsewhere(cx.entity_id(), cx))
            .collect()
    }
}

/// What a person is told when a session is not put on another
/// conversation.
pub(super) fn resume_refused(why: ResumeRefused) -> String {
    match why {
        ResumeRefused::LeadsWorkers => {
            "This session leads workers; close them or the session first"
        }
        ResumeRefused::AlreadyOpen => "This conversation is already open in a session",
        ResumeRefused::RunWorks => "A run works in this session: stop it first",
        ResumeRefused::TurnRunning => "Wait for the turn to end first",
    }
    .to_string()
}

/// The conversations a session of another window has open, by their ids,
/// `skip` being this window's pane.
fn open_elsewhere(skip: gpui::EntityId, cx: &App) -> Vec<String> {
    crate::windows::live(cx)
        .into_iter()
        .map(|(_, shell)| shell.read(cx).chat_pane().clone())
        .filter(|pane| pane.entity_id() != skip)
        .flat_map(|pane| pane.read(cx).open_ids(cx))
        .collect()
}

/// Which of `open`, sessions with the ids of their conversations, holds the
/// one kept in `dir`.
pub(super) fn held_by(open: &[(u64, String)], dir: &Path) -> Option<u64> {
    let store = onehand_core::chat::conversations_dir();
    open.iter()
        .find(|(_, id)| onehand_core::chat::conv_dir(&store, id) == dir)
        .map(|(uid, _)| *uid)
}

/// Whether one of `open`, conversations by their ids, is the one kept in
/// `dir`.
pub(crate) fn is_open(open: &[String], dir: &Path) -> bool {
    let store = onehand_core::chat::conversations_dir();
    open.iter()
        .any(|id| onehand_core::chat::conv_dir(&store, id) == dir)
}
