//! A build asked from a command line, with no window: which project the
//! folder belongs to, what it brings back from the host named, and what the
//! process prints and exits with.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::shell::Shell;
use super::{build_blocking, AskedBy, Built, Job};
use crate::config::{HostOs, HostSpec};
use crate::git::worktree::worker::repo_of_blocking;
use crate::project::Project;
use crate::workspace::BuildHost;

/// What a build was asked of, from a folder.
#[derive(Debug)]
pub(crate) struct Asked {
    /// The working folder's top: the project's own, or a worktree of it.
    pub top: PathBuf,
    /// Where under `top` the person stands, and so where the command runs.
    pub within: PathBuf,
    pub entry: BuildHost,
    /// The system the host was declared with.
    pub os: HostOs,
    /// What a build keeps free on the host's disk, in bytes.
    pub reserve: u64,
    /// The host builds even with no `flock`, then with no limit on builds
    /// at once.
    pub unprotected: bool,
}

/// The system `host` was declared with, or why nothing builds on it: a
/// Linux host and a Windows one build, each asked in its own shell's words,
/// and a system this build does not know does not. One nobody declared is
/// taken for Linux.
fn os_of(host: &str, declared: &[HostSpec]) -> Result<HostOs, String> {
    let Some(spec) = crate::config::declared(declared, host) else {
        return Ok(HostOs::Linux);
    };
    match spec.builds() {
        true => Ok(spec.os.clone()),
        false => Err(format!(
            "{host} runs {}; nothing builds on it yet",
            spec.os_name()
        )),
    }
}

/// The entry among `builds`, a project's build hosts, for `host`, with the
/// host's system, or why `project` cannot build there: it names no such
/// host, or the host is one nothing builds on yet.
pub fn entry_for(
    project: &str,
    builds: &[BuildHost],
    host: &str,
    declared: &[HostSpec],
) -> Result<(BuildHost, HostOs), String> {
    let Some(entry) = builds.iter().find(|entry| entry.host.0 == host) else {
        let mut names: Vec<&str> = Vec::new();
        for entry in builds {
            if !names.contains(&entry.host.0.as_str()) {
                names.push(&entry.host.0);
            }
        }
        return Err(match names.is_empty() {
            true => format!("{project} builds on no host; add one on its page"),
            false => format!(
                "{project} does not build on {host}; it builds on {}",
                names.join(", ")
            ),
        });
    };
    Ok((entry.clone(), os_of(host, declared)?))
}

/// The project a folder belongs to, and where in it the folder stands.
#[derive(Debug)]
pub(crate) struct Found {
    pub project: Project,
    /// The working folder's top: the project's own, or a worktree of it.
    pub top: PathBuf,
    /// Where under `top` the folder stands.
    pub within: PathBuf,
}

/// What looking a folder's project up came to.
#[derive(Debug)]
pub(crate) enum Lookup {
    /// The folder is in no project onehand keeps, and every project file
    /// was read: nothing is routed for it.
    NotKept,
    Found(Box<Found>),
    /// Whether it is in a project could not be told, and why: a project
    /// file that could not be read may be the one.
    Unknown(String),
}

/// Look up the project `cwd` belongs to, as its own folder or a worktree of
/// it, among the projects kept under the config root `root`.
pub(crate) fn lookup_blocking(root: &Path, cwd: &Path) -> Lookup {
    let repo = match repo_of_blocking(cwd) {
        Ok(Some(repo)) => repo,
        Ok(None) => return Lookup::NotKept,
        Err(why) => return Lookup::Unknown(why),
    };
    // The checkout every worktree of the repository hangs off.
    let main = match repo.common.file_name() {
        Some(name) if name == ".git" => repo.common.parent().unwrap_or(&repo.common),
        _ => &repo.common,
    };
    let (projects, problems) =
        crate::project::file::load_all_blocking(&crate::config::projects_in(root));
    let is_here = |path: &Path| path == repo.top || path == main;
    let Some(project) = projects.iter().find(|project| {
        project.host.is_none()
            && (is_here(&project.path) || project.worktrees.iter().any(|w| is_here(&w.path)))
    }) else {
        return match problems.is_empty() {
            true => Lookup::NotKept,
            false => Lookup::Unknown(problems.join("; ")),
        };
    };
    let cwd = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let within = cwd
        .strip_prefix(&repo.top)
        .map(Path::to_path_buf)
        .unwrap_or_default();
    Lookup::Found(Box::new(Found {
        project: project.clone(),
        top: repo.top,
        within,
    }))
}

