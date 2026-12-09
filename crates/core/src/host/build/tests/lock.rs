//! The lock that keeps a folder to one build at a time, whatever host.

use super::super::lock_in;
use super::Scratch;
use std::path::Path;

#[test]
fn two_hosts_share_one_folder_lock() {
    let dir = Scratch::new("locks");
    let _a = lock_in(&dir.0, Path::new("/w1")).unwrap().unwrap();
    assert!(lock_in(&dir.0, Path::new("/w1")).unwrap().is_none());
    assert!(lock_in(&dir.0, Path::new("/w2")).unwrap().is_some());
}
