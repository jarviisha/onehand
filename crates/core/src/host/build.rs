//! Building a folder on a host over the person's own ssh.
//!
//! **Five steps, none needing a service on the host.** The folder as it
//! stands, uncommitted work included and ignored files left out, is committed
//! aside as a snapshot that moves neither the branch nor the index; pushed to
//! a repository the host keeps for this folder; checked out there, which
//! removes what the snapshot dropped and leaves what git ignores, so a build
//! is incremental; the command run in it, each line it prints handed over as
//! it comes; and, when it exits 0, the paths the project names brought back.
//!
//! **Every word onehand writes into a shell line is quoted for the host's
//! shell** (`Shell::word`), or refused where that shell has no way to hold
//! it: a folder and an artifact reach it as one word each, and the command
//! reaches the shell that runs it as the person wrote it.
//!
//! **A stopped build ends its command on the host** before the folder's lock
//! is let go, so the next build never checks out under a command still
//! writing. On a POSIX host with `setsid` the command runs in a session of
//! its own, still in the foreground, its process group written to
//! `RUN_PID` while it runs; a stop sends that group TERM, then KILL after
//! five seconds, over a connection of its own. Without `setsid` the file holds
//! the command's own id, and only it is stopped. A stop during the checkout,
//! before the file is written, stops nothing there; a Windows host writes no
//! such file, and its command is left as ssh going leaves it.
//!
//! **A routed run brings back what it wrote:** `ROUTE_MARK` is touched just
//! before the command, and of the route's artifacts those holding something
//! newer come back, as does a file whose host copy is newer than the one
//! here (one that once failed to arrive would never be written again).
//!
//! Blocking throughout; a front end runs it off its UI.

mod bring;
pub mod cli;
pub(crate) mod shell;
pub mod slots;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::client::HostAddr;
use super::offload::branch::{git_to_host, git_url};
use super::ssh::{self, said};
use crate::config::HostOs;
use crate::git::run::{git_message, look, COPY_LIMIT, LOCAL_LIMIT};
use crate::process::output_within;
use crate::workspace::{inside_refusal, BuildHost, HostName};
use shell::Shell;

/// How long a build may run before it is stopped.
pub(crate) const BUILD_LIMIT: Duration = Duration::from_secs(2 * 60 * 60);

/// The line the host prints once the snapshot is checked out and the command
/// is about to run: what comes before it is not the command's.
pub(super) const MARK: &str = "__ONEHAND_BUILD__";

/// The file in the host's folder a routed run touches just before its
/// command, so what it wrote is what is newer.
pub(super) const ROUTE_MARK: &str = ".git/onehand-route-mark";

/// The file in the host's folder the command's process group id is kept
/// in while it runs on a POSIX host.
pub(super) const RUN_PID: &str = ".git/onehand-route-pid";

/// The ref the snapshot is pushed to on the host.
const SNAP_REF: &str = "refs/onehand/snap";

/// One build to run.
pub struct Job<'a> {
    /// The working folder's top: the project's, or one of its worktrees'.
    pub top: &'a Path,
    /// Where under `top` the command runs; empty for the top itself.
    pub within: &'a Path,
    /// The project's entry for the host it builds on.
    pub entry: &'a BuildHost,
    /// The system the host was declared with, which says whose shell the
    /// steps are spelled for.
    pub os: HostOs,
    pub command: &'a str,
    pub asked_by: AskedBy,
    /// For a routed command that names no artifacts, those its build host's
    /// entry names: said, when the run writes them, as left on the host.
    pub left_there: &'a [PathBuf],
    /// What the build keeps free on the host's disk, in bytes: under it,
    /// nothing is sent and a running command is stopped.
    pub reserve: u64,
    /// The host builds even with no `flock`, and then with no limit on
    /// builds at once; with `flock` it takes slots as any host does.
    pub unprotected: bool,
}

/// Who asked for a build, which says how it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AskedBy {
    /// A person or a tool: a build of the folder already running on the
    /// host is refused, and every artifact named comes back.
    Person,
    /// An agent's routed command: it waits for the folder's build already
    /// running on the host, and brings back only the artifacts this run
    /// wrote, none written no failure.
    Route,
}

