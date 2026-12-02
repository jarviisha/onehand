//! Bringing a build's artifacts back from its host: which the host names,
//! whether they fit here, and writing them so that a copy that cannot be
//! written leaves the one already here whole.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::attachment::size_label;

/// Below this much free space a disk is said to be full: what is left is
/// too little for a build to have failed of anything else.
const FULL_BELOW: u64 = 64 << 20;

/// The paths a host's `send_fresh` names before its tar, each ended by a
/// NUL and the list by an empty one, then the size it sends; kept only
/// where they are among those `asked`, since what a host says is the host's
/// to choose.
pub(super) fn fresh_named(out: &mut impl BufRead, asked: &[PathBuf]) -> (Vec<PathBuf>, u64) {
    let mut named = Vec::new();
    let word = |out: &mut dyn BufRead| {
        let mut word = Vec::new();
        let ended = out.read_until(0, &mut word).is_ok() && word.pop() == Some(0);
        ended.then_some(word)
    };
    while let Some(word) = word(out).filter(|word| !word.is_empty()) {
        let path = PathBuf::from(String::from_utf8_lossy(&word).into_owned());
        if asked.contains(&path) {
            named.push(path);
        }
    }
    let size = word(out)
        .and_then(|word| String::from_utf8_lossy(&word).trim().parse().ok())
        .unwrap_or(0);
    (named, size)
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
pub(super) fn room(out: &[u8]) -> Option<(u64, String)> {
    let text = String::from_utf8_lossy(out);
    let fields: Vec<&str> = text.lines().last()?.split_whitespace().collect();
    let free: u64 = fields.get(3)?.parse().ok()?;
    Some((free * 1024, fields.get(5)?.to_string()))
}

/// What a step that failed on `host` is put down to when the disk it
/// builds on is all but full, from what `df` said of it.
pub(super) fn full(host: &str, df: &[u8]) -> Option<String> {
    let (free, mount) = room(df).filter(|(free, _)| *free < FULL_BELOW)?;
    Some(format!(
        "{host}'s disk is full: {} free on {mount}",
        size_label(free)
    ))
}

/// Refuse what `host` sends, `size` bytes, when the disk holding `into`
/// has less room: said before anything here is written.
pub(super) fn refuse_no_room(into: &Path, size: u64, host: &str) -> Result<(), String> {
    let Ok(df) = Command::new("df").arg("-Pk").arg(into).output() else {
        return Ok(());
    };
    match room(&df.stdout) {
        Some((free, mount)) if free < size => Err(format!(
            "No room here for what {host} built: it needs {}, and {mount} has {} free",
            size_label(size),
            size_label(free)
        )),
        _ => Ok(()),
    }
}

/// The folder under `into` a tar is unpacked into before its paths are
/// moved into place: on the same disk, so the move is a rename.
pub(super) fn incoming(into: &Path) -> PathBuf {
    into.join(format!(".onehand-incoming-{}", std::process::id()))
}

/// Move each of `paths` from `incoming` to its place under `into`, a file
/// by rename, a folder replacing the one there; then remove `incoming`.
/// A path the tar did not write is left where it is.
pub(super) fn settle(incoming: &Path, into: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let moved = paths.iter().try_for_each(|path| {
        let (from, to) = (incoming.join(path), into.join(path));
        if std::fs::symlink_metadata(&from).is_err() {
            return Ok(());
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if to.is_dir() && !to.is_symlink() {
            std::fs::remove_dir_all(&to)?;
        }
        // A path whose folder here is a link to another disk cannot be
        // renamed into; a file is copied over instead.
        crate::config::move_into(&from, &to).or_else(|e| match from.is_file() {
            true => std::fs::copy(&from, &to).map(drop),
            false => Err(e),
        })
    });
    let _ = std::fs::remove_dir_all(incoming);
    moved.map_err(|e| format!("{}: {e}", into.display()))
}

/// `tar` unpacking only `paths` from its stdin into `into`.
pub(super) fn unpack(into: &Path, paths: &[PathBuf]) -> Command {
    let mut tar = Command::new("tar");
    tar.args(["-xf", "-", "-C"]).arg(into).arg("--").args(paths);
    tar
}

#[cfg(test)]
mod tests;
