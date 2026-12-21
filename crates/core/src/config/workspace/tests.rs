use super::*;
use crate::workspace::{HostName, Offloaded};

fn read(text: &str) -> WorkspaceConfig {
    toml::from_str(text).unwrap()
}

/// What this build writes reads back the same: a row of a project, a row of
/// no project carrying its own facts, a row on a host, and the active row.
#[test]
fn a_save_reads_back_as_written() {
    let cfg = read(
        r#"
        name = "W"
        active = "build01:/srv/b"
        [[projects]]
        id = "p-1"
        path = "/a"
        pinned = true
        [[projects]]
        path = "/c"
        check = "cargo test"
        [projects.offload]
        host = "build01"
        mirror = "/m"
        branch = "feat/x"
        [[projects]]
        path = "/srv/b"
        host = "build01"
        "#,
    );
    assert_eq!(
        cfg.projects[1],
        ProjectConfig {
            id: None,
            path: "/c".into(),
            host: None,
            pinned: false,
            check: Some("cargo test".into()),
            offload: Some(Offloaded {
                host: HostName("build01".into()),
                mirror: "/m".into(),
                branch: Some("feat/x".into()),
            }),
            builds: Vec::new(),
            sessions: Vec::new(),
        }
    );
    let text = toml::to_string_pretty(&cfg).unwrap();
    assert!(
        !text.contains("unattended"),
        "a default is left out: {text}"
    );
    assert_eq!(read(&text), cfg);
}

/// A file with only some of its keys reads with the rest at their defaults,
/// the layout the built-in one.
#[test]
fn a_sparse_file_reads() {
    let cfg = read("name = \"W\"\n");
    assert!(cfg.projects.is_empty() && cfg.active.is_none());
    assert_eq!(cfg.layout, PanelLayout::default());
    assert_eq!(read(""), WorkspaceConfig::default());
}

/// `roots` is not this build's: it reads as no projects, and is gone at the
/// next save.
#[test]
fn roots_are_not_read() {
    let cfg = read("roots = [\"/a\"]\n");
    assert!(cfg.projects.is_empty());
    assert!(!toml::to_string_pretty(&cfg).unwrap().contains("roots"));
}

#[test]
fn an_unreadable_file_says_why() {
    let dir = std::env::temp_dir().join(format!("onehand-ws-unreadable-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(WorkspaceConfig::FILE), "name = ").unwrap();
    match WorkspaceConfig::load_from(&dir) {
        WorkspaceLoad::Unreadable(why) => assert!(!why.is_empty()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_entry_writes_its_id_and_no_facts_of_its_project() {
    let id = crate::project::ProjectId::mint(3);
    let cfg = WorkspaceConfig {
        projects: vec![ProjectConfig {
            id: Some(id.clone()),
            path: "/a".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let text = toml::to_string_pretty(&cfg).unwrap();
    assert!(text.contains(&format!("id = \"{id}\"")), "{text}");
    assert!(text.contains("path = \"/a\""), "{text}");
    assert_eq!(read(&text).projects[0].id, Some(id));
}

#[test]
fn an_older_entry_still_reads_its_facts() {
    let cfg = read("name = \"w\"\n[[projects]]\npath = \"/a\"\ncheck = \"make\"\n");
    assert_eq!(cfg.projects[0].id, None);
    assert_eq!(cfg.projects[0].check.as_deref(), Some("make"));
}
