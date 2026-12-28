//! Per-root git status: the rail meta line (branch + changed-file count) and
//! the per-path change map behind the file tree's VSCode-style badges. The
//! porcelain parser is pure (unit-testable); [`read`] shells out to `git`
//! asynchronously so it never runs on the UI loop.

use super::run::{git_message, look, LOCAL_LIMIT};
use super::snapshot::with_index;
use crate::process::output_within;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How one path differs from HEAD — drives the tree row's badge and tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileChange {
    Modified,
    Added,
    Untracked,
    Deleted,
    Renamed,
    Conflicted,
}

impl FileChange {
    /// The one-letter badge on a tree file row (VSCode-style).
    pub fn badge(self) -> &'static str {
        match self {
            FileChange::Modified => "M",
            FileChange::Added => "A",
            FileChange::Untracked => "U",
            FileChange::Deleted => "D",
            FileChange::Renamed => "R",
            FileChange::Conflicted => "!",
        }
    }

    /// Ordering for folding a directory's contents into one indicator —
    /// the most severe change wins.
    fn severity(self) -> u8 {
        match self {
            FileChange::Conflicted => 4,
            FileChange::Deleted => 3,
            FileChange::Modified => 2,
            FileChange::Renamed | FileChange::Added => 1,
            FileChange::Untracked => 0,
        }
    }
}

/// One root's working-tree summary: the rail meta line plus the per-path
/// change map (paths are repo-relative, as porcelain prints them).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GitStatus {
    /// `branch.head` from porcelain v2 — `"(detached)"` when headless.
    pub branch: String,
    /// Changed entries: tracked changes, renames, unmerged, and untracked.
    pub changed: usize,
    /// Commits the branch is ahead of and behind its upstream, from
    /// `branch.ab`; both zero when there is no upstream.
    pub ahead: usize,
    pub behind: usize,
    /// Per-path change state, keyed by repo-relative path.
    pub entries: HashMap<PathBuf, FileChange>,
}

impl GitStatus {
    /// The rail meta line, e.g. `main` or `main · 3 changed`.
    pub fn label(&self) -> String {
        if self.changed > 0 {
            format!("{} · {} changed", self.branch, self.changed)
        } else {
            self.branch.clone()
        }
    }

    /// The change state of the file at repo-relative `rel`.
    pub fn file_change(&self, rel: &Path) -> Option<FileChange> {
        self.entries.get(rel).copied()
    }

    /// The most severe change *under* the directory at repo-relative `rel`
    /// (the tree's folder dot). `None` when nothing under it changed.
    pub fn dir_change(&self, rel: &Path) -> Option<FileChange> {
        self.entries
            .iter()
            .filter(|(p, _)| p.starts_with(rel))
            .map(|(_, c)| *c)
            .max_by_key(|c| c.severity())
    }
}

/// Fold porcelain's two status letters (`XY`, staged/unstaged) into one state.
fn classify(xy: &str) -> FileChange {
    if xy.contains('D') {
        FileChange::Deleted
    } else if xy.contains('R') {
        FileChange::Renamed
    } else if xy.contains('A') {
        FileChange::Added
    } else {
        FileChange::Modified
    }
}

/// The path tail of a porcelain line whose first `fields` space-separated
/// fields are metadata (paths may contain spaces, so only the tail is safe
/// to take whole).
fn path_tail(line: &[u8], fields: usize) -> Option<&[u8]> {
    line.splitn(fields + 1, |b| *b == b' ').nth(fields)
}

/// A path as git printed it, byte for byte: a name that is not UTF-8 is
/// still the file's name, and a lossy copy of it matches no file.
pub(crate) fn raw_path(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    return PathBuf::from(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(bytes));
    #[cfg(not(unix))]
    PathBuf::from(String::from_utf8_lossy(bytes).as_ref())
}

