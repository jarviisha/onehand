//! A build takes a slot on its host and is watched while it runs: the
//! supervisor run straight (a fake `df` on PATH says how much room there is),
//! and whole builds on the host `local`, whose slots are its scratch home's.

use super::super::shell::SUPERVISE;
use super::super::AskedBy;
use super::{git, on_local, repo, routed, Scratch};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A checkout where the supervisor looks for it, `<root>/.onehand-build/laptop/proj`,
/// and its commit.
fn checkout(scratch: &Scratch) -> (PathBuf, String) {
    let laptop = scratch.0.join(".onehand-build").join("laptop");
    std::fs::create_dir_all(&laptop).unwrap();
    let r = super::repo_in(&laptop, "proj");
    let sha = git(&r, &["rev-parse", "HEAD"]);
    (r, sha)
}

/// A folder of programs: `df` answering from the file `free` (KiB), ahead
/// of the system's own.
fn fake_df(scratch: &Scratch, free_kib: u64) -> (PathBuf, std::ffi::OsString) {
    let bin = scratch.0.join("fakebin");
    std::fs::create_dir_all(&bin).unwrap();
    let free = scratch.0.join("free");
    std::fs::write(&free, free_kib.to_string()).unwrap();
    std::fs::write(
        bin.join("df"),
        format!(
            "#!/bin/sh\necho 'Filesystem 1024-blocks Used Available Capacity Mounted on'\n\
             echo \"/dev/fake 100 1 $(cat {}) 1% /\"\n",
            free.display()
        ),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(bin.join("df"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin.clone())
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    (free, path)
}

/// The supervisor run straight on `r`, keeping `reserve_kib`, with `path`.
fn supervise(
    r: &Path,
    sha: &str,
    reserve_kib: u64,
    unprotected: bool,
    command: &str,
    path: &std::ffi::OsStr,
) -> Output {
    Command::new("sh")
        .arg("-c")
        .arg(SUPERVISE)
        .arg("onehand")
        .arg(r)
        .arg(sha)
        .arg("")
        .arg("")
        .arg(reserve_kib.to_string())
        .arg(if unprotected { "1" } else { "0" })
        .arg(command)
        .env("PATH", path)
        .output()
        .expect("sh runs")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn command_exit_code_kept() {
    let s = Scratch::new("sup-exit");
    let (r, sha) = checkout(&s);
    let (_, path) = fake_df(&s, 1 << 30);
    let o = supervise(&r, &sha, 0, false, "echo hi; exit 3", &path);
    assert_eq!(o.status.code(), Some(3), "{o:?}");
    assert!(out(&o).contains("__ONEHAND_BUILD__\nhi\n"), "{}", out(&o));
}

#[test]
fn supervisor_refuses_under_reserve() {
    let s = Scratch::new("sup-reserve");
    let (r, sha) = checkout(&s);
    let (_, path) = fake_df(&s, 1000);
    let o = supervise(&r, &sha, 5000, false, "true", &path);
    assert_eq!(o.status.code(), Some(super::super::shell::UNDER_RESERVE));
    assert_eq!(String::from_utf8_lossy(&o.stderr).trim(), "1000");
    assert!(!out(&o).contains("__ONEHAND_BUILD__"), "nothing ran");
}

#[test]
fn disk_falling_stops_the_build() {
    let s = Scratch::new("sup-disk");
    let (r, sha) = checkout(&s);
    let (free, path) = fake_df(&s, 1 << 30);
    let started = Instant::now();
    // The command takes the room itself, so the disk never falls before the
    // look a run makes ahead of it, however slowly that comes; and in one
    // step, so no look reads the file half written.
    let free = free.display();
    let command = format!("echo 4096 >{free}.new && mv {free}.new {free}; sleep 120");
    let o = supervise(&r, &sha, 1 << 20, false, &command, &path);
    assert!(
        started.elapsed() < Duration::from_secs(60),
        "stopped, not waited out"
    );
    assert!(out(&o).contains("__ONEHAND_DISK__ 4096"), "{}", out(&o));
}

#[test]
fn leftovers_are_stopped_when_the_command_ends() {
    let s = Scratch::new("sup-leftover");
    let (r, sha) = checkout(&s);
    let (_, path) = fake_df(&s, 1 << 30);
    let pid_file = s.0.join("leftover.pid");
    let command = format!("sleep 30 & echo $! > {}; exit 0", pid_file.display());
    let o = supervise(&r, &sha, 0, false, &command, &path);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    let alive = Command::new("kill")
        .args(["-0", pid.trim()])
        .status()
        .unwrap()
        .success();
    assert!(
        !alive,
        "what the command left running is stopped before the slot goes"
    );
}

/// A folder holding links to the programs the supervisor needs, `flock`
/// left out.
fn path_without_flock(s: &Scratch) -> std::ffi::OsString {
    let bin = s.0.join("noflock");
    std::fs::create_dir_all(&bin).unwrap();
    for tool in [
        "sh", "df", "awk", "git", "cat", "sleep", "ps", "mkdir", "rm", "touch", "setsid", "nice",
        "tr", "true", "env", "kill", "dirname",
    ] {
        let found = Command::new("sh")
            .arg("-c")
            .arg(format!("command -v {tool}"))
            .output()
            .unwrap();
        let found = String::from_utf8_lossy(&found.stdout).trim().to_string();
        if found.starts_with('/') {
            let _ = std::os::unix::fs::symlink(found, bin.join(tool));
        }
    }
    bin.into_os_string()
}

#[test]
fn no_flock_refuses_unless_unprotected() {
    let s = Scratch::new("sup-noflock");
    let (r, sha) = checkout(&s);
    let path = path_without_flock(&s);
    let o = supervise(&r, &sha, 0, false, "true", &path);
    assert_eq!(
        o.status.code(),
        Some(super::super::shell::NO_FLOCK),
        "{o:?}"
    );
    let o = supervise(&r, &sha, 0, true, "true", &path);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
}

fn write_max(home: &Scratch, max: u32) {
    let slots = home.0.join(".onehand-build").join(".slots");
    std::fs::create_dir_all(&slots).unwrap();
    std::fs::write(slots.join("max"), max.to_string()).unwrap();
}

/// A build of a folder of its own under `work`, on `local` with `home`:
/// the exit, the notes, and how long it took.
fn timed(
    home: &Scratch,
    work: &Scratch,
    name: &str,
    command: &str,
    cancel: &AtomicBool,
) -> (Option<i32>, Vec<String>, Duration) {
    let top = repo(work, name);
    let started = Instant::now();
    let (built, notes) = routed(
        home,
        &top,
        &on_local(&[], None),
        command,
        AskedBy::Route,
        cancel,
    );
    (built.expect("built").exit, notes, started.elapsed())
}

#[test]
fn second_build_waits_for_the_slot() {
    let (home, work) = (Scratch::new("home"), Scratch::new("work"));
    let never = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let a = scope.spawn(|| timed(&home, &work, "a", "sleep 2", &never));
        std::thread::sleep(Duration::from_millis(700));
        let (exit, notes, took) = timed(&home, &work, "b", "true", &never);
        assert_eq!(exit, Some(0));
        assert!(took >= Duration::from_millis(900), "{took:?}");
        assert!(
            notes
                .iter()
                .any(|n| n == "waiting for a build slot on local"),
            "{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("waited ") && n.ends_with(" for a build slot on local")),
            "{notes:?}"
        );
        assert_eq!(a.join().unwrap().0, Some(0));
    });
}

#[test]
fn max_two_runs_two_at_once() {
    let (home, work) = (Scratch::new("home"), Scratch::new("work"));
    write_max(&home, 2);
    let never = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let _a = scope.spawn(|| timed(&home, &work, "a", "sleep 2", &never));
        std::thread::sleep(Duration::from_millis(700));
        let (exit, notes, _) = timed(&home, &work, "b", "true", &never);
        assert_eq!(exit, Some(0));
        assert!(!notes.iter().any(|n| n.contains("build slot")), "{notes:?}");
    });
}

