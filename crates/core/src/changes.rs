//! What a checkout holds now, against a point a person picks: the files that
//! differ, how, and the lines of those they opened.
//!
//! **It only looks**, and it knows nothing of agents: a file changed by a
//! shell, a terminal or another program shows as one an agent edited does.
//! The whole checkout is looked at, also where the project is a folder of
//! it, since work next door is work a person would want to know of.
//!
//! **A read says when nothing moved.** Each keeps what it saw (the status git
//! gave and the stamp of every file in it), and the next one that sees the
//! same stops there, one git in place of three.
//!
//! What happens next (when to read, which answer still counts) is
//! [`drive::ChangesDrive`]'s; its carrier is the Workbench mode that shows
//! them.

use crate::base::{Base, StartFrom};
use crate::cut::Noun;
use crate::diff::Row;
use crate::git::compare::{self, Contents, Differs, Letter, Said, Stamp, Status};
use crate::git::start::{self, Began, Since};
use crate::git::status::FileChange;
use crate::git::{branch, remote, repo};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

pub mod drive;

/// How many files are listed; the counts are of all of them.
pub const FILES_SHOWN: usize = 200;

/// How many lines of one file's diff are drawn.
pub const LINES_SHOWN: usize = 2000;

/// How many open files' lines one read brings up to date, and how much of
/// them on disk; the rest wait for the next.
const FILES_A_READ: usize = 20;
const BYTES_A_READ: u64 = 4 << 20;

/// How much of the untracked files one read counts the lines of.
const COUNTED_A_READ: u64 = 16 << 20;

/// What the checkout is compared from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Comparison {
    /// The commit checked out.
    #[default]
    Uncommitted,
    /// Where the work left the project's base branch.
    Base,
    /// Where the checkout stood as the session on screen was sent its first
    /// prompt.
    Session,
}

impl Comparison {
    pub const ALL: [Self; 3] = [Self::Uncommitted, Self::Base, Self::Session];

    /// Its name, `base` being the base branch's, where it is known.
    pub fn name(self, base: Option<&str>) -> String {
        match self {
            Self::Uncommitted => "Uncommitted".to_string(),
            Self::Base => format!("Against {}", base.unwrap_or("the base branch")),
            Self::Session => "Since the session started".to_string(),
        }
    }

    /// Said where nothing differs.
    pub fn nothing(self, base: Option<&str>) -> String {
        match self {
            Self::Uncommitted => "No uncommitted changes".to_string(),
            Self::Base => format!("No changes against {}", base.unwrap_or("the base branch")),
            Self::Session => "No changes since the session started".to_string(),
        }
    }

    /// What it counts in that its name does not say.
    pub fn caveat(self) -> Option<&'static str> {
        match self {
            Self::Uncommitted | Self::Base => None,
            // Only the commit is kept of then, never the files.
            Self::Session => Some("Includes changes that were uncommitted when it started"),
        }
    }
}

/// Why there is nothing to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The folder is in no repository.
    NoRepository,
    /// Nobody chose a base, and none is known here.
    NoBase,
    /// The base branch has no copy here.
    BaseNotHere(String),
    /// The base branch shares no commit with what is checked out.
    NothingShared(String),
    /// No session is on screen.
    NoSession,
    /// The session on screen was sent nothing yet.
    NotStarted,
    /// Nobody kept when it was.
    StartUnknown,
    /// Its agent works in a copy on a host.
    OnHost,
    /// It started in another checkout.
    OtherCheckout,
    /// What is checked out does not build on the commit it started from.
    StartGone,
    /// Some of what was committed since was not committed here.
    Elsewhere,
    /// git's log does not go back to its start.
    NoLog,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRepository => f.write_str("This project is not in a git repository"),
            Self::NoBase => f.write_str(crate::base::NO_BASE),
            Self::BaseNotHere(name) => write!(f, "There is no copy of {name} here yet"),
            Self::NothingShared(name) => write!(f, "No commit is shared with {name}"),
            Self::NoSession => f.write_str("No session is on screen"),
            Self::NotStarted => f.write_str("The session was sent nothing yet"),
            Self::StartUnknown => f.write_str("When the session started was not kept"),
            Self::OnHost => f.write_str("The session works in its host's copy"),
            Self::OtherCheckout => f.write_str("The session started in another checkout"),
            Self::StartGone => f.write_str(
                "What is checked out does not build on the commit the session started from",
            ),
            Self::Elsewhere => f.write_str("This checkout now holds commits made elsewhere"),
            Self::NoLog => {
                f.write_str("Git's log of this checkout does not go back to the session's start")
            }
        }
    }
}