/// Parse `git status --porcelain=v2 --branch -z` output (NUL-terminated
/// records). `-z` matters: without it git C-quotes pathnames holding
/// non-ASCII bytes (`"t\341\273\207p.txt"` for `tệp.txt` under the default
/// `core.quotepath`), so the stored path would never match the real file and
/// its badge silently vanished. With `-z` paths are always raw, and they are
/// read as bytes for the same reason.
pub(crate) fn parse_porcelain(out: impl AsRef<[u8]>) -> GitStatus {
    let mut branch = String::new();
    let mut changed = 0;
    let (mut ahead, mut behind) = (0, 0);
    let mut entries = HashMap::new();
    let mut records = out.as_ref().split(|b| *b == 0);
    while let Some(line) = records.next() {
        if let Some(head) = line.strip_prefix(b"# branch.head ") {
            branch = String::from_utf8_lossy(head).trim().to_string();
            continue;
        }
        if let Some(ab) = line.strip_prefix(b"# branch.ab ") {
            for part in String::from_utf8_lossy(ab).split_whitespace() {
                let n = || part[1..].parse().unwrap_or(0);
                match part.as_bytes().first() {
                    Some(b'+') => ahead = n(),
                    Some(b'-') => behind = n(),
                    _ => {}
                }
            }
            continue;
        }
        // Entry lines: `1` ordinary change, `2` rename/copy, `u` unmerged,
        // `?` untracked. Field counts per the git-status(1) v2 format.
        let xy = line
            .get(2..4)
            .and_then(|xy| std::str::from_utf8(xy).ok())
            .unwrap_or("");
        let parsed: Option<(&[u8], FileChange)> = if line.starts_with(b"1 ") {
            path_tail(line, 8).map(|p| (p, classify(xy)))
        } else if line.starts_with(b"2 ") {
            // Under `-z` a rename's origPath is the *next* NUL record —
            // consume it so it can't be misread as an entry; badge the new path.
            let p = path_tail(line, 9).map(|p| (p, classify(xy)));
            records.next();
            p
        } else if line.starts_with(b"u ") {
            path_tail(line, 10).map(|p| (p, FileChange::Conflicted))
        } else if line.starts_with(b"? ") {
            path_tail(line, 1).map(|p| (p, FileChange::Untracked))
        } else {
            None
        };
        if let Some((path, change)) = parsed {
            changed += 1;
            entries.insert(raw_path(path), change);
        }
    }
    GitStatus {
        branch,
        changed,
        ahead,
        behind,
        entries,
    }
}

/// Re-base toplevel-relative entries onto a root that sits *below* the repo's
/// toplevel (a monorepo-subdir root): keep only entries under `prefix` (the
/// root's repo-relative path, as `git rev-parse --show-prefix` prints it,
/// trailing slash included) and strip it — consumers look paths up relative
/// to the *root*, and would otherwise never match. A toplevel root
/// (empty prefix) passes through untouched.
pub(crate) fn rebase_to_root(status: GitStatus, prefix: &str) -> GitStatus {
    if prefix.is_empty() {
        return status;
    }
    let prefix = Path::new(prefix.trim_end_matches('/'));
    let entries: HashMap<PathBuf, FileChange> = status
        .entries
        .into_iter()
        .filter_map(|(p, c)| p.strip_prefix(prefix).ok().map(|r| (r.to_path_buf(), c)))
        .collect();
    GitStatus {
        // Scope the rail count to this root's subtree too — a count that
        // includes changes the panel can't show would read as a bug.
        changed: entries.len(),
        entries,
        ..status
    }
}

/// Run `git status` in `root`. `None` when the root isn't a git repo, or git
/// isn't installed or gave no answer in time.
///
/// Blocking, and deliberately runtime-agnostic: core must not dictate which
/// async runtime its callers use -- the GPUI shell drives it through
/// `cx.background_executor()` on smol, and a caller on tokio would reach for
/// `spawn_blocking`. Either way it must never run on a UI loop.
pub fn read_blocking(root: &Path) -> Option<GitStatus> {
    let git = |args: &[&str]| {
        output_within(look(root).args(args), LOCAL_LIMIT)
            .ok()
            .filter(|out| out.status.success())
    };

    let out = git(&["status", "--porcelain=v2", "--branch", "-z"])?;
    let status = parse_porcelain(&out.stdout);
    // Porcelain paths are relative to the repo *toplevel*; the root may be a
    // subdir of it. Fetch the offset and re-base.
    let prefix = git(&["rev-parse", "--show-prefix"])
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    Some(rebase_to_root(status, &prefix))
}

/// Async wrapper over [`read_blocking`] for callers already on tokio.
pub async fn read(root: PathBuf) -> Option<GitStatus> {
    tokio::task::spawn_blocking(move || read_blocking(&root))
        .await
        .ok()
        .flatten()
}

