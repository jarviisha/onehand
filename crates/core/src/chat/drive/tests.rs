use super::host::offline_line;
use super::*;
use crate::acp::{
    AcpRequest, ConfigChoice, ConfigOption, PermissionOption, PermissionRequest, ReqTx, Usage,
};
use crate::workspace::HostName;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;

/// What a session sent its agent, read off in order as a channel is.
#[derive(Clone, Default)]
struct Rx(Rc<RefCell<VecDeque<AcpRequest>>>);

impl Rx {
    fn try_recv(&mut self) -> Result<AcpRequest, ()> {
        self.0.borrow_mut().pop_front().ok_or(())
    }
}

/// The time now, as a front end reads it for the drive.
fn now() -> Now {
    Now {
        secs: crate::chat::now_secs(),
        at: std::time::Instant::now(),
    }
}

/// A drive with the one part of a front end these tests need: every request
/// it answers is taken off, as its carrier sends it to the agent. Its methods
/// stand in front of the drive's own of the same name.
struct Front {
    drive: SessionDrive,
    sent: Rx,
}

impl std::ops::Deref for Front {
    type Target = SessionDrive;
    fn deref(&self) -> &SessionDrive {
        &self.drive
    }
}

impl std::ops::DerefMut for Front {
    fn deref_mut(&mut self) -> &mut SessionDrive {
        &mut self.drive
    }
}

impl Front {
    fn new(drive: SessionDrive) -> (Self, Rx) {
        let sent = Rx::default();
        (
            Self {
                drive,
                sent: sent.clone(),
            },
            sent,
        )
    }

    fn take(&self, fx: &[Effect]) {
        for effect in fx {
            match effect {
                Effect::Request(request) => {
                    self.sent.0.borrow_mut().push_back(request.clone());
                }
                Effect::Signal(_)
                | Effect::Changed
                | Effect::OfferChanged
                | Effect::Save(_)
                | Effect::Arm { .. }
                | Effect::Disarm
                | Effect::Disconnect
                | Effect::Connect { .. }
                | Effect::CommitSwitch(_)
                | Effect::SendCode { .. }
                | Effect::WriteHandoff { .. }
                | Effect::ReadStart
                | Effect::ReadEarlier { .. }
                | Effect::PromptAgain
                | Effect::Unsent(_)
                | Effect::SaveTitle { .. }
                | Effect::Look(_)
                | Effect::Tell { .. } => {}
            }
        }
    }

    fn prompt(
        &mut self,
        text: &str,
        staged: &[StagedAttachment],
        origin: Origin,
        code: Code,
    ) -> (Intake, Vec<Effect>) {
        let out = self.drive.prompt(text, staged, origin, code, now());
        self.take(&out.1);
        out
    }

    fn prompt_when_up(&mut self, text: &str, origin: Origin) -> (Intake, Vec<Effect>) {
        let out = self.drive.prompt_when_up(text, &[], origin, now());
        self.take(&out.1);
        out
    }

    fn tell_agent(&mut self, text: &str) -> Vec<Effect> {
        let out = self.drive.tell_agent(text, now());
        self.take(&out);
        out
    }

    fn resend(&mut self) -> (Intake, Vec<Effect>) {
        let out = self.drive.resend(now());
        self.take(&out.1);
        out
    }

    fn continue_after_limit(&mut self) -> (Intake, Vec<Effect>) {
        let out = self.drive.continue_after_limit(now());
        self.take(&out.1);
        out
    }

    fn stop(&mut self) -> Vec<Effect> {
        let out = self.drive.stop();
        self.take(&out);
        out
    }

    fn apply(&mut self, event: AcpEvent) -> (Vec<Effect>, Next) {
        let out = self.drive.apply(event, now());
        self.take(&out.0);
        out
    }

    fn handle(&mut self, input: Input) -> Vec<Effect> {
        let out = self.drive.handle(input, now());
        self.take(&out);
        out
    }

    fn read_back(
        &mut self,
        kept: impl IntoIterator<Item = AcpEvent>,
        away: Option<(HostName, Option<u64>)>,
    ) -> Vec<Effect> {
        let out = self.drive.read_back(kept, away, now());
        self.take(&out);
        out
    }

    fn watched(&mut self, event: AcpEvent, link: &HostLink) -> (Vec<Effect>, Next) {
        let out = self.drive.apply_watched(event, Some(link), now());
        self.take(&out.0);
        out
    }

    fn ask_pick(&mut self, idx: usize, field: usize, option: usize) -> (bool, Vec<Effect>) {
        let out = self.drive.ask_pick(idx, field, option);
        self.take(&out.1);
        out
    }

    fn ask_skip(&mut self, idx: usize, field: usize) -> (Option<usize>, Vec<Effect>) {
        let out = self.drive.ask_skip(idx, field);
        self.take(&out.1);
        out
    }

    fn ask_advance(&mut self, idx: usize, field: usize) -> (Option<usize>, Vec<Effect>) {
        let out = self.drive.ask_advance(idx, field);
        self.take(&out.1);
        out
    }

    fn ask_submit(&mut self, idx: usize) -> Vec<Effect> {
        let out = self.drive.ask_submit(idx);
        self.take(&out);
        out
    }

    fn ask_decline(&mut self, idx: usize) -> Vec<Effect> {
        let out = self.drive.ask_decline(idx);
        self.take(&out);
        out
    }
}

/// A connected session that keeps a transcript, and what it sends.
///
/// The store is a path nothing can be written to: a save is only built here,
/// and the drop that writes the rest fails there, as it may.
fn connected() -> (Front, Rx) {
    let store = PathBuf::from("/nonexistent/onehand-drive-tests");
    let chat = Chat::new(1, PathBuf::from("/repo"), "agent".into(), Some(store), None);
    let (mut drive, rx) = Front::new(SessionDrive::new(chat));
    let (tx, _): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    feed(&mut drive, AcpEvent::SessionId("s1".into()));
    (drive, rx)
}

/// One event in its own batch, as a front end with nothing else waiting
/// would fold it: what the event said, then what the batch's end said.
fn feed(drive: &mut Front, event: AcpEvent) -> Vec<Effect> {
    let (mut fx, _) = drive.apply(event);
    fx.extend(drive.end_batch());
    fx
}

fn turn_ends() -> AcpEvent {
    AcpEvent::TurnEnded {
        stop_reason: "end_turn".into(),
    }
}

fn chunk(text: &str) -> AcpEvent {
    AcpEvent::AgentChunk {
        text: text.into(),
        message: None,
    }
}

fn permission() -> PermissionRequest {
    PermissionRequest {
        rpc_id: serde_json::Value::from(7),
        tool_call_id: None,
        kind: crate::acp::ToolKind::Execute,
        child: None,
        locations: Vec::new(),
        title: "Run command".into(),
        options: vec![PermissionOption {
            id: "allow-1".into(),
            name: "Allow once".into(),
            kind: "allow_once".into(),
        }],
    }
}

/// Effects as names, for asserting their order. Requests to the agent are
/// left out: they are read off what was sent.
fn names(fx: &[Effect]) -> Vec<String> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Signal(signal) => Some(format!("{signal:?}")),
            Effect::Changed => Some("Changed".into()),
            Effect::OfferChanged => Some("OfferChanged".into()),
            Effect::Save(_) => Some("Save".into()),
            Effect::Arm { .. } => Some("Arm".into()),
            Effect::Disarm => Some("Disarm".into()),
            Effect::Disconnect => Some("Disconnect".into()),
            Effect::Connect { .. } => Some("Connect".into()),
            Effect::CommitSwitch(_) => Some("CommitSwitch".into()),
            Effect::SendCode { .. } => Some("SendCode".into()),
            Effect::WriteHandoff { .. } => Some("WriteHandoff".into()),
            // Of every first prompt; a test of its own holds it.
            Effect::ReadStart | Effect::ReadEarlier { .. } => None,
            Effect::PromptAgain => Some("PromptAgain".into()),
            Effect::Unsent(_) => Some("Unsent".into()),
            Effect::SaveTitle { .. } => Some("SaveTitle".into()),
            Effect::Look(what) => Some(format!("Look({what:?})")),
            Effect::Tell { what, .. } => Some(format!("Tell({what:?})")),
            Effect::Request(_) => None,
        })
        .collect()
}

/// A request by its name.
fn request_name(request: &AcpRequest) -> &'static str {
    match request {
        AcpRequest::Prompt { .. } => "Prompt",
        AcpRequest::Cancel => "Cancel",
        AcpRequest::PermissionResponse { .. } => "PermissionResponse",
        AcpRequest::ElicitationResponse { .. } => "ElicitationResponse",
        AcpRequest::SetMode(_) => "SetMode",
        AcpRequest::SetConfigOption { .. } => "SetConfigOption",
        AcpRequest::StopBackground { .. } => "StopBackground",
    }
}

fn sent(rx: &mut Rx) -> Option<String> {
    match rx.try_recv() {
        Ok(AcpRequest::Prompt { text, .. }) => Some(text),
        Ok(
            AcpRequest::Cancel
            | AcpRequest::PermissionResponse { .. }
            | AcpRequest::ElicitationResponse { .. }
            | AcpRequest::SetMode(_)
            | AcpRequest::SetConfigOption { .. }
            | AcpRequest::StopBackground { .. },
        )
        | Err(()) => None,
    }
}