#[test]
fn lowering_max_drains() {
    let (home, work) = (Scratch::new("home"), Scratch::new("work"));
    write_max(&home, 2);
    let never = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let a = scope.spawn(|| timed(&home, &work, "a", "sleep 2", &never));
        let b = scope.spawn(|| timed(&home, &work, "b", "sleep 2", &never));
        std::thread::sleep(Duration::from_millis(700));
        write_max(&home, 1);
        let (exit, notes, took) = timed(&home, &work, "c", "true", &never);
        assert_eq!(exit, Some(0));
        assert!(
            notes.iter().any(|n| n.contains("waiting for a build slot")),
            "{notes:?}"
        );
        assert!(took >= Duration::from_millis(900), "{took:?}");
        assert_eq!(a.join().unwrap().0, Some(0));
        assert_eq!(b.join().unwrap().0, Some(0));
    });
}

#[test]
fn stop_while_waiting_frees_nothing() {
    let (home, work) = (Scratch::new("home"), Scratch::new("work"));
    let (never, stop_b) = (AtomicBool::new(false), AtomicBool::new(false));
    std::thread::scope(|scope| {
        let a = scope.spawn(|| timed(&home, &work, "a", "sleep 2", &never));
        std::thread::sleep(Duration::from_millis(500));
        let b = scope.spawn(|| timed(&home, &work, "b", "true", &stop_b));
        std::thread::sleep(Duration::from_millis(500));
        stop_b.store(true, Ordering::Relaxed);
        assert_eq!(b.join().unwrap().0, None);
        assert_eq!(a.join().unwrap().0, Some(0));
        let (exit, notes, _) = timed(&home, &work, "c", "true", &never);
        assert_eq!(exit, Some(0));
        assert!(!notes.iter().any(|n| n.contains("build slot")), "{notes:?}");
    });
}

