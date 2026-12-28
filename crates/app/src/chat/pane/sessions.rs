use super::fork::StagedFork;
use super::project_page::EmptyProject;
use super::{ChatPane, ChatPaneEvent, ProjectFacts, Restart, SessionSignal, switching_away};
use crate::chat::conversation::HostAt;
use crate::chat::conversation::{Conversation, SessionPhase};
use crate::chat::session::{BeginOnHost, ChatEvent, ChatSession};
use gpui::{App, Context, Entity, SharedString, Window};
use onehand_core::acp::Opening;
use onehand_core::chat::drive::{Closing, Ended, Input, Restarting, Signal};
use onehand_core::chat::{Chat, ConvMeta};
use onehand_core::config::AgentSpec;
use onehand_core::host::session::host_begin;
use onehand_core::host::wire::HostSession;
use onehand_core::workspace::HostName;
use onehand_core::workspace::drive::StartsOn;
use std::collections::hash_map::Entry;
use std::path::PathBuf;

impl ChatPane {
    /// Show `uid`'s conversation, spawning its adapter the first time.
    ///
    /// Lazy on purpose: a workspace with a dozen roots must not launch a dozen
    /// agent processes at boot. `host` is the host the project's sessions run
    /// on, and the folder they run in there; `starts` what the workspace's
    /// drive says a session shown the first time starts on.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        uid: u64,
        root: PathBuf,
        host: Option<HostAt>,
        spec: &AgentSpec,
        starts: StartsOn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A host project keeps none of its conversations here; an offloaded
        // one keeps those it had before it went.
        let kept_here = host.as_ref().is_none_or(|(_, cwd)| *cwd != root);
        // A fork's staged read is the pane's, taken for the session it was
        // staged for whatever happens next.
        let fork = self.take_fork(uid);
        // An entry in the map *is* "already being set up", whatever phase it has
        // reached. Before there was one entry there were three maps and three
        // checks, and two quick selections of the same session could both pass
        // them and both run the history scan -- one adapter process spawned for
        // nothing, and the conversation it belonged to archiving itself on the
        // way out.
        if let Entry::Vacant(slot) = self.conversations.entry(uid) {
            slot.insert(Conversation {
                host,
                dirs: self.held_dirs.remove(&uid).unwrap_or_default(),
                ..Conversation::opening(root.clone(), spec.clone())
            });
            // **A new session connects; it does not ask.** Every session in this
            // app is minted by an explicit action -- the rail's *New*, a
            // project's menu, the project page -- and each of those is a request
            // for a session, not a question about which conversation to have.
            // This used to scan for past conversations first and put the resume
            // picker up whenever it found any, so *New session* landed on a page
            // asking the user to choose a conversation, immediately after they
            // had chosen not to resume one.
            //
            // Nothing went with it: the project page lists that project's
            // archives above the button that starts a session, and a session
            // already running reaches the same picker from its header menu.
            match (starts, fork) {
                (StartsOn::Fork, Some(staged)) => {
                    self.connect_as(uid, Start::Fork(staged), None, cx)
                }
                (StartsOn::Watch(id), _) => self.connect_as(uid, Start::Watch(id), None, cx),
                (StartsOn::Resume(archive), _) => self.resume(uid, archive, cx),
                // A fork whose staged read went meanwhile starts fresh.
                (StartsOn::Fresh | StartsOn::Fork, _) => self.connect(uid, None, cx),
            }
        }
        if switching_away(self.active, uid) {
            self.leave_shown_session(window, cx);
            self.restore_draft(uid, window, cx);
        }
        self.leave_page(window, cx);
        self.page = None;
        // The project's page is made again when the pane next stands on it,
        // so it reads its lists anew: a session closed meanwhile is among its
        // past conversations, or its host's sessions.
        self.put_project_page(None, cx);
        self.active = Some(uid);
        // The header's menu is about the project, so it follows the project
        // rather than the session: switching between two sessions of one root
        // reads the same list and does not re-read it. A host's session lists
        // nothing of this machine's.
        if kept_here {
            self.follow_archives(&root, cx);
        }
        if window.is_window_active() {
            self.shown(uid, cx);
        }

