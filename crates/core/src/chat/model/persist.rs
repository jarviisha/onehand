use super::items::ChatItem;
use super::{Chat, Earlier, Replay, Unread};
use crate::chat::store;
use crate::chat::store::{ConversationSnapshot, MetaWrite, PendingWrite};
use crate::git::start::Began;

impl Chat {
    /// Whether an adopted archive is still waiting for the agent to replay it.
    ///
    /// Only the tests ask this: the app never inspects the replay window, it
    /// just keeps prompting. [`Chat::flush`] is what consults the state before
    /// anything is written, and [`Chat::take_snapshot`] is what settles it.
    #[cfg(test)]
    pub(super) fn replay_pending(&self) -> bool {
        matches!(self.replay, Replay::Armed)
    }

    /// Everything not yet on disk, and the metadata that goes with it.
    ///
    /// `None` when there is nowhere to write, nothing to identify the
    /// conversation by, or nothing new — which is what keeps a session nobody
    /// used from creating a directory and standing in the list beside
    /// conversations that were had.
    ///
    /// The mark moves here, as the save is *built* rather than when it lands,
    /// so a second save started before the first has finished finds nothing
    /// left to add instead of adding it twice.
    pub(crate) fn flush(&mut self) -> Option<PendingWrite> {
        // Nothing is written while a replay is in flight. What `items` holds
        // then is a re-delivery of lines that are already on disk, at indices
        // that mean a different thing on each side of the comparison.
        if matches!(self.replay, Replay::Partial(_)) {
            return None;
        }
        let total = self.saveable_len();
        let from = if self.rewrite { 0 } else { self.persisted };
        if from >= total {
            return None;
        }

        let mut lines = Vec::new();
        let mut blobs = Vec::new();
        for item in self
            .history
            .iter()
            .chain(self.items.iter())
            .take(total)
            .skip(from)
        {
            if let Some((line, mut carried)) = store::line_of(self, item) {
                lines.push(line);
                blobs.append(&mut carried);
            }
        }

        let mut write = self.meta_write(total)?;
        // Only a save that added messages moves the conversation's date -- see
        // the field on the file for why the list must not reorder otherwise.
        let wall = self.wall();
        write.meta.updated = (!lines.is_empty()).then_some(wall);
        write.lines = lines;
        write.blobs = blobs;
        write.from = self.first() + from;
        write.rewrite = self.rewrite;

        self.persisted = total;
        self.rewrite = false;
        Some(write)
    }

    /// Hand back the mark a save that did not land took.
    ///
    /// The next save then carries what this one did not. A rewrite that failed
    /// leaves the file as it was, so the next save has to be the rewrite.
    ///
    /// ponytail: a save built after this one and already landed is sent again,
    /// so a turn can appear twice; that takes two saves in flight across a disk
    /// failure, and a duplicate is the recoverable half of that trade.
    pub(crate) fn unflush(&mut self, write: &PendingWrite) {
        // Counted from the conversation's start: earlier messages can have
        // been read in since the save was built.
        let from = write.from.saturating_sub(self.first());
        self.persisted = self.persisted.min(from);
        self.rewrite |= write.rewrite;
    }

    /// The metadata alone — a rename, a reset, a change of selector.
    ///
    /// Separate from [`Self::flush`] because these can happen *during* a turn,
    /// and a line written mid-turn describes a tool call that has not finished.
    /// It would never be revisited: the turn's own save writes only what came
    /// after it, so the half-finished card is what the conversation would hold
    /// from then on.
    ///
    /// `None` for a conversation with nothing on disk yet. Metadata by itself
    /// would put an empty conversation in the list.
    pub(crate) fn flush_meta(&mut self) -> Option<PendingWrite> {
        if self.persisted == 0 {
            return None;
        }
        self.meta_write(self.persisted)
    }

    /// Where this conversation is kept, once the agent named it; never for
    /// a chat that does not persist.
    pub fn conversation_dir(&self) -> Option<std::path::PathBuf> {
        Some(store::conv_dir(self.store.as_ref()?, self.conv_key()?))
    }