fn armed(fx: &[Effect]) -> Option<u64> {
    fx.iter().find_map(|effect| match effect {
        Effect::Arm { token, .. } => Some(*token),
        Effect::Signal(_)
        | Effect::Changed
        | Effect::OfferChanged
        | Effect::Save(_)
        | Effect::Disarm
        | Effect::Disconnect
        | Effect::Connect { .. }
        | Effect::CommitSwitch(_)
        | Effect::SendCode { .. }
        | Effect::WriteHandoff { .. }
        | Effect::ReadStart
        | Effect::ReadEarlier { .. }
        | Effect::PromptAgain
        | Effect::Unsent(_)
        | Effect::Request(_)
        | Effect::SaveTitle { .. }
        | Effect::Look(_)
        | Effect::Tell { .. } => None,
    })
}

fn take_save(fx: Vec<Effect>) -> Box<PendingWrite> {
    fx.into_iter()
        .find_map(|effect| match effect {
            Effect::Save(write) => Some(write),
            Effect::Signal(_)
            | Effect::Changed
            | Effect::OfferChanged
            | Effect::Arm { .. }
            | Effect::Disarm
            | Effect::Disconnect
            | Effect::Connect { .. }
            | Effect::CommitSwitch(_)
            | Effect::SendCode { .. }
            | Effect::WriteHandoff { .. }
            | Effect::ReadStart
            | Effect::ReadEarlier { .. }
            | Effect::PromptAgain
            | Effect::Unsent(_)
            | Effect::Request(_)
            | Effect::SaveTitle { .. }
            | Effect::Look(_)
            | Effect::Tell { .. } => None,
        })
        .expect("a save")
}

/// The token of the code sent up last in `fx`.
fn code_token(fx: &[Effect]) -> u64 {
    match fx.last() {
        Some(Effect::SendCode { token }) => *token,
        Some(
            Effect::Signal(_)
            | Effect::Changed
            | Effect::OfferChanged
            | Effect::Save(_)
            | Effect::Arm { .. }
            | Effect::Disarm
            | Effect::Disconnect
            | Effect::Connect { .. }
            | Effect::CommitSwitch(_)
            | Effect::WriteHandoff { .. }
            | Effect::ReadStart
            | Effect::ReadEarlier { .. }
            | Effect::PromptAgain
            | Effect::Unsent(_)
            | Effect::Request(_)
            | Effect::SaveTitle { .. }
            | Effect::Look(_)
            | Effect::Tell { .. },
        )
        | None => panic!("the code is sent last: {:?}", names(fx)),
    }
}

/// The text of the notice `item` is.
fn notice(item: Option<&crate::chat::ChatItem>) -> &str {
    use crate::chat::ChatItem;
    match item {
        Some(ChatItem::Notice { text, .. }) => text,
        Some(
            ChatItem::User(_)
            | ChatItem::Agent(_)
            | ChatItem::Thought(_)
            | ChatItem::Tool(_)
            | ChatItem::Plan(_)
            | ChatItem::Permission(_)
            | ChatItem::Ask(_)
            | ChatItem::Subagent(_)
            | ChatItem::Woke(_)
            | ChatItem::Switched(_),
        )
        | None => panic!("not a notice"),
    }
}

// Intake, by origin.

#[test]
fn an_idle_session_takes_every_origins_prompt() {
    for origin in [
        Origin::Person,
        Origin::Remote,
        Origin::Tools,
        Origin::Run,
        Origin::Issue,
    ] {
        let (mut drive, mut rx) = connected();
        let (intake, fx) = drive.prompt("go", &[], origin, Code::Here);
        assert_eq!(intake, Intake::Sent, "{origin:?}");
        assert_eq!(names(&fx), ["Changed"]);
        assert_eq!(sent(&mut rx).as_deref(), Some("go"));
    }
}

#[test]
fn a_person_and_the_remote_queue_behind_a_turn_and_the_rest_are_refused() {
    for (origin, queues) in [
        (Origin::Person, true),
        (Origin::Remote, true),
        (Origin::Tools, false),
        (Origin::Run, false),
        (Origin::Issue, false),
    ] {
        let (mut drive, _rx) = connected();
        drive.prompt("first", &[], Origin::Person, Code::Here);
        let (intake, _) = drive.prompt("second", &[], origin, Code::Here);
        match queues {
            true => assert_eq!(intake, Intake::Queued, "{origin:?}"),
            false => assert_eq!(
                intake,
                Intake::Refused(Refusal::Blocked(SubmitBlock::Busy)),
                "{origin:?}"
            ),
        }
    }
}

#[test]
fn a_person_replaces_what_waits_and_the_remote_does_not() {
    let (mut drive, _rx) = connected();
    drive.prompt("first", &[], Origin::Person, Code::Here);
    drive.prompt("second", &[], Origin::Person, Code::Here);
    let (intake, _) = drive.prompt("third", &[], Origin::Person, Code::Here);
    assert_eq!(intake, Intake::Queued);
    let (intake, _) = drive.prompt("fourth", &[], Origin::Remote, Code::Here);
    assert_eq!(intake, Intake::Refused(Refusal::AlreadyQueued));
    assert_eq!(
        drive.queued.as_ref().map(|q| q.text.as_str()),
        Some("third")
    );
}

#[test]
fn a_blank_prompt_is_refused_for_what_it_is() {
    let (mut drive, _rx) = connected();
    let (intake, _) = drive.prompt("  ", &[], Origin::Person, Code::Here);
    assert_eq!(
        intake,
        Intake::Refused(Refusal::Blocked(SubmitBlock::Empty))
    );
}

#[test]
fn a_queued_prompt_goes_out_when_the_turn_ends() {
    let (mut drive, mut rx) = connected();
    drive.prompt("first", &[], Origin::Person, Code::Here);
    assert_eq!(sent(&mut rx).as_deref(), Some("first"));
    drive.prompt("second", &[], Origin::Person, Code::Here);
    assert!(sent(&mut rx).is_none(), "queued is not sent");

    feed(&mut drive, turn_ends());
    assert_eq!(sent(&mut rx).as_deref(), Some("second"));
    assert!(drive.busy, "the queued prompt opened its own turn");
    assert!(drive.queued.is_none());
}

/// The turn a queued prompt opens is written whole, when it ends: the save
/// of the turn before leaves it out, so its line is not frozen on disk while
/// the turn is still running, without the time it finished.
#[test]
fn a_queued_prompt_is_written_with_its_own_turn() {
    let (mut drive, _rx) = connected();
    drive.prompt("first", &[], Origin::Person, Code::Here);
    drive.prompt("second", &[], Origin::Person, Code::Here);
    let first = take_save(feed(&mut drive, turn_ends()));
    assert!(drive.busy, "the queued prompt went");
    assert!(
        !first.lines.iter().any(|line| line.contains("second")),
        "{:?}",
        first.lines
    );

    let second = take_save(feed(&mut drive, turn_ends()));
    let line = second
        .lines
        .iter()
        .find(|line| line.contains("\"second\""))
        .expect("written with its own turn");
    assert!(line.contains("completed_at"), "{line}");
}

#[test]
fn prompted_since_counts_what_went_not_what_waits() {
    let (mut drive, _rx) = connected();
    drive.prompt("lead", &[], Origin::Tools, Code::Here);
    let sent = drive.prompts_sent;
    drive.prompt("person", &[], Origin::Person, Code::Here);
    assert!(!drive.prompted_since(sent));
    feed(&mut drive, turn_ends());
    assert!(drive.prompted_since(sent));
}

// An offloaded project's code.

#[test]
fn a_persons_prompt_waits_for_code_already_going_up() {
    let (mut drive, mut rx) = connected();
    let (intake, fx) = drive.prompt("go", &[], Origin::Person, Code::Going);
    assert_eq!(intake, Intake::Waiting);
    assert!(fx.is_empty());
    assert!(sent(&mut rx).is_none());
}

#[test]
fn a_persons_prompt_sends_the_code_first_and_goes_again_once_it_is_up() {
    let (mut drive, mut rx) = connected();
    let line = Code::MustGo {
        line: "Sending the code to box…".into(),
    };
    let (intake, fx) = drive.prompt("go", &[], Origin::Person, line);
    assert_eq!(intake, Intake::CodeFirst);
    assert_eq!(names(&fx), ["Appended", "Changed", "SendCode"]);
    assert!(sent(&mut rx).is_none(), "nothing goes before the code");
    let token = code_token(&fx);

    let fx = drive.handle(Input::CodeSent {
        token,
        result: Ok(()),
        still: true,
    });
    assert_eq!(names(&fx), ["Appended", "Changed", "PromptAgain"]);
}

#[test]
fn code_that_went_up_under_a_changed_prompt_sends_nothing() {
    let (mut drive, _rx) = connected();
    let line = Code::MustGo { line: "up".into() };
    let (_, fx) = drive.prompt("go", &[], Origin::Person, line);
    let token = code_token(&fx);
    let fx = drive.handle(Input::CodeSent {
        token,
        result: Ok(()),
        still: false,
    });
    assert_eq!(names(&fx), ["Appended", "Changed"]);
}

#[test]
fn code_that_could_not_go_up_is_said() {
    let (mut drive, _rx) = connected();
    let (_, fx) = drive.prompt(
        "go",
        &[],
        Origin::Person,
        Code::MustGo { line: "up".into() },
    );
    let token = code_token(&fx);
    let fx = drive.handle(Input::CodeSent {
        token,
        result: Err("no route".into()),
        still: true,
    });
    assert_eq!(
        names(&fx),
        ["Appended", "Changed", "CodeFailed(\"no route\")"]
    );
}