/// What to know of a file besides its badge and its lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    NowExecutable,
    NoLongerExecutable,
    NowLink,
    NoLongerLink,
    Submodule,
    /// A submodule on the same commit, with changes of its own.
    InsideSubmodule,
    /// An untracked repository.
    Repository,
    /// Staged, and the disk since put back as the commit has it.
    StagedThenUndone,
    /// Taken out of the index and left on disk.
    NoLongerTracked,
}

impl Note {
    pub fn words(self) -> &'static str {
        match self {
            Self::NowExecutable => "Now executable",
            Self::NoLongerExecutable => "No longer executable",
            Self::NowLink => "Now a symbolic link",
            Self::NoLongerLink => "No longer a symbolic link",
            Self::Submodule => "Submodule",
            Self::InsideSubmodule => "Submodule with changes inside",
            Self::Repository => "A repository of its own",
            Self::StagedThenUndone => "Staged, then undone on disk",
            Self::NoLongerTracked => "No longer tracked, still on disk",
        }
    }
}

/// The lines a file's change added and removed, or why they are not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lines {
    Counted {
        added: usize,
        removed: usize,
    },
    Binary,
    TooLarge,
    /// One of the two; git does not say which of a file no longer here.
    BinaryOrTooLarge,
    /// Its turn to be counted has not come.
    NotYet,
    /// It has none, being no file.
    None,
}

impl Lines {
    const NO_LINES: Self = Self::Counted {
        added: 0,
        removed: 0,
    };

    /// Why it has no diff to open, in words; none where it may have.
    pub fn words(self) -> Option<&'static str> {
        match self {
            Self::Binary => Some("Binary"),
            Self::TooLarge => Some("Too large to show"),
            Self::BinaryOrTooLarge => Some("Binary or too large to show"),
            Self::Counted { .. } | Self::NotYet | Self::None => None,
        }
    }
}

/// One state of one file against one commit: equal to another exactly when
/// neither moved. Equal counts of lines say nothing of the kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    from: String,
    was: Option<PathBuf>,
    modes: (u32, u32),
    disk: Option<Stamp>,
}

impl Version {
    /// Whether the file on disk is as it was at `other`, whatever each is
    /// compared from.
    pub fn same_on_disk(&self, other: &Self) -> bool {
        self.disk == other.disk
    }
}

/// A file that differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Its path from the checkout's top.
    pub path: PathBuf,
    /// What it was called, renamed.
    pub was: Option<PathBuf>,
    pub change: FileChange,
    pub note: Option<Note>,
    pub lines: Lines,
    pub version: Version,
}

impl File {
    /// Whether it has lines to open onto.
    pub fn opens(&self) -> bool {
        match self.lines {
            Lines::Counted { added, removed } => {
                added + removed > 0 || self.change == FileChange::Conflicted
            }
            Lines::NotYet => true,
            Lines::Binary | Lines::TooLarge | Lines::BinaryOrTooLarge | Lines::None => false,
        }
    }

    /// Whether it is new, so its lines are its content rather than a change
    /// to it.
    pub fn is_new(&self) -> bool {
        match self.change {
            FileChange::Added | FileChange::Untracked => true,
            FileChange::Modified
            | FileChange::Deleted
            | FileChange::Renamed
            | FileChange::Conflicted => false,
        }
    }
}