    /// What names the conversation's folder: its first agent's id, or, on a
    /// chat that was never told one apart, the id it has.
    pub(super) fn conv_key(&self) -> Option<&String> {
        self.conv_id.as_ref().or(self.session_id.as_ref())
    }

    /// The id the conversation is known by, open or kept: its folder's,
    /// whichever agent serves it now.
    pub fn conversation_key(&self) -> Option<&str> {
        self.conv_key().map(String::as_str)
    }

    /// The commit of a switch of this conversation's agent to the session it
    /// has now: the metadata naming it, and `note`'s divider line.
    pub(crate) fn switch_write(
        &self,
        note: super::SwitchNote,
        handoff_owed: bool,
        agent: &str,
        current_id: Option<String>,
    ) -> Option<store::SwitchWrite> {
        let mut pending = self.meta_write(self.persisted)?;
        pending.meta.agent = agent.to_string();
        if let Some(current) = current_id {
            pending.meta.current_id = Some(current).filter(|id| *id != pending.meta.session_id);
        }
        pending.meta.switched = Some(note.clone());
        pending.meta.handoff_owed = handoff_owed;
        let (line, _) = store::line_of(self, &ChatItem::Switched(note))?;
        Some(store::SwitchWrite {
            dir: pending.dir,
            meta: pending.meta,
            line,
        })
    }

    /// The metadata half of a save, with no lines in it yet.
    fn meta_write(&self, items: usize) -> Option<PendingWrite> {
        let store = self.store.as_ref()?;
        let session_id = self.conv_key()?.clone();
        let current_id = self.session_id.clone().filter(|id| *id != session_id);
        Some(PendingWrite {
            dir: store::conv_dir(store, &session_id),
            lines: Vec::new(),
            blobs: Vec::new(),
            from: self.first() + self.persisted,
            rewrite: false,
            meta: MetaWrite {
                session_id,
                current_id,
                switched: self.switched.clone(),
                handoff_owed: self.handoff_owed,
                began: self.began.clone(),
                root: self.root.display().to_string(),
                project: self.project.clone(),
                agent: self.agent.clone(),
                title: self.custom_title.clone(),
                preview: self.first_prompt(),
                prefs: self.prefs(),
                updated: None,
                items,
                read_at: store::next_meta_read(),
            },
        })
    }

    /// Build and write, for the paths with no async context to hand the write
    /// off to — a session being taken apart, or the app closing.
    ///
    /// A failure is logged and nothing more, deliberately: this runs while the
    /// window it would have spoken to is being torn down. The per-turn save
    /// covers the same conversation every turn and does report, so a standing
    /// condition has already been said out loud long before this runs.
    fn save_blocking(&mut self) {
        // The adapter goes with the chat, so a card still working never ends;
        // held back, it and everything after it would never be written. Its
        // background work ends here too, and says so.
        self.forget_activity();
        if let Some(write) = self.flush() {
            if let Err(e) = store::commit(&write) {
                eprintln!("onehand: conversation not archived: {e}");
            }
        }
    }

    /// Write the whole transcript at the next save, over the file, rather than
    /// what came after the mark: for a session closed with a save still on its
    /// way, whose turn that save would lose if it then failed. Never for a
    /// transcript read back only to its bound, as the file is longer than it.
    pub(crate) fn write_whole(&mut self) {
        if !self.bounded {
            self.rewrite = true;
        }
    }

