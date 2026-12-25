//! A checkout as it stands on disk against one commit: which files differ
//! and how, and the lines of the ones asked for.
//!
//! **Nothing here changes the repository.** The index is read and never
//! written back, no external diff, text converter or file system monitor is
//! started, and nothing is fetched for a clone that lacks an old file. What a
//! repository's own configuration can still have git run is a `clean` or
//! `process` filter, Git LFS among them: git cannot tell what a file holds
//! without it, and `git status` runs it too.
//!
//! **Two answers, joined by the caller.** A diff says what differs from the
//! commit and how; only the status knows what is untracked, in conflict, or
//! staged and since undone on disk.

use super::run::{git_message, look, LOCAL_LIMIT};
use super::status::raw_path;
use crate::diff::Row;
use crate::process::output_within;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// The size, in bytes, past which a file is named and its lines not looked
/// at.
pub(crate) const FILE_BYTES: u64 = 1 << 20;

/// The mode git keeps a symbolic link under.
pub(crate) const LINK: u32 = 0o120_000;
/// The mode git keeps another repository under.
pub(crate) const SUBMODULE: u32 = 0o160_000;
/// The mode of a file that can be run.
pub(crate) const EXECUTABLE: u32 = 0o100_755;

/// `git` at `top` for a read that starts nothing it can do without and
/// takes a path as it is spelt.
pub(super) fn steady(top: &Path) -> Command {
    let mut cmd = look(top);
    cmd.env("GIT_LITERAL_PATHSPECS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .args(["-c", "core.fsmonitor=false"])
        // `git diff` writes the refreshed index back even when told to take
        // no optional lock.
        .args(["-c", "diff.autoRefreshIndex=false"])
        .args(["-c", &format!("core.bigFileThreshold={FILE_BYTES}")]);
    cmd
}

/// What `cmd` printed, byte for byte.
fn printed(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let out = output_within(cmd, LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    match out.status.success() {
        true => Ok(out.stdout),
        false => Err(git_message(&out.stderr)),
    }
}

/// What the status says of one path.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) untracked: bool,
    /// Untracked, and a repository of its own.
    pub(crate) repository: bool,
    pub(crate) conflicted: bool,
    pub(crate) staged: bool,
    /// A submodule holding changes of its own.
    pub(crate) inside: bool,
}

/// The status of a checkout, by path from its top.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Status {
    /// As git printed it: equal to another exactly when git said the same.
    pub(crate) raw: Vec<u8>,
    /// The commit checked out; none before the first one.
    pub(crate) head: Option<String>,
    pub(crate) paths: BTreeMap<PathBuf, Said>,
}

/// The status of the checkout whose top is `top`. Blocking.
pub(crate) fn status_blocking(top: &Path) -> Result<Status, String> {
    let raw = printed(steady(top).args([
        "status",
        "--porcelain=v2",
        "--branch",
        "--untracked-files=all",
        "--no-renames",
        "-z",
    ]))?;
    Ok(parse_status(raw))
}

fn parse_status(raw: Vec<u8>) -> Status {
    let mut status = Status::default();
    for line in raw.split(|b| *b == 0) {
        if let Some(oid) = line.strip_prefix(b"# branch.oid ") {
            let oid = String::from_utf8_lossy(oid).into_owned();
            status.head = (oid != "(initial)").then_some(oid);
            continue;
        }
        // A tracked path stands after eight fields, one in conflict after
        // ten; with renames off, neither has a second path.
        let fields = match line.first() {
            Some(b'1') => 8,
            Some(b'u') => 10,
            Some(b'?') => 1,
            Some(_) | None => continue,
        };
        let mut parts = line.splitn(fields + 1, |b| *b == b' ');
        let (letters, submodule) = match fields {
            1 => (None, None),
            _ => (parts.nth(1), parts.next()),
        };
        let Some(path) = parts.last() else { continue };
        let (path, repository) = match path.strip_suffix(b"/") {
            Some(path) => (path, true),
            None => (path, false),
        };
        // A path taken out of the index and still on disk has two lines.
        let said = status.paths.entry(raw_path(path)).or_default();
        said.untracked |= fields == 1;
        said.repository |= repository;
        said.conflicted |= fields == 10;
        said.staged |= letters.is_some_and(|xy| xy.first() != Some(&b'.'));
        // `S.M.`: tracked files of it changed; `S..U`: it holds new ones.
        said.inside |= submodule.is_some_and(|sub| {
            sub.first() == Some(&b'S') && (sub.get(2) == Some(&b'M') || sub.get(3) == Some(&b'U'))
        });
    }
    status.raw = raw;
    status
}

/// The tree with nothing in it, which is what a checkout with no commit yet
/// is compared from. Blocking.
pub(crate) fn empty_tree_blocking(top: &Path) -> Result<String, String> {
    let made = printed(steady(top).args(["hash-object", "-t", "tree", "--stdin"]))?;
    Ok(String::from_utf8_lossy(&made).trim().to_string())
}

