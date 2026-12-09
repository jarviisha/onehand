//! Bringing a build's artifacts back from its host: which the host names,
//! whether they fit here, and writing them so that a copy that cannot be
//! written leaves the one already here whole.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use super::shell::{self, Artifact, Shell};
use super::{AskedBy, Job, Place, ROUTE_MARK};
use crate::attachment::size_label;
use crate::host::ssh::{self, said};

/// Below this much free space a disk is said to be full: what is left is
/// too little for a build to have failed of anything else.
const FULL_BELOW: u64 = 64 << 20;

impl Place<'_> {
    /// Bring the job's artifacts back from the host, into the working folder
    /// or the folder under it the entry names. All of them or none: one the
    /// build did not make fails the lot before anything is written here. A
    /// job that wants only what its run wrote gets those, with any copy here
    /// older than the host's, and no failure for the rest. What comes back
    /// is unpacked on the disk it lands on and moved into place only once
    /// whole, so a copy that cannot be written leaves the one here as it was.
    pub(super) fn send_back(&self, job: &Job<'_>) -> Result<Vec<PathBuf>, String> {
        let host = self.host;
        let entry = job.entry;
        if entry.artifacts.is_empty() {
            return Ok(Vec::new());
        }
        let into = match &entry.into {
            Some(into) => job.top.join(into),
            None => job.top.to_path_buf(),
        };
        let script = match job.asked_by {
            AskedBy::Route => {
                let here: Vec<Artifact> = entry
                    .artifacts
                    .iter()
                    .map(|path| Artifact {
                        path: path.clone(),
                        here: time_here(&into.join(path)),
                    })
                    .collect();
                self.shell.send_fresh(&self.dir, &here, ROUTE_MARK)?
            }
            AskedBy::Person => self.shell.send(&self.dir, &entry.artifacts)?,
        };
        let mut sent = self
            .on_host(&script)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ssh: {e}"))?;
        let mut out = BufReader::new(sent.stdout.take().expect("piped"));
        let (paths, size) = match (job.asked_by, self.shell) {
            (AskedBy::Route, _) => fresh_named(&mut out, &entry.artifacts),
            (AskedBy::Person, Shell::Posix) => (entry.artifacts.clone(), size(&mut out)),
            (AskedBy::Person, Shell::Cmd) => (entry.artifacts.clone(), 0),
        };
        let staging = (!paths.is_empty())
            .then(|| staging(&into, &paths))
            .transpose();
        let unpacked = match &staging {
            Ok(Some(staging)) => self.unpack(&mut out, staging, &paths, size).map(Some),
            Ok(None) => Ok(None),
            Err(why) => Err(why.clone()),
        };
        let staging = staging.ok().flatten();
        // Closed before the wait, so a host still sending to a tar that gave
        // up is not left writing to nobody.
        drop(out);
        let fail = |why: String| {
            if let Some(staging) = &staging {
                let _ = std::fs::remove_dir_all(staging);
            }
            Err(why)
        };
        let sent = match sent.wait_with_output() {
            Ok(sent) => sent,
            Err(e) => return fail(format!("ssh: {e}")),
        };
        if let Err(why) = ssh::unreached(&self.addr, &sent.status, &sent.stderr) {
            return fail(why);
        }
        // A path the build did not make is said first: the tar here, fed
        // nothing, fails for it. Then what failed here, which ends the
        // host's send too, before what the host says of that.
        if sent.status.code() == Some(shell::NOT_BUILT) {
            return fail(format!(
                "{} was not built on {host}",
                String::from_utf8_lossy(&sent.stderr).trim()
            ));
        }
        match unpacked {
            Err(why) => return fail(why),
            Ok(Some(unpacked)) if !unpacked.status.success() => {
                return fail(format!(
                    "What {host} built could not be written here: {}",
                    said(&unpacked.stderr)
                ));
            }
            Ok(_) => {}
        }
        if !sent.status.success() {
            return fail(format!(
                "{host} could not send what it built: {}",
                self.full().unwrap_or_else(|| said(&sent.stderr))
            ));
        }
        if let Some(staging) = &staging {
            settle(staging, &into, &paths)?;
        }
        Ok(paths
            .iter()
            .map(|path| match &entry.into {
                Some(into) => into.join(path),
                None => path.clone(),
            })
            .collect())
    }

    /// Unpack the tar on `out`, `size` bytes, into `staging`, refused first
    /// when the disk it is on has less room than that.
    fn unpack(
        &self,
        out: &mut impl std::io::Read,
        staging: &Path,
        paths: &[PathBuf],
        size: u64,
    ) -> Result<Output, String> {
        std::fs::create_dir_all(staging).map_err(|e| format!("{}: {e}", staging.display()))?;
        refuse_no_room(staging, size, &self.host.0)?;
        let mut tar = unpack(staging, paths)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("tar: {e}"))?;
        // A tar that gave up has said why; what it was still being fed is of
        // no use.
        let _ = std::io::copy(out, &mut tar.stdin.take().expect("piped"));
        tar.wait_with_output().map_err(|e| format!("tar: {e}"))
    }

    /// What a routed run that names no artifacts wrote of those its build
    /// host's entry names, which stays on the host. Nothing when it cannot
    /// be asked: it is only ever said.
    pub(super) fn left_there(&self, job: &Job<'_>) -> Vec<PathBuf> {
        let asked = job.asked_by == AskedBy::Route && job.entry.artifacts.is_empty();
        if !asked || job.left_there.is_empty() {
            return Vec::new();
        }
        let Ok(script) = self.shell.written(&self.dir, job.left_there, ROUTE_MARK) else {
            return Vec::new();
        };
        match self.ask(&script) {
            Ok(out) => named(&mut out.stdout.as_slice(), job.left_there),
            Err(_) => Vec::new(),
        }
    }
}