/// [`lookup_blocking`] for a person's build, which needs the project:
/// anything else is refused in words.
pub(crate) fn project_of_blocking(root: &Path, cwd: &Path) -> Result<Found, String> {
    match lookup_blocking(root, cwd) {
        Lookup::Found(found) => Ok(*found),
        Lookup::Unknown(why) => Err(why),
        Lookup::NotKept => Err(match repo_of_blocking(cwd) {
            Ok(Some(repo)) => format!("{} is not a project onehand keeps", repo.top.display()),
            _ => format!("{} is not inside a git working tree", cwd.display()),
        }),
    }
}

/// Find the project `cwd` belongs to and its entry for `host`.
pub(crate) fn asked_blocking(
    root: &Path,
    declared: &[HostSpec],
    cwd: &Path,
    host: &str,
) -> Result<Asked, String> {
    let Found {
        project,
        top,
        within,
    } = project_of_blocking(root, cwd)?;
    let (entry, os) = entry_for(&project.name, &project.builds, host, declared)?;
    let spec = crate::config::spec_for(declared, &entry.host);
    Ok(Asked {
        top,
        within,
        entry,
        os,
        reserve: spec.reserve_bytes(),
        unprotected: spec.unprotected,
    })
}

/// The command a person gave after `--`, for a host of system `os`: one
/// word is a line for that host's shell, taken as written; several are each
/// a word of their own, joined as that shell reads words.
pub(crate) fn command_line(words: &[String], os: &HostOs) -> Result<String, String> {
    let line = match words {
        [one] => one.trim().to_string(),
        many => Shell::of(os).join(many)?,
    };
    match line.is_empty() {
        true => Err("Give the command after --".into()),
        false => Ok(line),
    }
}

/// The exit code of a build that was stopped, as a shell says of one ended
/// by an interrupt.
const STOPPED: i32 = 130;

/// The whole flag, from the folder `cwd`: print the build's lines on `out`
/// as they come and what onehand has to say on `err`, and answer the
/// process's exit code: the command's own, 1 for a refusal or a step that
/// failed.
pub fn run(
    host: &str,
    words: &[String],
    cwd: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let declared = crate::config::AppConfig::load_resolved().0.hosts;
    let asked = asked_blocking(&crate::config::config_dir(), &declared, cwd, host);
    run_with(asked, words, out, err, build_blocking)
}

/// [`run`], with the project already looked for and the build given.
pub(crate) fn run_with(
    asked: Result<Asked, String>,
    words: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
    build: impl FnOnce(&Job<'_>, &mut dyn FnMut(&str)) -> Result<Built, String>,
) -> i32 {
    let mut refuse = |why: String| {
        let _ = writeln!(err, "onehand: {why}");
        1
    };
    let asked = match asked {
        Ok(asked) => asked,
        Err(why) => return refuse(why),
    };
    let command = match command_line(words, &asked.os) {
        Ok(command) => command,
        Err(why) => return refuse(why),
    };
    let job = Job {
        top: &asked.top,
        within: &asked.within,
        entry: &asked.entry,
        os: asked.os.clone(),
        command: &command,
        asked_by: AskedBy::Person,
        left_there: &[],
        reserve: asked.reserve,
        unprotected: asked.unprotected,
    };
    // An interrupt at the terminal reaches this process and its ssh alike.
    let built = build(&job, &mut |line| {
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    });
    let built = match built {
        Ok(built) => built,
        Err(why) => return refuse(why),
    };
    told(built, &mut |note| {
        let _ = writeln!(err, "onehand: {note}");
    })
}

/// What onehand says of a build that ran, each a note for `note`, and the
/// exit code it comes to: the command's own, or [`STOPPED`] for one that
/// did not finish.
pub(crate) fn told(built: Built, note: &mut dyn FnMut(&str)) -> i32 {
    if let Some(hint) = &built.hint {
        note(hint);
    }
    if !built.brought.is_empty() {
        let brought: Vec<String> = built
            .brought
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        note(&format!("brought back {}", brought.join(", ")));
    }
    if !built.left.is_empty() {
        let left: Vec<String> = built.left.iter().map(|p| p.display().to_string()).collect();
        note(&format!(
            "{} built and left on the host: this routed command names no artifacts to bring back",
            left.join(", ")
        ));
    }
    match built.exit {
        Some(code) => code,
        None => {
            note("the build did not finish");
            STOPPED
        }
    }
}