        self.composer
            .read(cx)
            .state
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    /// Put down everything that belonged to the session leaving the screen.
    ///
    /// One place, because both of these are the same rule wearing two hats:
    /// each is pane-level state whose meaning is a single conversation. Spread
    /// across the call sites they were written at some of them and not others,
    /// which is a session opening onto the previous one's half-typed prompt.
    pub(super) fn leave_shown_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The composer is emptied *unconditionally*, so "no session showing"
        // always means "nothing composed". Anything weaker leaves a prompt in
        // the box after the session it was written for was closed, and the next
        // session opens holding it.
        let draft = self
            .composer
            .update(cx, |composer, cx| composer.take_draft(window, cx));
        // A draft belonging to nobody -- typed against a session that has since
        // been closed -- has nowhere to go back to.
        match self.active_conversation_mut() {
            Some(conv) => conv.draft = (!draft.is_empty()).then_some(draft),
            // Off a project's page, what was written there stays with it.
            None => self.stash_page_draft(draft, cx),
        }
        self.prompt_list.put_away();
    }

    /// Put back `back`, a prompt of `uid`'s that never went, where it is
    /// written: its words ahead of whatever was typed since, its files with
    /// what is staged, so nothing is lost.
    pub(super) fn unsent(
        &mut self,
        uid: u64,
        back: onehand_core::chat::QueuedPrompt,
        cx: &mut Context<Self>,
    ) {
        if self.active != Some(uid) {
            if let Some(conv) = self.conversations.get_mut(&uid) {
                conv.draft
                    .get_or_insert_with(crate::chat::composer::Draft::default)
                    .put_first(back);
            }
            return;
        }
        let composer = self.composer.clone();
        let at = self.window_handle();
        // The window is not in reach from a session's news; written into the
        // composer once this update is done.
        cx.defer(move |cx| {
            let _ = at.update(cx, |_, window, cx| {
                composer.update(cx, |composer, cx| {
                    let mut draft = composer.take_draft(window, cx);
                    draft.put_first(back);
                    composer.restore_draft(draft, window, cx);
                });
            });
        });
    }

    /// Give `uid` back whatever it had unsent. The composer was emptied by the
    /// stash, so a session with no draft correctly opens on a blank one.
    fn restore_draft(&mut self, uid: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self
            .conversations
            .get_mut(&uid)
            .and_then(|conv| conv.draft.take())
        else {
            return;
        };
        self.composer
            .update(cx, |composer, cx| composer.restore_draft(draft, window, cx));
    }

    /// Connect `uid`, optionally resuming an archived conversation.
    pub(super) fn start(
        &mut self,
        uid: u64,
        resume: Option<ConvMeta>,
        cx: &mut Context<Self>,
    ) -> bool {
        // The picker may hold the session it was opened over live, and a run
        // may have come back to it meanwhile: leaving it is asked again.
        let held = (self.conversations.get(&uid)).and_then(|conv| conv.held().cloned());
        if let Some(held) = held {
            let busy = held.read(cx).chat().busy;
            let run = crate::task::works_in(uid, cx);
            if let Err(why) = crate::control::drive().may_leave_conversation(uid, busy, run) {
                cx.emit(ChatPaneEvent::SwitchRefused(
                    super::history::resume_refused(why),
                ));
                return false;
            }
        }
        match resume {
            Some(meta) => {
                let open = self.open_everywhere(cx);
                if let Err(why) = crate::control::drive().may_resume(&meta.session_id, &open) {
                    cx.emit(ChatPaneEvent::SwitchRefused(
                        super::history::resume_refused(why),
                    ));
                    return false;
                }
                // Off the picker at once, so nothing else is chosen while
                // the conversation is read; the session it held goes with it.
                if let Some(conv) = self.conversations.get_mut(&uid) {
                    conv.disconnect();
                }
                cx.notify();
                self.resume(uid, meta.dir, cx);
            }
            None => self.connect(uid, None, cx),
        }
        true
    }

    /// Connect `uid` on the conversation kept in `archive`, read off the UI
    /// thread first. Only the last read asked for lands, and only on a
    /// session still opening: one closed, connected or sent back to the
    /// picker meanwhile is not taken over by it.
    ///
    /// A lead's conversation brings back the workers it still held.
    pub(super) fn resume(&mut self, uid: u64, archive: PathBuf, cx: &mut Context<Self>) {
        self.reading.insert(uid, archive.clone());
        cx.spawn(async move |pane, cx| {
            let read = archive.clone();
            let stored = cx
                .background_executor()
                .spawn(async move { onehand_core::chat::load(&read) })
                .await;
            let _ = pane.update(cx, |pane, cx| {
                if pane.reading.get(&uid) != Some(&archive) {
                    return;
                }
                pane.reading.remove(&uid);
                if pane
                    .conversations
                    .get(&uid)
                    .is_some_and(Conversation::is_opening)
                {
                    pane.connect(uid, stored, cx);
                    crate::control::bring_back(uid, archive.clone(), cx);
                }
            });
        })
        .detach();
    }

    /// Spawn an adapter for `uid` and fold its events into this pane.
    ///
    /// `stored` is both the conversation to resume *and* what the transcript
    /// shows until the agent's replay arrives -- adopting it up front is what
    /// keeps a resume (or a restart) from blanking the pane while the adapter
    /// comes up.
    pub(super) fn connect(
        &mut self,
        uid: u64,
        stored: Option<onehand_core::chat::ConversationSnapshot>,
        cx: &mut Context<Self>,
    ) {
        let start = match stored {
            Some(stored) => Start::Resume(stored),
            None => Start::Fresh,
        };
        self.connect_as(uid, start, None, cx);
    }

    /// [`Self::connect`], starting the conversation as `start` says; on a
    /// host, a restart watching `watched` again, the host session the
    /// workspace says it was on.
    fn connect_as(
        &mut self,
        uid: u64,
        start: Start,
        watched: Option<HostSession>,
        cx: &mut Context<Self>,
    ) {
        let Some(conv) = self.conversations.get_mut(&uid) else {
            return;
        };
        let (root, spec, dirs) = (conv.root.clone(), conv.spec.clone(), conv.dirs.clone());
        // What the old session had sent, counted on: who prompted a worker is
        // read from it, and the new chat would start it from nothing.
        let sent = conv
            .session()
            .map_or(0, |session| session.read(cx).chat().prompts_sent);
        let (on_host, start, sent_before) = match &conv.host {
            None => (None, start, sent),
            Some((host, cwd)) => {
                let (begin, start, sent) = host_begin(start, watched.as_ref(), sent);
                let (host, cwd) = (host.clone(), cwd.clone());
                (Some(BeginOnHost { host, cwd, begin }), start, sent)
            }
        };
        // Its names too: a worker's stand-in is never saved, and a name its
        // lead gave is not written down until a turn ends.
        let titles = conv.session().map(|session| {
            let chat = &session.read(cx).chat();
            (chat.custom_title.clone(), chat.stand_in_title.clone())
        });
        // And what onehand still had to tell its agent: a lead restarted
        // after losing its agent is still owed its workers' news.
        let notes = conv
            .session()
            .map(|session| session.read(cx).chat().notes_kept().to_vec())
            .unwrap_or_default();
        // Whatever the session was on goes *before* the replacement is spawned.
        // On a restart that is the old adapter, and its pump owns the event
        // stream: dropping it afterwards would briefly leave two processes on
        // one conversation.
        conv.disconnect();
        let session = ChatSession::spawn(
            uid,
            root.clone(),
            &spec,
            start.opening(|staged| Opening::Fork {
                from: staged.from.clone(),
                message: staged.message.clone(),
            }),
            dirs,
            on_host,
            cx,
        );
        // A board task's lane comes back under its board's policy.
        crate::task::cap_restarted(uid, &session, cx);
        if sent_before > 0 {
            session.update(cx, |session, cx| {
                session.drive(cx, |chat, _| {
                    chat.carry_sent(sent_before);
                    ((), Vec::new())
                })
            });
        }
        if let Some((custom, stand_in)) = titles {
            session.update(cx, |session, cx| {
                session.drive(cx, |chat, _| {
                    chat.carry_titles(custom, stand_in);
                    ((), Vec::new())
                })
            });
        }
        if !notes.is_empty() {
            session.update(cx, |session, cx| {
                session.drive(cx, |chat, _| {
                    chat.carry_notes(notes);
                    ((), Vec::new())
                })
            });
        }
        crate::control::watch_conversation(uid, &session, cx);
        cx.emit(ChatPaneEvent::AgentStarted);
        // The conversation is adopted *before* the adapter's replay lands,
        // so a stale resume still shows it instead of a blank pane. Through
        // the session rather than into its model directly: adopting is what
        // parses the markdown being adopted, and a transcript whose blocks
        // are unparsed draws its own source.
        match start {
            Start::Fresh | Start::Watch(_) | Start::Restart(None, _) => {}
            Start::Resume(stored) | Start::Restart(Some(stored), _) => {
                session.update(cx, |session, cx| session.adopt(stored, cx))
            }
            Start::Fork(staged) => {
                session.update(cx, |session, cx| session.adopt_fork(staged.seed, cx));
                if let Some(conv) = self.conversations.get_mut(&uid) {
                    conv.draft = Some(staged.draft);
                }
            }
        }

        let agent = spec.name.clone();
        let root_label = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let watch = cx.subscribe(
            &session,
            move |pane: &mut Self, session, event: &ChatEvent, cx| {
                match event {
                    // Work the agent did between turns is said as a turn's
                    // is; the drive has saved both.
                    ChatEvent::Session(said @ (Signal::CycleEnded | Signal::TurnEnded)) => {
                        let (root, on_host) = {
                            let session = session.read(cx);
                            (session.chat().root.clone(), session.on_host)
                        };
                        crate::offload::session_said(cx, &root, on_host, said);
                        // The turn that just ended is what wrote the archive, so
                        // this is the moment a conversation first exists on disk
                        // and the moment its summary and its age change.
                        pane.refresh_archives(cx);
                        cx.emit(ChatPaneEvent::WorkTreeTouched);
                    }
                    ChatEvent::Session(Signal::AwaitingUser(_)) => {
                        // **An agent that has stopped outranks a list the user
                        // left open.** The popup is drawn over the pinned
                        // cards, so a card arriving while one is up would park
                        // behind it — and this is the one moment nothing else
                        // would say so: the desktop notification is withheld
                        // precisely because the user is looking at this
                        // conversation, which is exactly where the card now is
                        // and exactly where they cannot see it.
                        //
                        // Only for a card that *arrives*. One already on screen
                        // when the picker was opened is one the user saw and
                        // chose to open a picker over.
                        // **Only when the asking session is the one on
                        // screen.** This subscription is per session while the
                        // composer is one entity shared by all of them, so
                        // unguarded it let a background agent reach across and
                        // shut the list the user was reading — with no card
                        // appearing to account for it, because the card belongs
                        // to a conversation that is not being shown.
                        if pane.active == Some(uid) {
                            pane.composer
                                .update(cx, |composer, cx| composer.close_overlay(cx));
                        }
                        // The card the agent parked is in the transcript now,
                        // and the reader of that conversation has to see it.
                        cx.notify();
                    }
                    ChatEvent::Look(what) => pane.look(uid, *what, &agent, &root_label, cx),
                    ChatEvent::Unsent(back) => pane.unsent(uid, back.clone(), cx),
                    // Re-emitted rather than acted on: the transcript says what
                    // was asked for, and where a file goes is the shell's call.
                    // Matched exhaustively so a new variant cannot be added and
                    // silently dropped here -- which is how this one was lost.
                    ChatEvent::OpenFile(path) => cx.emit(ChatPaneEvent::OpenFile(path.clone())),
                    // A fork that never opened goes, and says why, rather than
                    // stand on the rail as a session holding someone else's
                    // history with no agent behind it. A host session read
                    // from this machine's copy is out of reach, not lost:
                    // nothing is announced, and it is restarted once the
                    // host is back.
                    ChatEvent::Session(Signal::Disconnected(ended)) => match ended {
                        Ended::ForkNeverOpened(why) => cx.emit(ChatPaneEvent::ForkFailed {
                            uid: Some(uid),
                            why: why.clone(),
                        }),
                        Ended::OutOfReach(host) => cx.emit(ChatPaneEvent::HostLost {
                            uid: Some(uid),
                            host: host.clone(),
                        }),
                        // A lost agent is the drive's news (`ChatEvent::Look`);
                        // one waiting on a busy host said so as it began.
                        Ended::Lost | Ended::Waiting(_) => {}
                    },
                    ChatEvent::Fork(target) => pane.begin_fork(uid, *target, cx),
                    ChatEvent::OpenSubagent(key) => pane.open_subagent(uid, *key, cx),
                    ChatEvent::Session(Signal::Appended) => {}
                    ChatEvent::Session(Signal::PickRefused(why)) => {
                        cx.emit(ChatPaneEvent::PickRefused(why.clone()));
                        cx.notify();
                    }
                    ChatEvent::Session(Signal::StopRefused(why)) => {
                        cx.emit(ChatPaneEvent::StopRefused(why.clone()));
                    }
                    ChatEvent::Session(Signal::EarlierFailed(why)) => {
                        cx.emit(ChatPaneEvent::EarlierFailed(why.clone()));
                    }
                    ChatEvent::Session(Signal::SaveFailed(why)) => {
                        cx.emit(ChatPaneEvent::ArchiveFailed(why.clone()));
                    }
                    ChatEvent::Session(Signal::CodeFailed(why)) => {
                        cx.emit(ChatPaneEvent::CodeFailed(why.clone()));
                    }
                    ChatEvent::Session(Signal::RenameFailed(why)) => {
                        cx.emit(ChatPaneEvent::RenameFailed(why.clone()));
                        cx.notify();
                    }
                    ChatEvent::Session(Signal::Switched { to, .. }) => {
                        if let Some(conv) = pane.conversations.get_mut(&uid) {
                            conv.spec = to.clone();
                        }
                        cx.emit(ChatPaneEvent::AgentSwitched {
                            uid,
                            spec: to.clone(),
                        });
                        cx.notify();
                    }
                    // Its notice in the transcript says why.
                    ChatEvent::Session(Signal::SwitchFailed(_)) => cx.notify(),
                    ChatEvent::Session(Signal::HandoffFailed(why)) => {
                        cx.emit(ChatPaneEvent::HandoffFailed(why.clone()));
                        cx.notify();
                    }
                    ChatEvent::SwitchAgent(to) => {
                        cx.emit(ChatPaneEvent::SwitchAgent {
                            uid,
                            to: to.clone(),
                        });
                    }
                    ChatEvent::HostSession(id) => {
                        cx.emit(ChatPaneEvent::Watching {
                            uid,
                            id: id.clone(),
                        });
                    }
                    ChatEvent::HostBusy => {
                        if let Some((host, _)) =
                            pane.conversations.get(&uid).and_then(|c| c.host.as_ref())
                        {
                            cx.emit(ChatPaneEvent::HostBusy {
                                uid: Some(uid),
                                host: host.clone(),
                            });
                        }
                    }
                    ChatEvent::RestartHost(host) => {
                        cx.emit(ChatPaneEvent::RestartHost(host.clone()));
                    }
                }
                cx.notify();
            },
        );
        // A turn's start is no event of the session's, whoever sent the prompt:
        // told on here when where it stands moves, and not on every word.
        let mut stood = None;
        let turns = cx.observe(&session, move |_: &mut Self, session, cx| {
            let stands = Self::signal_of(uid, &session, cx);
            if stood != Some(stands) {
                stood = Some(stands);
                cx.notify();
            }
        });
        self.set_phase(
            uid,
            SessionPhase::Live {
                session,
                _watch: gpui::Subscription::join(watch, turns),
            },
        );
        cx.notify();
    }

    /// Move `uid` to a new phase, if it still exists.
    pub(super) fn set_phase(&mut self, uid: u64, phase: SessionPhase) {
        if let Some(conv) = self.conversations.get_mut(&uid) {
            conv.phase = phase;
        }
    }

    /// Whether `uid` exists and has nothing connected yet.
    pub(super) fn is_opening(&self, uid: u64) -> bool {
        self.conversations
            .get(&uid)
            .is_some_and(Conversation::is_opening)
    }

    /// Whether `uid` is waiting on the user to pick a conversation to resume.
    pub(super) fn is_choosing(&self, uid: u64) -> bool {
        self.conversations
            .get(&uid)
            .is_some_and(|conv| conv.choices().is_some())
    }

    /// The conversation showing right now, if one is.
    pub(super) fn active_conversation(&self) -> Option<&Conversation> {
        self.conversations.get(&self.active?)
    }

    pub(super) fn active_conversation_mut(&mut self) -> Option<&mut Conversation> {
        self.conversations.get_mut(&self.active?)
    }

    /// Restart session `uid`'s adapter on the same conversation;
    /// `after_service` when its host's service has just been restarted.
    ///
    /// Dropping the old session is what kills the old adapter (its pump task
    /// owns the event stream), so this cannot leave two processes replaying
    /// into one transcript. The live transcript is snapshotted and handed to
    /// the new session as history, so the pane keeps reading as itself while
    /// the agent replays -- the model comes back empty, and a restart that
    /// blanks the conversation looks like data loss even though it is not.
    ///
    /// Mid-turn this throws away the turn the user is waiting on; asking
    /// first is the caller's, through [`Self::restarting`].
    ///
    /// On a host it watches `watched` again, the host session the workspace
    /// says it was on.
    pub fn restart(
        &mut self,
        uid: u64,
        after_service: bool,
        watched: Option<HostSession>,
        cx: &mut Context<Self>,
    ) -> Restart {
        // The session is looked up twice rather than held across the whole
        // function, and neither look-up is a clone. A cloned handle is a second
        // strong reference to the old session, and the old adapter only dies
        // when the last one goes -- so holding one here would keep the process
        // alive right through the spawn of its replacement, which is the one
        // thing this is careful about.
        if self.session_of(uid).is_none() {
            return Restart::Nothing;
        }

        // The conversation is *moved* out of the old session rather than copied
        // from it. The old one is about to be dropped, and a drop still holding
        // these items would write them to the file a second time -- while the
        // mark riding along is what lets the replacement carry on the same file
        // instead of starting the conversation again inside it.
        let stored = self.session_of(uid).and_then(|s| {
            s.update(cx, |s, cx| {
                // Its line about waiting, or about being out of reach, is
                // over with the restart.
                s.forget_host_wait(cx);
                s.forget_host_offline(cx);
                // Lent, not driven: the session is being emptied for its
                // replacement, and nothing watching it is to hear it changed.
                let (snapshot, owed) = s.lend(|chat, now| (chat.take_snapshot(now), Vec::new()));
                debug_assert!(owed.is_empty());
                snapshot
            })
        });
        // `connect_as` drops the old adapter before spawning the new one, so
        // nothing here has to take the session apart first.
        self.connect_as(uid, Start::Restart(stored, after_service), watched, cx);
        Restart::Restarted
    }

    /// Drop a session and, with it, its agent process.
    ///
    /// One `remove`. Everything the session had -- its adapter, its unseen
    /// badge, its scroll position, its unsent draft -- goes with the entry,
    /// because all of it lives on the entry. This used to be six removals, and
    /// the way that fails is silent: forget one and a closed session keeps a
    /// dot on a rail row that no longer exists.
    pub fn close(&mut self, uid: u64, cx: &mut Context<Self>) {
        self.conversations.remove(&uid);
        self.resuming.remove(&uid);
        self.held_dirs.remove(&uid);
        crate::control::forget(uid, cx);
        if self.active == Some(uid) {
            // What the composer still holds is dropped by the next `show`,
            // which treats an unaddressed draft as unaddressed.
            self.active = None;
        }
        // The conversation just closed is the one most likely to be wanted back,
        // and until this read lands the menu still lists it as open.
        self.refresh_archives(cx);
        cx.notify();
    }

    /// Stop showing any session, without closing one.
    ///
    /// A project root can have no sessions at all -- a freshly added one always
    /// does. The shell points the Workbench and the Terminal at that root
    /// regardless, so the pane has to let go too: leaving the previous root's
    /// transcript up means the composer keeps sending prompts to *that* root's
    /// agent while every other panel says the user is somewhere else, and the
    /// agent writes files into the wrong project.
    ///
    /// Not `close`: the old session stays alive and connected in `sessions`,
    /// exactly as it does when switching between two roots that both have one.
    ///
    /// `root` is the project the pane then stands in -- its label, and the path
    /// its past conversations are keyed by. It is recorded *before* the early
    /// return, because moving between two sessionless projects changes nothing
    /// about the pane except which one it is offering.
    pub fn clear_active(
        &mut self,
        root: Option<(SharedString, PathBuf, Option<HostAt>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let standing_in = self
            .empty
            .as_ref()
            .map(|project| (&project.path, project.on_host()));
        let unchanged = self.active.is_none()
            && self.page.is_none()
            && standing_in
                == root
                    .as_ref()
                    .map(|(_, path, host)| (path, host.as_ref().map(|(h, c)| (h, c.as_path()))));
        if unchanged {
            return;
        }
        self.leave_page(window, cx);
        // Before the page changes: what was written on the one left is set
        // aside under its own project.
        self.leave_shown_session(window, cx);
        self.page = None;
        let page = root.map(|(label, path, on)| {
            // An offloaded project's sessions run in its mirror there.
            let mirror = on
                .as_ref()
                .filter(|(_, cwd)| *cwd != path)
                .map(|(_, cwd)| cwd.clone());
            let host = on.map(|(host, _)| host);
            let host_rows = match host {
                Some(_) => super::project_page::host_rows(cx),
                None => Vec::new(),
            };
            EmptyProject {
                label,
                // A folder on a host keeps none of its conversations here; the
                // host lists its sessions instead. An offloaded one keeps those
                // it had before it went.
                history: (host.is_some() && mirror.is_none()).then(Vec::new),
                path,
                mirror,
                listed: None,
                listing: false,
                bypass: None,
                asked: 0,
                host,
                // They arrive from the shell a moment later, on the same switch
                // that brought this page up. Defaulting to "not pinned, not a
                // repository, no switch offered" is what a menu drawn in that
                // moment can honestly say.
                facts: ProjectFacts::default(),
                on_disk: Vec::new(),
                rows: super::project_page::home_rows(cx),
                scroll: gpui::ScrollHandle::new(),
                list_scroll: gpui::ScrollHandle::new(),
                focused: Default::default(),
                host_rows,
            }
        });
        self.put_project_page(page, cx);
        self.scan_project_history(cx);
        self.list_host_sessions(cx);
        self.active = None;
        self.restore_page_draft(window, cx);
        cx.notify();
    }

    pub(super) fn active_chat<'a>(&self, cx: &'a App) -> Option<&'a Chat> {
        Some(self.active_conversation()?.session()?.read(cx).chat())
    }

    pub(super) fn session(&self) -> Option<Entity<ChatSession>> {
        self.active_conversation()?.session().cloned()
    }

    /// What the rail should show for `uid`, if anything.
    ///
    /// A *query*, not a mirrored field: the truth lives on the conversation,
    /// and the previous design -- a `Session::runtime` one level up in the
    /// workspace tree -- had nothing that could keep it current, so it stayed
    /// at its default forever.
    ///
    /// One dot, priority-ordered, rather than one per condition. Two adjacent
    /// coloured dots on a rail row are a code nobody learns, and when a session
    /// is both lost *and* unseen, "lost" is the half that needs acting on.
    pub fn signal(&self, uid: u64, cx: &App) -> Option<SessionSignal> {
        // A session still on its resume picker has no conversation yet -- and
        // nothing has been asked of the user, so it is not a signal.
        let conv = self.conversations.get(&uid)?;
        Self::signal_of(uid, conv.session()?, cx)
    }

    /// What `session`, `uid`'s, signals, on screen or held out of sight.
    pub(super) fn signal_of(
        uid: u64,
        session: &Entity<ChatSession>,
        cx: &App,
    ) -> Option<SessionSignal> {
        let session = session.read(cx);
        let chat = &session.chat();
        SessionSignal::pick(
            session.chat().host_waiting().is_some(),
            session.chat().host_away().is_some(),
            chat.link,
            chat.failed(),
            chat.awaiting_permission() || crate::task::waits_on_person(uid, cx),
            chat.running(),
            session.chat().unseen(),
        )
    }

    /// The wait session `uid` was on ended on `why`, its host out of reach:
    /// it ends as a lost agent does, which Restart tries again.
    pub(crate) fn host_wait_failed(&mut self, uid: u64, why: &str, cx: &mut Context<Self>) {
        let Some(session) = self.session_of(uid) else {
            return;
        };
        session.update(cx, |session, cx| session.wait_failed(why, cx));
    }

    /// The host session `uid` is out of reach of, until it is back.
    pub(crate) fn host_lost(&self, uid: u64, cx: &App) -> Option<HostName> {
        let conv = self.conversations.get(&uid)?;
        conv.session()?.read(cx).chat().host_away().cloned()
    }

    /// The wait for `uid`'s host to be back ended on `why`, the host taken
    /// by another machine: it ends as a lost agent does, which Restart tries
    /// again.
    pub(crate) fn host_back_failed(&mut self, uid: u64, why: &str, cx: &mut Context<Self>) {
        let Some(session) = self.session_of(uid) else {
            return;
        };
        session.update(cx, |session, cx| session.back_failed(why, cx));
    }

    /// The host session `uid` waits on, its busy sessions to finish.
    pub(crate) fn host_wait(&self, uid: u64, cx: &App) -> Option<HostName> {
        let conv = self.conversations.get(&uid)?;
        conv.session()?.read(cx).chat().host_waiting().cloned()
    }

    /// How many background items `uid`'s agent has alive, how many subagents
    /// work, and whether a turn is open -- the half of running that Stop ends.
    pub fn activity(&self, uid: u64, cx: &App) -> (usize, usize, bool) {
        self.conversations
            .get(&uid)
            .and_then(|conv| conv.session())
            .map_or((0, 0, false), |session| {
                let chat = &session.read(cx).chat();
                (chat.background().len(), chat.subagents_working(), chat.busy)
            })
    }

    /// Whether a turn is running on `uid`: streaming, or parked on a permission
    /// or a question nobody has answered.
    ///
    /// Asked of the conversation rather than read off [`Self::signal`], which
    /// collapses four facts to the one worth drawing: a session that is both
    /// lost and mid-turn reports `Lost` there, and a caller guarding against
    /// throwing a turn away needs the fact, not the priority.
    pub fn turn_in_flight(&self, uid: u64, cx: &App) -> bool {
        self.closing(uid, cx) == Closing::Ask
    }

    /// What closing session `uid` asks first; one with nothing live closes
    /// at once.
    pub fn closing(&self, uid: u64, cx: &App) -> Closing {
        self.session_of(uid)
            .map_or(Closing::Now, |session| session.read(cx).chat().closing())
    }

    /// What restarting session `uid`'s agent asks first.
    pub fn restarting(&self, uid: u64, cx: &App) -> Restarting {
        let run = crate::task::works_in(uid, cx);
        self.session_of(uid).map_or(Restarting::Now, |session| {
            session.read(cx).chat().restarting(run)
        })
    }

    /// Forget the badge on the session being looked at.
    ///
    /// Called when this window becomes the active one: `show` only clears on a
    /// session *switch*, so returning to a window whose session is already on
    /// screen would otherwise leave the badge up.
    pub fn mark_active_seen(&mut self, cx: &mut Context<Self>) {
        if let Some(uid) = self.active {
            self.shown(uid, cx);
        }
    }

    /// The person is looking at `uid`'s conversation: tell its drive, and draw
    /// its row again.
    fn shown(&mut self, uid: u64, cx: &mut Context<Self>) {
        let Some(session) = self.session_of(uid).cloned() else {
            return;
        };
        session.update(cx, |session, cx| {
            session.drive(cx, |chat, now| ((), chat.handle(Input::Shown, now)))
        });
        cx.notify();
    }

    /// Write the whole conversation to a Markdown file, saying so in a toast
    /// when the write fails: the picker is gone by then, and nothing else on
    /// screen would.
    pub fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.active_chat(cx) else {
            return;
        };
        let markdown = onehand_core::chat::export_markdown(chat);
        let suggested = chat
            .conversation_title()
            .unwrap_or_else(|| "conversation".to_string());
        self.write_export(markdown, suggested, window, cx);
    }

    /// Ask where `markdown` goes, under `suggested`, and write it there. A
    /// failed write offers to write the same text again, whatever the pane
    /// shows by the time it is pressed.
    fn write_export(
        &mut self,
        markdown: String,
        suggested: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |pane, cx| {
            // Picker *and* write both go to the background executor: the dialog
            // blocks until the user is done, and the write can be megabytes.
            // A write that failed hands its text back for the retry, so
            // only a failure keeps a copy.
            let saved = cx
                .background_executor()
                .spawn(async move {
                    let path = rfd::FileDialog::new()
                        .set_file_name(format!("{suggested}.md"))
                        .save_file()?;
                    let error = std::fs::write(&path, &markdown).err()?;
                    Some((error.to_string(), markdown, suggested))
                })
                .await;
            if let Some((error, markdown, suggested)) = saved {
                let again = (markdown, suggested);
                let _ = pane.update_in(cx, |_: &mut Self, window, cx| {
                    let this = cx.entity().downgrade();
                    let again = move |window: &mut Window, cx: &mut App| {
                        let (markdown, suggested) = again.clone();
                        let _ = this.update(cx, |pane, cx| {
                            pane.write_export(markdown, suggested, window, cx)
                        });
                    };
                    let what = "Exporting the conversation";
                    let note = crate::toast::failed_then(what, error, "Try again", again);
                    onehand_ui::Overlays::toast(window, note, cx);
                });
            }
        })
        .detach();
    }
}

/// How a session's conversation starts, a fork from what the pane staged.
pub(super) type Start = onehand_core::host::session::Start<StagedFork>;