/// What a build came to.
#[derive(Debug, PartialEq, Eq)]
pub struct Built {
    /// The command's exit code; `None` when it was stopped or ran out of time.
    pub exit: Option<i32>,
    /// What came back, as paths under the working folder's top.
    pub brought: Vec<PathBuf>,
    /// Whose `PATH` lacks the program, after a command that was not found.
    pub hint: Option<String>,
    /// What the run wrote on the host that stays there, its command naming
    /// no artifacts to bring back.
    pub left: Vec<PathBuf>,
}

/// Run `job`, handing each line the command prints to `line` as it comes,
/// until it ends or [`BUILD_LIMIT`] passes. `Err` is a step of onehand's own
/// that failed, in words naming the host; the command's own failure is `Ok`
/// with its exit code.
pub fn build_blocking(job: &Job<'_>, line: &mut dyn FnMut(&str)) -> Result<Built, String> {
    // Nothing sets it: whoever asked ends the build by ending this.
    build_cancellable(job, line, &mut |_| {}, &AtomicBool::new(false))
}

/// What a build says of its own while it runs, beside the command's lines.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Told<'a> {
    /// Words for whoever asked: that it waits its turn.
    Note(&'a str),
    /// The code is checked out and the command is about to run on the host:
    /// past here, something has run there.
    Running,
}

/// [`build_blocking`], stopped when `cancel` is set, handing `told` what
/// onehand says of its own while it runs.
pub(crate) fn build_cancellable(
    job: &Job<'_>,
    line: &mut dyn FnMut(&str),
    told: &mut dyn FnMut(Told),
    cancel: &AtomicBool,
) -> Result<Built, String> {
    let home = dirs::home_dir().ok_or("This machine has no home folder to build in")?;
    build_in(job, &home, super::client::laptop(), line, told, cancel)
}

/// Whether `host` answers ssh at all: `false` only when ssh could not
/// reach it, whatever the line it ran came to. This machine always does.
pub(crate) fn reachable_blocking(host: &HostName) -> bool {
    let addr = host.addr();
    if addr.local {
        return true;
    }
    Command::new("ssh")
        .args(super::client::SSH_OPTS)
        .args(["-o", "ConnectTimeout=5", "--"])
        .arg(&addr.ssh)
        .arg("true")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.code() != Some(255))
}

/// [`build_blocking`], with the folder the host `local` builds under, the
/// laptop's id, and a flag that stops it.
fn build_in(
    job: &Job<'_>,
    local_home: &Path,
    laptop: &str,
    line: &mut dyn FnMut(&str),
    told: &mut dyn FnMut(Told),
    cancel: &AtomicBool,
) -> Result<Built, String> {
    let host = &job.entry.host;
    // Checked here too, where every way in arrives: an entry written into
    // the workspace's file by hand has been through no form.
    let named = job.entry.artifacts.iter().chain(&job.entry.into);
    if let Some(why) = named
        .filter_map(|path| inside_refusal(&path.display().to_string()))
        .next()
    {
        return Err(why);
    }
    let _held = match job.asked_by {
        AskedBy::Route => match hold_folder_blocking(job.top, cancel, told)? {
            Some(held) => held,
            None => {
                return Ok(Built {
                    exit: None,
                    brought: Vec::new(),
                    hint: None,
                    left: Vec::new(),
                })
            }
        },
        AskedBy::Person => match lock(job.top)? {
            Some(held) => held,
            None => {
                return Err(format!(
                    "A build of {} is already running on {host}",
                    folder_name(job.top)
                ))
            }
        },
    };
    refuse_unfit(job.top)?;
    let place = Place::of(host, &job.os, &host_dir(laptop, job.top), local_home);
    place.keeps(job.reserve)?;
    let snapshot = crate::git::snapshot::pin_blocking(job.top, &[])?;

    place.receive(job.top, &snapshot)?;
    let (exit, hint) = place.run(job, &snapshot, line, told, cancel)?;
    let (brought, left) = match exit {
        Some(0) => (place.send_back(job)?, place.left_there(job)),
        Some(_) | None => (Vec::new(), Vec::new()),
    };
    Ok(Built {
        exit,
        brought,
        hint,
        left,
    })
}

/// Where a build happens: the host, how its shell is spoken to, and the
/// folder it keeps for the working folder being built.
struct Place<'a> {
    host: &'a HostName,
    addr: HostAddr,
    shell: Shell,
    /// The folder as the host's shell is told it: relative to the home ssh
    /// starts in, or whole for this machine.
    dir: String,
    /// The same folder as `git push` is told it.
    url: String,
}