    /// Lift this conversation out, leaving the chat empty — the handoff a
    /// restart makes to the session replacing it.
    ///
    /// A move rather than a copy, and that is what makes it safe: the chat it
    /// came from is about to be dropped, and a drop still holding these items
    /// would write them a second time. It carries the mark with it, so the
    /// replacement continues the same file rather than starting one.
    pub(crate) fn take_snapshot(&mut self) -> Option<ConversationSnapshot> {
        let session_id = self.session_id.clone()?;
        // The adapter that would end a working card is the one being
        // replaced; carried over working, it would hold every save back. Its
        // background work goes with it, each item's end said before the lift.
        self.forget_activity();
        // Whatever is known to be whole. Mid-replay that is the copy that was
        // adopted, not the re-delivery that has not finished arriving.
        let items = match std::mem::replace(&mut self.replay, Replay::Settled) {
            Replay::Partial(stash) => {
                self.history.clear();
                self.items.clear();
                stash
            }
            Replay::Settled | Replay::Armed => {
                let mut items = std::mem::take(&mut self.history);
                items.append(&mut self.items);
                items
            }
        };
        // The cards that are a question go, since the adapter that asked is the
        // one being replaced and an answer would reach nobody. Dropping one
        // shifts every position after it, so any dropped from before the mark
        // come off the mark too.
        let mut dropped_before = 0;
        let mut kept = Vec::with_capacity(items.len());
        for (at, item) in items.into_iter().enumerate() {
            if matches!(item, ChatItem::Permission(_) | ChatItem::Ask(_)) {
                if at < self.persisted {
                    dropped_before += 1;
                }
                continue;
            }
            kept.push(item);
        }

        Some(ConversationSnapshot {
            current_id: Some(session_id),
            session_id: self.conv_key().cloned()?,
            switched: self.switched.clone(),
            handoff_owed: self.handoff_owed,
            began: match self.began() {
                // Carried on here, it did not begin here.
                Began::OnHost => Began::Unknown,
                began @ (Began::NotYet | Began::Unknown | Began::At(_)) => began.clone(),
            },
            title: self.custom_title.clone(),
            updated: self.last_activity.unwrap_or(self.wall()),
            // The file's own, and the file keeps it: a snapshot passing through
            // memory has no business telling a conversation when it began.
            prefs: self.prefs(),
            items: kept,
            written: self.persisted.saturating_sub(dropped_before),
            complete: !self.bounded,
            unread: self.unread.clone(),
            rewrite: false,
        })
    }

    /// Close the replay window, putting the adopted copy back if the replay
    /// came up short of it.
    ///
    /// Short is the case that restores, and so is a copy holding a subagent's
    /// card, which no replay carries. Otherwise a replay that delivered at least as
    /// much *is* the better record — it is the agent's own, and it can be longer
    /// than the file when a previous run died between the last save and the end
    /// of a turn. Locally-minted notices are not part of the count and are kept
    /// either way: they say why the resume went as it did, which is exactly what
    /// the reader needs on screen when this puts a conversation back.
    ///
    /// The two outcomes leave the file in different states, and that is why the
    /// rewrite exists. Putting the copy back leaves the file as it was, so the
    /// mark is what it was. Keeping the replay means the file has to *become*
    /// it: a re-delivery is chunked as the agent chose rather than as the file
    /// was, so adding to it at an index that means a different thing on each
    /// side is how a seam drops or doubles a message. Once per resume, and the
    /// same size of read the resume already paid for. Never when the transcript
    /// came back bounded, because then what is on screen is a tail and the file
    /// is longer than it.
    pub(in crate::chat) fn settle_replay(&mut self) {
        let Replay::Partial(stash) = std::mem::replace(&mut self.replay, Replay::Settled) else {
            return;
        };
        let replayed =
            super::cycle::count(&self.items, |it| !matches!(it, ChatItem::Notice { .. }));
        // Only the current segment is the agent's to replay: what came before
        // its session is kept as it is, and so are its own dividers.
        let seg = super::switch::segment_start_of(stash.iter());
        let segment = &stash[seg..];
        let kept = super::cycle::count(segment, |it| {
            !matches!(it, ChatItem::Switched(_) | ChatItem::Woke(_))
        });
        // A replay never holds a subagent's card (its end is not part of it),
        // so a file that has one keeps its copy however long the replay ran.
        let has_card = segment.iter().any(|it| matches!(it, ChatItem::Subagent(_)));
        // Nor where a cycle began. What the file says of that is put back into
        // the replay, and one it has no place in gives way to the file, unless
        // it holds more.
        let mut short = replayed < kept || self.bounded || has_card;
        if !short {
            match super::cycle::put_back(segment, std::mem::take(&mut self.items), replayed > kept)
            {
                Ok(items) => self.items = items,
                Err(items) => {
                    self.items = items;
                    short = true;
                }
            }
        }
        if short {
            self.persisted = stash.len();
            self.items
                .retain(|it| matches!(it, ChatItem::Notice { .. }));
            // The failure the copy put back stands on is said there already;
            // the replay saying it again goes, once. Every other notice is
            // this resume's own news and stays.
            let again = super::turn::standing_failure(stash.iter().rev())
                .and_then(|standing| self.items.iter().position(|it| same_notice(it, standing)));
            if let Some(again) = again {
                self.items.remove(again);
            }
            self.history = stash;
            self.numbering = self.numbering.wrapping_add(1);
            self.touch();
        } else {
            // The agent replays what was said, never what onehand said about
            // it: a turn the conversation ended failed on is carried over, or
            // the replay would answer a failure nobody tried again.
            let failure = match super::turn::standing_failure(stash.iter().rev()) {
                Some(ChatItem::Notice {
                    text,
                    level,
                    detail,
                }) => Some(ChatItem::failure(text.clone(), *level, detail.clone())),
                _ => None,
            };
            // Unless the replay said it again itself.
            super::cycle::put_ends_back(&stash[seg..], &mut self.items);
            let failure = failure.filter(|f| !self.items.iter().any(|said| same_notice(said, f)));
            self.items.extend(failure);
            let dividers = super::switch::native_dividers(&stash[seg..]);
            let replay = std::mem::take(&mut self.items);
            self.items = super::switch::place_native_dividers(replay, dividers);
            let mut stash = stash;
            stash.truncate(seg);
            self.history = stash;
            self.rewrite = true;
            self.persisted = 0;
        }
    }

