//! The project page's *Builds* chip: where the project's routed commands
//! build, this machine or one of its build hosts, and the machine's switch
//! for builds on hosts, which the palette's command turns too.
//!
//! Its menu also pins the project folder, and each worktree's row a picker
//! of its own pins that folder: a folder pinned builds there whatever the
//! pick.
//!
//! The pick is the projects' drive's; the switch and each host's standing
//! are the route drive's, read again on every render, since a routed run
//! refreshes the windows when it ends and when a host's standing changes.

use super::ChatPane;
use crate::state::Shared;
use gpui::{AnyElement, App, BorrowAppContext as _, Context, IntoElement as _, Window};
use onehand_core::host::route::drive::{RouteEffect, route_drive, write_switch_blocking};
use onehand_core::host::route::{
    Builds, Machine, builds, builds_at, offers_build_choice, routable_hosts,
};
use onehand_core::project::{BuildPin, Project};
use onehand_core::workspace::HostName;
use onehand_ui::Overlays as _;
use std::path::{Path, PathBuf};

/// How many build hosts the menu lists before it says how many it left out,
/// as Settings lists them.
const HOSTS_SHOWN: usize = crate::settings::BUILD_HOSTS_SHOWN;

/// The chip for `project`'s head; none for a project with no build host a
/// command of it can be routed to.
pub(super) fn build_chip(project: &Project, cx: &mut Context<ChatPane>) -> Option<AnyElement> {
    let machine = Machine::this(&Shared::global(cx).settings.hosts);
    // Shown while a pick or pin stands with its host gone, too: only a new
    // choice clears it.
    if !offers_build_choice(project, &machine) {
        return None;
    }
    let hosts = routable_hosts(project, &machine);
    let (on, now, unrouted) = {
        let drive = route_drive();
        let now = builds(project, &drive, &machine);
        let unrouted = drive.shown_unrouted(project);
        (drive.hosts_on(), now, unrouted)
    };
    // The row checked is the pick itself, while the switch is off too.
    let picked =
        (project.builds_on.clone()).filter(|on| hosts.contains(on) && !project.builds_on_removed);
    let (label, warn) = head_label(&now, unrouted.as_deref());
    let size = onehand_ui::ControlSize::Short;
    let trigger = match warn {
        true => onehand_ui::warned_picker("page-builds-trigger", label, size, cx),
        false => onehand_ui::picker("page-builds-trigger", label, false, size, cx),
    };
    let id = project.id.clone();
    let more = hosts.len().saturating_sub(HOSTS_SHOWN);
    let folder = project.path.clone();
    let pins = pin_rows(project.build_pin.as_ref(), &hosts);
    let rows: Vec<(Option<HostName>, String)> = std::iter::once((None, "This machine".into()))
        .chain(hosts.into_iter().take(HOSTS_SHOWN).map(|host| {
            let label = host.to_string();
            (Some(host), label)
        }))
        .collect();
    Some(
        crate::controls::menu_below("page-builds", trigger, move |mut menu, _, _| {
            menu = menu.heading("Builds");
            for (host, label) in &rows {
                let (id, host) = (id.clone(), host.clone());
                menu = menu.item(
                    crate::controls::menu_item(label.clone())
                        .checked(host == picked)
                        .on_click(move |_, window, cx: &mut App| {
                            pick(&id, host.clone(), window, cx)
                        }),
                );
            }
            menu = menu.cut(&onehand_ui::Cut::more(more));
            menu = menu.separator().heading("Project folder");
            menu = pin_items(menu, &id, &folder, &pins, more);
            menu.separator().item(
                crate::controls::menu_item("Build on hosts")
                    .checked(on)
                    .on_click(move |_, window, cx: &mut App| set_host_builds(!on, window, cx)),
            )
        })
        .into_any_element(),
    )
}

/// A folder's pin menu: each choice, its words, and whether it stands now.
/// A pin to a removed host stands as none of them, until another is picked.
fn pin_rows(now: Option<&BuildPin>, hosts: &[HostName]) -> Vec<(Option<BuildPin>, String, bool)> {
    let choices = [
        (None, "Follow project".to_string()),
        (Some(BuildPin::ThisMachine), "This machine".to_string()),
    ];
    choices
        .into_iter()
        .chain(hosts.iter().take(HOSTS_SHOWN).map(|host| {
            let pin = BuildPin::Host {
                host: host.clone(),
                removed: false,
            };
            (Some(pin), host.to_string())
        }))
        .map(|(pin, label)| {
            let checked = pin.as_ref() == now;
            (pin, label, checked)
        })
        .collect()
}

/// `rows` into `menu`, each pinning `folder` of project `id` as it says.
fn pin_items(
    mut menu: onehand_ui::Menu,
    id: &onehand_core::project::ProjectId,
    folder: &Path,
    rows: &[(Option<BuildPin>, String, bool)],
    more: usize,
) -> onehand_ui::Menu {
    for (pin, label, checked) in rows {
        let (id, folder, pin) = (id.clone(), folder.to_path_buf(), pin.clone());
        menu = menu.item(
            crate::controls::menu_item(label.clone())
                .checked(*checked)
                .on_click(move |_, window, cx: &mut App| {
                    pin_folder(&id, &folder, pin.clone(), window, cx)
                }),
        );
    }
    menu.cut(&onehand_ui::Cut::more(more))
}

