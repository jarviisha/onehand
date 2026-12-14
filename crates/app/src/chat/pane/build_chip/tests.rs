use super::{chip_label, head_label};
use onehand_core::host::route::Builds;
use onehand_core::workspace::HostName;

#[test]
fn the_chip_words_each_place_builds_go() {
    let host = HostName("build01".into());
    assert_eq!(
        chip_label(&Builds::Here),
        ("Builds: This machine".into(), false)
    );
    assert_eq!(
        chip_label(&Builds::On(host.clone())),
        ("Builds: build01".into(), false)
    );
    assert_eq!(
        chip_label(&Builds::HostsOff),
        ("Builds: This machine (hosts off)".into(), false)
    );
    assert_eq!(
        chip_label(&Builds::NotAnswering(host.clone())),
        ("Builds: build01 (not answering)".into(), true)
    );
    assert_eq!(
        chip_label(&Builds::Unroutable(host.clone())),
        ("Builds: build01 (cannot reach)".into(), true)
    );
    assert_eq!(
        chip_label(&Builds::Removed(host)),
        ("Builds: build01 (removed)".into(), true)
    );
}

#[test]
fn a_folders_pin_is_worded_as_where_it_goes() {
    use super::pin_label;
    use onehand_core::project::BuildPin;
    let vps2 = HostName("vps2".into());
    let pin = BuildPin::Host {
        host: vps2.clone(),
        removed: false,
    };
    // Unpinned, it follows whatever the pick does.
    assert_eq!(
        pin_label(None, &Builds::HostsOff),
        ("Builds: Follow project".into(), false)
    );
    assert_eq!(
        pin_label(Some(&pin), &Builds::On(vps2.clone())),
        ("Builds: vps2".into(), false)
    );
    assert_eq!(
        pin_label(Some(&pin), &Builds::HostsOff),
        ("Builds: This machine (hosts off)".into(), false)
    );
    assert_eq!(
        pin_label(Some(&pin), &Builds::NotAnswering(vps2.clone())),
        ("Builds: vps2 (not answering)".into(), true)
    );
    assert_eq!(
        pin_label(Some(&pin), &Builds::Removed(vps2)),
        ("Builds: vps2 (removed)".into(), true)
    );
}

#[test]
fn a_pin_menu_checks_the_pin_standing_and_none_for_a_removed_host() {
    use super::{HOSTS_SHOWN, pin_rows};
    use onehand_core::project::BuildPin;
    let hosts: Vec<HostName> = (0..HOSTS_SHOWN + 2)
        .map(|n| HostName(format!("h{n}")))
        .collect();
    let checked = |now: Option<&BuildPin>| -> Vec<String> {
        pin_rows(now, &hosts)
            .into_iter()
            .filter(|(_, _, on)| *on)
            .map(|(_, label, _)| label)
            .collect()
    };
    assert_eq!(pin_rows(None, &hosts).len(), 2 + HOSTS_SHOWN);
    assert_eq!(checked(None), vec!["Follow project"]);
    assert_eq!(checked(Some(&BuildPin::ThisMachine)), vec!["This machine"]);
    let on = |removed| BuildPin::Host {
        host: HostName("h1".into()),
        removed,
    };
    assert_eq!(checked(Some(&on(false))), vec!["h1"]);
    assert!(checked(Some(&on(true))).is_empty());
}

/// **A command that ran here for want of a route shows on the chip**, in the
/// warning ink, while the pick is a host that answers; a host's own trouble
/// says itself first.
#[test]
fn the_chip_says_a_build_ran_here_unrouted() {
    let host = HostName("build01".into());
    assert_eq!(
        head_label(&Builds::On(host.clone()), Some("cargo check")),
        ("Builds: build01 (cargo check ran here)".into(), true)
    );
    assert_eq!(
        head_label(&Builds::On(host.clone()), None),
        chip_label(&Builds::On(host.clone()))
    );
    assert_eq!(
        head_label(&Builds::NotAnswering(host.clone()), Some("cargo check")),
        chip_label(&Builds::NotAnswering(host))
    );
}
