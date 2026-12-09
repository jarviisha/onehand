use super::*;
use crate::config::HostOs;
use crate::project::{Project, ProjectId};
use crate::workspace::{Offloaded, RoutedCommand};

fn project() -> Project {
    let mut p = Project::new(ProjectId::mint(1), None, "/p".into());
    p.builds = vec![BuildHost {
        host: HostName("100-52".into()),
        artifacts: vec![],
        into: Some("x".into()),
    }];
    p.builds_on = Some(HostName("100-52".into()));
    p.routes = vec![RoutedCommand::parse("cargo build", "target/debug/x").unwrap()];
    p
}

fn found(p: Project) -> Lookup {
    Lookup::Found(Box::new(Found {
        project: p,
        top: "/p".into(),
        within: "crates/a".into(),
    }))
}

fn ask(args: &[&str]) -> Ask {
    Ask {
        program: "cargo".into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: "/p/crates/a".into(),
    }
}

fn linux(declared: &[HostSpec]) -> Machine<'_> {
    Machine {
        declared,
        os: HostOs::Linux,
    }
}

fn mac() -> Machine<'static> {
    Machine {
        declared: &[],
        os: HostOs::Other("macos".into()),
    }
}

fn here(found: Lookup) -> bool {
    matches!(
        decide(found, true, &linux(&[]), &ask(&["build"])),
        Decision::Here { settled: false, .. }
    )
}

#[test]
fn here_without_a_project() {
    assert!(here(Lookup::NotKept));
}

fn refused(found: Lookup, machine: &Machine) -> Option<String> {
    match decide(found, true, machine, &ask(&["build"])) {
        Decision::Refused(why) => Some(why),
        _ => None,
    }
}

#[test]
fn unreadable_project_file_refuses() {
    let why = refused(
        Lookup::Unknown("bad.toml: expected `=`".into()),
        &linux(&[]),
    )
    .unwrap();
    assert!(why.contains("bad.toml"), "{why}");
    assert!(why.contains("nothing was built"), "{why}");
}

#[test]
fn here_without_a_pick() {
    let mut p = project();
    p.builds_on = None;
    assert!(here(found(p)));
}

#[test]
fn here_when_hosts_are_off() {
    // Settled: what the command starts in turn runs here too, unasked.
    let d = decide(found(project()), false, &linux(&[]), &ask(&["build"]));
    assert!(matches!(d, Decision::Here { settled: true, .. }));
}

#[test]
fn here_for_a_host_project() {
    let mut p = project();
    p.host = Some(HostName("h".into()));
    assert!(here(found(p)));
}

#[test]
fn here_for_an_offloaded_project() {
    let mut p = project();
    p.offload = Some(Offloaded {
        host: HostName("h".into()),
        mirror: "/m".into(),
        branch: None,
    });
    assert!(here(found(p)));
}

#[test]
fn pick_no_longer_a_build_host_refuses() {
    let mut p = project();
    p.builds.clear();
    let why = refused(found(p), &linux(&[])).unwrap();
    assert!(why.contains("100-52"), "{why}");
}

#[test]
fn here_when_no_route_matches() {
    let d = decide(found(project()), true, &linux(&[]), &ask(&["test"]));
    assert!(matches!(d, Decision::Here { settled: false, .. }));
}

#[test]
fn pick_naming_a_windows_host_refuses() {
    let declared = [HostSpec {
        name: HostName("100-52".into()),
        os: HostOs::Windows,
        arch: "x86_64".into(),
        reserve_gib: None,
        unprotected: false,
    }];
    let why = refused(found(project()), &linux(&declared)).unwrap();
    assert!(why.contains("100-52"), "{why}");
}

#[test]
fn here_from_a_mac() {
    let d = decide(found(project()), true, &mac(), &ask(&["build"]));
    assert!(matches!(d, Decision::Here { settled: false, .. }));
}

#[test]
fn host_for_a_matching_route() {
    let d = decide(
        found(project()),
        true,
        &linux(&[]),
        &ask(&["build", "-p", "x"]),
    );
    let Decision::Host(r) = d else { panic!("host") };
    assert_eq!(r.host.0, "100-52");
    assert_eq!(r.entry.artifacts, vec![PathBuf::from("target/debug/x")]);
    assert_eq!(r.entry.into, None);
    assert_eq!(r.command, "'cargo' 'build' '-p' 'x'");
    assert_eq!(r.within, PathBuf::from("crates/a"));
}

