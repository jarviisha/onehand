use super::*;

fn dir(n: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("onehand-route-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn on_by_default() {
    assert!(RouteDrive::load(&dir("default")).hosts_on());
}

#[test]
fn off_when_the_flag_file_is_there() {
    let d = dir("flag");
    std::fs::create_dir_all(d.join("builds")).unwrap();
    std::fs::write(d.join("builds/hosts-off"), b"").unwrap();
    assert!(!RouteDrive::load(&d).hosts_on());
}

#[test]
fn set_hosts_on_answers_a_write_only_on_change() {
    let mut r = RouteDrive::load(&dir("set"));
    assert!(r.set_hosts_on(true).is_empty());
    assert_eq!(r.set_hosts_on(false), vec![RouteEffect::WriteSwitch(false)]);
    assert!(r.set_hosts_on(false).is_empty());
    assert!(!r.hosts_on());
}

#[test]
fn write_switch_round_trips() {
    let d = dir("trip");
    write_switch_blocking(&d, false).unwrap();
    assert!(!RouteDrive::load(&d).hosts_on());
    write_switch_blocking(&d, true).unwrap();
    assert!(!d.join("builds/hosts-off").exists());
    write_switch_blocking(&d, true).unwrap();
}

#[test]
fn standing_follows_the_last_run() {
    let mut r = RouteDrive::load(&dir("standing"));
    let h = HostName("h".into());
    assert_eq!(r.standing(&h), None);
    r.reached(&h, false);
    assert_eq!(r.standing(&h), Some(Standing::NotAnswering));
    r.reached(&h, true);
    assert_eq!(r.standing(&h), Some(Standing::Reached));
}

#[test]
fn a_host_down_is_not_asked_again_for_a_while() {
    let mut r = RouteDrive::load(&dir("down"));
    let h = HostName("h".into());
    let t = std::time::Instant::now();
    let later = |s| t + std::time::Duration::from_secs(s);
    assert!(!r.recently_down(&h, t));
    assert!(r.reached_at(&h, false, t), "a change");
    assert!(r.recently_down(&h, later(29)));
    assert!(!r.recently_down(&h, later(30)));
    assert!(!r.reached_at(&h, false, later(31)), "no change");
    assert!(r.recently_down(&h, later(40)));
    assert!(r.reached_at(&h, true, later(70)));
    assert!(!r.recently_down(&h, later(71)));
}

/// A failed write puts the switch back as the file still has it, writing
/// nothing; unless the switch was turned again meanwhile.
#[test]
fn a_failed_write_puts_the_switch_back() {
    let mut r = RouteDrive::load(&dir("failed"));
    let _ = r.set_hosts_on(false);
    assert!(r.write_failed(false).is_empty());
    assert!(r.hosts_on());
    let _ = r.set_hosts_on(false);
    let _ = r.set_hosts_on(true);
    assert!(r.write_failed(false).is_empty());
    assert!(r.hosts_on());
    let _ = r.set_hosts_on(false);
    assert!(r.write_failed(true).is_empty());
    assert!(!r.hosts_on());
}

/// **A run kept here for want of a route is the project's last such**, until
/// a route takes it.
#[test]
fn an_unrouted_run_is_kept_until_routed() {
    use crate::host::route::Ask;
    use crate::project::ProjectId;
    use crate::workspace::RoutedCommand;
    let ask = |args: &[&str]| Ask {
        program: "cargo".into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        cwd: "/p".into(),
    };
    let mut r = RouteDrive::load(&dir("unrouted"));
    let id = ProjectId::mint(1);
    assert!(r.unrouted(&id).is_none());
    r.ran_unrouted(id.clone(), &ask(&["--locked", "check", "-p", "x"]));
    let kept = r.unrouted(&id).unwrap();
    assert_eq!(kept.words(), "cargo check");
    let route = |words: &str| RoutedCommand::parse(words, "").unwrap();
    assert!(kept.routed_by(&[route("cargo build"), route("cargo check")]));
    assert!(!kept.routed_by(&[route("cargo build")]));
    r.ran_unrouted(id.clone(), &ask(&["doc"]));
    assert_eq!(r.unrouted(&id).unwrap().words(), "cargo doc");
    assert!(r.unrouted(&ProjectId::mint(2)).is_none());
}

/// **What the chip says of a project** is its last unrouted build, until one
/// of its routes takes it: a rule of core's, the page only shows it.
#[test]
fn an_unrouted_build_is_shown_until_a_route_takes_it() {
    use crate::host::route::Ask;
    use crate::project::{Project, ProjectId};
    use crate::workspace::RoutedCommand;
    let mut r = RouteDrive::load(&dir("shown"));
    let mut p = Project::new(ProjectId::mint(1), None, "/p".into());
    let check = Ask {
        program: "cargo".into(),
        args: vec!["--config".into(), "x.toml".into(), "check".into()],
        cwd: "/p".into(),
    };
    r.ran_unrouted(p.id.clone(), &check);
    assert_eq!(r.shown_unrouted(&p).as_deref(), Some("cargo check"));
    p.routes = vec![RoutedCommand::parse("cargo check", "").unwrap()];
    assert_eq!(r.shown_unrouted(&p), None);
}