/// The paths a host's `send_fresh` names before its tar, each ended by a
/// NUL and the list by an empty one, then the size it sends; kept only
/// where they are among those `asked`, since what a host says is the host's
/// to choose.
pub(super) fn fresh_named(out: &mut impl BufRead, asked: &[PathBuf]) -> (Vec<PathBuf>, u64) {
    let named = named(out, asked);
    (named, size(out))
}

/// The paths a host names, each ended by a NUL and the list by an empty
/// one; kept only where they are among those `asked`.
pub(super) fn named(out: &mut impl BufRead, asked: &[PathBuf]) -> Vec<PathBuf> {
    let mut named = Vec::new();
    while let Some(word) = word(out).filter(|word| !word.is_empty()) {
        let path = PathBuf::from(String::from_utf8_lossy(&word).into_owned());
        if asked.contains(&path) {
            named.push(path);
        }
    }
    named
}

/// The size in bytes a host says it sends, in kilobytes ended by a NUL;
/// none said is 0.
pub(super) fn size(out: &mut impl BufRead) -> u64 {
    word(out)
        .and_then(|word| String::from_utf8_lossy(&word).trim().parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

/// One word a host wrote, ended by a NUL.
fn word(out: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut word = Vec::new();
    let ended = out.read_until(0, &mut word).is_ok() && word.pop() == Some(0);
    ended.then_some(word)
}

/// The time of the file `path` here, in whole seconds as a tar keeps it;
/// `None` for one that is not a file here.
pub(super) fn time_here(path: &Path) -> Option<i64> {
    let meta = std::fs::metadata(path).ok().filter(|meta| meta.is_file())?;
    let secs = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    i64::try_from(secs).ok()
}

/// The free bytes and the mount point `df -Pk` names in `out`.
fn room(out: &[u8]) -> Option<Room> {
    let text = String::from_utf8_lossy(out);
    // PowerShell's answer: the free bytes alone.
    if let Ok(free) = text.trim().parse::<u64>() {
        return Some(Room {
            free,
            mount: "its drive".into(),
        });
    }
    let fields: Vec<&str> = text.lines().last()?.split_whitespace().collect();
    let free: u64 = fields.get(3)?.parse().ok()?;
    Some(Room {
        free: free * 1024,
        mount: fields.get(5)?.to_string(),
    })
}

/// How much a disk has free, and where it is mounted.
#[derive(Debug, PartialEq, Eq)]
struct Room {
    free: u64,
    mount: String,
}

/// What a step that failed on `host` is put down to when the disk it
/// builds on is all but full, from what `df` said of it.
pub(super) fn full(host: &str, df: &[u8]) -> Option<String> {
    let room = room(df).filter(|room| room.free < FULL_BELOW)?;
    Some(format!(
        "{host}'s disk is full: {} free on {}",
        size_label(room.free),
        room.mount
    ))
}

/// Why a build is refused on `host`, from what `df` said of its disk: under
/// `reserve` bytes free, or nothing read.
pub(super) fn under_reserve(host: &str, df: &[u8], reserve: u64) -> Option<String> {
    let free = room(df).map(|room| room.free);
    match free {
        Some(free) if free >= reserve => None,
        _ => Some(reserve_words(host, free, reserve)),
    }
}

/// Why nothing was built on `host`: `free` bytes under its `reserve`, or no
/// free space said at all.
pub(super) fn reserve_words(host: &str, free: Option<u64>, reserve: u64) -> String {
    match free {
        Some(free) => format!(
            "{host} has {} free, under the {} it keeps free; nothing was built",
            size_label(free),
            size_label(reserve)
        ),
        None => format!("{host} did not say how much room it has; nothing was built"),
    }
}

/// Refuse what `host` sends, `size` bytes, when the disk holding `at` has
/// less room: said before anything here is written. A `df` that cannot be
/// run or read lets it through on purpose: the tar then fails on its own,
/// and what is here stays whole all the same.
pub(super) fn refuse_no_room(at: &Path, size: u64, host: &str) -> Result<(), String> {
    let Ok(df) = Command::new("df").arg("-Pk").arg(at).output() else {
        return Ok(());
    };
    match room(&df.stdout) {
        Some(room) if room.free < size => Err(format!(
            "No room here for what {host} built: it needs {}, and {} has {} free",
            size_label(size),
            room.mount,
            size_label(room.free)
        )),
        _ => Ok(()),
    }
}

/// What a staging folder is named, beside the process that made it.
const INCOMING: &str = ".onehand-incoming-";

/// The folder a tar is unpacked into before its paths are moved into
/// place: in the folder all of `paths` under `into` share, as it really is
/// once links are followed, so it is on the disk they land on and each move
/// is a rename. One a process that is gone left there is removed first.
pub(super) fn staging(into: &Path, paths: &[PathBuf]) -> Result<PathBuf, String> {
    let mut shared: Option<Vec<std::path::Component>> = None;
    for parent in paths
        .iter()
        .map(|path| path.parent().unwrap_or(Path::new("")))
    {
        let parts: Vec<_> = parent.components().collect();
        shared = Some(match shared {
            None => parts,
            Some(had) => had
                .into_iter()
                .zip(parts)
                .take_while(|(a, b)| a == b)
                .map(|(a, _)| a)
                .collect(),
        });
    }
    let base = into.join(shared.unwrap_or_default().iter().collect::<PathBuf>());
    let base = std::fs::create_dir_all(&base)
        .and_then(|_| base.canonicalize())
        .map_err(|e| format!("{}: {e}", base.display()))?;
    sweep(&base);
    Ok(base.join(format!("{INCOMING}{}", std::process::id())))
}

/// Remove from `dir` the staging folders of processes no longer running:
/// one that died while it unpacked would otherwise stay, as large as what
/// it was bringing back.
fn sweep(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let pid = name.to_str().and_then(|name| name.strip_prefix(INCOMING));
        let gone = pid.is_some_and(|pid| !Path::new("/proc").join(pid).exists());
        if gone && Path::new("/proc/self").exists() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Move each of `paths` from `staging` to its place under `into`, then
/// remove `staging`. A path the tar did not write is left where it is. A
/// move that fails part way says which paths were already moved, every
/// other copy here being as it was.
pub(super) fn settle(staging: &Path, into: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let mut moved = Vec::new();
    let mut failed = None;
    for path in paths {
        let from = staging.join(path);
        if std::fs::symlink_metadata(&from).is_err() {
            continue;
        }
        let to = into.join(path);
        match place(&from, &to) {
            Ok(()) => moved.push(path.display().to_string()),
            Err(e) => {
                failed = Some(format!("{}: {e}", to.display()));
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(staging);
    match (failed, moved.is_empty()) {
        (None, _) => Ok(()),
        (Some(why), true) => Err(why),
        (Some(why), false) => Err(format!(
            "{why}; {} came back, the rest are as they were",
            moved.join(", ")
        )),
    }
}

/// Put `from` at `to` in one step. A folder there is set aside first and
/// put back if the move fails. A file that cannot be renamed there, its
/// folder being a link to another disk, is copied beside it and renamed
/// over it, keeping the host's time, so a failed copy leaves the old whole.
fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let aside = beside(to, "old");
    let folder = to.is_dir() && !to.is_symlink();
    if folder {
        crate::config::move_into(to, &aside)?;
    }
    let moved = crate::config::move_into(from, to).or_else(|e| match from.is_file() {
        true => copy_over(from, to),
        false => Err(e),
    });
    match (moved, folder) {
        (Ok(()), true) => {
            let _ = std::fs::remove_dir_all(&aside);
            Ok(())
        }
        (Err(e), true) => {
            let _ = crate::config::move_into(&aside, to);
            Err(e)
        }
        (moved, false) => moved,
    }
}

/// Copy the file `from` beside `to`, with its time, and rename it over `to`.
fn copy_over(from: &Path, to: &Path) -> std::io::Result<()> {
    let copy = beside(to, "incoming");
    let copied = std::fs::copy(from, &copy)
        .and_then(|_| std::fs::metadata(from)?.modified())
        .and_then(|time| {
            std::fs::File::options()
                .write(true)
                .open(&copy)?
                .set_modified(time)
        })
        .and_then(|_| crate::config::move_into(&copy, to));
    if copied.is_err() {
        let _ = std::fs::remove_file(&copy);
    }
    copied
}

/// A name beside `to` for a copy of it on its way in or out.
fn beside(to: &Path, why: &str) -> PathBuf {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    to.with_file_name(format!(".{name}.onehand-{why}-{}", std::process::id()))
}

/// `tar` unpacking only `paths` from its stdin into `into`.
pub(super) fn unpack(into: &Path, paths: &[PathBuf]) -> Command {
    let mut tar = Command::new("tar");
    tar.args(["-xf", "-", "-C"]).arg(into).arg("--").args(paths);
    tar
}

#[cfg(test)]
mod tests;