/// The checkout a project's folder is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub top: PathBuf,
    /// The project's folder from the top; empty where it is the top.
    pub within: PathBuf,
    /// The default branch of `origin`, as last known here.
    default: Option<Base>,
}

impl Place {
    /// Whose changes are shown: everybody's, in the whole checkout.
    pub fn scope(&self) -> String {
        let name = |path: &Path| match path.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => path.display().to_string(),
        };
        match self.within.as_os_str().is_empty() {
            true => "Everything changed in this checkout, whoever changed it".to_string(),
            false => format!(
                "Everything changed in {}, not only in {}",
                name(&self.top),
                self.within.display()
            ),
        }
    }

    /// The branch work here is compared with, `from` being where the
    /// project's new work starts.
    fn base(&self, from: &StartFrom) -> Option<Base> {
        match from {
            StartFrom::Branch(base) => Some(base.clone()),
            StartFrom::Default => self.default.clone(),
            // Picked for one piece of new work, never a project's own.
            StartFrom::Current | StartFrom::Kept(_) => None,
        }
    }
}

/// What the lines of the whole list come to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    /// Files with lines nobody counted: binary ones and those too large.
    pub unread: usize,
    /// Files whose turn has not come.
    pub not_yet: usize,
}

impl Totals {
    fn of(files: &BTreeMap<PathBuf, File>) -> Self {
        let mut totals = Self {
            files: files.len(),
            ..Self::default()
        };
        for file in files.values() {
            totals.tally(file.lines, usize::saturating_add);
        }
        totals
    }

    /// Put `lines` in the counts, or take them out, as `by` says.
    fn tally(&mut self, lines: Lines, by: fn(usize, usize) -> usize) {
        match lines {
            Lines::Counted { added, removed } => {
                self.added = by(self.added, added);
                self.removed = by(self.removed, removed);
            }
            Lines::Binary | Lines::TooLarge | Lines::BinaryOrTooLarge => {
                self.unread = by(self.unread, 1)
            }
            Lines::NotYet => self.not_yet = by(self.not_yet, 1),
            Lines::None => {}
        }
    }

    /// What the counts leave out, or nothing where they are exact.
    pub fn left_out(&self) -> Option<String> {
        let unread = (self.unread > 0).then(|| format!("{} binary or too large", self.unread));
        let not_yet = (self.not_yet > 0).then(|| format!("{} not counted yet", self.not_yet));
        let said: Vec<String> = unread.into_iter().chain(not_yet).collect();
        (!said.is_empty()).then(|| said.join(", "))
    }
}

/// The files that differ, as one read found them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing {
    pub place: Place,
    pub comparison: Comparison,
    /// The base branch, where one is known.
    pub base: Option<String>,
    /// By path, [`FILES_SHOWN`] at most.
    pub files: Vec<File>,
    pub totals: Totals,
    seen: Seen,
}

/// What a read saw, which tells the next one whether anything moved.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    from: String,
    /// The commit checked out, which `from` was found for.
    head: Option<String>,
    status: Vec<u8>,
    /// Of every file the status or the list names: one the list alone names
    /// moved while it was made, or differs from a base and not from `HEAD`.
    stamps: HashMap<PathBuf, Option<Stamp>>,
    /// Every stamp can be told from a later one, and every file is counted.
    settled: bool,
    /// What each untracked file came to, kept while its stamp holds.
    counted: HashMap<PathBuf, (Stamp, Lines)>,
}

/// The lines of one open file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text {
    pub version: Version,
    /// Whether the version can be told from a later one.
    settled: bool,
    pub rows: Vec<Row>,
}

impl Text {
    /// What its lines come to.
    fn lines(&self) -> Lines {
        let (mut added, mut removed) = (0, 0);
        for row in &self.rows {
            match row {
                Row::Added(_) => added += 1,
                Row::Removed(_) => removed += 1,
                Row::Context(_) | Row::Skipped(_) => {}
            }
        }
        Lines::Counted { added, removed }
    }

