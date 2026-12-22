//! A change to an issues file, and what it came to: made on the copy on
//! screen and again on the file under its lock, so the one rule answers both.

use super::super::standing::Standing;
use super::super::{Draft, Holder, Issues, PullRef, RunEnd};
use crate::workflow::PrOpened;

/// A change to an issues file: one a person makes, or what the work on an
/// issue says of it (its take, its run's report, its hold given back).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A new issue, as the form drafted it.
    Create(Draft),
    /// Issue `number` as the form redrafted it.
    Edit { number: u64, draft: Draft },
    /// Issue `number` closed by a person, or with `open` opened again, its
    /// hold let go too: refused while `at_work` says the holder is at work,
    /// and once other work than `seen`, the holder as the person saw it,
    /// holds the issue.
    SetOpen {
        number: u64,
        open: bool,
        seen: Option<Holder>,
        at_work: bool,
    },
    /// Issue `number`'s board entry entered Done, `by` being its task's last
    /// run, at rest, if there is one, `opened` the pull request to wait for,
    /// and the project's connector the one so named, if any. Held by any other
    /// run or work, it changes nothing.
    BoardDone {
        number: u64,
        forge: Option<String>,
        by: Option<Holder>,
        opened: Opened,
    },
    /// Issue `number` taken by `by`, as its work starts: refused while it
    /// is closed or other work holds it.
    Take { number: u64, by: Holder },
    /// Issue `number` accepted to run as a person saw it, `seen` its title
    /// and body, or as it stands with none (a move on the board, which shows
    /// it as read), no hold let go. Refused while it is closed, held by a
    /// session, or changed since.
    Accept {
        number: u64,
        seen: Option<(String, String)>,
    },
    /// Issue `number` admitted to run by `by` and taken, in one write: with
    /// `if_accepted`, refused unless it was accepted.
    Admit {
        number: u64,
        by: Holder,
        if_accepted: bool,
    },
    /// How run `run` of task `task`, holding issue `number`, ended, and the
    /// pull request it opened, if it did. Stale once the issue names
    /// another run, or none.
    Report {
        number: u64,
        task: String,
        run: String,
        ended: RunEnd,
        pull: Option<PrOpened>,
    },
    /// What run `run` of task `task`, ended done, delivered on issue `number`,
    /// `pull` its pull request, taken up again from its history, which an
    /// older build wrote without a result. Stale unless the issue is open and
    /// free with no result, and that end is the last thing said about it. Its
    /// merge closes nothing.
    Recall {
        number: u64,
        task: String,
        run: String,
        pull: Option<PullRef>,
    },
    /// Issue `number`'s hold let go by a person, `seen` being the holder as
    /// they saw it: refused while `at_work` says that holder is at work, and
    /// once other work holds the issue.
    Release {
        number: u64,
        seen: Option<Holder>,
        at_work: bool,
    },
    /// Issue `number`'s hold given back if it is task `task`'s, without a
    /// word; stale for any other. A task that `ran` takes the issue's
    /// acceptance with it; a start that made none leaves it.
    GiveBack {
        number: u64,
        task: String,
        ran: bool,
    },
    /// A person asked for issue `number` to be worked again, or took it back
    /// out of Done, whatever comes of that: no merge of what was delivered is
    /// to close it, and the rest of that result stands.
    KeepOpen { number: u64 },
    /// The work of `by`, which took issue `number`, has begun: what other work
    /// delivered before it is history now. Stale unless `by` still holds it.
    Began { number: u64, by: Holder },
    /// Issue `number`, taken by the session start `start`, now worked in
    /// `conversation`, which its agent named, so begun. Stale unless that start
    /// still holds it: handed on meanwhile, it stays handed on.
    NameStart {
        number: u64,
        start: String,
        conversation: String,
    },
    /// Issue `number`'s hold let go if the session start `start` holds it,
    /// its conversation not named. Stale for any other hold, and for none.
    GiveBackStart { number: u64, start: String },
    /// Issue `number`'s work called finished by a person: its result kept,
    /// and let go from the session on `conversation`, in one write. Refused
    /// while that session, at `standing` as read at the press, still works;
    /// stale unless it still holds the issue.
    FinishBySession {
        number: u64,
        conversation: String,
        standing: Standing,
    },
    /// `pull` named as what the work of `by` delivered on issue `number`:
    /// picked by a person, in place of any there, `closes` whether its merge
    /// is to close the issue; or, `closes` absent, found as the work was
    /// finished, which only fills a result naming none and closes nothing.
    /// Stale unless the issue is open, free, not queued again and stands on
    /// that result.
    LinkPull {
        number: u64,
        by: Holder,
        pull: PullRef,
        closes: Option<bool>,
    },
    /// Whether the merge of `pull`, delivered by `by`, is to close issue
    /// `number`. Stale as [`Self::LinkPull`] is, once the result names
    /// another, and for an issue its forge closes.
    CloseWhenMerged {
        number: u64,
        by: Holder,
        pull: PullRef,
        on: bool,
    },
    /// `pull`, delivered by `by` on issue `number`, merged: the issue closes
    /// if its result asked for that. Stale as [`Self::CloseWhenMerged`] is.
    Merged {
        number: u64,
        by: Holder,
        pull: PullRef,
    },
    /// Issue `number`'s conflict with its forge settled, this side's copy
    /// kept or the forge's.
    Resolve { number: u64, keep_mine: bool },
    /// The file kept in step with the forge so named, or with none.
    SyncWith(Option<String>),
    /// `text` added to what has been said about issue `number`.
    Note { number: u64, text: String },
    /// Said on issue `number`, in the words `text`, that the conversation
    /// `session` took it up. Stale unless that conversation holds it.
    TakenUp {
        number: u64,
        text: String,
        session: String,
    },
    /// `label` taken off issue `number`, if it carries it.
    RemoveLabel { number: u64, label: String },
    /// A new issue, as drafted, unless an open one already has its title,
    /// case and surrounding spaces aside.
    CreateUnlessOpen(Draft),
}

