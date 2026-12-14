//! Whether an agent's command goes to its project's build host: a pure
//! decision over the project found for the folder and what the machine is.
//!
//! **Run here only when nothing is routed; refused when a route cannot be
//! settled.** In order: a folder in no project onehand keeps (its own folder
//! or a worktree, found as `--build` finds one, every project file read)
//! runs here; one whose project could not be told, a project file unread, is
//! refused. Builds on hosts off settles the command here. A project whose
//! sessions run on a host or offloaded, a machine that is not Linux, and a
//! command matching none of the project's routed commands run here, as does
//! a project with no pick (this machine). A pick that is not one of its
//! routable hosts is refused, never run here. Only then is the host asked
//! whether it answers at all, before any snapshot; one that does not is
//! refused too, and not asked again for a short while.
//!
//! **Only from Linux to Linux:** another system compiles other `cfg` code, so
//! its errors and tests would not be this machine's. A host nobody declared
//! is taken for Linux.

pub mod bypass;
pub mod call;
pub mod drive;
pub mod shim;

use std::path::{Path, PathBuf};

use super::build::cli::{command_line, Found, Lookup};
use crate::config::{HostOs, HostSpec};
use crate::project::{BuildPin, Project, ProjectId};
use crate::workspace::{BuildHost, HostName};
use drive::{RouteDrive, Standing};

/// A command an agent asked to run, and the folder it asked from.
#[derive(Debug)]
pub struct Ask {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
}

/// Where the command runs.
#[derive(Debug)]
pub(crate) enum Decision {
    /// On this machine, as the agent asked; `settled` when what it starts
    /// in turn runs here too without asking, as with builds on hosts off.
    Here {
        settled: bool,
        /// The folder whose build lock the run holds until it ends: a
        /// routed command run here, so it never writes under a build of the
        /// same folder still bringing artifacts back.
        lock: Option<PathBuf>,
        /// The project a routed program's command ran here in only because
        /// none of its routes matches, while its folder builds on a host.
        unrouted: Option<ProjectId>,
    },
    Host(Routed),
    /// Not run anywhere, and why, in words for the agent to stop on: the
    /// command is routed, or may be, but cannot reach its host.
    Refused(String),
}

/// A command handed to the build host.
#[derive(Debug)]
pub(crate) struct Routed {
    pub host: HostName,
    pub top: PathBuf,
    pub within: PathBuf,
    /// The project's entry for the host, with this route's artifacts.
    pub entry: BuildHost,
    /// The whole line, for the host's POSIX shell.
    pub command: String,
    /// What the host's own entry brings back, for a route that names
    /// nothing: said when the run writes it, as left on the host.
    pub left_there: Vec<PathBuf>,
}

/// The machine a command is asked from: its system, and the hosts it
/// declared.
#[derive(Debug)]
pub struct Machine<'a> {
    pub declared: &'a [HostSpec],
    pub os: HostOs,
}

impl<'a> Machine<'a> {
    /// The machine onehand runs on, with the hosts it declared.
    pub fn this(declared: &'a [HostSpec]) -> Self {
        Self {
            declared,
            os: crate::config::this_machine_os(),
        }
    }
}