impl<'a> Place<'a> {
    /// The folder `rel` on `host`, a system `os`; under `local_home` when
    /// the host is this machine, which is always asked through `sh`.
    fn of(host: &'a HostName, os: &HostOs, rel: &str, local_home: &Path) -> Self {
        let addr = host.addr();
        let (shell, dir, url) = match (addr.local, Shell::of(os)) {
            (true, _) => {
                let dir = local_home.join(rel);
                (
                    Shell::Posix,
                    dir.display().to_string(),
                    git_url(&addr, &dir),
                )
            }
            (false, Shell::Posix) => (
                Shell::Posix,
                rel.to_string(),
                git_url(&addr, Path::new(&format!("/~/{rel}"))),
            ),
            // `cmd.exe` cannot take git's own quoting of the folder, so it
            // is named as scp names one, relative to the home.
            (false, Shell::Cmd) => (Shell::Cmd, rel.to_string(), format!("{}:{rel}", addr.ssh)),
        };
        Self {
            host,
            addr,
            shell,
            dir,
            url,
        }
    }

    /// `script` run on the host to its end. Only ssh's own failure is an error.
    fn ask(&self, script: &str) -> Result<Output, String> {
        let out = self
            .on_host(script)
            .output()
            .map_err(|e| format!("ssh: {e}"))?;
        ssh::unreached(&self.addr, &out.status, &out.stderr)?;
        Ok(out)
    }

    /// Why a step failed, when the disk the host builds on is all but full:
    /// what the step itself says of it names something else.
    fn full(&self) -> Option<String> {
        let df = self.ask(&self.shell.room(&self.dir)?).ok()?;
        bring::full(&self.host.0, &df.stdout)
    }

