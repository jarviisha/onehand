//! A build keeps its host's disk reserve: checked before anything is sent.

use super::super::bring::under_reserve;
use super::super::{build_in, AskedBy, Job};
use super::{on_local, repo, Scratch};
use std::path::Path;
use std::sync::atomic::AtomicBool;

const DF_HEAD: &str = "Filesystem 1024-blocks Used Available Capacity Mounted on\n";

fn df(free_kib: u64) -> Vec<u8> {
    format!("{DF_HEAD}/dev/x 100 90 {free_kib} 94% /\n").into_bytes()
}

#[test]
fn under_reserve_refuses() {
    assert_eq!(
        under_reserve("h", &df(6 << 20), 10 << 30).as_deref(),
        Some("h has 6.0 GB free, under the 10 GB it keeps free; nothing was built")
    );
}

#[test]
fn unreadable_df_refuses() {
    let why = under_reserve("h", b"", 1).expect("refused");
    assert_eq!(why, "h did not say how much room it has; nothing was built");
}

#[test]
fn enough_room_passes() {
    assert_eq!(under_reserve("h", &df(20 << 20), 10 << 30), None);
}

#[test]
fn a_windows_answer_in_bytes_is_read() {
    assert_eq!(under_reserve("w", b"21474836480\r\n", 10 << 30), None);
    assert!(under_reserve("w", b"1073741824\r\n", 10 << 30).is_some());
}

#[test]
fn a_host_under_its_reserve_gets_nothing() {
    let (home, scratch) = (Scratch::new("home"), Scratch::new("work"));
    let top = repo(&scratch, "proj");
    let host = on_local(&[], None);
    let job = Job {
        top: &top,
        within: Path::new(""),
        entry: &host,
        os: crate::config::HostOs::Linux,
        command: "true",
        asked_by: AskedBy::Person,
        left_there: &[],
        reserve: u64::MAX / 2,
        unprotected: false,
    };
    let built = build_in(
        &job,
        &home.0,
        "laptop",
        &mut |_| {},
        &mut |_| {},
        &AtomicBool::new(false),
    );
    let why = built.expect_err("refused");
    assert!(why.contains("it keeps free; nothing was built"), "{why}");
    assert!(
        !home.0.join(".onehand-build/laptop").exists(),
        "nothing was sent"
    );
}