#[test]
fn args_keep_their_words() {
    let args = ["build", "--", "a b", "it's"];
    let Decision::Host(r) = decide(found(project()), true, &linux(&[]), &ask(&args)) else {
        panic!("host")
    };
    let mut words = vec!["cargo".to_string()];
    words.extend(args.iter().map(|a| a.to_string()));
    assert_eq!(r.command, command_line(&words, &HostOs::Linux).unwrap());
}

fn route_drive_in(n: &str, on: bool) -> RouteDrive {
    let d = std::env::temp_dir().join(format!("onehand-builds-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let mut drive = RouteDrive::load(&d);
    let _ = drive.set_hosts_on(on);
    drive
}

#[test]
fn routable_hosts_are_linux_ones_from_linux() {
    let mut p = project();
    p.builds.push(BuildHost {
        host: HostName("win".into()),
        artifacts: vec![],
        into: None,
    });
    let declared = [HostSpec {
        name: HostName("win".into()),
        os: HostOs::Windows,
        arch: "x86_64".into(),
        reserve_gib: None,
        unprotected: false,
    }];
    assert_eq!(
        routable_hosts(&p, &linux(&declared)),
        vec![HostName("100-52".into())]
    );
    assert!(routable_hosts(
        &p,
        &Machine {
            declared: &declared,
            os: HostOs::Other("macos".into())
        }
    )
    .is_empty());
    p.host = Some(HostName("h".into()));
    assert!(routable_hosts(&p, &linux(&declared)).is_empty());
}

#[test]
fn builds_says_where_the_next_routed_command_goes() {
    let host = HostName("100-52".into());
    let on = route_drive_in("on", true);
    assert_eq!(
        builds(&project(), &on, &linux(&[])),
        Builds::On(host.clone())
    );
    let mut none = project();
    none.builds_on = None;
    assert_eq!(builds(&none, &on, &linux(&[])), Builds::Here);
    // A pick it cannot route to reads as none.
    assert_eq!(builds(&project(), &on, &mac()), Builds::Here);
    let off = route_drive_in("off", false);
    assert_eq!(builds(&project(), &off, &linux(&[])), Builds::HostsOff);
    let mut down = route_drive_in("down", true);
    down.reached(&host, false);
    assert_eq!(
        builds(&project(), &down, &linux(&[])),
        Builds::NotAnswering(host.clone())
    );
    down.reached(&host, true);
    assert_eq!(builds(&project(), &down, &linux(&[])), Builds::On(host));
}

#[test]
fn a_command_named_by_its_path_would_have_gone_where_its_route_goes() {
    let host = Some(HostName("100-52".into()));
    let would =
        |found, on, args: Option<&[String]>| would_route(found, on, &linux(&[]), "cargo", args);
    let build = ["build".to_string()];
    let fmt = ["fmt".to_string()];
    assert_eq!(would(found(project()), true, Some(&build)), host);
    assert_eq!(would(found(project()), true, None), host);
    assert_eq!(would(found(project()), true, Some(&fmt)), None);
    assert_eq!(would(found(project()), false, Some(&build)), None);
    assert_eq!(would(Lookup::NotKept, true, Some(&build)), None);
    assert_eq!(would(Lookup::Unknown("x".into()), true, Some(&build)), None);
    let mut unpicked = project();
    unpicked.builds_on = None;
    assert_eq!(would(found(unpicked), true, None), None);
}

#[test]
fn unmatched_command_runs_here_whatever_the_pick() {
    let mut p = project();
    p.builds.clear();
    let d = decide(found(p), true, &linux(&[]), &ask(&["fmt"]));
    assert!(matches!(d, Decision::Here { settled: false, .. }));
}

#[test]
fn builds_says_an_unroutable_pick_is_refused() {
    let on = route_drive_in("refused", true);
    let mut p = project();
    p.builds.clear();
    assert_eq!(
        builds(&p, &on, &linux(&[])),
        Builds::Unroutable(HostName("100-52".into()))
    );
}

#[test]
fn a_routed_command_run_here_holds_its_folder() {
    let lock = |d: Decision| match d {
        Decision::Here { lock, .. } => lock,
        other => panic!("{other:?}"),
    };
    let mut unpicked = project();
    unpicked.builds_on = None;
    let p = PathBuf::from("/p");
    let build = ask(&["build"]);
    assert_eq!(
        lock(decide(found(unpicked), true, &linux(&[]), &build)),
        Some(p.clone())
    );
    assert_eq!(
        lock(decide(found(project()), false, &linux(&[]), &build)),
        Some(p)
    );
    assert_eq!(
        lock(decide(found(project()), true, &linux(&[]), &ask(&["fmt"]))),
        None
    );
    assert_eq!(
        lock(decide(Lookup::NotKept, true, &linux(&[]), &build)),
        None
    );
}