/// The commit `name` and what is checked out both come from; none when they
/// share no history. Blocking.
pub(crate) fn merge_base_blocking(top: &Path, name: &str) -> Result<Option<String>, String> {
    let out = output_within(steady(top).args(["merge-base", name, "HEAD"]), LOCAL_LIMIT)
        .map_err(|err| format!("git {err}"))?;
    match out.status.code() {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
        )),
        Some(1) => Ok(None),
        Some(_) | None => Err(git_message(&out.stderr)),
    }
}

/// How git says a file differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Letter {
    Added,
    Deleted,
    Modified,
    Renamed,
    /// A file turned link, or the other way.
    Retyped,
}

/// A file that differs from the commit compared from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Differs {
    pub(crate) path: PathBuf,
    /// What a renamed file was called.
    pub(crate) was: Option<PathBuf>,
    pub(crate) letter: Letter,
    /// Its mode there and here, zero where it is not.
    pub(crate) modes: (u32, u32),
    /// Lines added and removed; none where git compared no lines, the file
    /// being binary or past [`FILE_BYTES`].
    pub(crate) lines: Option<(usize, usize)>,
}

/// The arguments every diff here takes.
fn diff(top: &Path) -> Command {
    let mut cmd = steady(top);
    cmd.args([
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-relative",
        "--ignore-submodules=dirty",
        "--submodule=short",
        "-M",
        "--numstat",
        "-z",
    ]);
    cmd
}

/// Every file that differs between the commit or tree `from` and the disk,
/// untracked ones left out. Blocking.
pub(crate) fn list_blocking(top: &Path, from: &str) -> Result<Vec<Differs>, String> {
    parse_list(&printed(diff(top).args(["--raw", from, "--"]))?)
}

/// A count of lines for a path, with the name it had before.
struct Counted {
    was: Option<PathBuf>,
    path: PathBuf,
    lines: Option<(usize, usize)>,
}

/// The next record of `records` as a count, or none where it is not one.
fn counted<'a>(first: &[u8], records: &mut impl Iterator<Item = &'a [u8]>) -> Option<Counted> {
    let mut parts = first.splitn(3, |b| *b == b'\t');
    let mut number = || {
        let said = std::str::from_utf8(parts.next()?).ok()?;
        match said {
            "-" => Some(None),
            said => said.parse().ok().map(Some),
        }
    };
    let (added, removed): (Option<usize>, Option<usize>) = (number()?, number()?);
    let path = parts.next()?;
    // A renamed file's two names are records of their own.
    let (was, path) = match path.is_empty() {
        true => (Some(raw_path(records.next()?)), records.next()?),
        false => (None, path),
    };
    Some(Counted {
        was,
        path: raw_path(path),
        lines: added.zip(removed),
    })
}

/// **What is listed is what has a count.** The raw half also names a file
/// only touched, and one changed and put back; the count half does not.
fn parse_list(out: &[u8]) -> Result<Vec<Differs>, String> {
    let odd = || "git listed the changes in a way that could not be read".to_string();
    let mut how = BTreeMap::new();
    let mut found = Vec::new();
    let mut records = out.split(|b| *b == 0);
    while let Some(record) = records.next() {
        if let Some(raw) = record.strip_prefix(b":") {
            let raw = std::str::from_utf8(raw).map_err(|_| odd())?;
            let fields: Vec<&str> = raw.split(' ').collect();
            let &[old, new, _, _, letter] = fields.as_slice() else {
                return Err(odd());
            };
            let mode = |said: &str| u32::from_str_radix(said, 8).map_err(|_| odd());
            let modes = (mode(old)?, mode(new)?);
            let letter = match letter.as_bytes().first() {
                Some(b'A' | b'C') => Letter::Added,
                Some(b'D') => Letter::Deleted,
                Some(b'R') => Letter::Renamed,
                Some(b'T') => Letter::Retyped,
                Some(_) => Letter::Modified,
                None => return Err(odd()),
            };
            let mut path = records.next().ok_or_else(odd)?;
            if letter == Letter::Renamed {
                path = records.next().ok_or_else(odd)?;
            }
            how.insert(raw_path(path), (letter, modes));
        } else if !record.is_empty() {
            let count = counted(record, &mut records).ok_or_else(odd)?;
            let (letter, modes) = *how.get(&count.path).ok_or_else(odd)?;
            found.push(Differs {
                path: count.path,
                was: count.was,
                letter,
                modes,
                lines: count.lines,
            });
        }
    }
    Ok(found)
}

