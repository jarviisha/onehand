use super::*;

fn programs() -> Vec<String> {
    vec!["cargo".into(), "dotnet".into()]
}

fn words(list: &[&str]) -> Option<Vec<String>> {
    Some(list.iter().map(|w| w.to_string()).collect())
}

#[test]
fn a_routed_program_named_by_its_path_is_seen_with_its_words() {
    for (command, args) in [
        ("/usr/bin/cargo build", words(&["build"])),
        (
            "cd crates && ~/.cargo/bin/cargo test -p x",
            words(&["test", "-p", "x"]),
        ),
        ("RUSTFLAGS=-g env /usr/bin/cargo clippy", words(&["clippy"])),
        (
            "bash -lc '/usr/bin/cargo build --release'",
            words(&["build", "--release"]),
        ),
        ("make clippy CARGO=/usr/bin/cargo", None),
        ("CARGO=/usr/bin/cargo make test", None),
    ] {
        let seen = named_by_path(command, &programs());
        assert_eq!(
            seen,
            Some(Bypass {
                program: "cargo".into(),
                args
            }),
            "{command}"
        );
    }
}

#[test]
fn a_path_that_is_only_an_argument_is_not_a_bypass() {
    for command in [
        "cargo build",
        "make clippy CARGO=cargo",
        "ls -l /usr/bin/cargo",
        "cat ~/.cargo/bin/cargo",
        "git commit -m 'run /usr/bin/cargo build'",
        "cat crates/cargo.toml",
        "/usr/bin/make test",
        "ls target/cargo-x/",
    ] {
        assert_eq!(named_by_path(command, &programs()), None, "{command}");
    }
}