    /// Refuse a build the host's disk has no room for: under `reserve`
    /// bytes free, or a free space it did not say. Asked before anything is
    /// sent.
    fn keeps(&self, reserve: u64) -> Result<(), String> {
        let out = self.ask(&self.shell.free(&self.dir)?)?;
        match bring::under_reserve(&self.host.0, &out.stdout, reserve) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// `script` as the host is to run it.
    fn on_host(&self, script: &str) -> Command {
        on_host(&self.addr, self.shell, script)
    }

    /// Make the folder and its repository on the host, refusing one with no
    /// `git` or `tar` before anything is sent, then push `snapshot` to it.
    fn receive(&self, top: &Path, snapshot: &str) -> Result<(), String> {
        let host = self.host;
        let made = self.ask(&self.shell.init(&self.dir)?)?;
        if let Some(why) = needs_refusal(host, made.status.code(), &made.stderr) {
            return Err(why);
        }
        if !made.status.success() {
            return Err(format!(
                "{host} could not make the folder to build in: {}",
                self.full().unwrap_or_else(|| said(&made.stderr))
            ));
        }
        // On Windows the push is received through PowerShell, for the same
        // reason the folder is named as scp names it.
        let receive = match self.shell {
            Shell::Posix => None,
            Shell::Cmd => Some("--receive-pack=powershell -NoProfile git receive-pack"),
        };
        let mut push = git_to_host(top);
        push.env("GIT_SSH_COMMAND", ssh::for_git())
            .args(["push", "-q", "--no-verify"])
            .args(receive)
            .arg(&self.url)
            .arg(format!("+{snapshot}:{SNAP_REF}"));
        let pushed = output_within(&mut push, COPY_LIMIT).map_err(|e| format!("git {e}"))?;
        match pushed.status.success() {
            true => Ok(()),
            false => Err(format!(
                "The code did not reach {host}: {}",
                self.full().unwrap_or_else(|| git_message(&pushed.stderr))
            )),
        }
    }

    /// Check `snapshot` out and run the job's command: its exit code, none
    /// when it was stopped, and whose `PATH` lacked its program when it was
    /// not found.
    fn run(
        &self,
        job: &Job<'_>,
        snapshot: &str,
        line: &mut dyn FnMut(&str),
        told: &mut dyn FnMut(Told),
        cancel: &AtomicBool,
    ) -> Result<(Option<i32>, Option<String>), String> {
        let host = self.host;
        let mark = match job.asked_by {
            AskedBy::Route => Some(ROUTE_MARK),
            AskedBy::Person => None,
        };
        let script = self.shell.run(
            &self.dir,
            snapshot,
            job.within,
            job.command,
            mark,
            job.reserve / 1024,
            job.unprotected,
        )?;
        let mut waited: Option<Instant> = None;
        let mut disk_fell: Option<u64> = None;
        // The last lines printed are kept: they are where a shell says a
        // program was not there, and which.
        let mut last: Vec<String> = Vec::new();
        let ran = run_streaming(
            self.on_host(&script),
            &self.addr,
            &mut |text| {
                if !text.trim().is_empty() {
                    if last.len() == LAST_LINES {
                        last.remove(0);
                    }
                    last.push(text.to_string());
                }
                line(text);
            },
            &mut |said| match said {
                HostSaid::Waiting => {
                    waited = Some(Instant::now());
                    told(Told::Note(&format!("waiting for a build slot on {host}")));
                }
                HostSaid::Running => {
                    if let Some(at) = waited {
                        told(Told::Note(&waited_line(at.elapsed(), host)));
                    }
                    told(Told::Running);
                }
                HostSaid::DiskFell(kib) => disk_fell = Some(kib),
            },
            cancel,
        )?;
        if let Some(kib) = disk_fell {
            return Err(format!(
                "the build on {host} was stopped: its disk fell to {} free",
                crate::attachment::size_label(kib.saturating_mul(1024))
            ));
        }
        let exit = match ran {
            Ran::Exited(code) => Some(code),
            Ran::Stopped => {
                // Ended on the host before the folder is let go, so the next
                // build never checks out under a command still writing. ssh
                // going does not end it there.
                if let Some(stop) = self.shell.stop(&self.dir) {
                    self.ask(&stop).map_err(|why| {
                        format!("{host} did not confirm the build stopped: {why}")
                    })?;
                }
                None
            }
            Ran::NeverStarted { code, why } => {
                return Err(match code {
                    Some(shell::NO_FLOCK) => format!(
                        "{host} has no flock, so onehand cannot limit builds there; nothing was built. \
                         Install util-linux, or mark the host unprotected"
                    ),
                    Some(shell::UNDER_RESERVE) => {
                        let free = why.trim().parse::<u64>().ok().map(|kib| kib * 1024);
                        bring::reserve_words(&host.0, free, job.reserve)
                    }
                    _ => {
                        let why = self.full().unwrap_or(why);
                        format!("{host} could not check the code out: {why}")
                    }
                });
            }
        };
        let hint = self
            .shell
            .not_found(exit, &last, job.command)
            .map(|program| format!("{program} is not on {host}'s PATH for ssh"));
        Ok((exit, hint))
    }
}

/// How many of the last lines a command printed are kept to read what its
/// shell said of a program it could not find: `cmd.exe` says it over two.
const LAST_LINES: usize = 2;

/// Why nothing builds on `host`, when making its folder ended saying which
/// of the programs a build needs it lacks.
fn needs_refusal(host: &HostName, exit: Option<i32>, stderr: &[u8]) -> Option<String> {
    if exit != Some(shell::NEEDS) {
        return None;
    }
    let text = String::from_utf8_lossy(stderr);
    let lacking: Vec<&str> = text.split_whitespace().collect();
    Some(match lacking.as_slice() {
        [one] => format!("{host} has no {one}; a build needs git and tar"),
        many => format!("{host} has no {}; a build needs both", many.join(" or ")),
    })
}

/// How many of the last lines a command printed a tool's answer carries.
pub(crate) const TOOL_LINES: usize = 200;

/// The last [`TOOL_LINES`] lines a command printed, and how many came before
/// them: what a build of any length leaves for an answer.
#[derive(Default)]
pub struct Tail {
    lines: std::collections::VecDeque<String>,
    earlier: usize,
}

impl Tail {
    pub fn push(&mut self, line: &str) {
        if self.lines.len() == TOOL_LINES {
            self.lines.pop_front();
            self.earlier += 1;
        }
        self.lines.push_back(line.to_string());
    }
}

/// What a tool answers of a build: how the command ended, whose `PATH`
/// lacked it, what came back, then the last lines it printed, saying how
/// many came before them.
pub fn answer(built: &Built, tail: &Tail) -> String {
    let mut said = vec![match built.exit {
        Some(code) => format!("exit {code}"),
        None => "did not finish".to_string(),
    }];
    said.extend(built.hint.clone());
    if !built.brought.is_empty() {
        let brought: Vec<String> = built
            .brought
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        said.push(format!("brought back: {}", brought.join(", ")));
    }
    said.extend(
        crate::cut::Cut::earlier(tail.earlier)
            .of(crate::cut::Noun::new("line", "lines"))
            .words(),
    );
    said.extend(tail.lines.iter().cloned());
    said.join("\n")
}

/// The folder on the host a working folder is built in, relative to the
/// host's home: by this laptop, then the folder's name and a hash of its
/// whole path, so two folders of one name never share one. The name is kept
/// to letters a shell and a URL both take as they are.
pub(crate) fn host_dir(laptop: &str, top: &Path) -> String {
    let name = folder_name(top);
    let hash = crate::chat::store::fnv1a(top.as_os_str().as_encoded_bytes());
    // The laptop's id is read from a file, and goes into a URL and a shell
    // line as the name does.
    format!(
        ".onehand-build/{}/{}-{hash:016x}",
        safe(laptop),
        safe(&name)
    )
}

/// `text` kept to the letters a shell and a URL both take as they are.
fn safe(text: &str) -> String {
    text.chars()
        .map(
            |c| match c.is_ascii_alphanumeric() || matches!(c, '.' | '-') {
                true => c,
                false => '_',
            },
        )
        .collect()
}

fn folder_name(top: &Path) -> String {
    top.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| top.display().to_string())
}

