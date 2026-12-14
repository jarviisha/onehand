//! `onehand --route`, and the shims that call it: one small script per
//! routed program, in a folder put first on the agent's PATH, so the
//! agent's `cargo` reaches the running onehand, which builds it on the
//! project's build host or answers that it runs here.
//!
//! **A shim names its own instance's binary and socket**, so a `make dev`
//! build and the installed one never route through each other. The binary
//! is named as its file is, never with the ` (deleted)` Linux adds once a
//! newer build replaced it. A shim whose binary is gone runs nothing and
//! fails, saying so on stderr: it cannot tell whether its folder routes the
//! program. One that cannot reach onehand, gone or blocked by the agent's
//! sandbox, decides from the project files as onehand would: a command that
//! routes nothing runs here, one that routes is refused. The shims are written at every agent start from the project files
//! on disk, and again at every change to any project's routed commands, so an
//! agent already running reaches a new program at once; a program no longer
//! named loses its shim, and only a plain program name gets one. With no
//! routed command anywhere an agent's PATH is left alone.
//!
//! **Told to run here**, `--route` replaces itself with the real program: the
//! first executable of that name on PATH outside the shim folder, same
//! arguments, folder and environment. Found nowhere, or only as a shim
//! reached through a link, it is `command not found`, exit 127.

use std::ffi::{OsStr, OsString};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use super::call::{client_blocking, RouteEnd, Unreached};
use super::{decide, Ask, Decision, Machine};
use crate::host::build::shell::Shell;

/// Set for a command run here once its route was settled (builds on hosts
/// off, or the host or onehand out of reach), so a shim it starts in turn
/// runs here at once rather than asking again.
const ROUTED_HERE: &str = "ONEHAND_ROUTED_HERE";

/// Set, to the folder, for a routed command run here under its folder's
/// build lock, so a shim it starts in turn for the same folder runs without
/// waiting on its own parent's lock.
const FOLDER_HELD: &str = "ONEHAND_FOLDER_HELD";

/// What a shim reads of its environment.
pub(super) struct ShimEnv<'a> {
    /// Its route was settled here by a shim above it.
    pub routed_here: bool,
    pub path: Option<&'a OsStr>,
    /// The folder a shim above it holds the build lock of.
    pub held: Option<&'a OsStr>,
    /// The folder the build locks are kept in.
    pub locks: &'a Path,
}

/// The exit code a shell gives a command it could not find.
const NOT_FOUND: i32 = 127;

/// The exit code a shell gives a command it found but could not run.
const NOT_RUN: i32 = 126;

/// The folder the shims are written to.
pub(crate) fn shim_dir(config: &Path) -> PathBuf {
    config.join("route-shims")
}

/// The whole of `onehand --route <socket> <shims> <program> <args…>`: the
/// command built where onehand decides, and its exit code. Returns only when
/// the command did not run here; running here replaces this process.
///
/// `shims` is the folder the calling shim lives in, named by the shim
/// itself: the agent's environment may not lead to the config folder
/// onehand wrote it in, and the real program is looked for outside it.
pub fn route_main(socket: &Path, shims: &Path, program: &str, args: &[String]) -> i32 {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (path, held) = (std::env::var_os("PATH"), std::env::var_os(FOLDER_HELD));
    let env = ShimEnv {
        routed_here: std::env::var_os(ROUTED_HERE).is_some(),
        path: path.as_deref(),
        held: held.as_deref(),
        locks: &crate::host::build::locks_dir(),
    };
    route_in(socket, program, args, &env, shims, &|| {
        offline_decision(program, args, &cwd)
    })
}