    /// The lines drawn, and how many are left out.
    pub fn shown(&self) -> (&[Row], usize) {
        let shown = self.rows.len().min(LINES_SHOWN);
        (&self.rows[..shown], self.rows.len() - shown)
    }
}

/// What to read.
#[derive(Debug, Clone)]
pub struct Ask {
    pub(crate) root: PathBuf,
    pub(crate) comparison: Comparison,
    /// Where the project's new work starts.
    pub(crate) base: StartFrom,
    /// When the session on screen began; none with none on screen.
    pub(crate) session: Option<Began>,
    /// What the last read of this found, if anything is kept of it.
    pub(crate) before: Option<Arc<Listing>>,
    /// The files whose lines are shown, those on screen first, each with
    /// the version held of it when it can still be told from a later one.
    pub(crate) open: Vec<(PathBuf, Option<Version>)>,
}

/// What a read found.
#[derive(Debug)]
pub struct Reading {
    /// The files, or none where they are as before.
    pub(crate) listing: Option<Arc<Listing>>,
    /// The lines of the open files that were out of date.
    pub(crate) texts: Vec<(PathBuf, Text)>,
}

/// Why a read found nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    Refused(Refusal),
    /// git failed, which it does for a file taken away while it looks.
    Failed(String),
}

impl From<String> for Miss {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

/// Read what `ask` asks for, and how long it took. Blocking.
pub fn read_blocking(ask: &Ask) -> (Result<Reading, Miss>, Duration) {
    let began = Instant::now();
    (read(ask), began.elapsed())
}

fn read(ask: &Ask) -> Result<Reading, Miss> {
    let place = match &ask.before {
        Some(before) => before.place.clone(),
        None => place_blocking(&ask.root)?,
    };
    let status = compare::status_blocking(&place.top)?;
    let base = place.base(&ask.base).map(|base| base.to_string());
    let from = from_blocking(ask, &place, &status)?;
    // Taken before anything is read of the files: a write that lands later
    // leaves another stamp, and the next read sees it.
    let now = SystemTime::now();
    let before = ask.before.as_ref().map(|before| &before.seen.stamps);
    let mut stamps: HashMap<PathBuf, Option<Stamp>> = status
        .paths
        .keys()
        .chain(before.into_iter().flat_map(HashMap::keys))
        .map(|path| (path.clone(), Stamp::of(&place.top.join(path))))
        .collect();
    let same = ask.before.as_ref().filter(|before| {
        let seen = &before.seen;
        seen.settled
            && before.comparison == ask.comparison
            && before.base == base
            && seen.from == from
            && seen.status == status.raw
            && seen.stamps == stamps
    });
    let mut listing = match same {
        Some(before) => before.clone(),
        None => {
            let differs = compare::list_blocking(&place.top, &from)?;
            let counted = ask.before.as_ref().map(|before| &before.seen.counted);
            let (files, counted) = files(&place.top, ask, &from, differs, &status, counted);
            let totals = Totals::of(&files);
            stamps.retain(|path, _| status.paths.contains_key(path) || files.contains_key(path));
            for (path, file) in &files {
                stamps.entry(path.clone()).or_insert(file.version.disk);
            }
            let settled = totals.not_yet == 0
                && !stamps
                    .values()
                    .flatten()
                    .any(|stamp| stamp.just_written(now));
            let mut files: Vec<File> = files.into_values().take(FILES_SHOWN).collect();
            for file in &mut files {
                sort_unread(&place.top, file);
            }
            Arc::new(Listing {
                comparison: ask.comparison,
                base,
                files,
                totals,
                seen: Seen {
                    from: from.clone(),
                    head: status.head,
                    status: status.raw,
                    stamps,
                    settled,
                    counted,
                },
                place,
            })
        }
    };
    let texts = texts_blocking(&listing, &from, &ask.open, now)?;
    let agreed = agree(&mut listing, &texts);
    Ok(Reading {
        listing: (same.is_none() || !agreed).then_some(listing),
        texts: texts
            .into_iter()
            .filter_map(|(path, text)| Some((path, text?)))
            .collect(),
    })
}

/// Have the list count each file as its text does, the later look of the
/// two, and say whether it already did. `None` is a file too large to read.
fn agree(listing: &mut Arc<Listing>, texts: &[(PathBuf, Option<Text>)]) -> bool {
    let mut agreed = true;
    for (path, text) in texts {
        let Some(at) = listing.files.iter().position(|file| file.path == *path) else {
            continue;
        };
        let lines = text.as_ref().map_or(Lines::TooLarge, Text::lines);
        let was = listing.files[at].lines;
        if was == lines {
            continue;
        }
        agreed = false;
        let listing = Arc::make_mut(listing);
        listing.files[at].lines = lines;
        listing.totals.tally(was, usize::saturating_sub);
        listing.totals.tally(lines, usize::saturating_add);
        // It moved between the two looks, so the next read looks anew; one
        // too large stays so.
        listing.seen.settled &= lines == Lines::TooLarge;
    }
    agreed
}

/// The checkout `root` is in.
fn place_blocking(root: &Path) -> Result<Place, Miss> {
    let top = repo::repo_of_blocking(root)?
        .ok_or(Miss::Refused(Refusal::NoRepository))?
        .top;
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let within = root.strip_prefix(&top).unwrap_or("".as_ref()).to_path_buf();
    let default = remote::kept_default_blocking(&top).map(Base::origin);
    Ok(Place {
        top,
        within,
        default,
    })
}

/// The commit or tree compared from.
fn from_blocking(ask: &Ask, place: &Place, status: &Status) -> Result<String, Miss> {
    match ask.comparison {
        Comparison::Uncommitted => match &status.head {
            Some(head) => Ok(head.clone()),
            None => Ok(compare::empty_tree_blocking(&place.top)?),
        },
        Comparison::Base => {
            let refused = |why: Refusal| Err(Miss::Refused(why));
            let Some(base) = place.base(&ask.base) else {
                return refused(Refusal::NoBase);
            };
            let kept = match &base.remote {
                Some(remote) => format!("refs/remotes/{remote}/{}", base.branch),
                None => format!("refs/heads/{}", base.branch),
            };
            if status.head.is_none() {
                return refused(Refusal::NothingShared(base.to_string()));
            }
            match compare::merge_base_blocking(&place.top, &kept) {
                Ok(Some(from)) => Ok(from),
                Ok(None) => refused(Refusal::NothingShared(base.to_string())),
                Err(why) => match branch::commit_blocking(&place.top, &kept) {
                    Ok(_) => Err(Miss::Failed(why)),
                    Err(_) => refused(Refusal::BaseNotHere(base.to_string())),
                },
            }
        }
        Comparison::Session => {
            // It moves only with the commit checked out.
            let before = ask.before.as_ref().map(|before| &before.seen);
            if let Some(seen) = before.filter(|seen| seen.head == status.head) {
                return Ok(seen.from.clone());
            }
            let why = match &ask.session {
                None => Refusal::NoSession,
                Some(Began::NotYet) => Refusal::NotStarted,
                Some(Began::Unknown) => Refusal::StartUnknown,
                Some(Began::OnHost) => Refusal::OnHost,
                Some(Began::At(at)) => {
                    match start::since_blocking(&place.top, at, status.head.as_deref())? {
                        Since::From(Some(from)) => return Ok(from),
                        Since::From(None) => return Ok(compare::empty_tree_blocking(&place.top)?),
                        Since::OtherCheckout => Refusal::OtherCheckout,
                        Since::Gone => Refusal::StartGone,
                        Since::Elsewhere => Refusal::Elsewhere,
                        Since::NoLog => Refusal::NoLog,
                    }
                }
            };
            Err(Miss::Refused(why))
        }
    }
}

/// What each untracked file came to, by path, with the stamp it had.
type Counted = HashMap<PathBuf, (Stamp, Lines)>;

/// Every file to show, by path: what git found to differ, then what only the
/// status knows.
fn files(
    top: &Path,
    ask: &Ask,
    from: &str,
    differs: Vec<Differs>,
    status: &Status,
    before: Option<&Counted>,
) -> (BTreeMap<PathBuf, File>, Counted) {
    let version = |path: &Path, was: Option<&PathBuf>, modes| Version {
        from: from.to_string(),
        was: was.cloned(),
        modes,
        disk: Stamp::of(&top.join(path)),
    };
    let mut files = BTreeMap::new();
    let mut names = std::collections::HashSet::new();
    for file in differs {
        let said = status.paths.get(&file.path).copied().unwrap_or_default();
        names.extend(file.was.clone());
        let version = version(&file.path, file.was.as_ref(), file.modes);
        let made = differing(file, said, version);
        files.insert(made.path.clone(), made);
    }
    let (mut counted, mut room) = (Counted::new(), COUNTED_A_READ);
    for (path, said) in &status.paths {
        if files.contains_key(path) || (names.contains(path) && !said.untracked) {
            continue;
        }
        let version = version(path, None, (0, 0));
        let undone = said.staged && ask.comparison == Comparison::Uncommitted;
        let (change, note, lines) = if said.conflicted {
            (FileChange::Conflicted, None, Lines::NO_LINES)
        } else if said.repository {
            (FileChange::Untracked, Some(Note::Repository), Lines::None)
        } else if said.untracked {
            let lines = match (version.disk, before.and_then(|before| before.get(path))) {
                (None, _) => continue,
                (Some(disk), Some((then, lines))) if *then == disk => *lines,
                (Some(disk), _) => count(&top.join(path), disk, &mut room),
            };
            if let Some(disk) = version.disk.filter(|_| lines != Lines::NotYet) {
                counted.insert(path.clone(), (disk, lines));
            }
            (FileChange::Untracked, None, lines)
        } else if said.inside {
            let note = Some(Note::InsideSubmodule);
            (FileChange::Modified, note, Lines::None)
        } else if undone {
            let note = Some(Note::StagedThenUndone);
            (FileChange::Modified, note, Lines::None)
        } else {
            continue;
        };
        let file = File {
            path: path.clone(),
            was: None,
            change,
            note,
            lines,
            version,
        };
        files.insert(path.clone(), file);
    }
    (files, counted)
}

/// A file git found to differ, with what the status `said` of it.
fn differing(file: Differs, said: Said, version: Version) -> File {
    let (old, new) = file.modes;
    let submodule = old == compare::SUBMODULE || new == compare::SUBMODULE;
    let change = match (said.conflicted, file.letter) {
        (true, _) => FileChange::Conflicted,
        (false, Letter::Added) => FileChange::Added,
        (false, Letter::Deleted) => FileChange::Deleted,
        (false, Letter::Renamed) => FileChange::Renamed,
        (false, Letter::Modified | Letter::Retyped) => FileChange::Modified,
    };
    let untracked = said.untracked && file.letter == Letter::Deleted;
    let there = old != 0 && new != 0;
    let note = if submodule {
        Some(Note::Submodule)
    } else if untracked {
        Some(Note::NoLongerTracked)
    } else if there && old != new && new == compare::LINK {
        Some(Note::NowLink)
    } else if there && old != new && old == compare::LINK {
        Some(Note::NoLongerLink)
    } else if there && old != new && new == compare::EXECUTABLE {
        Some(Note::NowExecutable)
    } else if there && old != new && old == compare::EXECUTABLE {
        Some(Note::NoLongerExecutable)
    } else {
        None
    };
    let lines = match file.lines {
        _ if submodule || untracked => Lines::None,
        // Told to by its attributes, git diffs a file of any size.
        Some(_)
            if version
                .disk
                .is_some_and(|disk| disk.len > compare::FILE_BYTES) =>
        {
            Lines::TooLarge
        }
        Some((added, removed)) => Lines::Counted { added, removed },
        None => Lines::BinaryOrTooLarge,
    };
    File {
        path: file.path,
        was: file.was,
        change,
        note,
        lines,
        version,
    }
}

/// What the untracked file at `path` comes to, while there is `room` left to
/// read it in.
fn count(path: &Path, disk: Stamp, room: &mut u64) -> Lines {
    if disk.len <= compare::FILE_BYTES {
        if disk.len > *room {
            return Lines::NotYet;
        }
        *room -= disk.len;
    }
    match compare::contents_blocking(path) {
        Contents::Lines(lines) => Lines::Counted {
            added: lines.len(),
            removed: 0,
        },
        Contents::Binary => Lines::Binary,
        Contents::Large => Lines::TooLarge,
        Contents::Nothing => Lines::None,
    }
}

/// Tell a binary file from one too large, for one git counted no lines of,
/// by what is on disk now. One that is neither was too large before; what
/// stands where a deleted one was is no file of the checkout's.
fn sort_unread(top: &Path, file: &mut File) {
    let Some(disk) = file.version.disk else {
        return;
    };
    if file.lines == Lines::BinaryOrTooLarge && file.change != FileChange::Deleted {
        if disk.len > compare::FILE_BYTES {
            file.lines = Lines::TooLarge;
        } else if compare::binary_blocking(&top.join(&file.path)) {
            file.lines = Lines::Binary;
        }
    }
}

/// The lines of those of `open` that are out of date, as many as one read
/// takes, first first, and none for one that was too large before. One git
/// reads all of them git keeps.
fn texts_blocking(
    listing: &Listing,
    from: &str,
    open: &[(PathBuf, Option<Version>)],
    now: SystemTime,
) -> Result<Vec<(PathBuf, Option<Text>)>, Miss> {
    let mut room = BYTES_A_READ;
    let mut due: Vec<&File> = Vec::new();
    for (path, held) in open {
        let Some(file) = listing.files.iter().find(|file| file.path == *path) else {
            continue;
        };
        if !file.opens() || held.as_ref() == Some(&file.version) {
            continue;
        }
        let bytes = file.version.disk.map_or(0, |disk| disk.len);
        if due.len() == FILES_A_READ || (bytes > room && !due.is_empty()) {
            break;
        }
        room = room.saturating_sub(bytes);
        due.push(file);
    }
    let kept: Vec<(PathBuf, Option<PathBuf>)> = due
        .iter()
        .filter(|file| file.change != FileChange::Untracked)
        .map(|file| (file.path.clone(), file.was.clone()))
        .collect();
    let mut texts = compare::texts_blocking(&listing.place.top, from, &kept)?;
    let text = |file: &File| {
        let rows = match file.change {
            FileChange::Untracked => {
                match compare::contents_blocking(&listing.place.top.join(&file.path)) {
                    Contents::Lines(lines) => Some(lines.into_iter().map(Row::Added).collect()),
                    Contents::Large => None,
                    Contents::Binary | Contents::Nothing => Some(Vec::new()),
                }
            }
            FileChange::Modified
            | FileChange::Added
            | FileChange::Deleted
            | FileChange::Renamed
            | FileChange::Conflicted => match texts.remove(&file.path) {
                Some(rows) => rows,
                None => Some(Vec::new()),
            },
        };
        let text = rows.map(|rows| Text {
            version: file.version.clone(),
            settled: !file.version.disk.is_some_and(|disk| disk.just_written(now)),
            rows,
        });
        (file.path.clone(), text)
    };
    Ok(due.into_iter().map(text).collect())
}

/// What the list counts, in words: *1 file*, *12 files*.
pub fn files_said(count: usize) -> String {
    const FILES: Noun = Noun::new("file", "files");
    FILES.counted(count)
}

#[cfg(test)]
mod tests;