/// Recorded, not dropped: the line said about the send is taken back, and
/// nothing is sent on an answer the session no longer waits for.
#[test]
fn a_late_code_answer_takes_back_its_line_and_sends_nothing() {
    let (mut drive, _rx) = connected();
    drive.prompt(
        "go",
        &[],
        Origin::Person,
        Code::MustGo { line: "up".into() },
    );
    let fx = drive.handle(Input::CodeSent {
        token: 99,
        result: Ok(()),
        still: true,
    });
    assert_eq!(names(&fx), ["Appended", "Changed"]);
}

#[test]
fn a_busy_offloaded_session_queues_as_any_does() {
    let (mut drive, _rx) = connected();
    drive.prompt("first", &[], Origin::Person, Code::Here);
    let (intake, fx) = drive.prompt(
        "second",
        &[],
        Origin::Person,
        Code::MustGo { line: "up".into() },
    );
    assert_eq!(intake, Intake::Queued);
    assert!(fx.is_empty());
}

#[test]
fn only_a_person_waits_on_the_code() {
    let (mut drive, mut rx) = connected();
    let (intake, _) = drive.prompt("go", &[], Origin::Remote, Code::Going);
    assert_eq!(intake, Intake::Sent);
    assert_eq!(sent(&mut rx).as_deref(), Some("go"));
}

// A first prompt held until the agent is up.

fn connecting() -> (Front, ReqTx, Rx) {
    let (mut drive, rx) = Front::new(SessionDrive::new(Chat::default()));
    let (tx, _): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    drive.chat.store = None;
    (drive, tx, rx)
}

#[test]
fn a_prompt_held_until_the_agent_is_up_goes_then() {
    let (mut drive, tx, mut rx) = connecting();
    let (intake, _) = drive.prompt_when_up("go", Origin::Tools);
    assert_eq!(intake, Intake::Held);
    let fx = feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    assert!(names(&fx).contains(&"Changed".to_string()));
    assert_eq!(sent(&mut rx).as_deref(), Some("go"));
}

#[test]
fn a_held_prompt_is_dropped_when_the_agent_never_comes_up() {
    let (mut drive, _tx, mut rx) = connecting();
    drive.prompt_when_up("go", Origin::Tools);
    feed(&mut drive, AcpEvent::Disconnected("gone".into()));
    assert!(sent(&mut rx).is_none());
    assert!(drive.held.is_none());
}

/// What is staged with a held prompt goes with it once the agent is up.
#[test]
fn a_held_prompt_takes_what_was_staged_with_it() {
    let (mut drive, tx, mut rx) = connecting();
    let file = std::env::temp_dir().join(format!("onehand-held-{}.txt", std::process::id()));
    std::fs::write(&file, "notes").unwrap();
    let staged = [crate::attachment::StagedAttachment::inspect(
        file.clone(),
        crate::attachment::AttachmentSource::Picker,
    )];
    let out = drive
        .drive
        .prompt_when_up("look", &staged, Origin::Person, now());
    drive.take(&out.1);
    assert_eq!(out.0, Intake::Held);
    feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    match rx.try_recv() {
        Ok(AcpRequest::Prompt { text, attachments }) => {
            assert_eq!(text, "look");
            assert_eq!(attachments.len(), 1);
        }
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_persons_held_prompt_comes_back_when_the_agent_never_comes_up() {
    let (mut drive, _tx, mut rx) = connecting();
    let (intake, _) = drive.prompt_when_up("hi", Origin::Person);
    assert_eq!(intake, Intake::Held);
    let fx = feed(&mut drive, AcpEvent::Disconnected("gone".into()));
    assert!(sent(&mut rx).is_none());
    assert!(
        fx.iter()
            .any(|effect| matches!(effect, Effect::Unsent(back) if back.text == "hi")),
        "{:?}",
        names(&fx)
    );
}

/// A person's held prompt the agent cannot take (a staged file that cannot
/// be read) comes back with its files, rather than going nowhere.
#[test]
fn a_persons_held_prompt_with_an_unreadable_file_comes_back() {
    let (mut drive, tx, mut rx) = connecting();
    let gone = std::env::temp_dir().join("onehand-held-never-there");
    let staged = [crate::attachment::StagedAttachment::inspect(
        gone,
        crate::attachment::AttachmentSource::Picker,
    )];
    let out = drive
        .drive
        .prompt_when_up("look", &staged, Origin::Person, now());
    drive.take(&out.1);
    let fx = feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    assert!(sent(&mut rx).is_none());
    assert!(
        fx.iter().any(|effect| matches!(
            effect,
            Effect::Unsent(back) if back.text == "look" && back.attachments.len() == 1
        )),
        "{:?}",
        names(&fx)
    );
}

#[test]
fn an_issues_held_prompt_is_dropped_without_a_word() {
    let (mut drive, _tx, _rx) = connecting();
    drive.prompt_when_up("the issue", Origin::Issue);
    let fx = feed(&mut drive, AcpEvent::Disconnected("gone".into()));
    assert!(!fx.iter().any(|effect| matches!(effect, Effect::Unsent(_))));
}

#[test]
fn issue_work_holds_off_a_session_a_person_prompted_first() {
    let (mut drive, mut rx) = connected();
    drive.prompt("mine", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    let (intake, _) = drive.prompt_when_up("the issue", Origin::Issue);
    match intake {
        Intake::Refused(_) => {}
        Intake::Sent
        | Intake::Queued
        | Intake::Held
        | Intake::Waiting
        | Intake::CodeFirst
        | Intake::HandoffFirst => {
            panic!("{intake:?}")
        }
    }
    assert!(sent(&mut rx).is_none());
}

#[test]
fn a_prompt_to_a_session_already_up_goes_at_once() {
    let (mut drive, mut rx) = connected();
    let (intake, _) = drive.prompt_when_up("go", Origin::Issue);
    assert_eq!(intake, Intake::Sent);
    assert_eq!(sent(&mut rx).as_deref(), Some("go"));
}

// Events, batches and the save at a turn's end.

#[test]
fn a_turn_end_saves_then_says_so_and_ends_the_batch() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let (_, next) = drive.apply(chunk("done"));
    assert_eq!(next, Next::More);
    let (fx, next) = drive.apply(turn_ends());
    assert_eq!(next, Next::Stop);
    assert_eq!(
        names(&fx),
        ["Appended", "Save", "TurnEnded", "Look(TurnEnded)"]
    );
    assert_eq!(names(&drive.end_batch()), ["Changed"]);
}

#[test]
fn a_card_takes_the_next_event_past_the_cap_and_is_said_at_the_batch_end() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let (fx, next) = drive.apply(AcpEvent::Permission(permission()));
    assert_eq!(next, Next::PastCap);
    assert_eq!(names(&fx), ["Appended"]);
    let end = drive.end_batch();
    assert_eq!(names(&end)[0], "AwaitingUser(Permission)");
}

#[test]
fn a_card_asked_in_a_batch_that_tells_is_said_before_what_ends_it() {
    let (mut drive, _rx) = connected();
    feed(
        &mut drive,
        AcpEvent::ConfigOptions(vec![ConfigOption {
            id: "effort".into(),
            name: "Effort".into(),
            category: None,
            current: Some("low".into()),
            choices: ["low", "high"]
                .into_iter()
                .map(|value| ConfigChoice {
                    value: value.into(),
                    name: value.into(),
                    description: None,
                })
                .collect(),
        }]),
    );
    drive.chat.set_config_option("effort", "high");
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let (_, next) = drive.apply(AcpEvent::Permission(permission()));
    assert_eq!(next, Next::PastCap);
    // The refusal tells a watcher something and ends the batch; the card,
    // still waiting, was asked first and is said first.
    let (fx, next) = drive.apply(AcpEvent::PickRefused {
        group: "effort".into(),
        why: "not on this plan".into(),
    });
    assert_eq!(next, Next::Stop);
    assert_eq!(
        names(&fx),
        [
            "Appended",
            "AwaitingUser(Permission)",
            "Look(Asked(Permission))",
            "PickRefused(\"not on this plan\")"
        ]
    );
    assert!(
        !names(&drive.end_batch()).contains(&"AwaitingUser(Permission)".to_string()),
        "and only once"
    );
}

#[test]
fn a_card_the_turns_end_cancelled_is_not_said() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    drive.apply(AcpEvent::Permission(permission()));
    // A turn that ends with the card unanswered cancels it, so nothing waits
    // and nothing is said: the card went with the turn.
    let (fx, _) = drive.apply(turn_ends());
    assert_eq!(
        names(&fx),
        ["Appended", "Save", "TurnEnded", "Look(TurnEnded)"]
    );
    assert!(!names(&drive.end_batch()).contains(&"AwaitingUser(Permission)".to_string()));
}

#[test]
fn a_busy_session_calls_off_the_quiet_wait() {
    let (mut drive, _rx) = connected();
    feed(&mut drive, chunk("between turns"));
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let fx = feed(&mut drive, chunk("working"));
    assert!(names(&fx).contains(&"Disarm".to_string()));
}

// The quiet spell between turns.