/// The picker on a worktree's row: where `folder` of `project` builds. None
/// for a project with no build host a command of it can be routed to.
pub(crate) fn pin_picker(
    project: &Project,
    folder: &Path,
    idx: usize,
    cx: &App,
) -> Option<AnyElement> {
    let machine = Machine::this(&Shared::global(cx).settings.hosts);
    if !offers_build_choice(project, &machine) {
        return None;
    }
    let hosts = routable_hosts(project, &machine);
    let now = project.pin_of(folder).flatten();
    let goes = builds_at(project, Some(folder), &route_drive(), &machine);
    let (label, warn) = pin_label(now, &goes);
    let size = onehand_ui::ControlSize::Short;
    let trigger = match warn {
        true => onehand_ui::warned_picker(("worktree-pin-trigger", idx), label.clone(), size, cx),
        false => onehand_ui::picker(
            ("worktree-pin-trigger", idx),
            label.clone(),
            now.is_some(),
            size,
            cx,
        ),
    }
    // Said whole where a narrow row cuts it.
    .tooltip(label);
    let more = hosts.len().saturating_sub(HOSTS_SHOWN);
    let rows = pin_rows(now, &hosts);
    let (id, folder): (_, PathBuf) = (project.id.clone(), folder.to_path_buf());
    Some(
        crate::controls::menu_below(("worktree-pin", idx), trigger, move |mut menu, _, _| {
            menu = menu.heading("Builds");
            pin_items(menu, &id, &folder, &rows, more)
        })
        .into_any_element(),
    )
}

/// What a folder's picker reads, and whether in the warning ink: *Follow
/// project* with no `pin`, else where it now `goes`, as the chip words it.
fn pin_label(pin: Option<&BuildPin>, goes: &Builds) -> (String, bool) {
    match pin {
        None => ("Builds: Follow project".to_string(), false),
        Some(_) => chip_label(goes),
    }
}

/// Pin `folder` of project `id`; a refusal said in a toast.
fn pin_folder(
    id: &onehand_core::project::ProjectId,
    folder: &Path,
    pin: Option<BuildPin>,
    window: &mut Window,
    cx: &mut App,
) {
    let pinned =
        cx.update_global::<Shared, _>(|shared, _| shared.projects.pin_folder(id, folder, pin));
    match pinned {
        Ok(fx) => crate::projects::carry(fx, cx),
        Err(why) => window.toast(
            crate::toast::failed("Choosing where the worktree builds", why),
            cx,
        ),
    }
    cx.refresh_windows();
}

/// What the chip at the page's head reads, and whether in the warning ink:
/// as [`chip_label`], or, while the pick is a host that answers, the last
/// command that ran here for want of a route (`unrouted`).
fn head_label(now: &Builds, unrouted: Option<&str>) -> (String, bool) {
    match (now, unrouted) {
        (Builds::On(host), Some(words)) => (format!("Builds: {host} ({words} ran here)"), true),
        _ => chip_label(now),
    }
}

/// What the chip reads, and whether in the warning ink.
fn chip_label(now: &Builds) -> (String, bool) {
    match now {
        Builds::Here => ("Builds: This machine".to_string(), false),
        Builds::On(host) => (format!("Builds: {host}"), false),
        Builds::HostsOff => ("Builds: This machine (hosts off)".to_string(), false),
        Builds::NotAnswering(host) => (format!("Builds: {host} (not answering)"), true),
        Builds::Unroutable(host) => (format!("Builds: {host} (cannot reach)"), true),
        Builds::Removed(host) => (format!("Builds: {host} (removed)"), true),
    }
}

/// Make `host` where project `id` builds, or this machine; a refusal said in
/// a toast.
fn pick(
    id: &onehand_core::project::ProjectId,
    host: Option<HostName>,
    window: &mut Window,
    cx: &mut App,
) {
    let picked =
        cx.update_global::<Shared, _>(|shared, _| shared.projects.pick_build_host(id, host));
    match picked {
        Ok(fx) => crate::projects::carry(fx, cx),
        Err(why) => window.toast(
            crate::toast::failed("Choosing where the project builds", why),
            cx,
        ),
    }
    cx.refresh_windows();
}

/// Turn builds on hosts on or off for the whole machine: shown at once, the
/// flag file written off the UI thread, and a write that fails puts the
/// switch back and says why.
fn set_host_builds(on: bool, window: &mut Window, cx: &mut App) {
    let fx = route_drive().set_hosts_on(on);
    carry(fx, window, cx);
}

/// Carry what the route drive answered.
fn carry(fx: Vec<RouteEffect>, window: &mut Window, cx: &mut App) {
    cx.refresh_windows();
    for effect in fx {
        match effect {
            RouteEffect::WriteSwitch(on) => {
                let dir = onehand_core::config::config_dir();
                let written = cx
                    .background_executor()
                    .spawn(async move { write_switch_blocking(&dir, on) });
                window
                    .spawn(cx, async move |cx| {
                        let Err(why) = written.await else {
                            return;
                        };
                        let _ = cx.update(|window, cx| {
                            let fx = route_drive().write_failed(on);
                            carry(fx, window, cx);
                            window.toast(
                                onehand_ui::toast::failed("Changing builds on hosts", why),
                                cx,
                            );
                        });
                    })
                    .detach();
            }
        }
    }
}

/// The palette's command: the switch the other way.
pub(crate) fn toggle_host_builds(window: &mut Window, cx: &mut App) {
    let on = route_drive().hosts_on();
    set_host_builds(!on, window, cx);
}

#[cfg(test)]
mod tests;