/// Where `program` with `args` from `cwd` runs, decided as the running
/// onehand would, from the project files on disk: for when it cannot be
/// asked, so a routed command is refused rather than run here.
fn offline_decision(program: &str, args: &[String], cwd: &Path) -> Decision {
    let root = crate::config::config_dir();
    let cwd = std::path::absolute(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    let found = crate::host::build::cli::lookup_blocking(&root, &cwd);
    let declared = crate::config::AppConfig::load_resolved().0.hosts;
    let hosts_on = super::drive::RouteDrive::load(&root.join("builds")).hosts_on();
    let ask = Ask {
        program: program.to_string(),
        args: args.to_vec(),
        cwd,
    };
    decide(found, hosts_on, &Machine::this(&declared), &ask)
}

pub(super) fn route_in(
    socket: &Path,
    program: &str,
    args: &[String],
    env: &ShimEnv,
    shims: &Path,
    offline: &dyn Fn() -> Decision,
) -> i32 {
    let here = |settled: bool, lock: Option<PathBuf>| match lock {
        Some(top) => run_held(program, args, env, shims, settled, &top),
        None => run_here(program, args, env.path, shims, settled, None),
    };
    // onehand could not be asked: decided from the files, and a command
    // that would have gone to a host is refused, saying why.
    let unasked = |why: &str| match offline() {
        Decision::Here { settled, lock, .. } => here(settled, lock),
        Decision::Host(routed) => {
            eprintln!(
                "onehand: {why}, and this folder builds on {}; nothing was built. Ask the person to {}",
                routed.host,
                match why.contains("sandbox") {
                    true => "allow network in the agent's sandbox",
                    false => "restart onehand, or switch builds on hosts off",
                }
            );
            1
        }
        Decision::Refused(refused) => {
            eprintln!("onehand: {refused}");
            1
        }
    };
    if env.routed_here {
        return here(true, None);
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let (out, err) = (std::io::stdout(), std::io::stderr());
    let end = client_blocking(
        socket,
        program,
        args,
        &cwd,
        &mut out.lock(),
        &mut err.lock(),
    );
    match end {
        Ok(RouteEnd::Exit(code)) => code,
        Ok(RouteEnd::Here { settled, lock }) => here(settled, lock),
        Err(Unreached::Blocked) => unasked("the agent's sandbox blocks onehand's socket"),
        Err(Unreached::Cut(why)) => {
            eprintln!("onehand: {why}");
            1
        }
        Err(Unreached::Gone(_)) => unasked("onehand is not reachable"),
    }
}

/// Run the real `program` here under `top`'s build lock, taken unless a
/// shim above holds it already, until the program and what it waits on
/// end: its exit code, or 128 and the signal that ended it.
///
/// A shim killed outright (SIGKILL) leaves its program running unlocked.
fn run_held(
    program: &str,
    args: &[String],
    env: &ShimEnv,
    shims: &Path,
    settled: bool,
    top: &Path,
) -> i32 {
    let _held = match env.held == Some(top.as_os_str()) {
        true => None,
        false => {
            let never = std::sync::atomic::AtomicBool::new(false);
            let mut told = |told: crate::host::build::Told| {
                if let crate::host::build::Told::Note(note) = told {
                    eprintln!("onehand: {note}");
                }
            };
            match crate::host::build::hold_folder_in(env.locks, top, &never, &mut told) {
                Ok(held) => held,
                Err(why) => {
                    eprintln!("onehand: {why}; nothing was built");
                    return 1;
                }
            }
        }
    };
    run_here(program, args, env.path, shims, settled, Some(top))
}

/// Run the real `program`, marked when its route was settled here. With
/// `held`, a folder whose lock this process holds, it runs as a child waited
/// on, marked as holding it; without, it replaces this process. The code to
/// exit with.
fn run_here(
    program: &str,
    args: &[String],
    path: Option<&OsStr>,
    shims: &Path,
    settled: bool,
    held: Option<&Path>,
) -> i32 {
    use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
    let Some(real) = real_program(program, path, shims) else {
        eprintln!("onehand: {program}: command not found");
        return NOT_FOUND;
    };
    let mut command = std::process::Command::new(real);
    command.args(args);
    if settled {
        command.env(ROUTED_HERE, "1");
    }
    let Some(top) = held else {
        let why = command.exec();
        eprintln!("onehand: {program}: {why}");
        return NOT_RUN;
    };
    command.env(FOLDER_HELD, top);
    match command.status() {
        Ok(status) => status
            .code()
            .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)),
        Err(why) => {
            eprintln!("onehand: {program}: {why}");
            NOT_RUN
        }
    }
}

/// The first executable `program` on `path` outside the shim folder.
/// `None` too when what is found is a shim still, reached through a link:
/// running it would call itself for ever.
pub(crate) fn real_program(
    program: &str,
    path: Option<&OsStr>,
    shim_dir: &Path,
) -> Option<PathBuf> {
    let shims = shim_dir.canonicalize().ok();
    let found = std::env::split_paths(path?)
        .filter(|dir| shims.is_none() || dir.canonicalize().ok() != shims)
        .map(|dir| dir.join(program))
        .find(|file| {
            std::fs::metadata(file)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })?;
    let target = found.canonicalize().ok();
    let in_shims = shims.is_some() && target.as_deref().and_then(Path::parent) == shims.as_deref();
    (!in_shims).then_some(found)
}

