//! The machine's switch for builds on hosts, and what each host last did
//! when a routed run reached for it. The drive only answers; the carrier
//! writes the flag file.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use super::Ask;
use crate::project::{Project, ProjectId};
use crate::workspace::{HostName, RoutedCommand};

/// How long a host that did not answer is taken as down without asking
/// again: a burst of routed commands then falls back at once, not after
/// ssh's wait each.
const DOWN_FOR: Duration = Duration::from_secs(30);

/// How a host answered the last routed run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    Reached,
    NotAnswering,
}

/// What the carrier does for the drive.
#[derive(Debug, PartialEq, Eq)]
pub enum RouteEffect {
    WriteSwitch(bool),
}

#[derive(Debug)]
pub struct RouteDrive {
    hosts_on: bool,
    /// Each host's standing, and when it was last set.
    standing: BTreeMap<HostName, (Standing, Instant)>,
    /// Each project's last routed program's command run here only because
    /// no route of it matched, while its folder builds on a host.
    unrouted: BTreeMap<ProjectId, Unrouted>,
}

/// A routed program's command run here for want of a route: the program and
/// the word that made it a build, as a route would name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unrouted {
    pub program: String,
    pub word: String,
}

impl Unrouted {
    /// As a route names it: `cargo check`.
    pub fn words(&self) -> String {
        format!("{} {}", self.program, self.word)
    }

    /// Whether one of `routes` now takes it.
    pub fn routed_by(&self, routes: &[RoutedCommand]) -> bool {
        let args = [self.word.clone()];
        routes.iter().any(|r| r.matches(&self.program, &args))
    }
}

/// The words that build, of each program that has a shim by default: a
/// command of one with none of them (`cargo fmt`, `dotnet add`) builds
/// nothing that should have gone to a host.
const BUILD_WORDS: &[(&str, &[&str])] = &[
    (
        "cargo",
        &[
            "build", "b", "check", "c", "test", "t", "clippy", "doc", "d", "bench", "run", "r",
            "nextest", "llvm-cov", "miri",
        ],
    ),
    (
        "dotnet",
        &["build", "test", "run", "publish", "pack", "msbuild"],
    ),
];

/// The word of `args` that makes a command of `program` a build, wherever it
/// stands among options and their values; none for a program not known to
/// build, or a command that builds nothing.
pub(crate) fn build_word<'a>(program: &str, args: &'a [String]) -> Option<&'a String> {
    let (_, words) = BUILD_WORDS.iter().find(|(name, _)| *name == program)?;
    args.iter().find(|a| words.contains(&a.as_str()))
}

fn flag(dir: &Path) -> std::path::PathBuf {
    dir.join("builds").join("hosts-off")
}

/// Carries out `RouteEffect::WriteSwitch`: the flag file is there when off.
pub fn write_switch_blocking(dir: &Path, on: bool) -> std::io::Result<()> {
    let file = flag(dir);
    if on {
        match std::fs::remove_file(&file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        std::fs::create_dir_all(file.parent().expect("flag has a parent"))?;
        std::fs::write(&file, b"")
    }
}

impl RouteDrive {
    pub(crate) fn load(dir: &Path) -> Self {
        Self {
            hosts_on: !flag(dir).exists(),
            standing: BTreeMap::new(),
            unrouted: BTreeMap::new(),
        }
    }

    pub fn hosts_on(&self) -> bool {
        self.hosts_on
    }

    pub(crate) fn standing(&self, host: &HostName) -> Option<Standing> {
        self.standing.get(host).map(|(s, _)| *s)
    }

    /// Whether `host` did not answer a routed run less than [`DOWN_FOR`]
    /// before `now`.
    pub(crate) fn recently_down(&self, host: &HostName, now: Instant) -> bool {
        matches!(self.standing.get(host), Some((Standing::NotAnswering, at)) if now.duration_since(*at) < DOWN_FOR)
    }

    #[must_use]
    pub fn set_hosts_on(&mut self, on: bool) -> Vec<RouteEffect> {
        if self.hosts_on == on {
            return Vec::new();
        }
        self.hosts_on = on;
        vec![RouteEffect::WriteSwitch(on)]
    }

    /// The write of the switch to `on` failed: the file is as it was, so
    /// the switch goes back to it, unless it was turned again meanwhile.
    /// Nothing is written either way.
    #[must_use]
    pub fn write_failed(&mut self, on: bool) -> Vec<RouteEffect> {
        if self.hosts_on == on {
            self.hosts_on = !on;
        }
        Vec::new()
    }

    /// Keep `ask` as `project`'s last command run here for want of a route;
    /// one that builds nothing is not kept.
    pub(crate) fn ran_unrouted(&mut self, project: ProjectId, ask: &Ask) {
        if let Some(word) = build_word(&ask.program, &ask.args) {
            let kept = Unrouted {
                program: ask.program.clone(),
                word: word.clone(),
            };
            self.unrouted.insert(project, kept);
        }
    }

    /// `project`'s last command run here for want of a route.
    pub(crate) fn unrouted(&self, project: &ProjectId) -> Option<&Unrouted> {
        self.unrouted.get(project)
    }

    /// What the page says ran here in `project` for want of a route: its
    /// last such command, until one of its routes takes it.
    pub fn shown_unrouted(&self, project: &Project) -> Option<String> {
        (self.unrouted(&project.id))
            .filter(|u| !u.routed_by(&project.routes))
            .map(Unrouted::words)
    }

    /// Record how `host` answered; whether its standing changed.
    pub(crate) fn reached(&mut self, host: &HostName, answered: bool) -> bool {
        self.reached_at(host, answered, Instant::now())
    }

    pub(crate) fn reached_at(&mut self, host: &HostName, answered: bool, now: Instant) -> bool {
        let s = if answered {
            Standing::Reached
        } else {
            Standing::NotAnswering
        };
        let had = self.standing.insert(host.clone(), (s, now));
        had.map(|(had, _)| had) != Some(s)
    }
}

/// The process's one drive, loaded from the config directory on first use.
pub fn route_drive() -> MutexGuard<'static, RouteDrive> {
    static DRIVE: LazyLock<Mutex<RouteDrive>> =
        LazyLock::new(|| Mutex::new(RouteDrive::load(&crate::config::config_dir())));
    DRIVE.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests;