/// Where `ask` runs, given the project looked up for its folder. Only a
/// folder in no project, a command no route matches, a project that routes
/// nothing and builds on hosts switched off run here; a route that cannot
/// be settled is refused, never run here.
pub(crate) fn decide(found: Lookup, hosts_on: bool, machine: &Machine, ask: &Ask) -> Decision {
    let Found {
        project,
        top,
        within,
    } = match found {
        Lookup::NotKept => {
            return Decision::Here {
                settled: false,
                lock: None,
                unrouted: None,
            }
        }
        Lookup::Unknown(why) => return Decision::Refused(unknown(&why)),
        Lookup::Found(found) => *found,
    };
    let route = match routes_nothing(&project, machine) {
        true => None,
        false => project
            .routes
            .iter()
            .find(|route| route.matches(&ask.program, &ask.args)),
    };
    let here = |settled: bool, routed: bool| Decision::Here {
        settled,
        lock: routed.then(|| top.clone()),
        unrouted: None,
    };
    if !hosts_on {
        return here(true, route.is_some());
    }
    let Some(route) = route else {
        let slipped = drive::build_word(&ask.program, &ask.args).is_some()
            && matches!(destination(&project, Some(&top), machine), Dest::Host(_));
        return Decision::Here {
            settled: false,
            lock: None,
            unrouted: slipped.then(|| project.id.clone()),
        };
    };
    let host = match destination(&project, Some(&top), machine) {
        Dest::Here => return here(false, true),
        Dest::Removed(_, why) | Dest::Refused(_, why) => return Decision::Refused(why),
        Dest::Host(host) => host,
    };
    let words: Vec<String> = std::iter::once(ask.program.clone())
        .chain(ask.args.iter().cloned())
        .collect();
    let command = match command_line(&words, &HostOs::Linux) {
        Ok(command) => command,
        Err(why) => return Decision::Refused(format!("{why}; nothing was built")),
    };
    let left_there = match route.artifacts.is_empty() {
        true => project
            .builds
            .iter()
            .find(|entry| entry.host == host)
            .map(|entry| entry.artifacts.clone())
            .unwrap_or_default(),
        false => Vec::new(),
    };
    Decision::Host(Routed {
        left_there,
        entry: BuildHost {
            host: host.clone(),
            artifacts: route.artifacts.clone(),
            into: None,
        },
        host,
        top,
        within,
        command,
    })
}

/// The words for a folder whose project could not be told.
fn unknown(why: &str) -> String {
    format!("onehand could not tell where this builds: {why}; nothing was built")
}

/// The build host a command of `program` would go to from the project found,
/// were it named plainly: with `args`, that command; without them (a program
/// named through a variable, its words unknown), any the project routes of
/// `program`. `None` where it would run here anyway.
pub(crate) fn would_route(
    found: Lookup,
    hosts_on: bool,
    machine: &Machine,
    program: &str,
    args: Option<&[String]>,
) -> Option<HostName> {
    let Lookup::Found(found) = found else {
        return None;
    };
    let Dest::Host(host) = destination(&found.project, Some(&found.top), machine) else {
        return None;
    };
    let project = found.project;
    if !hosts_on {
        return None;
    }
    project
        .routes
        .iter()
        .any(|route| match args {
            Some(args) => route.matches(program, args),
            None => route.program() == program,
        })
        .then_some(host)
}

/// The build hosts of `project` a command of it can be routed to: a Linux
/// host (one nobody declared is taken for one) from a Linux machine alone,
/// and none for a project whose sessions run on a host, which builds there
/// already.
pub fn routable_hosts(project: &Project, machine: &Machine) -> Vec<HostName> {
    if project.host.is_some() || project.offload.is_some() || machine.os != HostOs::Linux {
        return Vec::new();
    }
    project
        .builds
        .iter()
        .map(|entry| entry.host.clone())
        .filter(|host| {
            crate::config::declared(machine.declared, &host.0)
                .is_none_or(|spec| spec.os == HostOs::Linux)
        })
        .collect()
}

/// Whether nothing of `project` is routed from `machine`: its sessions run
/// on a host or offloaded, which builds there already, or this machine is
/// not Linux.
fn routes_nothing(project: &Project, machine: &Machine) -> bool {
    project.host.is_some() || project.offload.is_some() || machine.os != HostOs::Linux
}

/// Where a folder's routed commands go.
pub(crate) enum Dest {
    /// Nothing picked, or the folder pinned to this machine.
    Here,
    Host(HostName),
    /// A pin or pick naming a host the project no longer builds on, and why
    /// in words.
    Removed(HostName, String),
    /// A pin or pick that cannot be routed to, the host it names, and why
    /// in words.
    Refused(HostName, String),
}

