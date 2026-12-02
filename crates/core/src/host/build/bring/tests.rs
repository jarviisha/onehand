use super::*;

const DF: &[u8] = b"Filesystem 1024-blocks Used Available Capacity Mounted on\n\
/dev/nvme0n1p8 128000000 127000000 1009664 100% /data\n";

#[test]
fn df_says_the_room_and_the_mount() {
    assert_eq!(room(DF), Some((1009664 * 1024, "/data".to_string())));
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
    assert_eq!(size, 525);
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
    let incoming = incoming(&into);
    std::fs::create_dir_all(incoming.join("dist")).unwrap();
    std::fs::create_dir_all(into.join("dist/old")).unwrap();
    std::fs::write(incoming.join("app"), "new").unwrap();
    std::fs::write(incoming.join("dist/page"), "new").unwrap();
    std::fs::write(into.join("app"), "old").unwrap();
    let paths = [
        PathBuf::from("app"),
        PathBuf::from("dist"),
        PathBuf::from("gone"),
    ];
    settle(&incoming, &into, &paths).unwrap();
    assert_eq!(std::fs::read_to_string(into.join("app")).unwrap(), "new");
    assert_eq!(
        std::fs::read_to_string(into.join("dist/page")).unwrap(),
        "new"
    );
    assert!(
        !into.join("dist/old").exists(),
        "a folder is replaced whole"
    );
    assert!(!incoming.exists());
    let _ = std::fs::remove_dir_all(&into);
}