#[test]
fn what_the_agent_writes_between_turns_is_saved_after_a_quiet_spell() {
    let (mut drive, _rx) = connected();
    let fx = feed(&mut drive, chunk("by itself"));
    let token = armed(&fx).expect("a wait is armed");
    let fx = drive.handle(Input::Elapsed { token });
    assert_eq!(names(&fx)[..2], ["Save", "CycleEnded"]);
}

#[test]
fn a_wait_replaced_by_a_later_one_is_dropped() {
    let (mut drive, _rx) = connected();
    let first = armed(&feed(&mut drive, chunk("one"))).unwrap();
    let second = armed(&feed(&mut drive, chunk("two"))).unwrap();
    assert_ne!(first, second);
    assert!(drive.handle(Input::Elapsed { token: first }).is_empty());
    assert!(!drive.handle(Input::Elapsed { token: second }).is_empty());
}

#[test]
fn a_cycle_the_agent_marks_ends_the_batch_and_saves() {
    let (mut drive, _rx) = connected();
    drive.apply(chunk("by itself"));
    let (fx, next) = drive.apply(AcpEvent::Usage(Usage {
        used: 1,
        size: 10,
        limit: None,
        cycle_end: true,
        marks_cycles: true,
    }));
    assert_eq!(next, Next::Stop);
    assert_eq!(
        names(&fx),
        ["Appended", "Save", "CycleEnded", "Look(TurnEnded)"]
    );
}

// What came of a save.

#[test]
fn a_failed_save_is_handed_back_and_said_once() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let write = take_save(feed(&mut drive, turn_ends()));
    let fx = drive.handle(Input::Saved {
        write,
        result: Err("read-only".into()),
    });
    assert_eq!(names(&fx), ["SaveFailed(\"read-only\")"]);

    // Handed back: the next save carries it, and fails without a word.
    drive.prompt("again", &[], Origin::Person, Code::Here);
    let write = take_save(feed(&mut drive, turn_ends()));
    assert_eq!(
        write.from, 0,
        "the next save starts where the failed one did"
    );
    let fx = drive.handle(Input::Saved {
        write,
        result: Err("read-only".into()),
    });
    assert!(fx.is_empty());

    // A save that lands says the next failure again.
    drive.prompt("third", &[], Origin::Person, Code::Here);
    let write = take_save(feed(&mut drive, turn_ends()));
    assert!(drive
        .handle(Input::Saved {
            write,
            result: Ok(())
        })
        .is_empty());
    drive.prompt("fourth", &[], Origin::Person, Code::Here);
    let write = take_save(feed(&mut drive, turn_ends()));
    let fx = drive.handle(Input::Saved {
        write,
        result: Err("again".into()),
    });
    assert_eq!(fx.len(), 1);
}

// The stream ending, and stopping.

#[test]
fn a_stream_that_ends_calls_off_the_wait_and_says_so() {
    let (mut drive, _rx) = connected();
    feed(&mut drive, chunk("by itself"));
    let fx = drive.handle(Input::StreamEnded);
    assert_eq!(
        names(&fx),
        ["Disarm", "Disconnected(Lost)", "Look(LinkLost)"]
    );
    assert!(!drive.busy);
}