/// Where the routed commands of folder `top` of `project` go: its pin (the
/// project's own folder, or a recorded worktree), else the project's pick;
/// the pick alone with no `top`.
/// Refused when that names a host the project no longer builds on, or one
/// its routed commands cannot reach. A project that routes nothing has
/// nothing to refuse.
pub(crate) fn destination(project: &Project, top: Option<&Path>, machine: &Machine) -> Dest {
    if routes_nothing(project, machine) {
        return Dest::Here;
    }
    let (host, removed, pin) = match top.and_then(|top| project.pin_of(top)).flatten() {
        Some(BuildPin::ThisMachine) => return Dest::Here,
        Some(BuildPin::Host { host, removed }) => (host.clone(), *removed, true),
        None => match &project.builds_on {
            None => return Dest::Here,
            Some(on) => (on.clone(), project.builds_on_removed, false),
        },
    };
    let ask = match pin {
        true => "Ask the person to pick another host, or Follow project",
        false => "Ask the person to pick another host",
    };
    if removed {
        let why = match pin {
            true => format!(
                "{} is pinned to {host}, which {} no longer builds on",
                top.map(Path::display)
                    .map(|d| d.to_string())
                    .unwrap_or_default(),
                project.name
            ),
            false => format!(
                "{} no longer builds on {host}, the host its routed commands go to",
                project.name
            ),
        };
        return Dest::Removed(host, format!("{why}; nothing was built. {ask}"));
    }
    match routable_hosts(project, machine).contains(&host) {
        true => Dest::Host(host),
        false => {
            let why = format!(
                "{} builds on {host}, which its routed commands cannot reach (not one of its Linux build hosts); \
                 nothing was built. {ask}",
                match pin {
                    true => top.map(|top| top.display().to_string()).unwrap_or_default(),
                    false => project.name.clone(),
                }
            );
            Dest::Refused(host, why)
        }
    }
}

/// Where the project's next routed command goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Builds {
    /// Nothing picked: this machine.
    Here,
    On(HostName),
    /// A host picked, and builds on hosts switched off for the machine.
    HostsOff,
    /// A host picked that did not answer the last routed run.
    NotAnswering(HostName),
    /// A pick its routed commands cannot reach: they are refused.
    Unroutable(HostName),
    /// A pin or pick naming a host the project no longer builds on: refused
    /// until another is picked.
    Removed(HostName),
}

/// Where `project`'s next routed command goes, as the switch and the picked
/// host's standing stand now: the pick's.
pub fn builds(project: &Project, drive: &RouteDrive, machine: &Machine) -> Builds {
    builds_at(project, None, drive, machine)
}

/// [`builds`] for folder `top` of `project`, its pin first; the pick's with
/// no `top`.
pub fn builds_at(
    project: &Project,
    top: Option<&Path>,
    drive: &RouteDrive,
    machine: &Machine,
) -> Builds {
    let host = match destination(project, top, machine) {
        Dest::Here => return Builds::Here,
        Dest::Removed(host, _) => return Builds::Removed(host),
        Dest::Refused(host, _) => return Builds::Unroutable(host),
        Dest::Host(host) => host,
    };
    if !drive.hosts_on() {
        return Builds::HostsOff;
    }
    match drive.standing(&host) {
        Some(Standing::NotAnswering) => Builds::NotAnswering(host),
        Some(Standing::Reached) | None => Builds::On(host),
    }
}

/// Whether `project` offers a choice of where its routed commands build: a
/// build host they can reach, or a pick or pin still standing once its host
/// went, which only a new choice clears.
pub fn offers_build_choice(project: &Project, machine: &Machine) -> bool {
    if routes_nothing(project, machine) {
        return false;
    }
    !routable_hosts(project, machine).is_empty()
        || project.builds_on.is_some()
        || project.build_pin.is_some()
        || project.worktrees.iter().any(|w| w.build_pin.is_some())
}

#[cfg(test)]
mod tests;