/// The changed lines of `files` against `from`, by path, all read by one
/// git: each by its path and, renamed, the name it had. A file with no line
/// to show is there with none; one git no longer finds changed is left out,
/// and one the commit holds past [`FILE_BYTES`] is there unread, since its
/// attributes can have git diff a file of any size. Blocking.
pub(crate) fn texts_blocking(
    top: &Path,
    from: &str,
    files: &[(PathBuf, Option<PathBuf>)],
) -> Result<BTreeMap<PathBuf, Option<Vec<Row>>>, String> {
    if files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let large = large_blocking(top, from, files)?;
    let old = |file: &(PathBuf, Option<PathBuf>)| file.1.clone().unwrap_or(file.0.clone());
    let (unread, files): (Vec<_>, Vec<_>) =
        (files.iter().cloned()).partition(|file| large.contains(&old(file)));
    let unread = unread.into_iter().map(|(path, _)| (path, None));
    if files.is_empty() {
        return Ok(unread.collect());
    }
    let mut cmd = diff(top);
    cmd.args(["--raw", "--patch", "--unified=3"]);
    // Paired as the list paired them, never anew among these few.
    if files.iter().all(|(_, was)| was.is_none()) {
        cmd.arg("--no-renames");
    }
    cmd.args([from, "--"]);
    for (path, was) in &files {
        cmd.args(was);
        cmd.arg(path);
    }
    let texts = parse_texts(&printed(&mut cmd)?)?;
    Ok(texts
        .into_iter()
        .map(|(path, rows)| (path, Some(rows)))
        .chain(unread)
        .collect())
}

/// The paths of `files` that `from` holds past [`FILE_BYTES`], by the names
/// they had there.
fn large_blocking(
    top: &Path,
    from: &str,
    files: &[(PathBuf, Option<PathBuf>)],
) -> Result<HashSet<PathBuf>, String> {
    let mut cmd = steady(top);
    cmd.args(["ls-tree", "--long", "-z", from, "--"]);
    cmd.args(files.iter().map(|(path, was)| was.as_ref().unwrap_or(path)));
    let out = printed(&mut cmd)?;
    let large = out.split(|b| *b == 0).filter_map(|entry| {
        let tab = entry.iter().position(|b| *b == b'\t')?;
        let size = entry[..tab].rsplit(|b| *b == b' ').next()?;
        let size: u64 = std::str::from_utf8(size).ok()?.parse().ok()?;
        (size > FILE_BYTES).then(|| raw_path(&entry[tab + 1..]))
    });
    Ok(large.collect())
}

/// The list stands before the text, an empty record between them, and the
/// text names its files in the list's order: names are read from the list,
/// which spells them as they are.
fn parse_texts(out: &[u8]) -> Result<BTreeMap<PathBuf, Vec<Row>>, String> {
    let Some(end) = out.windows(2).position(|two| two == [0, 0]) else {
        return Ok(BTreeMap::new());
    };
    let (list, text) = (parse_list(&out[..end])?, &out[end + 2..]);
    let mut parts = parse_patch(text).into_iter();
    let mut texts = BTreeMap::new();
    for file in list {
        let mut rows = parts.next().unwrap_or_default();
        // A file turned link is two parts: one gone, one new.
        if file.letter == Letter::Retyped {
            rows.extend(parts.next().unwrap_or_default());
        }
        texts.insert(file.path, rows);
    }
    match parts.next() {
        None => Ok(texts),
        Some(_) => Err("git named fewer files than it compared".to_string()),
    }
}

/// The rows of each file's part of a patch.
fn parse_patch(text: &[u8]) -> Vec<Vec<Row>> {
    let mut files: Vec<Vec<Row>> = Vec::new();
    // Lines of the hunk still to come on the old side and the new, and the
    // new side's next line, by its number.
    let (mut old, mut new, mut at) = (0usize, 0usize, 1usize);
    for line in text.split(|b| *b == b'\n') {
        if old + new > 0 {
            let words = || line_text(line.get(1..).unwrap_or_default());
            let row = match line.first() {
                Some(b'-') => Row::Removed(words()),
                Some(b'+') => Row::Added(words()),
                Some(b'\\') => continue,
                // A blank line may be written with no sign at all.
                Some(_) | None => Row::Context(words()),
            };
            match &row {
                Row::Removed(_) => old = old.saturating_sub(1),
                Row::Added(_) => (new, at) = (new.saturating_sub(1), at + 1),
                Row::Context(_) | Row::Skipped(_) => {
                    (old, new, at) = (old.saturating_sub(1), new.saturating_sub(1), at + 1)
                }
            }
            if let Some(rows) = files.last_mut() {
                rows.push(row);
            }
        } else if line.starts_with(b"diff --git ") {
            files.push(Vec::new());
            at = 1;
        } else if let Some((counts, rows)) = hunk(line).zip(files.last_mut()) {
            let ((_, olds), (start, news)) = counts;
            // A hunk with no line of the new side stands after the line it
            // names, not on it.
            let start = if news == 0 { start + 1 } else { start };
            if start > at {
                rows.push(Row::Skipped(start - at));
                at = start;
            }
            (old, new) = (olds, news);
        }
    }
    files
}