    /// Load a resumed conversation's transcript as read-only history.
    ///
    /// Arms `replay_pending` immediately: a `session/load` resume replays its
    /// history as `session/update`s, and those can arrive *before* the
    /// `Connected { resumed: true }` event (the load response). Arming here — not
    /// on `Connected` — means the first replayed content drops the placeholder
    /// history regardless of event order; a `session/new` fallback disarms it via
    /// `Connected { resumed: false }` so old history stays as read-only context.
    /// `written` is how many of `items` are already on disk — the mark the
    /// conversation carries on from.
    pub(crate) fn load_history(
        &mut self,
        items: Vec<ChatItem>,
        session_id: String,
        written: usize,
    ) {
        // The loaded transcript *is* this conversation, and a `session/load`
        // replay re-delivers it into `items`. Without the reset the view
        // (history ⧺ items) shows everything twice.
        //
        // Nothing is saved on the way past any more. Under a file that is only
        // added to there is nothing to rescue: whatever the live items held is
        // either already written, or is being carried in here with the mark
        // that says so.
        self.items.clear();
        self.terminals.clear();
        self.history = items;
        self.persisted = written;
        self.conv_id = Some(session_id.clone());
        self.session_id = Some(session_id);
        self.replay = Replay::Armed;
        self.rewrite = false;
        self.touch();
    }

    /// Adopt a conversation: its transcript, its title, the selector state to
    /// replay, when it was last touched, and how much of it is on disk.
    ///
    /// They happen together and none of them is optional, which is why this is
    /// one call rather than five at a call site. Forget `arm_prefs` and a
    /// reopened conversation silently loses its effort/agent (the adapter
    /// rebuilds those from static settings on `session/load`); forget
    /// `last_activity` and the rail dates the session from the moment it was
    /// reopened rather than from its last real turn; forget the mark and the
    /// conversation is written to its own file a second time.
    pub(crate) fn resume_from(&mut self, snapshot: ConversationSnapshot) {
        self.bounded = !snapshot.complete;
        self.unread = snapshot.unread;
        self.earlier = Earlier::Kept;
        self.custom_title = snapshot.title;
        self.last_activity = Some(snapshot.updated);
        self.take_prefs_permissions(&snapshot.prefs);
        self.arm_prefs(
            snapshot
                .prefs
                .config
                .into_iter()
                .map(|c| (c.id, c.value))
                .collect(),
        );
        self.switched = snapshot.switched;
        self.handoff_owed = snapshot.handoff_owed;
        self.began = snapshot.began;
        self.load_history(snapshot.items, snapshot.session_id, snapshot.written);
        if let Some(current) = snapshot.current_id {
            self.session_id = Some(current);
        }
        if snapshot.rewrite {
            self.write_whole();
        }
    }

