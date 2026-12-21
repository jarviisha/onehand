use super::*;
use crate::host::wire::HostSession;
use crate::workspace::{HostName, Offloaded, ProjectRoot, Workspace};
use std::path::PathBuf;

fn agent(name: &str) -> AgentSpec {
    AgentSpec {
        name: name.into(),
        command: "x".into(),
        ..Default::default()
    }
}

fn told(uid: u64, conversation: &str, title: &str) -> Told {
    Told {
        uid,
        conversation: Some(conversation.into()),
        title: Some(title.into()),
        held: false,
    }
}

/// A drive on `/a` and `/b`, `/a` selected.
fn two() -> WorkspaceDrive {
    let mut ws = Workspace::seeded("/a");
    ws.roots.push(ProjectRoot::new("/b"));
    WorkspaceDrive::new(ws)
}

/// Add session `uid` of `name` to project `root`, shown there.
fn open(drive: &mut WorkspaceDrive, root: usize, uid: u64, name: &str) {
    let (added, _) = drive.add_session_in(root, Some(agent(name)), uid);
    assert_eq!(added, Ok(uid));
}

/// The next launch on what `drive` writes, through the file's own words.
fn next_launch(drive: &WorkspaceDrive) -> WorkspaceDrive {
    let text = toml::to_string(&drive.config()).unwrap();
    let config: WorkspaceConfig = toml::from_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    WorkspaceDrive::new(Workspace::from_config(
        config,
        PathBuf::from("/store"),
        &Default::default(),
    ))
}

fn reopen(drive: &mut WorkspaceDrive, agents: &[&str], open: &[&str]) -> Vec<(u64, String)> {
    let agents: Vec<AgentSpec> = agents.iter().map(|name| agent(name)).collect();
    let open = open.iter().map(|id| id.to_string()).collect();
    let mut next = 100;
    drive.reopen(&agents, open, || {
        next += 1;
        next
    })
}

fn titles(drive: &WorkspaceDrive, root: usize) -> Vec<Option<&str>> {
    let sessions = drive.roots[root].sessions.iter();
    sessions.map(|s| drive.known_title(s.uid)).collect()
}

#[test]
fn open_sessions_come_back_in_order_each_on_its_conversation() {
    let mut drive = two();
    open(&mut drive, 0, 1, "claude");
    open(&mut drive, 0, 2, "codex");
    open(&mut drive, 1, 3, "claude");
    let _ = drive.move_session(0, 1, 0);
    let _ = drive.select_project_session(0, 1);
    let said = vec![
        told(1, "c1", "One"),
        told(2, "c2", "Two"),
        told(3, "c3", ""),
    ];
    assert!(matches!(
        drive.sessions_told(said.clone()).as_slice(),
        [Effect::Arm { .. }]
    ));
    assert!(drive.sessions_told(said).is_empty(), "nothing moved since");

    let mut next = next_launch(&drive);
    let resuming = reopen(&mut next, &["claude", "codex"], &[]);
    assert_eq!(
        resuming,
        [(101, "c2".into()), (102, "c1".into()), (103, "c3".into())]
    );
    assert_eq!(titles(&next, 0), [Some("Two"), Some("One")]);
    assert_eq!(next.roots[0].sessions[0].spec.name, "codex");
    assert_eq!(next.active_uid(), Some(102), "the one on screen, again");
    assert_eq!(next.roots[1].active_session, Some(0));
    let archive = conv_dir(&conversations_dir(), "c1");
    assert_eq!(next.take_start(102), StartsOn::Resume(archive));
    assert!(
        next.sessions_told(Vec::new()).is_empty(),
        "listed again as the file has them, nothing is written"
    );
}

#[test]
fn going_to_another_project_is_written_so_a_launch_comes_back_to_it() {
    let mut drive = two();
    open(&mut drive, 1, 2, "claude");
    open(&mut drive, 0, 1, "claude");
    let _ = drive.sessions_told(vec![told(1, "c1", "One"), told(2, "c2", "Two")]);
    let _ = drive.select_project(1);
    assert!(!drive.sessions_told(Vec::new()).is_empty());
    let mut next = next_launch(&drive);
    let _ = reopen(&mut next, &["claude"], &[]);
    let shown = next.active_uid().and_then(|uid| next.known_title(uid));
    assert_eq!(shown, Some("Two"));
}

