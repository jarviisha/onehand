use super::*;

const DF: &[u8] = b"Filesystem 1024-blocks Used Available Capacity Mounted on\n\
/dev/nvme0n1p8 128000000 127000000 1009664 100% /data\n";

#[test]
fn df_says_the_room_and_the_mount() {
    assert_eq!(
        room(DF),
        Some(Room {
            free: 1009664 * 1024,
            mount: "/data".to_string()
        })
    );
    assert_eq!(room(b"df: nothing here\n"), None);
}

#[test]
fn a_disk_is_full_only_below_the_line() {
    let empty = b"Filesystem 1024-blocks Used Available Capacity Mounted on\n\
/dev/mapper/vg 204800000 204800000 0 100% /\n";
    assert_eq!(
        full("100-52", empty),
        Some("100-52's disk is full: 0 B free on /".to_string())
    );
    assert_eq!(full("100-52", DF), None);
}

#[test]
fn the_host_names_its_paths_then_their_size() {
    let asked = [PathBuf::from("target/a"), PathBuf::from("target/b")];
    let mut out: &[u8] = b"target/a\0elsewhere\0\x00525\0TAR";
    let (named, size) = fresh_named(&mut out, &asked);
    assert_eq!(named, [PathBuf::from("target/a")]);
    assert_eq!(size, 525 * 1024, "said in kilobytes");
    assert_eq!(out, b"TAR", "the tar is left to read");
}

#[test]
fn what_will_not_fit_is_refused_before_anything_is_written() {
    let here = std::env::temp_dir();
    let refused = refuse_no_room(&here, u64::MAX / 2, "100-52").unwrap_err();
    assert!(
        refused.starts_with("No room here for what 100-52 built"),
        "{refused}"
    );
    assert_eq!(refuse_no_room(&here, 1, "100-52"), Ok(()));
}

#[test]
fn settled_paths_replace_what_was_here() {
    let into = std::env::temp_dir().join(format!("onehand-bring-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    let paths = [
        PathBuf::from("app"),
        PathBuf::from("dist"),
        PathBuf::from("gone"),
    ];
    let staging = staging(&into, &paths).unwrap();
    assert_eq!(
        staging.parent(),
        Some(into.canonicalize().unwrap().as_path())
    );
    std::fs::create_dir_all(staging.join("dist")).unwrap();
    std::fs::create_dir_all(into.join("dist/old")).unwrap();
    std::fs::write(staging.join("app"), "new").unwrap();
    std::fs::write(staging.join("dist/page"), "new").unwrap();
    std::fs::write(into.join("app"), "old").unwrap();
    settle(&staging, &into, &paths).unwrap();
    assert_eq!(std::fs::read_to_string(into.join("app")).unwrap(), "new");
    assert_eq!(
        std::fs::read_to_string(into.join("dist/page")).unwrap(),
        "new"
    );
    assert!(
        !into.join("dist/old").exists(),
        "a folder is replaced whole"
    );
    assert!(!staging.exists());
    let left: Vec<_> = std::fs::read_dir(&into)
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left.len(), 2, "nothing set aside is left: {left:?}");
    let _ = std::fs::remove_dir_all(&into);
}

/// Staging sits on the disk the artifacts land on: in the folder they
/// share, as it is once links are followed.
#[test]
fn staging_follows_a_link_to_where_the_artifacts_land() {
    let root = std::env::temp_dir().join(format!("onehand-stage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (top, elsewhere) = (root.join("top"), root.join("elsewhere"));
    std::fs::create_dir_all(&top).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, top.join("target")).unwrap();
    let paths = [
        PathBuf::from("target/debug/app"),
        PathBuf::from("target/debug/app-host"),
    ];
    let staging = staging(&top, &paths).unwrap();
    assert_eq!(
        staging.parent(),
        Some(elsewhere.join("debug").canonicalize().unwrap().as_path())
    );
    // A staging folder a process that is gone left there is swept.
    let dead = staging.with_file_name(format!("{INCOMING}999999999"));
    std::fs::create_dir_all(&dead).unwrap();
    staging_again(&top, &paths);
    assert!(!dead.exists());
    let _ = std::fs::remove_dir_all(&root);
}

fn staging_again(top: &Path, paths: &[PathBuf]) {
    staging(top, paths).unwrap();
}

/// A move that fails part way says what came back and what did not.
#[test]
fn a_move_that_fails_part_way_says_what_came_back() {
    let into = std::env::temp_dir().join(format!("onehand-part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&into);
    let paths = [PathBuf::from("a"), PathBuf::from("b/c")];
    let staging = staging(&into, &paths).unwrap();
    std::fs::create_dir_all(staging.join("b")).unwrap();
    std::fs::write(staging.join("a"), "new").unwrap();
    std::fs::write(staging.join("b/c"), "new").unwrap();
    // `b` here is a file, so nothing can be put under it.
    std::fs::write(into.join("b"), "in the way").unwrap();
    let said = settle(&staging, &into, &paths).unwrap_err();
    assert!(
        said.ends_with("; a came back, the rest are as they were"),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(into.join("b")).unwrap(),
        "in the way"
    );
    let _ = std::fs::remove_dir_all(&into);
}