    /// Whether messages before the first one loaded are still on disk, and how
    /// reading them goes. None while the agent sends the conversation again,
    /// when what is loaded is not yet known.
    pub fn earlier(&self) -> Option<Earlier> {
        let settled = !matches!(self.replay, Replay::Partial(_));
        (settled && self.first() > 0).then_some(self.earlier)
    }

    /// Start reading what is on disk before the first item loaded: from where,
    /// or `None` where there is none, or it is being read.
    pub(crate) fn begin_earlier(&mut self) -> Option<Unread> {
        if self.earlier()? == Earlier::Reading {
            return None;
        }
        self.earlier = Earlier::Reading;
        self.touch();
        self.unread.clone()
    }

    /// Put what was read of `dir` before item `before` in front of what is
    /// loaded; why, where it could not be read.
    pub(crate) fn put_earlier(
        &mut self,
        dir: &std::path::Path,
        before: usize,
        read: Result<Vec<ChatItem>, String>,
    ) -> Option<String> {
        let unread = self.unread.as_mut()?;
        // Read for a conversation, or a place in it, that is not this one's.
        if self.earlier != Earlier::Reading || unread.dir != dir || unread.items != before {
            return None;
        }
        self.earlier = Earlier::Kept;
        self.revision = self.revision.wrapping_add(1);
        // The agent is sending the conversation again, and what is loaded is
        // put aside until it is done: asked for later.
        if matches!(self.replay, Replay::Partial(_)) {
            return None;
        }
        let mut items = match read {
            Ok(items) => items,
            Err(why) => return Some(why),
        };
        unread.items = unread.items.saturating_sub(items.len());
        // Lines of the file, every one, so they count as written.
        self.persisted += items.len();
        items.append(&mut self.history);
        self.history = items;
        None
    }

    /// Take the loaded history off the screen the first time real replayed
    /// content arrives — and keep hold of it, because "the replay has begun" is
    /// not "the replay has finished". See [`Replay`].
    pub(in crate::chat) fn consume_replay(&mut self) {
        if matches!(self.replay, Replay::Armed) {
            self.replay = Replay::Partial(std::mem::take(&mut self.history));
        }
    }
}

/// Archive the conversation when the chat is dropped (session closed / app
/// exit). `save_chat` is a no-op while empty, so this never clobbers.
///
/// A failure here is logged and nothing more, which is the whole answer at this
/// one point: a chat is dropped while its window is being torn down, so there
/// is nothing left to raise a message on, and blocking teardown on one would be
/// worse than the loss. The per-turn save covers the same conversation every
/// turn and *does* speak up, so any standing condition — a full disk, a
/// read-only directory — has already been said out loud long before this runs.
impl Drop for Chat {
    fn drop(&mut self) {
        self.save_blocking();
    }
}

/// Whether `a` and `b` say the same line: what a replay says again of a
/// conversation's own notices, at whatever level it says it.
fn same_notice(a: &ChatItem, b: &ChatItem) -> bool {
    fn text(item: &ChatItem) -> Option<&str> {
        match item {
            ChatItem::Notice { text, .. } => Some(text),
            ChatItem::User(_)
            | ChatItem::Agent(_)
            | ChatItem::Thought(_)
            | ChatItem::Tool(_)
            | ChatItem::Plan(_)
            | ChatItem::Permission(_)
            | ChatItem::Ask(_)
            | ChatItem::Subagent(_)
            | ChatItem::Switched(_)
            | ChatItem::Woke(_) => None,
        }
    }
    text(a).is_some_and(|a| text(b) == Some(a))
}