/// What is known of the pull request a task at rest opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    /// It opened none.
    None,
    /// It opened one nobody read back.
    Unread,
    /// An earlier run opened one and its last run none. How that one stands
    /// is not known, and after a reopen it is the one merged already.
    /// These are those its runs had, each with when.
    Earlier(Vec<PrOpened>),
    /// Its last run opened this one.
    Named(PrOpened),
}

/// What a change came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// It names no issue.
    Nothing,
    /// It changed the issue so numbered.
    Named(u64),
    /// It opened a new issue, so numbered.
    New(u64),
    /// The issue so numbered already says what the change says: an open
    /// one has the title, it is open or closed as asked, or, entering Done,
    /// it is closed, gone or done already, or held as taken. Nothing
    /// changed.
    Already(u64),
    /// It speaks for work that no longer holds the issue so numbered, which
    /// a person closed or handed on meanwhile. Nothing changed.
    Stale(u64),
}

impl Applied {
    /// Whether the change changed the file, which is then written: all but
    /// one the issue already says.
    pub fn wrote(self) -> bool {
        match self {
            Self::Nothing | Self::Named(_) | Self::New(_) => true,
            Self::Already(_) | Self::Stale(_) => false,
        }
    }

    /// The issue it names, for whoever made the change to select.
    pub fn issue(self) -> Option<u64> {
        match self {
            Self::Nothing => None,
            Self::Named(number)
            | Self::New(number)
            | Self::Already(number)
            | Self::Stale(number) => Some(number),
        }
    }
}