#[test]
fn set_max_writes_the_file() {
    let home = Scratch::new("home");
    let local = crate::workspace::HostName("local".into());
    super::super::slots::set_max_in(&local, &home.0, 3).expect("set");
    let max = home.0.join(".onehand-build/.slots/max");
    assert_eq!(std::fs::read_to_string(max).unwrap().trim(), "3");
    assert_eq!(super::super::slots::max_in(&local, &home.0), Ok(3));
}

#[test]
fn set_max_refuses_zero() {
    let home = Scratch::new("home");
    let local = crate::workspace::HostName("local".into());
    let slots = super::super::slots::set_max_in;
    assert_eq!(
        slots(&local, &home.0, 0),
        Err("At least one build runs at a time".to_string())
    );
    assert!(slots(&local, &home.0, 65).is_err());
    assert!(!home.0.join(".onehand-build/.slots/max").exists());
    // Never set: one at a time.
    assert_eq!(super::super::slots::max_in(&local, &home.0), Ok(1));
}

#[test]
fn a_count_past_the_most_is_read_as_the_most() {
    let home = Scratch::new("home");
    let local = crate::workspace::HostName("local".into());
    let slots = home.0.join(".onehand-build/.slots");
    std::fs::create_dir_all(&slots).unwrap();
    std::fs::write(slots.join("max"), "100\n").unwrap();
    assert_eq!(super::super::slots::max_in(&local, &home.0), Ok(64));
}

/// `path` with a `ps` ahead of the system's that fails as BusyBox's does on
/// `-p`.
fn broken_ps(scratch: &Scratch, path: &std::ffi::OsStr) -> std::ffi::OsString {
    let bin = scratch.0.join("psbin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(
        bin.join("ps"),
        "#!/bin/sh\necho 'ps: unrecognized option: p' >&2\nexit 1\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(bin.join("ps"), std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(path))).unwrap()
}

#[test]
fn a_host_whose_ps_fails_keeps_its_build() {
    let s = Scratch::new("sup-nops");
    let (r, sha) = checkout(&s);
    let (_, path) = fake_df(&s, 1 << 30);
    let path = broken_ps(&s, &path);
    let o = supervise(&r, &sha, 0, false, "sleep 2; echo done", &path);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    assert!(out(&o).contains("done"), "{}", out(&o));
}

#[test]
fn a_second_run_in_one_folder_waits_and_is_not_stopped_by_the_first() {
    let s = Scratch::new("sup-twice");
    let (r, sha) = checkout(&s);
    let (_, path) = fake_df(&s, 1 << 30);
    let slots = s.0.join(".onehand-build").join(".slots");
    std::fs::create_dir_all(&slots).unwrap();
    std::fs::write(slots.join("max"), "2").unwrap();
    let (a, b) = std::thread::scope(|scope| {
        let a = scope.spawn(|| supervise(&r, &sha, 0, false, "sleep 1", &path));
        std::thread::sleep(Duration::from_millis(300));
        let b = supervise(&r, &sha, 0, false, "sleep 2; echo b-done", &path);
        (a.join().unwrap(), b)
    });
    assert_eq!(a.status.code(), Some(0), "{a:?}");
    assert_eq!(b.status.code(), Some(0), "{b:?}");
    assert!(out(&b).contains("b-done"), "{}", out(&b));
}