/// Where a side of a hunk starts, and how many lines it has.
type Side = (usize, usize);

/// `@@ -1,3 +1,4 @@` as its two sides.
fn hunk(line: &[u8]) -> Option<(Side, Side)> {
    let said = std::str::from_utf8(line.strip_prefix(b"@@ -")?.split(|b| *b == b'@').next()?);
    let (old, new) = said.ok()?.trim().split_once(" +")?;
    let side = |said: &str| -> Option<Side> {
        match said.split_once(',') {
            Some((start, lines)) => Some((start.parse().ok()?, lines.parse().ok()?)),
            None => Some((said.parse().ok()?, 1)),
        }
    };
    Some((side(old)?, side(new)?))
}

/// A line's own words, less the carriage return some files end it with.
fn line_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes.strip_suffix(b"\r").unwrap_or(bytes)).into_owned()
}

/// What tells one state of a file on disk from another without reading it.
///
/// **The time its record changed is part of it**: a file rewritten at the
/// same size, with its own time put back, has that one moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Stamp {
    pub(crate) len: u64,
    modified: Option<SystemTime>,
    changed: (i64, i64),
    inode: u64,
    mode: u32,
}

impl Stamp {
    /// The stamp of what is at `path`, a link's own; none where nothing is.
    pub(crate) fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::symlink_metadata(path).ok()?;
        #[cfg(unix)]
        let (changed, inode, mode) = {
            use std::os::unix::fs::MetadataExt as _;
            ((meta.ctime(), meta.ctime_nsec()), meta.ino(), meta.mode())
        };
        #[cfg(not(unix))]
        let (changed, inode, mode) = ((0, 0), 0, 0);
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            changed,
            inode,
            mode,
        })
    }

    /// Whether the file was written so close to `now` that another write in
    /// the same tick of the disk's clock could leave the same stamp.
    pub(crate) fn just_written(&self, now: SystemTime) -> bool {
        const TICK: std::time::Duration = std::time::Duration::from_secs(1);
        let near = |at: SystemTime| match now.duration_since(at) {
            Ok(age) => age < TICK,
            Err(ahead) => ahead.duration() < TICK,
        };
        // Later than `now`, however much, it was written since.
        let changed = u64::try_from(self.changed.0)
            .ok()
            .and_then(|secs| {
                SystemTime::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(secs))
            })
            .is_some_and(|at| near(at) || at > now);
        changed || self.modified.is_some_and(near)
    }
}

/// What a file no commit holds has in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Contents {
    /// Its lines; a link's is where it leads.
    Lines(Vec<String>),
    Binary,
    /// Past [`FILE_BYTES`], so not read.
    Large,
    /// Neither a file nor a link, or gone.
    Nothing,
}

/// What is at `path`, a link read as a link and never followed. Blocking.
pub(crate) fn contents_blocking(path: &Path) -> Contents {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return Contents::Nothing;
    };
    if meta.is_symlink() {
        return match std::fs::read_link(path) {
            Ok(to) => Contents::Lines(vec![to.to_string_lossy().into_owned()]),
            Err(_) => Contents::Nothing,
        };
    }
    if !meta.is_file() {
        return Contents::Nothing;
    }
    if meta.len() > FILE_BYTES {
        return Contents::Large;
    }
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path)
        // One byte past the bound tells a file grown since it was measured.
        .and_then(|file| file.take(FILE_BYTES + 1).read_to_end(&mut bytes));
    match read {
        Err(_) => Contents::Nothing,
        Ok(_) if bytes.len() as u64 > FILE_BYTES => Contents::Large,
        Ok(_) if is_binary(&bytes) => Contents::Binary,
        Ok(_) if bytes.is_empty() => Contents::Lines(Vec::new()),
        Ok(_) => {
            let whole = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
            Contents::Lines(whole.split(|b| *b == b'\n').map(line_text).collect())
        }
    }
}

/// Whether the file at `path` is binary, by its start alone. Blocking.
pub(crate) fn binary_blocking(path: &Path) -> bool {
    use std::io::Read as _;
    let file = std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file());
    let mut bytes = Vec::new();
    let read = |file: std::fs::File| file.take(BINARY_START).read_to_end(&mut bytes);
    file && std::fs::File::open(path).and_then(read).is_ok() && is_binary(&bytes)
}

/// How much of a file git looks at to tell whether it is binary.
const BINARY_START: u64 = 8000;

/// How git tells a binary file: a zero byte near its start.
fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(BINARY_START as usize).any(|b| *b == 0)
}

#[cfg(test)]
pub(crate) mod tests;