impl Change {
    /// Make the change on `kept` at `at`, seconds since the epoch, and say
    /// what it came to.
    pub fn apply(self, kept: &mut Issues, at: u64) -> Result<Applied, String> {
        match self {
            Self::Create(draft) => kept.create(draft, at).map(Applied::New),
            Self::Edit { number, draft } => kept
                .edit(number, draft, at)
                .map(|()| Applied::Named(number)),
            Self::SetOpen {
                number,
                open,
                seen,
                at_work,
            } => {
                kept.still_held_by(number, seen.as_ref())?;
                kept.set_open(number, open, at_work, at)
                    .map(|changed| named_if(changed, number))
            }
            Self::BoardDone {
                number,
                forge,
                by,
                opened,
            } => Ok(named_if(
                kept.board_done(number, forge.as_deref(), by, opened, at),
                number,
            )),
            Self::Take { number, by } => kept.take(number, by, at),
            Self::Accept { number, seen } => kept.accept(number, seen, at),
            Self::Admit {
                number,
                by,
                if_accepted,
            } => kept.admit(number, by, if_accepted, at),
            Self::Report {
                number,
                task,
                run,
                ended,
                pull,
            } => Ok(kept.report(number, (&task, &run), ended, pull, at)),
            Self::Recall {
                number,
                task,
                run,
                pull,
            } => Ok(kept.recall(number, (&task, &run), pull)),
            Self::Release {
                number,
                seen,
                at_work,
            } => {
                kept.still_held_by(number, seen.as_ref())?;
                kept.release(number, at_work, at)
            }
            Self::GiveBack { number, task, ran } => Ok(kept.give_back(number, &task, ran)),
            Self::KeepOpen { number } => Ok(named_if(kept.keep_open(number), number)),
            Self::Began { number, by } => Ok(kept.began(number, &by)),
            Self::NameStart {
                number,
                start,
                conversation,
            } => Ok(kept.name_start(number, &start, conversation)),
            Self::GiveBackStart { number, start } => Ok(kept.give_back_start(number, &start)),
            Self::FinishBySession {
                number,
                conversation,
                standing,
            } => kept.finish_by_session(number, conversation, standing, at),
            Self::LinkPull {
                number,
                by,
                pull,
                closes,
            } => Ok(kept.link_pull(number, &by, pull, closes, at)),
            Self::CloseWhenMerged {
                number,
                by,
                pull,
                on,
            } => Ok(kept.close_when_merged(number, (&by, &pull), on, at)),
            Self::Merged { number, by, pull } => Ok(kept.merged(number, &by, &pull, at)),
            Self::Resolve { number, keep_mine } => kept
                .resolve(number, keep_mine, at)
                .map(|()| Applied::Named(number)),
            Self::SyncWith(forge) => {
                kept.sync_with(forge);
                Ok(Applied::Nothing)
            }
            Self::Note { number, text } => kept
                .note(number, &text, at)
                .map(|()| Applied::Named(number)),
            Self::TakenUp {
                number,
                text,
                session,
            } => kept.taken_up(number, &text, session, at),
            Self::RemoveLabel { number, label } => kept
                .remove_label(number, &label, at)
                .map(|()| Applied::Named(number)),
            Self::CreateUnlessOpen(draft) => {
                let title = draft.title.trim().to_lowercase();
                match kept
                    .issues
                    .iter()
                    .find(|i| i.open && i.title.trim().to_lowercase() == title)
                {
                    Some(open) => Ok(Applied::Already(open.number)),
                    None => kept.create(draft, at).map(Applied::New),
                }
            }
        }
    }

    /// Whether it is shown before its write lands. A new issue unless one
    /// is open with its title is not, nor a change the hold decides: each
    /// is decided on disk alone, under the write's lock.
    pub(super) fn shown_first(&self) -> bool {
        match self {
            Self::CreateUnlessOpen(_)
            | Self::Take { .. }
            | Self::Accept { .. }
            | Self::Admit { .. }
            | Self::Report { .. }
            | Self::Recall { .. }
            | Self::Release { .. }
            | Self::GiveBack { .. }
            | Self::KeepOpen { .. }
            | Self::Began { .. }
            | Self::NameStart { .. }
            | Self::GiveBackStart { .. }
            | Self::FinishBySession { .. }
            | Self::LinkPull { .. }
            | Self::CloseWhenMerged { .. }
            | Self::Merged { .. }
            | Self::TakenUp { .. } => false,
            Self::Create(_)
            | Self::Edit { .. }
            | Self::SetOpen { .. }
            | Self::BoardDone { .. }
            | Self::Resolve { .. }
            | Self::SyncWith(_)
            | Self::Note { .. }
            | Self::RemoveLabel { .. } => true,
        }
    }
}

/// `Named` when the change changed the issue numbered `number`, else
/// `Already`.
fn named_if(changed: bool, number: u64) -> Applied {
    match changed {
        true => Applied::Named(number),
        false => Applied::Already(number),
    }
}