#[test]
fn a_projects_page_on_screen_comes_back_as_the_page() {
    let mut drive = two();
    open(&mut drive, 0, 1, "claude");
    let _ = drive.sessions_told(vec![told(1, "c1", "One")]);
    let _ = drive.show_project_page(0);
    let mut next = next_launch(&drive);
    let _ = reopen(&mut next, &["claude"], &[]);
    assert_eq!(next.roots[0].sessions.len(), 1);
    assert_eq!(next.active_uid(), None);
}

#[test]
fn a_session_never_asked_anything_or_held_by_a_run_or_a_lead_is_not_kept() {
    let mut drive = two();
    for uid in 1..=3 {
        open(&mut drive, 0, uid, "claude");
    }
    let said = vec![
        Told {
            title: None,
            ..told(1, "c1", "")
        },
        Told {
            held: true,
            ..told(2, "c2", "Two")
        },
    ];
    assert!(drive.sessions_told(said).is_empty());
    assert!(drive.config().projects[0].sessions.is_empty());
    // The run over, or the lead gone, it is the person's, and kept.
    assert!(!drive.sessions_told(vec![told(2, "c2", "Two")]).is_empty());
    assert_eq!(drive.config().projects[0].sessions.len(), 1);
}

#[test]
fn a_session_not_up_yet_is_kept_as_it_was_and_a_closed_one_is_not() {
    let mut drive = two();
    open(&mut drive, 0, 1, "claude");
    let _ = drive.sessions_told(vec![told(1, "c1", "One")]);
    let connecting = Told {
        conversation: None,
        title: None,
        ..told(1, "", "")
    };
    assert!(drive.sessions_told(vec![connecting]).is_empty());
    let _ = drive.drop_session(1);
    assert!(!drive.sessions_told(Vec::new()).is_empty(), "written");
    assert!(drive.config().projects[0].sessions.is_empty());
}

#[test]
fn one_whose_agent_is_gone_stays_in_the_file_and_one_open_elsewhere_does_not() {
    let mut drive = two();
    open(&mut drive, 0, 1, "gone");
    open(&mut drive, 0, 2, "claude");
    let _ = drive.sessions_told(vec![told(1, "c1", "One"), told(2, "c2", "Two")]);
    let mut next = next_launch(&drive);
    assert!(reopen(&mut next, &["claude"], &["c2"]).is_empty());
    assert!(next.roots[0].sessions.is_empty());
    assert!(!next.sessions_told(Vec::new()).is_empty());
    // Its agent set up again, it is listed again.
    let mut after = next_launch(&next);
    let resuming = reopen(&mut after, &["claude", "gone"], &[]);
    assert_eq!(resuming, [(101, "c1".into())]);
}

#[test]
fn a_host_session_is_watched_again_only_while_its_folder_is_on_a_host() {
    let mut drive = two();
    let on = Offloaded {
        host: HostName("box".into()),
        mirror: "/mirror/a".into(),
        branch: None,
    };
    drive.workspace.roots[0].offload = Some(on);
    open(&mut drive, 0, 1, "claude");
    assert!(
        drive.config().projects[0].sessions.is_empty(),
        "no host session named yet"
    );
    drive.watching(1, HostSession("9-1".into()));
    let _ = drive.sessions_told(vec![told(1, "c1", "One")]);

    let mut next = next_launch(&drive);
    assert!(reopen(&mut next, &["claude"], &[]).is_empty());
    assert_eq!(titles(&next, 0), [Some("One")]);
    assert_eq!(
        next.take_start(101),
        StartsOn::Watch(HostSession("9-1".into()))
    );

    let mut back = next_launch(&drive);
    back.workspace.roots[0].offload = None;
    let _ = reopen(&mut back, &["claude"], &[]);
    assert!(back.roots[0].sessions.is_empty());
}
