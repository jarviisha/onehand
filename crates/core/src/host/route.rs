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

use std::path::PathBuf;

use super::build::cli::{command_line, Found, Lookup};
use crate::config::{HostOs, HostSpec};
use crate::project::Project;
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
    };
    if !hosts_on {
        return here(true, route.is_some());
    }
    let Some(route) = route else {
        return here(false, false);
    };
    let host = match picked(&project, machine) {
        Pick::Here => return here(false, true),
        Pick::Refused(why) => return Decision::Refused(why),
        Pick::Host(host) => host,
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
    let project = found.project;
    let Pick::Host(host) = picked(&project, machine) else {
        return None;
    };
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

/// Where the project's pick sends its routed commands.
enum Pick {
    /// Nothing picked: this machine.
    Here,
    Host(HostName),
    /// A pick that cannot be routed to, in words.
    Refused(String),
}

/// The project's pick, refused when it names a host its routed commands
/// cannot reach. A project that routes nothing has no pick to refuse.
fn picked(project: &Project, machine: &Machine) -> Pick {
    let Some(on) = project.builds_on.clone() else {
        return Pick::Here;
    };
    if routes_nothing(project, machine) {
        return Pick::Here;
    }
    match routable_hosts(project, machine).contains(&on) {
        true => Pick::Host(on),
        false => Pick::Refused(format!(
            "{} builds on {on}, which its routed commands cannot reach (not one of its Linux build hosts); \
             nothing was built. Ask the person to pick another host",
            project.name
        )),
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
}

/// Where `project`'s next routed command goes, as the switch and the picked
/// host's standing stand now.
pub fn builds(project: &Project, drive: &RouteDrive, machine: &Machine) -> Builds {
    let host = match picked(project, machine) {
        Pick::Here => return Builds::Here,
        Pick::Refused(_) => {
            return Builds::Unroutable(project.builds_on.clone().expect("a refused pick names one"))
        }
        Pick::Host(host) => host,
    };
    if !drive.hosts_on() {
        return Builds::HostsOff;
    }
    match drive.standing(&host) {
        Some(Standing::NotAnswering) => Builds::NotAnswering(host),
        Some(Standing::Reached) | None => Builds::On(host),
    }
}

#[cfg(test)]
mod tests;
