//! A folder of a project pinned to a build host, or to this machine.

use super::super::*;
use super::{builds_on, drive, split, write_of};
use crate::project::BuildPin;
use crate::workspace::HostName;
use std::path::Path;

fn host(name: &str) -> HostName {
    HostName(name.into())
}

fn on(name: &str) -> Option<BuildPin> {
    Some(BuildPin::Host {
        host: host(name),
        removed: false,
    })
}

#[test]
fn pin_folder_writes_and_reads_back() {
    let (mut d, p) = drive();
    let _ = d.record_worktree(&p.id, split("/code/a-x"));
    let _ = d.put_build_host(&p.id, builds_on("100-52"), None).unwrap();
    let w = write_of(
        d.pin_folder(&p.id, Path::new("/code/a-x"), on("100-52"))
            .unwrap(),
    );
    assert_eq!(w.project.worktrees[0].build_pin, on("100-52"));
    let w = write_of(
        d.pin_folder(&p.id, Path::new("/code/a"), Some(BuildPin::ThisMachine))
            .unwrap(),
    );
    assert_eq!(w.project.build_pin, Some(BuildPin::ThisMachine));
    // Read back from the file as written.
    let text = toml::to_string_pretty(&w.project).unwrap();
    let read: Project = toml::from_str(&text).unwrap();
    assert_eq!(read, w.project);
    // Unchanged, nothing happens.
    assert!(d
        .pin_folder(&p.id, Path::new("/code/a"), Some(BuildPin::ThisMachine))
        .unwrap()
        .is_empty());
    // Follow project again.
    let _ = d.pin_folder(&p.id, Path::new("/code/a-x"), None).unwrap();
    assert_eq!(d.get(&p.id).unwrap().worktrees[0].build_pin, None);
}

#[test]
fn pin_refuses_unknown_host() {
    let (mut d, p) = drive();
    let _ = d.record_worktree(&p.id, split("/code/a-x"));
    assert_eq!(
        d.pin_folder(&p.id, Path::new("/code/a-x"), on("nope"))
            .err(),
        Some("a does not build on nope".to_string())
    );
    assert_eq!(
        d.pin_folder(&p.id, Path::new("/elsewhere"), Some(BuildPin::ThisMachine))
            .err(),
        Some("/elsewhere is not a folder of a".to_string())
    );
}

#[test]
fn removing_host_marks_pins_removed() {
    let (mut d, p) = drive();
    let _ = d.record_worktree(&p.id, split("/code/a-x"));
    let _ = d.put_build_host(&p.id, builds_on("100-52"), None).unwrap();
    let _ = d.pick_build_host(&p.id, Some(host("100-52"))).unwrap();
    let _ = d.pin_folder(&p.id, Path::new("/code/a-x"), on("100-52"));
    let w = write_of(d.remove_build_host(&p.id, &builds_on("100-52")));
    let removed = Some(BuildPin::Host {
        host: host("100-52"),
        removed: true,
    });
    assert_eq!(w.project.worktrees[0].build_pin, removed);
    assert_eq!(w.project.builds_on, Some(host("100-52")));
    assert!(w.project.builds_on_removed);
    // A new pick clears the mark.
    let _ = d.put_build_host(&p.id, builds_on("win"), None).unwrap();
    let _ = d.pick_build_host(&p.id, Some(host("win"))).unwrap();
    assert!(!d.get(&p.id).unwrap().builds_on_removed);
}

#[test]
fn adding_host_back_does_not_revive() {
    let (mut d, p) = drive();
    let _ = d.record_worktree(&p.id, split("/code/a-x"));
    let _ = d.put_build_host(&p.id, builds_on("100-52"), None).unwrap();
    let _ = d.pin_folder(&p.id, Path::new("/code/a-x"), on("100-52"));
    let _ = d.remove_build_host(&p.id, &builds_on("100-52"));
    let _ = d.put_build_host(&p.id, builds_on("100-52"), None).unwrap();
    assert_eq!(
        d.get(&p.id).unwrap().worktrees[0].build_pin,
        Some(BuildPin::Host {
            host: host("100-52"),
            removed: true,
        })
    );
}

#[test]
fn a_failed_write_puts_the_pin_back_and_a_worktrees_write_keeps_it() {
    let (mut d, p) = drive();
    // Each earlier write lands, so a failure puts back only its own.
    let landed = |d: &mut ProjectsDrive, fx: Vec<Effect>| {
        let w = write_of(fx);
        let _ = d.handle(Input::Written {
            id: w.id.clone(),
            pending: w.pending,
            result: Ok(()),
        });
    };
    let fx = d.record_worktree(&p.id, split("/code/a-x"));
    landed(&mut d, fx);
    let fx = d.put_build_host(&p.id, builds_on("100-52"), None).unwrap();
    landed(&mut d, fx);
    let w = write_of(
        d.pin_folder(&p.id, Path::new("/code/a-x"), on("100-52"))
            .unwrap(),
    );
    let _ = d.handle(Input::Written {
        id: p.id.clone(),
        pending: w.pending,
        result: Err("read-only".into()),
    });
    assert_eq!(d.get(&p.id).unwrap().worktrees[0].build_pin, None);
    // A worktrees write failing leaves each folder's pin as it now is.
    let fx = d
        .pin_folder(&p.id, Path::new("/code/a-x"), on("100-52"))
        .unwrap();
    landed(&mut d, fx);
    let w = write_of(d.record_worktree(&p.id, split("/code/a-y")));
    let _ = d.handle(Input::Written {
        id: p.id.clone(),
        pending: w.pending,
        result: Err("read-only".into()),
    });
    let now = d.get(&p.id).unwrap();
    assert_eq!(now.worktrees.len(), 1);
    assert_eq!(now.worktrees[0].build_pin, on("100-52"));
}

#[test]
fn old_project_file_reads_unchanged() {
    let text = "id = \"p1\"\nname = \"a\"\npath = \"/code/a\"\nbuilds_on = \"100-52\"\n\n\
                [[worktrees]]\npath = \"/code/a-x\"\nbranch = \"x\"\nmade_by = \"split\"\n";
    let read: Project = toml::from_str(text).unwrap();
    assert_eq!(read.build_pin, None);
    assert!(!read.builds_on_removed);
    assert_eq!(read.worktrees[0].build_pin, None);
    assert_eq!(toml::to_string_pretty(&read).unwrap(), text);
}