/// Whether the checkout at `dir` holds anything not committed, a new file
/// nobody added included: work that would be lost to everyone but this
/// folder.
pub(crate) fn dirty_blocking(dir: &Path) -> Result<bool, String> {
    uncommitted_blocking(dir).map(|paths| !paths.is_empty())
}

/// Every path not committed in the checkout at `dir`, untracked ones
/// included whatever the person has git show, as git's status prints it.
pub(crate) fn uncommitted_blocking(dir: &Path) -> Result<Vec<String>, String> {
    let status = ["status", "--porcelain", "--untracked-files=normal"];
    let out =
        output_within(look(dir).args(status), LOCAL_LIMIT).map_err(|err| format!("git {err}"))?;
    if !out.status.success() {
        return Err(git_message(&out.stderr));
    }
    let said = String::from_utf8_lossy(&out.stdout);
    Ok(said.trim().lines().map(str::to_string).collect())
}

/// A fingerprint of the work in the checkout at `dir` that no commit holds:
/// equal before and after a turn exactly when the turn left it as it was, so
/// a checkout that was already dirty is measured by what the turn changed.
///
/// **An untracked file counts by its contents**, not only its name, which is
/// all the status and the diff carry of it: the step after a failed check
/// often fixes the very file the change before it created, and by name alone
/// that fix reads as no change at all.
// ponytail: every untracked file is read whole at each measure; a checkout
// with a large tree nobody ignores pays for it. Hash by size and mtime first
// if that is ever felt.
///
/// **FNV-1a, not std's hasher**: the digest is kept in a run's file and
/// compared after a restart, and std makes no promise that its hasher gives
/// the same answer from one Rust release to the next.
pub(crate) fn work_digest_blocking(dir: &Path) -> Result<String, String> {
    let mut work = Vec::new();
    let mut status = look(dir);
    status.args(["status", "--porcelain=v1", "-z", "--untracked-files=all"]);
    let status = output_within(&mut status, LOCAL_LIMIT);
    // `git diff` writes the refreshed index back even when told to take no
    // optional lock, so it is given a copy to refresh. With no index to copy
    // there is none for it to read either.
    let index = dir.join(super::run::read_blocking(
        dir,
        &["rev-parse", "--git-path", "index"],
    )?);
    let diff = with_index(|copy| {
        let _ = std::fs::copy(&index, copy);
        let mut diff = look(dir);
        diff.env("GIT_INDEX_FILE", copy)
            // git's own words alone: a program of the person's may say the
            // same of two changes, or take long over each.
            .args(["diff", "--no-ext-diff", "--no-textconv", "HEAD", "--binary"]);
        output_within(&mut diff, LOCAL_LIMIT)
    });
    for out in [status, diff] {
        let out = out.map_err(|err| format!("git {err}"))?;
        if !out.status.success() {
            return Err(git_message(&out.stderr));
        }
        // The length first, so where one output ends is part of the digest.
        work.extend_from_slice(&(out.stdout.len() as u64).to_le_bytes());
        work.extend_from_slice(&out.stdout);
    }
    let untracked = output_within(
        look(dir).args(["ls-files", "--others", "--exclude-standard", "-z"]),
        LOCAL_LIMIT,
    )
    .map_err(|err| format!("git {err}"))?;
    if !untracked.status.success() {
        return Err(git_message(&untracked.stderr));
    }
    for name in untracked
        .stdout
        .split(|b| *b == 0)
        .filter(|n| !n.is_empty())
    {
        // A file gone since it was listed reads as empty; the next measure
        // sees it gone from the status.
        let contents = std::fs::read(dir.join(raw_path(name))).unwrap_or_default();
        work.extend_from_slice(&crate::fnv1a(&contents).to_le_bytes());
    }
    Ok(format!("{:016x}", crate::fnv1a(&work)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf8_keeps_its_bytes() {
        use std::os::unix::ffi::OsStrExt as _;
        let st = parse_porcelain(b"? caf\xe9.txt\0");
        let name = std::ffi::OsStr::from_bytes(b"caf\xe9.txt");
        assert!(st.entries.contains_key(Path::new(name)));
    }

    /// **Reading the status writes nothing.** A plain `git status` refreshes
    /// the index and writes it back under `index.lock`, and an agent's
    /// `git commit` landing at that moment fails on the lock it finds.
    #[test]
    fn reading_the_status_leaves_the_index_alone() {
        let dir = std::env::temp_dir().join(format!("onehand-gitstat-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .args(args)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("f"), "a").unwrap();
        git(&["add", "f"]);
        git(&["commit", "-qm", "a"]);
        // Stat data the index no longer matches, which a refresh would record.
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(dir.join("f"))
            .unwrap()
            .set_modified(later)
            .unwrap();
        let index = || {
            std::fs::metadata(dir.join(".git/index"))
                .unwrap()
                .modified()
                .unwrap()
        };
        let before = index();

        assert!(read_blocking(&dir).is_some());
        assert_eq!(dirty_blocking(&dir), Ok(false));
        work_digest_blocking(&dir).unwrap();

        assert_eq!(index(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // `-z` output: NUL-terminated records; a rename's origPath is its own
    // following record (no `\t`, no quoting).
    const SAMPLE: &str = "# branch.oid 1234567890abcdef\0\
# branch.head main\0\
# branch.upstream origin/main\0\
# branch.ab +1 -0\0\
1 .M N... 100644 100644 100644 abc def src/lib.rs\0\
2 R. N... 100644 100644 100644 abc def R100 new.rs\0old.rs\0\
u UU N... 100644 100644 100644 100644 abc def ghi conflict.rs\0\
? untracked.txt\0";

    #[test]
    fn parses_branch_and_counts_all_entry_kinds() {
        let st = parse_porcelain(SAMPLE);
        assert_eq!(st.branch, "main");
        assert_eq!(st.changed, 4);
        assert_eq!(st.label(), "main · 4 changed");
        assert_eq!((st.ahead, st.behind), (1, 0));
        let st = parse_porcelain("# branch.head main\0# branch.ab +0 -3\0");
        assert_eq!((st.ahead, st.behind), (0, 3));
    }

    #[test]
    fn clean_tree_is_branch_only() {
        let out = "# branch.oid abc\0# branch.head trunk\0";
        let st = parse_porcelain(out);
        assert_eq!(st.branch, "trunk");
        assert_eq!(st.changed, 0);
        assert!(st.entries.is_empty());
        assert_eq!(st.label(), "trunk");
        assert_eq!((st.ahead, st.behind), (0, 0));
    }

    #[test]
    fn detached_head_passes_through() {
        let st = parse_porcelain("# branch.head (detached)\0? x\0");
        assert_eq!(st.branch, "(detached)");
        assert_eq!(st.label(), "(detached) · 1 changed");
    }

    #[test]
    fn entries_map_paths_to_change_kinds() {
        let st = parse_porcelain(SAMPLE);
        assert_eq!(
            st.file_change(Path::new("src/lib.rs")),
            Some(FileChange::Modified)
        );
        // A rename badges the *new* path, without the `\told.rs` tail.
        assert_eq!(
            st.file_change(Path::new("new.rs")),
            Some(FileChange::Renamed)
        );
        assert_eq!(
            st.file_change(Path::new("conflict.rs")),
            Some(FileChange::Conflicted)
        );
        assert_eq!(
            st.file_change(Path::new("untracked.txt")),
            Some(FileChange::Untracked)
        );
        assert_eq!(st.file_change(Path::new("absent.rs")), None);
    }

    #[test]
    fn paths_with_spaces_survive() {
        let st = parse_porcelain("1 .M N... 100644 100644 100644 abc def my dir/my file.rs\0");
        assert_eq!(
            st.file_change(Path::new("my dir/my file.rs")),
            Some(FileChange::Modified)
        );
    }

    #[test]
    fn non_ascii_paths_survive_raw() {
        // Under `-z` git never C-quotes, so a Vietnamese filename arrives raw.
        let st = parse_porcelain("1 .M N... 100644 100644 100644 abc def docs/tệp.txt\0");
        assert_eq!(
            st.file_change(Path::new("docs/tệp.txt")),
            Some(FileChange::Modified)
        );
    }

    #[test]
    fn staged_letters_classify_too() {
        let st = parse_porcelain("1 A. N... 000000 100644 100644 0000 abc staged.rs\0");
        assert_eq!(
            st.file_change(Path::new("staged.rs")),
            Some(FileChange::Added)
        );
        let st = parse_porcelain("1 .D N... 100644 100644 000000 abc 0000 gone.rs\0");
        assert_eq!(
            st.file_change(Path::new("gone.rs")),
            Some(FileChange::Deleted)
        );
    }

    #[test]
    fn rebase_scopes_entries_to_a_subdir_root() {
        // A root at `crates/foo` inside a monorepo: only its subtree survives,
        // keys become root-relative, and the count follows.
        let st = parse_porcelain(
            "# branch.head main\0\
             1 .M N... 100644 100644 100644 abc def crates/foo/src/lib.rs\0\
             ? crates/bar/x.txt\0",
        );
        let st = rebase_to_root(st, "crates/foo/");
        assert_eq!(st.changed, 1);
        assert_eq!(
            st.file_change(Path::new("src/lib.rs")),
            Some(FileChange::Modified)
        );
        assert_eq!(st.file_change(Path::new("x.txt")), None);
        // A toplevel root (empty prefix) is untouched.
        let st2 = parse_porcelain("# branch.head main\0? a.txt\0");
        let st2 = rebase_to_root(st2, "");
        assert_eq!(
            st2.file_change(Path::new("a.txt")),
            Some(FileChange::Untracked)
        );
    }

    #[test]
    fn dir_change_folds_to_the_most_severe() {
        let st = parse_porcelain(
            // `\u{0}` rather than `\0`: the next record starts with the digit
            // `1`, and `"\01"` reads like an octal escape in every other
            // language even though Rust has none.
            "? src/new.rs\u{0}1 .M N... 100644 100644 100644 abc def src/app/mod.rs\u{0}",
        );
        // Modified (in a subdir) outranks Untracked.
        assert_eq!(st.dir_change(Path::new("src")), Some(FileChange::Modified));
        assert_eq!(
            st.dir_change(Path::new("src/app")),
            Some(FileChange::Modified)
        );
        assert_eq!(st.dir_change(Path::new("tests")), None);
    }

    /// A diff program or a text converter of the person's is not run, whose
    /// words may be the same for two changes.
    #[test]
    fn the_work_digest_runs_no_diff_program() {
        let base = crate::project::testing::scratch("digest-own-diff");
        let git = crate::project::testing::git;
        git(&base, &["init", "-q", "-b", "main"]);
        git(&base, &["config", "user.email", "t@example.com"]);
        git(&base, &["config", "user.name", "T"]);
        std::fs::write(base.join(".gitattributes"), "a diff=same\n").unwrap();
        std::fs::write(base.join("a"), "1").unwrap();
        git(&base, &["add", "."]);
        git(&base, &["commit", "-qm", "one"]);
        for (key, program) in [
            ("diff.external", "echo"),
            ("diff.same.textconv", "echo same #"),
        ] {
            git(&base, &["config", key, program]);
            std::fs::write(base.join("a"), "2").unwrap();
            let two = work_digest_blocking(&base).unwrap();
            std::fs::write(base.join("a"), "3").unwrap();
            assert_ne!(two, work_digest_blocking(&base).unwrap(), "{key}");
            git(&base, &["config", "--unset", key]);
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The digest moves with any change no commit holds, a new file included,
    /// and comes back when the change is undone.
    #[test]
    fn the_work_digest_follows_uncommitted_changes() {
        let git = |dir: &Path, args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(dir)
                .args(args)
                .output()
                .expect("git must be installed to run this test")
        };
        let repo = std::env::temp_dir().join(format!("onehand-digest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "T"]);
        std::fs::write(repo.join("a.txt"), "x").unwrap();
        git(&repo, &["add", "a.txt"]);
        git(&repo, &["commit", "-qm", "one"]);

        let clean = work_digest_blocking(&repo).unwrap();
        std::fs::write(repo.join("a.txt"), "y").unwrap();
        let edited = work_digest_blocking(&repo).unwrap();
        assert_ne!(clean, edited);
        std::fs::write(repo.join("a.txt"), "z").unwrap();
        assert_ne!(
            edited,
            work_digest_blocking(&repo).unwrap(),
            "a second edit"
        );
        std::fs::write(repo.join("a.txt"), "x").unwrap();
        assert_eq!(clean, work_digest_blocking(&repo).unwrap());
        std::fs::write(repo.join("new.txt"), "n").unwrap();
        let created = work_digest_blocking(&repo).unwrap();
        assert_ne!(clean, created, "a new file");
        // The fix a failed check asks for, made to the file the change created.
        std::fs::write(repo.join("new.txt"), "fixed").unwrap();
        assert_ne!(
            created,
            work_digest_blocking(&repo).unwrap(),
            "an edit inside an untracked file"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }
}