#[test]
fn stop_cancels_the_turn() {
    let (mut drive, mut rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    drive.stop();
    assert_eq!(rx.try_recv().as_ref().map(request_name), Ok("Cancel"));
    assert!(drive.cancelled);
}

// Sending a failed turn's prompt again.

#[test]
fn a_failed_turns_prompt_goes_again() {
    let (mut drive, mut rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    feed(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "refusal".into(),
        },
    );
    let (intake, _) = drive.resend();
    assert_eq!(intake, Intake::Sent);
    assert_eq!(sent(&mut rx).as_deref(), Some("go"));
}

#[test]
fn a_resend_while_the_turn_still_runs_is_refused_and_leaves_what_waits() {
    let (mut drive, mut rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    drive.prompt("waiting", &[], Origin::Person, Code::Here);
    // An error said before the turn it ends has closed.
    feed(
        &mut drive,
        AcpEvent::Error {
            text: "overloaded".into(),
            detail: None,
        },
    );
    assert!(drive.busy && drive.resend_text().is_some());
    let (intake, _) = drive.resend();
    assert_eq!(intake, Intake::Refused(Refusal::Blocked(SubmitBlock::Busy)));
    assert_eq!(
        drive.queued.as_ref().map(|q| q.text.as_str()),
        Some("waiting")
    );
    assert!(sent(&mut rx).is_none());
}

#[test]
fn nothing_failed_nothing_goes_again() {
    let (mut drive, mut rx) = connected();
    assert_eq!(drive.resend().0, Intake::Refused(Refusal::NotTaken));
    assert!(sent(&mut rx).is_none());
}

// Carrying on after a limit.

/// A turn stopped at a limit is carried on by asking the agent to go on; one
/// it refused is not, since the same ask would be refused again.
#[test]
fn a_turn_stopped_at_a_limit_can_be_continued() {
    for (reason, offered) in [
        ("max_tokens", true),
        ("max_turn_requests", true),
        ("refusal", false),
        ("end_turn", false),
    ] {
        let (mut drive, mut rx) = connected();
        drive.prompt("go", &[], Origin::Person, Code::Here);
        sent(&mut rx);
        feed(
            &mut drive,
            AcpEvent::TurnEnded {
                stop_reason: reason.into(),
            },
        );
        assert_eq!(drive.stopped_at_limit(), offered, "{reason}");
        let (intake, _) = drive.continue_after_limit();
        match offered {
            true => {
                assert_eq!(intake, Intake::Sent, "{reason}");
                assert_eq!(sent(&mut rx).as_deref(), Some(CONTINUE_PROMPT));
                // Sent, it is a turn like any other, and the limit is past.
                assert!(!drive.stopped_at_limit());
            }
            false => {
                assert_eq!(intake, Intake::Refused(Refusal::NotTaken), "{reason}");
                assert!(sent(&mut rx).is_none());
            }
        }
    }
}

#[test]
fn a_continue_while_a_turn_runs_is_refused() {
    let (mut drive, mut rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    feed(
        &mut drive,
        AcpEvent::TurnEnded {
            stop_reason: "max_tokens".into(),
        },
    );
    drive.prompt("something else", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    assert!(!drive.stopped_at_limit(), "a prompt went out after it");
    assert_eq!(
        drive.continue_after_limit().0,
        Intake::Refused(Refusal::NotTaken)
    );
}

// Answering cards.

/// A question parked on a running turn, of one single-select field, or of a
/// single-select then a multi-select: its live index.
fn ask(drive: &mut Front, two: bool) -> usize {
    use crate::acp::{ElicitChoice, ElicitField, ElicitKind, Elicitation};
    let choice = |v: &str| ElicitChoice {
        value: v.into(),
        label: v.to_uppercase(),
        description: None,
    };
    let field = |key: &str, kind| ElicitField {
        key: key.into(),
        title: None,
        description: None,
        kind,
        custom_key: None,
    };
    let mut fields = vec![field(
        "q0",
        ElicitKind::Select(vec![choice("a"), choice("b")]),
    )];
    if two {
        fields.push(field(
            "q1",
            ElicitKind::MultiSelect(vec![choice("x"), choice("y")]),
        ));
    }
    drive.prompt("go", &[], Origin::Person, Code::Here);
    feed(
        drive,
        AcpEvent::Elicitation(Elicitation {
            rpc_id: serde_json::Value::from(9),
            tool_call_id: None,
            message: "pick".into(),
            fields,
            child: None,
        }),
    );
    drive.items.len() - 1
}

/// How the first question answered among what was sent was answered, by name.
fn answered(rx: &mut Rx) -> Option<&'static str> {
    use crate::acp::ElicitOutcome;
    std::iter::from_fn(|| rx.try_recv().ok()).find_map(|request| match request {
        AcpRequest::ElicitationResponse { outcome, .. } => Some(match outcome {
            ElicitOutcome::Accept(_) => "Accept",
            ElicitOutcome::Decline => "Decline",
            ElicitOutcome::Cancel => "Cancel",
        }),
        AcpRequest::Prompt { .. }
        | AcpRequest::Cancel
        | AcpRequest::PermissionResponse { .. }
        | AcpRequest::SetMode(_)
        | AcpRequest::SetConfigOption { .. }
        | AcpRequest::StopBackground { .. } => None,
    })
}

#[test]
fn a_pick_answers_a_one_question_form_and_only_that() {
    let (mut drive, mut rx) = connected();
    let one = ask(&mut drive, false);
    assert!(drive.ask_pick(one, 0, 1).0, "nothing left to decide");
    assert_eq!(answered(&mut rx), Some("Accept"));

    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    assert!(!drive.ask_pick(two, 0, 1).0);
    assert!(
        answered(&mut rx).is_none(),
        "a second question is still open"
    );
}

#[test]
fn skipping_walks_on_and_the_last_skip_sends_what_the_rest_hold() {
    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    drive.ask_pick(two, 0, 0);
    assert_eq!(drive.ask_skip(two, 0).0, Some(1), "the next question shows");
    // The pick above was dropped with the skip, so nothing is left: declined.
    assert_eq!(drive.ask_skip(two, 1).0, None);
    assert_eq!(answered(&mut rx), Some("Decline"));

    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    drive.ask_pick(two, 0, 0);
    assert_eq!(drive.ask_advance(two, 0).0, Some(1));
    assert_eq!(drive.ask_skip(two, 1).0, None);
    assert_eq!(
        answered(&mut rx),
        Some("Accept"),
        "the answer above the skipped question is sent"
    );
}

#[test]
fn moving_on_from_the_last_question_sends_the_form() {
    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    drive.ask_pick(two, 0, 1);
    drive.ask_advance(two, 0);
    assert_eq!(drive.ask_advance(two, 1).0, None);
    assert_eq!(answered(&mut rx), Some("Accept"));
}

#[test]
fn a_form_is_sent_only_once_it_holds_an_answer() {
    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    drive.ask_submit(two);
    assert!(answered(&mut rx).is_none());
    drive.ask_type(two, 0, "mine".into());
    assert!(drive.ask_at(two).is_some_and(|a| a.custom[0] == "mine"));
    drive.ask_submit(two);
    assert_eq!(answered(&mut rx), Some("Accept"));
}

#[test]
fn a_declined_form_sends_no_answer() {
    let (mut drive, mut rx) = connected();
    let one = ask(&mut drive, false);
    drive.ask_decline(one);
    assert_eq!(answered(&mut rx), Some("Decline"));
    assert!(drive.ask_at(one).is_none(), "and the card is settled");
}

// A conversation's name.

/// A connected session whose conversation is on disk already, as a rename
/// writes only a conversation that has a file.
fn written() -> (Front, Rx) {
    let (mut drive, rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    take_save(feed(&mut drive, turn_ends()));
    (drive, rx)
}

fn title_write(fx: &[Effect]) -> Option<(u64, Option<String>)> {
    fx.iter().find_map(|effect| match effect {
        Effect::SaveTitle { change, title, .. } => Some((*change, title.clone())),
        Effect::Signal(_)
        | Effect::Changed
        | Effect::OfferChanged
        | Effect::Save(_)
        | Effect::Arm { .. }
        | Effect::Disarm
        | Effect::Disconnect
        | Effect::Connect { .. }
        | Effect::CommitSwitch(_)
        | Effect::SendCode { .. }
        | Effect::WriteHandoff { .. }
        | Effect::ReadStart
        | Effect::ReadEarlier { .. }
        | Effect::PromptAgain
        | Effect::Unsent(_)
        | Effect::Request(_)
        | Effect::Look(_)
        | Effect::Tell { .. } => None,
    })
}

#[test]
fn a_rename_shows_at_once_and_is_written() {
    let (mut drive, _rx) = written();
    let (renamed, fx) = drive.rename("  the  plan ");
    assert!(renamed);
    assert_eq!(drive.custom_title.as_deref(), Some("the plan"));
    assert_eq!(title_write(&fx), Some((1, Some("the plan".into()))));
    assert!(!drive.rename("   ").0, "a blank name is not a rename");
}

#[test]
fn a_conversation_with_no_file_is_renamed_and_not_written() {
    let (mut drive, _rx) = connected();
    let (renamed, fx) = drive.rename("named");
    assert!(renamed);
    assert!(title_write(&fx).is_none(), "the first turn's end writes it");
}

#[test]
fn the_newest_name_failing_puts_back_the_last_written_once() {
    let (mut drive, _rx) = written();
    let (first, _) = title_write(&drive.rename("one").1).unwrap();
    drive.handle(Input::TitleSaved {
        change: first,
        title: Some("one".into()),
        result: Ok(()),
    });
    let (second, title) = title_write(&drive.rename("two").1).unwrap();
    let fx = drive.handle(Input::TitleSaved {
        change: second,
        title,
        result: Err("read-only".into()),
    });
    assert_eq!(names(&fx), ["RenameFailed(\"read-only\")"]);
    assert_eq!(
        drive.custom_title.as_deref(),
        Some("one"),
        "the last written"
    );
}

#[test]
fn a_name_failing_behind_a_newer_one_changes_nothing() {
    let (mut drive, _rx) = written();
    let (first, title) = title_write(&drive.rename("one").1).unwrap();
    drive.rename("two");
    let fx = drive.handle(Input::TitleSaved {
        change: first,
        title,
        result: Err("read-only".into()),
    });
    assert!(fx.is_empty(), "the newer write carries what is shown");
    assert_eq!(drive.custom_title.as_deref(), Some("two"));
}

#[test]
fn a_reset_failing_puts_the_given_name_back() {
    let (mut drive, _rx) = written();
    let (first, title) = title_write(&drive.rename("mine").1).unwrap();
    drive.handle(Input::TitleSaved {
        change: first,
        title,
        result: Ok(()),
    });
    let (reset, title) = title_write(&drive.reset_title()).unwrap();
    assert!(drive.custom_title.is_none());
    drive.handle(Input::TitleSaved {
        change: reset,
        title,
        result: Err("gone".into()),
    });
    assert_eq!(drive.custom_title.as_deref(), Some("mine"));
}

// A session on a host.

#[test]
fn a_lost_host_drops_the_held_prompt_and_changes_the_batch() {
    let (mut drive, tx, mut rx) = connecting();
    drive.prompt_when_up("go", Origin::Tools);
    let lost = HostLink {
        host: HostName("box".into()),
        closed: true,
        taken: false,
    };
    let (fx, next) = drive.watched(AcpEvent::Disconnected("lost the connection".into()), &lost);
    assert_eq!(names(&fx), ["Appended"]);
    assert_eq!(next, Next::Stop, "the batch ends there");
    assert!(drive.held.is_none(), "dropped, as on any lost link");
    assert_eq!(drive.host_away(), Some(&HostName("box".into())));
    let text = notice(drive.items.last());
    assert!(
        text.starts_with("Not connected to box. This is the copy kept on this machine, up to"),
        "{text}"
    );
    assert_eq!(names(&drive.end_batch()), ["Changed"]);
    // The same session coming up later sends nothing it was not asked again.
    feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    assert!(sent(&mut rx).is_none());
}

#[test]
fn what_was_kept_is_read_back_without_a_word_of_turns() {
    let (mut drive, _rx) = connected();
    let fx = drive.read_back(
        [
            AcpEvent::UserChunk("then".into()),
            chunk("an old answer"),
            turn_ends(),
        ],
        Some((HostName("box".into()), None)),
    );
    assert_eq!(names(&fx), ["Changed", "Appended"], "no TurnEnded, no Save");
    assert_eq!(
        notice(drive.items.last()),
        "Not connected to box. This is the copy kept on this machine; \
         it carries on once the host is back"
    );
    assert_eq!(drive.host_away(), Some(&HostName("box".into())));
    let (was, _) = drive.drive.forget_host_away();
    assert!(was);
    assert!(drive.host_away().is_none());
}

/// A watch that ends with its connection taken by another machine, or on
/// its own end with the connection open, is folded as any end is: the
/// session's agent is lost, and nothing waits for the host.
#[test]
fn only_a_lost_connection_is_out_of_reach() {
    for (closed, taken) in [(true, true), (false, false)] {
        let (mut drive, _rx) = connected();
        let link = HostLink {
            host: HostName("box".into()),
            closed,
            taken,
        };
        drive.watched(AcpEvent::Disconnected("gone".into()), &link);
        assert!(drive.host_away().is_none(), "{closed} {taken}");
    }
}

/// A session waiting on its host's busy sessions says so, and stops
/// waiting once told; being out of reach is another wait, kept apart.
#[test]
fn a_busy_host_is_waited_on_apart_from_one_away() {
    let (mut drive, _rx) = connected();
    drive.drive.wait_on_host(HostName("box".into()), 2, 0);
    assert_eq!(drive.host_waiting(), Some(&HostName("box".into())));
    assert!(drive.host_away().is_none());
    assert!(!drive.drive.forget_host_away().0, "not away");
    assert!(drive.drive.forget_host_wait().0);
    assert!(drive.host_waiting().is_none());
    assert!(!drive.drive.forget_host_wait().0, "said once");
}

// How a stream's end is told, as the session's lifecycle reads it today.

/// A fork whose agent never opened ends without news: the failure is said
/// where the fork was asked for, and the session goes.
#[test]
fn a_fork_that_never_opened_ends_without_news() {
    let chat = Chat::new(1, PathBuf::from("/repo"), "agent".into(), None, None);
    let (mut drive, _rx) = Front::new(SessionDrive::new(chat));
    drive.drive.fork(crate::chat::ForkSeed::named("a fork"));
    feed(
        &mut drive,
        AcpEvent::Disconnected("Could not fork the conversation: no such session".into()),
    );
    let fx = drive.handle(Input::StreamEnded);
    assert_eq!(
        names(&fx),
        ["Disconnected(ForkNeverOpened(\"no such session\"))"]
    );
}

/// A host session read from its copy because the host is out of reach ends
/// without news: it is not lost, and restarts once the host is back.
#[test]
fn a_session_out_of_reach_of_its_host_ends_without_news() {
    let (mut drive, _rx) = connected();
    drive.read_back([], Some((HostName("box".into()), None)));
    let fx = drive.handle(Input::StreamEnded);
    assert_eq!(names(&fx), ["Disconnected(OutOfReach(HostName(\"box\")))"]);
}

/// A session waiting on its host's busy sessions is ended by a stream that
/// says nothing; it only waits, so the end is no news.
#[test]
fn a_session_waiting_on_a_busy_host_ends_without_news() {
    let (mut drive, _rx) = connected();
    drive.drive.wait_on_host(HostName("box".into()), 2, 0);
    let fx = drive.handle(Input::StreamEnded);
    assert_eq!(names(&fx), ["Disconnected(Waiting(HostName(\"box\")))"]);
    assert_eq!(drive.host_waiting(), Some(&HostName("box".into())));
}

/// A wait that fails folds the reason as the agent's end, so the session is
/// lost with no stream end of its own and nothing told; a session that was
/// not waiting folds nothing.
#[test]
fn a_failed_wait_folds_the_reason_as_an_end() {
    let (mut drive, _rx) = connected();
    drive.drive.wait_on_host(HostName("box".into()), 1, 0);
    let fx = drive.drive.wait_failed("Could not attach", now());
    assert!(!names(&fx)
        .iter()
        .any(|n| n.starts_with("Disconnected") || n.starts_with("Look")));
    assert_eq!(drive.link, crate::chat::Link::Lost);
    assert!(drive.host_waiting().is_none());
    assert!(
        drive.drive.wait_failed("again", now()).is_empty(),
        "not waiting"
    );

    let (mut drive, _rx) = connected();
    drive.read_back([], Some((HostName("box".into()), None)));
    let _ = drive
        .drive
        .back_failed("box was attached from another machine", now());
    assert_eq!(drive.link, crate::chat::Link::Lost);
    assert!(drive.host_away().is_none());
    assert!(
        drive.drive.back_failed("again", now()).is_empty(),
        "not away"
    );
}

/// The copy's notice says how recent it is when its entries kept a time, and
/// leaves that out when none did.
#[test]
fn the_offline_line_says_how_recent_the_copy_is() {
    let vps = HostName("vps".into());
    assert_eq!(
        offline_line(&vps, Some(1_000), 1_000 + 3 * 3600),
        "Not connected to vps. This is the copy kept on this machine, up to 3h ago; \
         it carries on once the host is back"
    );
    assert_eq!(
        offline_line(&vps, None, 5_000),
        "Not connected to vps. This is the copy kept on this machine; \
         it carries on once the host is back"
    );
}

// Closing with a save on its way.

/// A session on a store that can be written, under a directory of its own.
fn on_disk(name: &str) -> (Front, Rx, PathBuf) {
    let store =
        std::env::temp_dir().join(format!("onehand-drive-close-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    let chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "agent".into(),
        Some(store.clone()),
        None,
    );
    let (mut drive, rx) = Front::new(SessionDrive::new(chat));
    let (tx, _): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    feed(
        &mut drive,
        AcpEvent::Connected {
            tx,
            resumed: false,
            forkable: false,
        },
    );
    feed(&mut drive, AcpEvent::SessionId("s1".into()));
    (drive, rx, store)
}

fn turn(drive: &mut Front, prompt: &str, answer: &str) -> Vec<Effect> {
    drive.prompt(prompt, &[], Origin::Person, Code::Here);
    feed(drive, chunk(answer));
    feed(drive, turn_ends())
}

/// What the file says, prompts and answers alike, once each in order.
fn written_lines(store: &std::path::Path) -> Vec<String> {
    let dir = crate::chat::store::conv_dir(store, "s1");
    std::fs::read_to_string(dir.join("items.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

/// A session closed while its last turn's save is on its way, and
/// that save failing then: the turn is on disk all the same, as the close
/// wrote the whole transcript rather than what came after that save.
#[test]
fn a_session_closed_with_a_save_on_its_way_keeps_that_turn_if_the_save_fails() {
    let (mut drive, _rx, store) = on_disk("fails");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    // The second turn's save is on its way, and never lands.
    let _lost = take_save(turn(&mut drive, "two", "second answer"));
    drop(drive);
    let lines = written_lines(&store);
    assert!(
        lines.iter().any(|l| l.contains("second answer")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("first answer")),
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// A session restarted while its last turn's save is on its way, and that
/// save failing then: the turn is on disk all the same, as the session that
/// carries on writes the whole transcript at its first save.
#[test]
fn a_session_restarted_with_a_save_on_its_way_keeps_that_turn_if_the_save_fails() {
    let (mut drive, _rx, store) = on_disk("restarted");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    // The second turn's save is on its way, and never lands.
    let _lost = take_save(turn(&mut drive, "two", "second answer"));
    let snapshot = drive.drive.take_snapshot(now()).unwrap();
    assert!(snapshot.rewrite, "a save was on its way");
    drop(drive);
    let chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "agent".into(),
        Some(store.clone()),
        None,
    );
    let mut next = SessionDrive::new(chat);
    next.resume(snapshot);
    drop(next);
    let lines = written_lines(&store);
    assert!(
        lines.iter().any(|l| l.contains("second answer")),
        "{lines:?}"
    );
    assert_eq!(
        lines.iter().filter(|l| l.contains("first answer")).count(),
        1,
        "{lines:?}"
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// And that save landing late, after the session that carries on wrote the
/// whole file, adds nothing a second time.
#[test]
fn a_save_landing_after_the_restarted_session_wrote_the_whole_file_adds_nothing_twice() {
    let (mut drive, _rx, store) = on_disk("restart-lands");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    let late = take_save(turn(&mut drive, "two", "second answer"));
    let snapshot = drive.drive.take_snapshot(now()).unwrap();
    drop(drive);
    let chat = Chat::new(
        1,
        PathBuf::from("/repo"),
        "agent".into(),
        Some(store.clone()),
        None,
    );
    let mut next = SessionDrive::new(chat);
    next.resume(snapshot);
    drop(next);
    let whole = written_lines(&store);
    crate::chat::store::commit(&late).unwrap();
    assert_eq!(
        written_lines(&store),
        whole,
        "the late save's lines are in it"
    );
    for answer in ["first answer", "second answer"] {
        assert_eq!(
            whole.iter().filter(|l| l.contains(answer)).count(),
            1,
            "{whole:?}"
        );
    }
    let _ = std::fs::remove_dir_all(&store);
}

/// With every save answered, the next session carries on from the mark.
#[test]
fn a_session_restarted_with_nothing_on_its_way_carries_on_from_the_mark() {
    let (mut drive, _rx, store) = on_disk("settled");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    let snapshot = drive.drive.take_snapshot(now()).unwrap();
    assert!(!snapshot.rewrite);
    drop(drive);
    let _ = std::fs::remove_dir_all(&store);
}

/// And that save landing late, after the close wrote the whole file, adds
/// nothing a second time.
#[test]
fn a_save_landing_after_the_close_wrote_the_whole_file_adds_nothing_twice() {
    let (mut drive, _rx, store) = on_disk("lands");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    let late = take_save(turn(&mut drive, "two", "second answer"));
    drop(drive);
    let closed = written_lines(&store);
    crate::chat::store::commit(&late).unwrap();
    assert_eq!(
        written_lines(&store),
        closed,
        "the late save's lines are in it"
    );
    assert_eq!(
        closed
            .iter()
            .filter(|l| l.contains("second answer"))
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&store);
}

/// With nothing on its way, a close writes only what is left, as ever.
#[test]
fn a_session_closed_with_nothing_on_its_way_adds_only_the_rest() {
    let (mut drive, _rx, store) = on_disk("idle");
    let first = take_save(turn(&mut drive, "one", "first answer"));
    crate::chat::store::commit(&first).unwrap();
    drive.handle(Input::Saved {
        write: first,
        result: Ok(()),
    });
    let before = written_lines(&store);
    drop(drive);
    assert_eq!(
        written_lines(&store),
        before,
        "nothing left, nothing written"
    );
    let _ = std::fs::remove_dir_all(&store);
}

// The time, told rather than read.

/// What the session writes down and how long it says a step took come from
/// the time its front end told it, never from a clock of its own.
#[test]
fn a_session_stamps_and_times_by_the_time_it_is_told() {
    let (mut front, _rx) = connected();
    let start = std::time::Instant::now();
    let at = |secs: u64| Now {
        secs: 1_000 + secs,
        at: start + std::time::Duration::from_secs(secs),
    };
    front
        .drive
        .prompt("go", &[], Origin::Person, Code::Here, at(0));
    use crate::chat::ChatItem;
    let prompt = match front.items.last() {
        Some(ChatItem::User(prompt)) => prompt,
        Some(
            ChatItem::Agent(_)
            | ChatItem::Thought(_)
            | ChatItem::Tool(_)
            | ChatItem::Plan(_)
            | ChatItem::Permission(_)
            | ChatItem::Ask(_)
            | ChatItem::Subagent(_)
            | ChatItem::Notice { .. }
            | ChatItem::Woke(_)
            | ChatItem::Switched(_),
        )
        | None => panic!("no prompt"),
    };
    assert_eq!(prompt.sent_at, Some(1_000));

    front.drive.apply(
        AcpEvent::ToolCall(crate::acp::ToolCall {
            id: "t".into(),
            title: "cargo test".into(),
            description: None,
            kind: crate::acp::ToolKind::Execute,
            status: crate::acp::ToolStatus::InProgress,
            content: Vec::new(),
        }),
        at(1),
    );
    front.drive.apply(
        AcpEvent::ToolUpdate(crate::acp::ToolCallUpdate {
            id: "t".into(),
            status: Some(crate::acp::ToolStatus::Completed),
            title: None,
            description: None,
            content: None,
        }),
        at(6),
    );
    let step = match front.items.last() {
        Some(ChatItem::Tool(step)) => step,
        Some(
            ChatItem::User(_)
            | ChatItem::Agent(_)
            | ChatItem::Thought(_)
            | ChatItem::Plan(_)
            | ChatItem::Permission(_)
            | ChatItem::Ask(_)
            | ChatItem::Subagent(_)
            | ChatItem::Notice { .. }
            | ChatItem::Woke(_)
            | ChatItem::Switched(_),
        )
        | None => panic!("no step"),
    };
    assert_eq!(step.elapsed_secs, Some(5), "from 1 to 6, as told");
    assert_eq!(step.settled_at, Some(1_006));
}

// Telling.

fn tells(fx: &[Effect]) -> Vec<(Away, bool, bool)> {
    fx.iter()
        .filter_map(|effect| match effect {
            Effect::Tell {
                what,
                desktop,
                chat,
            } => Some((*what, *desktop, *chat)),
            Effect::Signal(_)
            | Effect::Changed
            | Effect::OfferChanged
            | Effect::Save(_)
            | Effect::Arm { .. }
            | Effect::Disarm
            | Effect::Disconnect
            | Effect::Connect { .. }
            | Effect::CommitSwitch(_)
            | Effect::SendCode { .. }
            | Effect::WriteHandoff { .. }
            | Effect::ReadStart
            | Effect::ReadEarlier { .. }
            | Effect::PromptAgain
            | Effect::Unsent(_)
            | Effect::Request(_)
            | Effect::SaveTitle { .. }
            | Effect::Look(_) => None,
        })
        .collect()
}

/// A turn that ends out of sight badges the session and is said everywhere;
/// one ended at the window on another conversation only badges it; one read
/// as it ends is said nowhere.
#[test]
fn a_turn_end_is_told_as_the_person_was_placed() {
    let (mut drive, _rx) = connected();
    let fx = drive.handle(Input::Seen {
        what: Away::TurnEnded,
        attention: Attention::Reading,
    });
    assert!(fx.is_empty());
    assert!(!drive.unseen());

    let fx = drive.handle(Input::Seen {
        what: Away::TurnEnded,
        attention: Attention::AtWindow,
    });
    assert!(fx.is_empty(), "a badge only");
    assert!(drive.unseen());

    drive.handle(Input::Shown);
    assert!(!drive.unseen(), "looking at it reads it");

    let fx = drive.handle(Input::Seen {
        what: Away::TurnEnded,
        attention: Attention::Absent,
    });
    assert_eq!(tells(&fx), [(Away::TurnEnded, true, true)]);
    assert!(drive.unseen());
}

/// A card that waits is said on the desktop and the chat and badges nothing;
/// a lost agent only on the chat.
#[test]
fn a_card_and_a_lost_agent_are_told_without_a_badge() {
    let (mut drive, _rx) = connected();
    let asked = Away::Asked(UserAsk::Permission);
    let fx = drive.handle(Input::Seen {
        what: asked,
        attention: Attention::AtWindow,
    });
    assert_eq!(tells(&fx), [(asked, true, true)]);
    let fx = drive.handle(Input::Seen {
        what: Away::LinkLost,
        attention: Attention::Absent,
    });
    assert_eq!(tells(&fx), [(Away::LinkLost, false, true)]);
    assert!(!drive.unseen());
}

// What closing and restarting ask first.

#[test]
fn closing_or_restarting_asks_only_while_a_turn_runs() {
    let (mut drive, _rx) = connected();
    assert_eq!(drive.closing(), Closing::Now);
    assert_eq!(drive.restarting(false), Restarting::Now);
    drive.prompt("go", &[], Origin::Person, Code::Here);
    assert_eq!(drive.closing(), Closing::Ask);
    assert_eq!(drive.restarting(false), Restarting::Ask);
}

/// A session waiting on its host's busy sessions is restarted through the
/// host service's restart, asked, whatever its turn.
#[test]
fn a_session_waiting_on_its_host_restarts_through_the_host() {
    let (mut drive, _rx) = connected();
    drive.drive.wait_on_host(HostName("box".into()), 1, 0);
    assert_eq!(
        drive.restarting(false),
        Restarting::Host(HostName("box".into()))
    );
}

/// A session a workflow run works in is not restarted: the run would read
/// its session as closed and end. Refused before anything is asked.
#[test]
fn a_session_a_run_works_in_is_not_restarted() {
    let (mut drive, _rx) = connected();
    assert_eq!(drive.restarting(true), Restarting::RunWorks);
    drive.prompt("go", &[], Origin::Person, Code::Here);
    assert_eq!(drive.restarting(true), Restarting::RunWorks);
    drive.drive.wait_on_host(HostName("box".into()), 1, 0);
    assert_eq!(drive.restarting(true), Restarting::RunWorks);
}

/// A level set on a conversation already kept is written at once, so a
/// resume never brings back the one it replaced.
#[test]
fn a_permissions_level_is_written_when_it_changes() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let write = take_save(feed(&mut drive, turn_ends()));
    drive.handle(Input::Saved {
        write,
        result: Ok(()),
    });
    let fx = drive
        .drive
        .set_permissions(crate::chat::Permissions::Bypass);
    assert!(names(&fx).contains(&"Save".to_string()), "{:?}", names(&fx));
}

// onehand's notes to the agent.

/// The last item, as a prompt: its text and whether it is a note.
fn last_prompt(drive: &Front) -> (String, bool) {
    use crate::chat::model::ChatItem;
    let last = drive
        .items
        .iter()
        .rev()
        .find(|item| matches!(item, ChatItem::User(_)));
    let Some(ChatItem::User(user)) = last else {
        panic!("a prompt")
    };
    (user.text.clone(), user.note)
}

/// **A note goes at once to an agent that is free**, drawn as a note.
#[test]
fn a_note_goes_at_once_to_a_free_agent() {
    let (mut drive, mut rx) = connected();
    drive.tell_agent("onehand: worker a ended turn 1.");
    assert_eq!(
        sent(&mut rx).as_deref(),
        Some("onehand: worker a ended turn 1.")
    );
    assert_eq!(
        last_prompt(&drive),
        ("onehand: worker a ended turn 1.".into(), true)
    );
}

/// **Never into a turn.** Notes that come while a turn runs go together,
/// once it ends, after a person's prompt that waited.
#[test]
fn notes_wait_for_the_turn_and_go_after_a_persons_queued_prompt() {
    let (mut drive, mut rx) = connected();
    drive.prompt("lead's own work", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    drive.tell_agent("onehand: one");
    drive.tell_agent("onehand: two");
    drive.prompt("the person's next", &[], Origin::Person, Code::Here);
    assert!(sent(&mut rx).is_none(), "nothing goes into the turn");

    feed(&mut drive, turn_ends());
    assert_eq!(sent(&mut rx).as_deref(), Some("the person's next"));
    assert!(sent(&mut rx).is_none(), "the notes wait for that turn too");

    feed(&mut drive, turn_ends());
    assert_eq!(sent(&mut rx).as_deref(), Some("onehand: one\nonehand: two"));
    assert!(last_prompt(&drive).1);
}

/// A note is no one's prompt: it does not count as one sent, so a lead
/// that is itself a worker never reads as taken over by the person.
#[test]
fn a_note_is_not_counted_as_a_prompt_sent() {
    let (mut drive, mut rx) = connected();
    let before = drive.prompts_sent;
    drive.tell_agent("onehand: worker a ended turn 1.");
    assert!(sent(&mut rx).is_some());
    assert_eq!(drive.prompts_sent, before);
}

/// A note kept while the link is down is not lost: it goes once the agent
/// is up, and a restart carries what was kept to the session after it.
#[test]
fn a_note_kept_while_down_goes_once_up_and_a_restart_carries_it() {
    let (mut drive, mut rx) = connected();
    drive.prompt("work", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    drive.tell_agent("onehand: worker a lost its agent.");
    assert_eq!(drive.notes_kept(), ["onehand: worker a lost its agent."]);

    let (mut next, mut rx) = connected();
    next.carry_notes(drive.notes_kept().to_vec());
    next.tell_agent("onehand: worker b ended turn 2.");
    assert_eq!(
        sent(&mut rx).as_deref(),
        Some("onehand: worker a lost its agent.\nonehand: worker b ended turn 2.")
    );
    assert!(next.notes_kept().is_empty());
}

/// **A person's prompt queued goes before the notes**, and the notes wait
/// while it does.
#[test]
fn notes_wait_while_a_persons_prompt_is_queued() {
    let (mut drive, mut rx) = connected();
    drive.prompt("one", &[], Origin::Person, Code::Here);
    sent(&mut rx);
    drive.prompt("two", &[], Origin::Person, Code::Here);
    drive.tell_agent("onehand: note");
    assert_eq!(drive.notes_kept().len(), 1);
    feed(&mut drive, turn_ends());
    assert_eq!(sent(&mut rx).as_deref(), Some("two"));
    assert_eq!(drive.notes_kept().len(), 1, "kept behind the person's");
}

/// A note's turn that failed is not offered again as the person's prompt.
#[test]
fn a_failed_notes_turn_offers_no_resend() {
    let (mut drive, mut rx) = connected();
    drive.tell_agent("onehand: worker a ended turn 1.");
    sent(&mut rx);
    feed(
        &mut drive,
        AcpEvent::Error {
            text: "overloaded".into(),
            detail: None,
        },
    );
    feed(&mut drive, turn_ends());
    assert!(drive.failed());
    assert_eq!(drive.resend_text(), None);
}

/// **A lead's answer sets the choices it names**: what the person ticked
/// and did not send goes, and naming a choice twice keeps it.
#[test]
fn a_leads_answer_sets_a_multi_select_rather_than_toggling_it() {
    use crate::acp::{ElicitOutcome, ElicitValue};
    let (mut drive, mut rx) = connected();
    let two = ask(&mut drive, true);
    drive.ask_pick(two, 1, 1);
    let answers = [
        AskAnswer::Pick {
            field: 0,
            option: 0,
        },
        AskAnswer::Pick {
            field: 1,
            option: 0,
        },
        AskAnswer::Pick {
            field: 1,
            option: 0,
        },
    ];
    let fx = drive.drive.answer_question(two, &answers);
    drive.take(&fx);
    let sent = std::iter::from_fn(|| rx.try_recv().ok()).find_map(|request| match request {
        AcpRequest::ElicitationResponse {
            outcome: ElicitOutcome::Accept(values),
            ..
        } => Some(values),
        AcpRequest::ElicitationResponse { .. }
        | AcpRequest::Prompt { .. }
        | AcpRequest::Cancel
        | AcpRequest::PermissionResponse { .. }
        | AcpRequest::SetMode(_)
        | AcpRequest::SetConfigOption { .. }
        | AcpRequest::StopBackground { .. } => None,
    });
    let q1 = sent
        .expect("answered")
        .into_iter()
        .find_map(|(key, value)| (key == "q1").then_some(value));
    assert!(
        matches!(q1, Some(ElicitValue::List(ref picked)) if picked == &["x"]),
        "{q1:?}"
    );
}

/// A tool's prompt, a queued turn's too, never goes to an agent looser than
/// its session's level; a person's does.
#[test]
fn a_tools_prompt_is_refused_by_a_looser_agent() {
    use crate::acp::Mode;
    use crate::chat::Permissions;
    let (mut drive, _rx) = connected();
    drive.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    let default = Mode {
        id: "default".into(),
        name: "Default".into(),
    };
    feed(
        &mut drive,
        AcpEvent::Modes {
            current: Some("default".into()),
            available: vec![default],
        },
    );
    feed(&mut drive, AcpEvent::ModeChanged("acceptEdits".into()));
    let (intake, _) = drive.prompt("go", &[], Origin::Tools, Code::Here);
    let refusal = Refusal::Looser {
        at: Permissions::AllowEdits,
        level: Permissions::Manual,
    };
    assert_eq!(
        refusal.hint(),
        "the agent is at Allow edits, not its level Manual"
    );
    assert_eq!(intake, Intake::Refused(refusal));
    let (intake, _) = drive.prompt("go", &[], Origin::Person, Code::Here);
    assert_eq!(intake, Intake::Sent);
}

/// A Claude session at Manual whose agent comes up at Bypass, with a tool's
/// first prompt held, and the asking mode sent.
fn held_on_a_looser_agent() -> (Front, Rx) {
    use crate::acp::Mode;
    let (mut drive, rx) = connected();
    drive.set_native(Some(&crate::config::Preset::ClaudeCode.info().native));
    let available = ["default", "bypassPermissions"]
        .map(|id| Mode {
            id: id.into(),
            name: id.into(),
        })
        .to_vec();
    feed(
        &mut drive,
        AcpEvent::Modes {
            current: Some("bypassPermissions".into()),
            available,
        },
    );
    let (intake, _) = drive.prompt_when_up("go", Origin::Tools);
    assert_eq!(intake, Intake::Held);
    (drive, rx)
}

/// A tool's first prompt waits for the agent to take its level: it goes once
/// it does, and the session says so where it does not.
#[test]
fn a_tools_first_prompt_waits_for_the_level() {
    let group = || crate::chat::MODE_SELECTOR.to_string();
    let (mut taken, _rx) = held_on_a_looser_agent();
    feed(
        &mut taken,
        AcpEvent::PickConfirmed {
            group: group(),
            value: "default".into(),
        },
    );
    assert_eq!(taken.prompts_sent, 1);
    let (mut refused, _rx) = held_on_a_looser_agent();
    feed(
        &mut refused,
        AcpEvent::PickRefused {
            group: group(),
            why: "no".into(),
        },
    );
    assert_eq!(refused.prompts_sent, 0);
    let said = refused.items.iter().any(|item| {
        matches!(item, crate::chat::ChatItem::Notice { text, .. }
            if text == "The first prompt was not sent: the agent is at Bypass, not its level Manual")
    });
    assert!(said, "the session says why");
}

// onehand changing the checkout.

const RENAMED: &str = "the branch is being renamed";

fn change(drive: &mut Front, what: Option<&str>) {
    let fx = drive.drive.checkout_changing(what, now());
    drive.take(&fx);
}

/// **Nobody's prompt goes while the checkout is being changed**, each told
/// why, a retry too; and the turn before it is not lost to one.
#[test]
fn a_changing_checkout_takes_no_prompt() {
    let (mut drive, mut rx) = connected();
    change(&mut drive, Some(RENAMED));
    let wait = SubmitBlock::Waiting(format!("Wait a moment: {RENAMED}"));
    for origin in [Origin::Person, Origin::Remote, Origin::Tools, Origin::Issue] {
        let (intake, _) = drive.prompt("go", &[], origin, Code::Here);
        let refused = Intake::Refused(Refusal::Blocked(wait.clone()));
        assert_eq!(intake, refused, "{origin:?}");
    }
    assert!(sent(&mut rx).is_none());
    // *Retry* and *Continue* say so before they are pressed.
    assert_eq!(drive.carrying_on_waits(), Some(wait));
    change(&mut drive, None);
    assert_eq!(drive.carrying_on_waits(), None);
}

/// **What onehand sends by itself is kept, never dropped**: a first prompt,
/// then the notes, go once the change is over.
#[test]
fn what_was_kept_goes_once_the_change_is_over() {
    let (mut drive, mut rx) = connected();
    change(&mut drive, Some(RENAMED));
    assert_eq!(
        drive.prompt_when_up("first", Origin::Person).0,
        Intake::Held
    );
    drive.tell_agent("onehand: worker a ended turn 1.");
    feed(&mut drive, chunk("hello"));
    assert!(sent(&mut rx).is_none(), "nothing goes meanwhile");
    change(&mut drive, None);
    assert_eq!(sent(&mut rx).as_deref(), Some("first"));
    assert!(sent(&mut rx).is_none(), "the note waits for that turn");
    feed(&mut drive, turn_ends());
    assert_eq!(
        sent(&mut rx).as_deref(),
        Some("onehand: worker a ended turn 1.")
    );
}

// Where the session's checkout stood as it began.

fn asks_where_it_stands(fx: &[Effect]) -> usize {
    fx.iter()
        .filter(|effect| matches!(effect, Effect::ReadStart))
        .count()
}

/// A checkout standing on a commit, as git answers it.
fn stood() -> crate::git::start::Stood {
    serde_json::from_str(r#"{"commit":"c","git_dir":"/p/.git"}"#).unwrap()
}

fn start(drive: &Front) -> crate::git::start::Start {
    use crate::git::start::Began;
    match drive.began() {
        Began::At(start) => start.clone(),
        Began::NotYet | Began::Unknown | Began::OnHost => panic!("it began here"),
    }
}

/// Asked once, ahead of the first prompt, which does not wait for it.
#[test]
fn the_first_prompt_alone_asks_where_the_checkout_stands() {
    let (mut drive, mut rx) = connected();
    assert_eq!(drive.began(), &crate::git::start::Began::NotYet);
    let (_, fx) = drive.prompt("go", &[], Origin::Person, Code::Here);
    let place = |wanted: fn(&Effect) -> bool| fx.iter().position(wanted);
    let asked = place(|effect| matches!(effect, Effect::ReadStart));
    assert!(asked.is_some());
    assert!(asked < place(|effect| matches!(effect, Effect::Request(_))));
    assert_eq!(sent(&mut rx).as_deref(), Some("go"));
    assert_eq!(start(&drive).stood, None);
    drive.drive.handle(Input::Stood(Some(stood())), now());
    let kept = start(&drive);
    assert_eq!(kept.stood, Some(stood()));

    feed(&mut drive, turn_ends());
    let (_, fx) = drive.prompt("more", &[], Origin::Person, Code::Here);
    assert_eq!(asks_where_it_stands(&fx), 0);
    assert_eq!(start(&drive), kept);
}

/// An answer the agent was faster than may be of its own commit.
#[test]
fn an_answer_after_the_agents_first_tool_is_dropped() {
    let (mut drive, _rx) = connected();
    drive.prompt("go", &[], Origin::Person, Code::Here);
    let tool = crate::acp::ToolCall {
        id: "t".into(),
        title: "git commit".into(),
        description: None,
        kind: crate::acp::ToolKind::Execute,
        status: crate::acp::ToolStatus::InProgress,
        content: Vec::new(),
    };
    feed(&mut drive, AcpEvent::ToolCall(tool));
    drive.drive.handle(Input::Stood(Some(stood())), now());
    assert_eq!(start(&drive).stood, None);
}

/// On a host the agent works in the host's copy: nothing is asked of this
/// machine's, and what is not known here is not taken for "none yet".
#[test]
fn a_session_on_a_host_began_in_no_checkout_here() {
    let (mut drive, _rx) = connected();
    drive.drive.set_answers_cards(false);
    let (_, fx) = drive.prompt("go", &[], Origin::Person, Code::Here);
    assert_eq!(asks_where_it_stands(&fx), 0);
    assert_eq!(drive.began(), &crate::git::start::Began::OnHost);
}