/// One executable shim in `dir` per program, handing it to `exe --route`
/// on `socket` with `dir` itself; a shim for a program no longer named is
/// removed. Only a program a routed command may name gets one.
pub(crate) fn write_shims_blocking(
    dir: &Path,
    exe: &Path,
    socket: &Path,
    programs: &[String],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let word = |path: &Path| Shell::Posix.word(&path.to_string_lossy());
    let (exe, socket, shims) = (
        word(exe).map_err(std::io::Error::other)?,
        word(socket).map_err(std::io::Error::other)?,
        word(dir).map_err(std::io::Error::other)?,
    );
    let programs: Vec<&String> = programs
        .iter()
        .filter(|p| crate::workspace::plain_program(p))
        .collect();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Kept: a shim still named, or one on its way in.
        let kept = |p: &&String| name == **p || name.starts_with(&format!("{p}.tmp"));
        if !programs.iter().any(kept) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for program in programs {
        // With its onehand gone (its file removed), the shim cannot tell
        // whether the folder routes the program, so it runs nothing and says
        // what to do: a build that quietly ran here instead of on its build
        // host is the one nobody would look for.
        let text = format!(
            "#!/bin/sh\n\
             [ -x {exe} ] && exec {exe} --route {socket} {shims} {program} \"$@\"\n\
             printf '%s\\n' \"onehand: \"{exe}\" is gone; restart onehand. Nothing was built\" >&2\n\
             exit 1\n"
        );
        let file = dir.join(program);
        if std::fs::read_to_string(&file).is_ok_and(|had| had == text) {
            continue;
        }
        // Whole, because an agent may be running the old one. A rewrite
        // keeps the mode; only a new shim is made executable after.
        crate::config::write_atomic(&file, &text)?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// What an agent starts with when some project routes a command.
pub struct Routing {
    /// The shim folder first, then the PATH it would have had.
    pub path: OsString,
    /// Every program a shim stands for, sorted.
    pub programs: Vec<String>,
}

/// What an agent starts with: its PATH, the shim folder first, then `base`,
/// the PATH it would have had; `None` when no project routes a command, or
/// the shims could not be written. Blocking: it reads every project file.
pub fn agent_path_blocking(base: Option<&OsStr>) -> Option<Routing> {
    let config = crate::config::config_dir();
    let (projects, _) =
        crate::project::file::load_all_blocking(&crate::config::projects_in(&config));
    let mut programs: Vec<String> = projects
        .iter()
        .flat_map(|project| project.routes.iter().map(|r| r.program().to_string()))
        .collect();
    programs.sort();
    programs.dedup();
    if programs.is_empty() {
        return None;
    }
    let dir = refresh_blocking(&programs).ok()?;
    Some(Routing {
        path: agent_path(&dir, base),
        programs,
    })
}

/// What an agent is told of `programs`, the ones routed, when it starts.
/// The shims stand only on PATH, so nothing but the agent itself can keep a
/// program named by its path going through them.
pub(crate) fn agent_note(programs: &[String]) -> String {
    let names = programs
        .iter()
        .map(|p| format!("`{p}`"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "onehand routes some commands of {names} to the project's build host, through a \
         program of that name first on PATH. Run {names} by its plain name, never by a path \
         (`/usr/bin/cargo`) or a variable set to one (`make CARGO=/usr/bin/cargo`): named \
         that way it skips onehand and runs on this machine."
    )
}

/// Write the shim folder for `programs`, every one any project routes, a
/// shim for any other removed; the folder. Carries out the projects'
/// `Effect::Shims`, so an agent already running with the folder on its
/// PATH reaches a program routed since it started.
pub fn refresh_blocking(programs: &[String]) -> std::io::Result<PathBuf> {
    let config = crate::config::config_dir();
    let dir = shim_dir(&config);
    let exe = live_exe(std::env::current_exe()?);
    let socket = crate::instance::socket_path(&config);
    write_shims_blocking(&dir, &exe, &socket, programs)?;
    Ok(dir)
}

/// `exe` as its file is named: Linux names a running binary whose file was
/// replaced, as every cargo build replaces it, with ` (deleted)` after it.
fn live_exe(exe: PathBuf) -> PathBuf {
    match exe.to_str().and_then(|e| e.strip_suffix(" (deleted)")) {
        Some(live) => PathBuf::from(live),
        None => exe,
    }
}

/// `shims` first, then `base`.
fn agent_path(shims: &Path, base: Option<&OsStr>) -> OsString {
    let mut path = OsString::from(shims);
    if let Some(base) = base.filter(|b| !b.is_empty()) {
        path.push(":");
        path.push(base);
    }
    path
}

#[cfg(test)]
mod tests;
