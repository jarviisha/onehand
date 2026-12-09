use super::chip_label;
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
        chip_label(&Builds::Unroutable(host)),
        ("Builds: build01 (cannot reach)".into(), true)
    );
}

#[test]
fn a_folders_pin_is_worded_and_a_removed_host_warns() {
    use super::pin_label;
    use onehand_core::project::BuildPin;
    let host = |removed| BuildPin::Host {
        host: HostName("vps2".into()),
        removed,
    };
    assert_eq!(pin_label(None), ("Builds: Follow project".into(), false));
    assert_eq!(
        pin_label(Some(&BuildPin::ThisMachine)),
        ("Builds: This machine".into(), false)
    );
    assert_eq!(
        pin_label(Some(&host(false))),
        ("Builds: vps2".into(), false)
    );
    assert_eq!(
        pin_label(Some(&host(true))),
        ("Builds: vps2 (removed)".into(), true)
    );
}