/// A folder's build, held: let go when dropped.
pub(crate) struct Held(std::fs::File);

impl Drop for Held {
    /// Unlocked in so many words, not left to the file closing: a process
    /// another thread forked while this was held carries a copy of the file
    /// until it execs, and a lock let go only by closing would outlive this
    /// for that moment, refusing the build that follows at once.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// The folder the build locks are kept in.
pub(crate) fn locks_dir() -> PathBuf {
    crate::config::config_dir().join("builds")
}

/// The lock that keeps a folder to one build at a time, whatever host it
/// builds on, this machine included; `None` while another holds it.
fn lock(top: &Path) -> Result<Option<Held>, String> {
    lock_in(&locks_dir(), top)
}

/// Wait for the folder's lock under `dir`, saying once that it waits, until
/// it is taken, [`BUILD_LIMIT`] passes, or `cancel` is set (`None`).
pub(crate) fn hold_folder_in(
    dir: &Path,
    top: &Path,
    cancel: &AtomicBool,
    told: &mut dyn FnMut(Told),
) -> Result<Option<Held>, String> {
    if let Some(held) = lock_in(dir, top)? {
        return Ok(Some(held));
    }
    told(Told::Note(&format!(
        "waiting for the build of {} already running",
        folder_name(top)
    )));
    let started = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if started.elapsed() >= BUILD_LIMIT {
            return Err(format!(
                "The build of {} already running did not end in time",
                folder_name(top)
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
        if let Some(held) = lock_in(dir, top)? {
            return Ok(Some(held));
        }
    }
}

/// [`hold_folder_in`] the build locks' own folder.
pub(crate) fn hold_folder_blocking(
    top: &Path,
    cancel: &AtomicBool,
    told: &mut dyn FnMut(Told),
) -> Result<Option<Held>, String> {
    hold_folder_in(&locks_dir(), top, cancel, told)
}

/// [`lock`], its file kept in `dir`. A file that cannot be made or locked
/// is an error naming it, never taken for a build already running.
pub(crate) fn lock_in(dir: &Path, top: &Path) -> Result<Option<Held>, String> {
    let key = top.display().to_string();
    let path = dir.join(format!(
        "{:016x}.lock",
        crate::chat::store::fnv1a(key.as_bytes())
    ));
    let failed =
        |e: std::io::Error| format!("The build lock {} could not be taken: {e}", path.display());
    std::fs::create_dir_all(dir).map_err(failed)?;
    let file = std::fs::File::create(&path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Held(file))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(failed(e)),
    }
}

/// Refuse a folder a snapshot cannot carry whole: one that is not a working
/// tree's top, or that holds another repository, which git lists as one
/// folder and commits as a pointer to it.
fn refuse_unfit(top: &Path) -> Result<(), String> {
    let is_top = crate::git::repo::repo_of_blocking(top)?
        .is_some_and(|found| top.canonicalize().is_ok_and(|top| top == found.top));
    if !is_top {
        return Err(format!(
            "{} is not the top of a git working tree",
            top.display()
        ));
    }
    let mut asked = look(top);
    asked.args([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
    ]);
    let out = output_within(&mut asked, LOCAL_LIMIT).map_err(|e| format!("git {e}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    for name in out.stdout.split(|b| *b == 0).filter(|n| !n.is_empty()) {
        let name = String::from_utf8_lossy(name);
        let nested = name.ends_with('/')
            || std::fs::symlink_metadata(top.join(&*name)).is_ok_and(|m| m.is_dir());
        if nested {
            return Err(format!(
                "{} is a repository inside this one; a project holding one cannot be built on a host yet",
                name.trim_end_matches('/')
            ));
        }
    }
    Ok(())
}

/// `script` as the host runs it: as it is for this machine, and for another
/// as its shell is handed a line over ssh.
fn on_host(addr: &HostAddr, shell: Shell, script: &str) -> Command {
    match addr.local {
        true => ssh::command(addr, script),
        false => ssh::command(addr, &shell.over_ssh(script)),
    }
}

/// How the command's run ended.
enum Ran {
    Exited(i32),
    /// Stopped by the caller, or out of time.
    Stopped,
    /// The host never reached the command: how its line ended, and why.
    NeverStarted {
        code: Option<i32>,
        why: String,
    },
}

/// What the host says of a run beside the command's lines.
#[derive(Debug, PartialEq, Eq)]
enum HostSaid {
    /// It waits for one of the host's build slots.
    Waiting,
    /// The code is checked out and the command is about to run.
    Running,
    /// The disk fell under the reserve, to so many KiB free, and the
    /// command was stopped.
    DiskFell(u64),
}

/// What a build that waited for a slot says once it runs.
fn waited_line(waited: Duration, host: &HostName) -> String {
    let secs = waited.as_secs();
    format!(
        "waited {}m {}s for a build slot on {host}",
        secs / 60,
        secs % 60
    )
}

/// How many of the command's lines wait to be handed on before the host's
/// output waits for them: a caller slower than the command holds back ssh's
/// pipe, not this process's memory.
const LINES_HELD: usize = 256;

/// Run `script`, handing `line` each line printed after [`MARK`], until it
/// ends, `cancel` is set or [`BUILD_LIMIT`] passes; `running` is called as
/// [`MARK`] comes.
///
/// A stopped run kills its ssh, which does not end the command on the host:
/// its caller does that, over a connection of its own.
fn run_streaming(
    mut on_host: Command,
    addr: &HostAddr,
    line: &mut dyn FnMut(&str),
    said: &mut dyn FnMut(HostSaid),
    cancel: &AtomicBool,
) -> Result<Ran, String> {
    let mut child = on_host
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ssh: {e}"))?;
    let stdout = child.stdout.take().expect("piped");
    let (tx, rx) = mpsc::sync_channel::<String>(LINES_HELD);
    // Never joined: a command that outlives a stopped run keeps the pipe
    // open, and the reader ends with it, or at its next line once this has
    // gone.
    std::thread::spawn(move || {
        for text in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            let text = String::from_utf8_lossy(&text)
                .trim_end_matches('\r')
                .to_string();
            if tx.send(text).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    let mut running = false;
    let mut take = |text: String, running: &mut bool| match *running {
        true => match text.strip_prefix(shell::DISK).map(str::trim) {
            Some(kib) => said(HostSaid::DiskFell(kib.parse().unwrap_or(0))),
            None => line(&text),
        },
        false => match text.trim() {
            shell::WAIT => said(HostSaid::Waiting),
            MARK => {
                *running = true;
                said(HostSaid::Running);
            }
            _ => {}
        },
    };
    let status = loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(text) => take(text, &mut running),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            // The pipe closed: the command is over, or about to be.
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break child.wait().map_err(|e| format!("ssh: {e}"))?;
            }
        }
        if cancel.load(Ordering::Relaxed) || started.elapsed() >= BUILD_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Ran::Stopped);
        }
    };
    for text in rx.try_iter() {
        take(text, &mut running);
    }
    let mut stderr = Vec::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = std::io::Read::read_to_end(&mut pipe, &mut stderr);
    }
    ssh::unreached(addr, &status, &stderr)?;
    if !running {
        return Ok(Ran::NeverStarted {
            code: status.code(),
            why: ssh::said(&stderr),
        });
    }
    Ok(match status.code() {
        Some(code) => Ran::Exited(code),
        None => Ran::Stopped,
    })
}

#[cfg(test)]
mod tests;
