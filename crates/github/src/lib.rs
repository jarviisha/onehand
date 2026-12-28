//! GitHub, as a connector: issues and pull requests through the GitHub CLI.
//!
//! **`gh` is the whole API layer.** It carries the authentication, the API
//! version and the JSON, so there is no HTTP client here and no token in any
//! config. Every call is blocking and runs in the directory of the project it
//! is about, because that is how `gh` knows which repository is meant.

// Nothing here is `pub` unless the binary names it: `dead_code` stops at a
// `pub` item in a library, so one that lost its last caller looks exactly like
// a working feature.
#![warn(unreachable_pub)]

mod pulls;
mod remote;

use onehand_core::connector::{Check, Connector, PullRequest, RemoteIssue, SyncListing};
use onehand_core::git::remote::{
    NotPushed, fetch_blocking, fetch_from_blocking, is_gone, push_blocking, push_to_blocking,
};
use onehand_core::issues::Snapshot;
use onehand_core::merge::{Merging, Way};
use pulls::{FIELDS, MERGING_FIELDS, WAYS_FIELDS, merging, pull_request_at, pull_requests};
use remote::{github_remote, https_url, origin_url, ssh_resolve_blocking};
use serde::Deserialize;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

/// The GitHub connector. It holds nothing: `gh` holds the account, and the
/// checkout says which repository.
pub struct GitHub;

impl Connector for GitHub {
    fn name(&self) -> &'static str {
        "GitHub"
    }

    /// A repository whose `origin` is on GitHub. Read locally, before anything
    /// asks GitHub, so a project that can never be worked costs nothing per
    /// tick but this.
    fn account_blocking(&self) -> Result<String, String> {
        match account_blocking() {
            Account::SignedIn(login) => Ok(format!("Signed in as {login}, through gh")),
            other => Err(other.problem().unwrap_or_default()),
        }
    }

    fn serves_blocking(&self, root: &Path) -> Result<(), String> {
        github_remote(&origin_url(root)?, ssh_resolve_blocking)
    }

    fn default_branch_blocking(&self, root: &Path) -> Result<String, String> {
        let name = gh(
            root,
            &[
                "repo",
                "view",
                "--json",
                "defaultBranchRef",
                "-q",
                ".defaultBranchRef.name",
            ],
        )?;
        if name.is_empty() {
            Err("GitHub named no default branch for this repository.".to_string())
        } else {
            Ok(name)
        }
    }

    fn pull_request_for_blocking(
        &self,
        root: &Path,
        branch: &str,
    ) -> Result<Option<PullRequest>, String> {
        // `--state all`, because a PR merged or closed before the run is
        // settled is still the answer to "did it open one". The checks come in
        // the same call, so they are always the checks on the head it reports.
        // More than one, because a fork's pull requests on a branch of the same
        // name come back too, and are passed over.
        let json = gh(
            root,
            &[
                "pr", "list", "--head", branch, "--state", "all", "--limit", "20", "--json", FIELDS,
            ],
        )?;
        pull_requests(&json).map(|found| found.into_iter().next())
    }

    fn pull_request_at_blocking(
        &self,
        root: &Path,
        at: &str,
    ) -> Result<Option<PullRequest>, String> {
        // After `--`, so what a person typed is never an option.
        match gh(root, &["pr", "view", "--json", FIELDS, "--", at]) {
            Ok(json) => pull_request_at(&json).map(Some),
            // `gh` says one that is not there in words, as it does an issue.
            Err(why) if is_no_pull_request(&why) => Ok(None),
            Err(why) => Err(why),
        }
    }

    fn merging_blocking(&self, root: &Path, url: &str) -> Result<Option<Merging>, String> {
        let fields = format!("{FIELDS},{MERGING_FIELDS}");
        let said = match gh(root, &["pr", "view", "--json", &fields, "--", url]) {
            Ok(said) => said,
            Err(why) if is_no_pull_request(&why) => return Ok(None),
            Err(why) => return Err(why),
        };
        // Its own repository's ways, whichever `gh` works on here.
        let repository = url.split("/pull/").next().unwrap_or(url);
        let ways = gh(
            root,
            &["repo", "view", "--json", WAYS_FIELDS, "--", repository],
        )?;
        let mut read = merging(&said, &ways)?;
        read.queue = queues(root, repository, &read.into)?;
        Ok(Some(read))
    }

    fn close_pull_blocking(&self, root: &Path, url: &str) -> Result<(), String> {
        gh(root, &["pr", "close", "--", url]).map(drop)
    }

    fn merge_blocking(&self, root: &Path, url: &str, way: Way, head: &str) -> Result<(), String> {
        (gh(root, &merge_args(url, way, head)).map(drop)).map_err(|said| merge_refused(&said))
    }

    fn open_pull_requests_blocking(
        &self,
        root: &Path,
        branch: &str,
    ) -> Result<Vec<PullRequest>, String> {
        let args = [
            "pr", "list", "--head", branch, "--state", "open", "--limit", "20", "--json", FIELDS,
        ];
        gh(root, &args).and_then(|json| pull_requests(&json))
    }

    /// `gh` works on `upstream` where there is one, whatever `origin` is.
    fn pulls_elsewhere_blocking(&self, root: &Path) -> Result<bool, String> {
        let args = [
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "-q",
            ".nameWithOwner",
        ];
        let works_on = gh(root, &args)?;
        Ok(!names_repository(&origin_url(root)?, &works_on))
    }

    fn mark_ready_blocking(&self, root: &Path, number: u64) -> Result<(), String> {
        gh(root, &["pr", "ready", &number.to_string()]).map(drop)
    }

    /// The log of an Actions job, its last lines only: the failure is at the
    /// end, and a whole log is more than any prompt should carry. Asked of
    /// the job rather than its run, because `gh run view` holds every log
    /// back until the whole run is over, and a job that failed fast is
    /// repaired while its slower siblings still run. A status check that is
    /// not an Actions job has no log `gh` can read.
    fn check_log_blocking(&self, root: &Path, check: &Check) -> Result<String, String> {
        let job = check
            .link
            .as_deref()
            .and_then(|link| link.rsplit_once("/job/"))
            .map(|(_, job)| job.split(['?', '#', '/']).next().unwrap_or(job))
            .filter(|job| !job.is_empty() && job.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| {
                format!(
                    "{} is not an Actions job, so it has no log here.",
                    check.name
                )
            })?;
        // A job's log is coloured for a terminal, and `gh` refuses to print
        // escape sequences unless asked; they are stripped here instead, so
        // none reaches a prompt.
        let log = gh(
            root,
            &[
                "api",
                "--allow-escape-sequences",
                &format!("repos/{{owner}}/{{repo}}/actions/jobs/{job}/logs"),
            ],
        )?;
        Ok(last_lines(&without_escapes(&log), LOG_LINES))
    }

    fn open_pull_request_blocking(
        &self,
        root: &Path,
        branch: &str,
        into: Option<&str>,
        title: &str,
        body: &str,
    ) -> Result<(), String> {
        gh(root, &create_args(branch, into, title, body)).map(drop)
    }

    /// `git fetch` as ever, and over HTTPS with `gh`'s own sign-in where an
    /// ssh `origin` fails, for the reasons a push is tried again. A branch
    /// GitHub does not have is its answer whichever way it was asked.
    fn fetch_blocking(&self, root: &Path, branch: &str, cancel: &AtomicBool) -> Result<(), String> {
        fetch_blocking(root, "origin", branch, cancel).or_else(|over_origin| {
            let https = match is_gone(&over_origin) {
                true => None,
                false => https_origin(root),
            };
            let Some(url) = https else {
                return Err(over_origin);
            };
            fetch_from_blocking(root, (&url, GH_SIGN_IN), branch, cancel)
                .map_err(|why| both_ways(&over_origin, &why))
        })
    }

    /// `git push` as ever, and, when that fails on an ssh `origin`, over HTTPS
    /// with `gh`'s own sign-in. An ssh remote fails for an app opened from the
    /// desktop far more often than for a terminal — no agent reachable, a key
    /// behind a passphrase nobody is there to type — while the person running
    /// it has already signed `gh` in, which is all HTTPS needs. An https
    /// `origin` is not tried twice: there is nothing different to try.
    /// A push the forge turned down, as one behind the branch it would
    /// replace, is its answer whichever way it went, and is not tried again.
    fn push_blocking(
        &self,
        root: &Path,
        commit: &str,
        branch: &str,
        limit: Duration,
        cancel: &AtomicBool,
    ) -> Result<(), NotPushed> {
        let began = std::time::Instant::now();
        push_blocking(root, commit, branch, limit, cancel).or_else(|over_origin| {
            let https = match another_way(&over_origin) {
                true => https_origin(root),
                false => None,
            };
            let Some(url) = https else {
                return Err(over_origin);
            };
            let to = (url.as_str(), GH_SIGN_IN);
            // Both tries share the one limit.
            let left = limit.saturating_sub(began.elapsed());
            push_to_blocking(root, to, commit, branch, left, cancel)
                .map_err(|over_https| both_ways_pushed(&over_origin, over_https))
        })
    }

    fn issue_url_blocking(&self, root: &Path, key: &str) -> Result<String, String> {
        let url = gh(root, &["issue", "view", key, "--json", "url", "-q", ".url"])?;
        if url.is_empty() {
            Err(format!("GitHub gave no address for issue {key}."))
        } else {
            Ok(url)
        }
    }

    /// The open issues, then every issue changed since `since` — asked
    /// from a day before it, because the search takes a day and not a moment,
    /// and two clocks never quite agree. Listing more than changed costs a
    /// comparison; listing less loses an edit.
    fn issues_for_sync_blocking(
        &self,
        root: &Path,
        since: Option<u64>,
        limit: usize,
    ) -> Result<SyncListing, String> {
        let limit = limit.to_string();
        let list = |state: &str, search: Option<String>| {
            let search = search.map(|day| format!("updated:>={day}"));
            let mut args = vec!["issue", "list", "--state", state, "--limit", &limit];
            if let Some(search) = &search {
                args.extend(["--search", search.as_str()]);
            }
            args.extend(["--json", SYNC_FIELDS]);
            gh(root, &args).and_then(|json| remote_issues(&json))
        };
        // `all` and not `closed`: an issue reopened there is a change too, and
        // it may be past the end of a cut open list.
        let changed = match since {
            Some(since) => list("all", Some(day_of(since.saturating_sub(86_400))))?,
            None => Vec::new(),
        };
        Ok(SyncListing {
            open: list("open", None)?,
            changed,
        })
    }

    fn issue_blocking(&self, root: &Path, key: &str) -> Result<Option<RemoteIssue>, String> {
        match gh(root, &["issue", "view", key, "--json", SYNC_FIELDS]) {
            Ok(json) => remote_issues(&format!("[{json}]")).map(|mut found| found.pop()),
            // `gh` says an issue that is not there in words rather than with a
            // code of its own, and gone is an answer, not a failure.
            Err(why) if why.contains("Could not resolve to an issue") => Ok(None),
            Err(why) => Err(why),
        }
    }

    fn create_issue_blocking(&self, root: &Path, said: &Snapshot) -> Result<RemoteIssue, String> {
        let printed = gh(
            root,
            &[
                "issue",
                "create",
                "--title",
                &said.title,
                "--body",
                &said.body,
            ],
        )
        .map_err(create_unsure)?;
        let number = created_number(&printed).ok_or_else(|| {
            format!(
                "gh created an issue and did not say which: {printed}. Look on GitHub before \
                 publishing it again, or it will be there twice."
            )
        })?;
        let key = number.to_string();
        // Created bare and then brought up to what was asked for, so a label
        // that does not exist on the repository yet is made rather than
        // failing the whole issue.
        let bare = Snapshot {
            title: said.title.clone(),
            body: said.body.clone(),
            open: true,
            labels: Vec::new(),
        };
        // The issue exists from here on, so it is handed back whatever happens
        // next: failing now would leave it on GitHub with nothing linked to
        // it, and the next press of Publish would make a second. What it says
        // is what it was brought up to, and a sync sends the rest.
        let snapshot = match self.update_issue_blocking(root, &key, &bare, said) {
            Ok(()) => said.clone(),
            Err(_) => bare,
        };
        Ok(RemoteIssue {
            key,
            reference: format!("#{number}"),
            snapshot,
        })
    }

    fn update_issue_blocking(
        &self,
        root: &Path,
        key: &str,
        from: &Snapshot,
        to: &Snapshot,
    ) -> Result<(), String> {
        if let Some(args) = edit_args(key, from, to) {
            for label in to.labels.iter().filter(|l| !from.labels.contains(l)) {
                // A label has to exist on the repository before an issue can
                // carry it. Made here, and "already exists" is the common,
                // harmless answer.
                // After `--`, so a name that starts with a dash is a name.
                let _ = gh(root, &["label", "create", "--", label]);
            }
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            gh(root, &args)?;
        }
        if from.open != to.open {
            gh(
                root,
                &["issue", if to.open { "reopen" } else { "close" }, key],
            )?;
        }
        Ok(())
    }
}

/// How many lines of a failed job's log an agent is handed.
const LOG_LINES: usize = 80;

/// `text` without terminal escape sequences (`ESC [ … letter`, and any other
/// `ESC` with the character after it) or other control characters but line
/// breaks and tabs.
fn without_escapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                if chars.next() == Some('[') {
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() || c == '~' {
                            break;
                        }
                    }
                }
            }
            '\n' | '\t' => out.push(c),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// The last `n` lines of `text`.
fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// What a sync reads of an issue.
const SYNC_FIELDS: &str = "number,title,body,state,labels";

/// `gh issue list --json` with [`SYNC_FIELDS`] as issues a sync can compare.
fn remote_issues(json: &str) -> Result<Vec<RemoteIssue>, String> {
    #[derive(Deserialize)]
    struct Label {
        name: String,
    }
    #[derive(Deserialize)]
    struct Row {
        number: u64,
        title: String,
        #[serde(default)]
        body: String,
        state: String,
        #[serde(default)]
        labels: Vec<Label>,
    }
    let rows: Vec<Row> = serde_json::from_str(json)
        .map_err(|err| format!("gh printed something unreadable: {err}"))?;
    Ok(rows
        .into_iter()
        .map(|row| RemoteIssue {
            key: row.number.to_string(),
            reference: format!("#{}", row.number),
            snapshot: Snapshot {
                title: row.title,
                body: row.body,
                open: row.state.eq_ignore_ascii_case("open"),
                labels: row.labels.into_iter().map(|l| l.name).collect(),
            }
            .normalized(),
        })
        .collect())
}

/// The day `secs` since the epoch falls on, as `YYYY-MM-DD` in UTC — the form a
/// `gh` search's `updated:` takes. The civil-from-days count, written out
/// rather than taken from a date library for the one place it is needed.
fn day_of(secs: u64) -> String {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The number of the issue `gh issue create` just made: its URL is the last
/// thing it prints, and the number is the URL's last part.
fn created_number(printed: &str) -> Option<u64> {
    printed
        .lines()
        .rev()
        .find(|line| line.contains("/issues/"))?
        .trim()
        .rsplit('/')
        .next()?
        .parse()
        .ok()
}

/// The `gh issue edit` that takes issue `key` from `from` to `to`, sending only
/// the fields that differ, or `None` when nothing it carries does. Open and
/// closed are not its to change — that is `gh issue close` and `reopen`.
fn edit_args(key: &str, from: &Snapshot, to: &Snapshot) -> Option<Vec<String>> {
    let mut args: Vec<String> = ["issue", "edit", key].map(String::from).to_vec();
    if from.title != to.title {
        args.extend(["--title".into(), to.title.clone()]);
    }
    if from.body != to.body {
        args.extend(["--body".into(), to.body.clone()]);
    }
    let added: Vec<&str> = to
        .labels
        .iter()
        .filter(|l| !from.labels.contains(l))
        .map(String::as_str)
        .collect();
    let removed: Vec<&str> = from
        .labels
        .iter()
        .filter(|l| !to.labels.contains(l))
        .map(String::as_str)
        .collect();
    if !added.is_empty() {
        args.extend(["--add-label".into(), label_list(&added)]);
    }
    if !removed.is_empty() {
        args.extend(["--remove-label".into(), label_list(&removed)]);
    }
    (args.len() > 3).then_some(args)
}

/// `labels` as one value of a `gh` label flag, which reads its value as a
/// line of CSV: a name holding a comma or a quote is quoted, or it would be
/// read as two labels, or as none.
fn label_list(labels: &[&str]) -> String {
    labels
        .iter()
        .map(|label| match label.contains([',', '"']) {
            true => format!("\"{}\"", label.replace('"', "\"\"")),
            false => label.to_string(),
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// How long one `gh` call may take. Each is one API request; one that has not
/// answered in this long is stuck, not slow.
const GH_LIMIT: Duration = Duration::from_secs(60);

/// The credential helper that signs git in as `gh` is.
const GH_SIGN_IN: &str = "!gh auth git-credential";

/// `origin`'s address over HTTPS, when it is an ssh remote.
fn https_origin(root: &Path) -> Option<String> {
    https_url(&origin_url(root).ok()?, ssh_resolve_blocking)
}

/// What failed over `origin`, then over HTTPS.
fn both_ways(over_origin: &str, over_https: &str) -> String {
    format!("{over_origin}, and over HTTPS with gh's sign-in: {over_https}")
}

/// Whether a push that did not land is worth another way in: only where
/// GitHub was not reached. A hook here that said no would say it again.
fn another_way(why: &NotPushed) -> bool {
    match why {
        NotPushed::Unreached(_) => true,
        NotPushed::Behind(_)
        | NotPushed::TurnedDown(_)
        | NotPushed::Unsent(_)
        | NotPushed::OutOfTime(_)
        | NotPushed::CalledOff => false,
    }
}

/// What a push came to over HTTPS, after GitHub was not reached over `origin`:
/// as it was answered there, with both ways' words where there was no answer.
fn both_ways_pushed(over_origin: &NotPushed, over_https: NotPushed) -> NotPushed {
    let both = |why: String| both_ways(&over_origin.to_string(), &why);
    match over_https {
        NotPushed::Unreached(why) => NotPushed::Unreached(both(why)),
        NotPushed::OutOfTime(why) => NotPushed::OutOfTime(both(why)),
        answered @ (NotPushed::Behind(_)
        | NotPushed::TurnedDown(_)
        | NotPushed::Unsent(_)
        | NotPushed::CalledOff) => answered,
    }
}

/// Whether `gh` said there is no such pull request, as it does in words.
fn is_no_pull_request(said: &str) -> bool {
    said.contains("Could not resolve to a PullRequest")
}

/// Whether the branch `into` of the repository at the address `repository`
/// takes pull requests through a merge queue, which `gh` says only by its API.
fn queues(root: &Path, repository: &str, into: &str) -> Result<bool, String> {
    let mut parts = repository.trim_end_matches('/').rsplit('/');
    let (name, owner) = (parts.next(), parts.next());
    let asked = "query($o:String!,$n:String!,$b:String!){\
                 repository(owner:$o,name:$n){mergeQueue(branch:$b){id}}}";
    let args = [
        "api".to_string(),
        "graphql".to_string(),
        format!("-fquery={asked}"),
        format!("-fo={}", owner.unwrap_or_default()),
        format!("-fn={}", name.unwrap_or_default()),
        format!("-fb={into}"),
        "-q.data.repository.mergeQueue.id".to_string(),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    gh(root, &args).map(|id| !id.is_empty())
}

/// Why a merge was refused, of what `gh` `said`: it goes on to advise a shell
/// user on their next command, passing over the repository's rules among them.
fn merge_refused(said: &str) -> String {
    let advice = |line: &str| {
        [
            "To have the pull request",
            "To use administrator",
            "Run the following",
            "gh pr ",
        ]
        .into_iter()
        .any(|start| line.trim_start().starts_with(start))
    };
    let why: Vec<&str> = (said.lines().take_while(|line| !advice(line)))
        .map(|line| line.trim().trim_start_matches(['X', '✗', '!']).trim())
        .filter(|line| !line.is_empty())
        .collect();
    match why.is_empty() {
        true => said.trim().to_string(),
        false => why.join(" "),
    }
}

/// `gh`'s arguments merging the pull request at `url`, `way`, at `head` alone.
fn merge_args<'a>(url: &'a str, way: Way, head: &'a str) -> [&'a str; 7] {
    let way = match way {
        Way::Squash => "--squash",
        Way::Merge => "--merge",
        Way::Rebase => "--rebase",
    };
    ["pr", "merge", way, "--match-head-commit", head, "--", url]
}

/// Whether the remote `url` is of the repository `name`, *owner/name*. By its
/// path alone: its host may be an alias from the person's ssh settings.
fn names_repository(url: &str, name: &str) -> bool {
    let path = url.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = path.rsplit(['/', ':']);
    let (repo, owner) = (parts.next(), parts.next());
    let said = format!("{}/{}", owner.unwrap_or_default(), repo.unwrap_or_default());
    said.eq_ignore_ascii_case(name)
}

/// `gh`'s arguments opening a draft pull request from `branch` into `into`,
/// or into the default branch with none.
fn create_args<'a>(
    branch: &'a str,
    into: Option<&'a str>,
    title: &'a str,
    body: &'a str,
) -> Vec<&'a str> {
    let mut args = vec!["pr", "create", "--draft", "--head", branch];
    args.extend(into.into_iter().flat_map(|into| ["--base", into]));
    args.extend(["--title", title, "--body", body]);
    args
}

/// How long a question answered from this machine alone may take — the
/// project's remote, what an ssh alias stands for. Seconds is already slow.
const LOCAL_LIMIT: Duration = Duration::from_secs(10);

/// Run `gh` in `root` and hand back what it printed.
fn gh(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = onehand_core::process::output_within(
        Command::new("gh")
            .args(args)
            .current_dir(root)
            .env("GH_PROMPT_DISABLED", "1"),
        GH_LIMIT,
    )
    .map_err(|err| format!("gh {}: {err}", args[0]))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if said.is_empty() {
            format!("gh {} failed and said nothing about why.", args[0])
        } else {
            said
        })
    }
}

/// Why an issue could not be created, said so that a create cut off by its
/// limit is not taken for one that never happened: GitHub may have made it
/// before `gh` was stopped, and publishing again would make it twice.
fn create_unsure(why: String) -> String {
    match why.contains("did not finish") {
        true => format!(
            "{why}. The issue may have been created on GitHub anyway; look there before \
             publishing it again."
        ),
        false => why,
    }
}

/// What `gh` says about being signed in. Kept as its four cases rather than
/// read straight into a sentence, because each one has a different fix.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Account {
    /// `gh` is signed in, as this login.
    SignedIn(String),
    /// `gh` is not installed.
    Missing,
    /// `gh` is installed and signed in to nothing.
    SignedOut,
    /// `gh` could not get an answer from GitHub.
    Unreachable(String),
}

impl Account {
    /// Why onehand cannot act on GitHub, in words that say what to do about
    /// it; `None` when it can.
    fn problem(&self) -> Option<String> {
        match self {
            Self::SignedIn(_) => None,
            Self::Missing => Some(
                "the GitHub CLI (`gh`) is not installed, and onehand reaches GitHub \
                 through it"
                    .to_string(),
            ),
            Self::SignedOut => {
                Some("`gh` is not signed in to GitHub: run `gh auth login`".to_string())
            }
            Self::Unreachable(why) => Some(format!("could not reach GitHub: {why}")),
        }
    }
}

/// Ask `gh` who it is signed in as. Blocking, and bounded: one API request
/// that has not answered in a minute is stuck, not slow.
fn account_blocking() -> Account {
    // A `gh` that is not installed fails to start at all, which the bounded
    // runner reports as its own kind of failure rather than as a slow answer.
    let out = match onehand_core::process::output_within(
        Command::new("gh")
            .args(["api", "user", "--jq", ".login"])
            .env("GH_PROMPT_DISABLED", "1"),
        GH_LIMIT,
    ) {
        Ok(out) => out,
        Err(onehand_core::process::Failure::Missing) => return Account::Missing,
        Err(why) => return Account::Unreachable(format!("gh {why}")),
    };
    let login = String::from_utf8_lossy(&out.stdout).trim().to_string();
    match out.status.code() {
        Some(0) if !login.is_empty() => Account::SignedIn(login),
        // `gh` exits 4 when a command needs a login it does not have.
        Some(4) => Account::SignedOut,
        _ => Account::Unreachable(
            String::from_utf8_lossy(&out.stderr)
                .lines()
                .next()
                .unwrap_or("gh gave no reason")
                .trim()
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::remote::{remote_host, ssh_hostname};
    use super::*;
    use onehand_core::connector::{CheckState, PrState};

    #[test]
    fn a_job_log_loses_its_colours() {
        assert_eq!(
            without_escapes("\u{1b}[36;1mok\u{1b}[0m\r\nerror: \u{1b}[31mboom\u{1b}[0m\n"),
            "ok\nerror: boom\n"
        );
    }

    /// Only GitHub not being reached is worth another way in; where neither
    /// reached it both are said, and an answer from it stands alone.
    #[test]
    fn a_push_is_tried_over_https_only_where_github_was_not_reached() {
        let lost = |why: &str| NotPushed::Unreached(why.to_string());
        assert!(another_way(&lost("no key")));
        for said in [
            NotPushed::Behind("[rejected]".into()),
            NotPushed::TurnedDown("[remote rejected]".into()),
            NotPushed::Unsent("a hook said no".into()),
            NotPushed::OutOfTime("late".into()),
            NotPushed::CalledOff,
        ] {
            assert!(!another_way(&said), "{said:?}");
        }
        let said = both_ways_pushed(&lost("no key"), lost("not signed in"));
        let both = "no key, and over HTTPS with gh's sign-in: not signed in";
        assert_eq!(said, lost(both));
        let behind = NotPushed::Behind("[rejected]".to_string());
        assert_eq!(both_ways_pushed(&lost("no key"), behind.clone()), behind);
    }

    /// At the commit shown, and with nothing that passes over a rule.
    #[test]
    fn a_merge_names_its_commit_and_forces_nothing() {
        let args = merge_args("u", Way::Squash, "c").join(" ");
        assert_eq!(args, "pr merge --squash --match-head-commit c -- u");
    }

    #[test]
    fn a_merge_refused_says_why_and_not_how_to_pass_over_it() {
        let said = "X Pull request o/r#7 is not mergeable: the base branch policy prohibits \
                    the merge.\nTo have the pull request merged after all the requirements \
                    have been met, add the `--auto` flag.\nTo use administrator privileges \
                    to immediately merge the pull request, add the `--admin` flag.";
        assert_eq!(
            merge_refused(said),
            "Pull request o/r#7 is not mergeable: the base branch policy prohibits the merge."
        );
        assert_eq!(merge_refused("HTTP 502"), "HTTP 502");
    }

    #[test]
    fn a_pull_request_is_read_with_the_ways_to_merge_it() {
        let said = r#"{"url":"u","number":7,"title":"T","state":"OPEN","isDraft":false,
            "headRefOid":"c","mergeable":"MERGEABLE","reviewDecision":"REVIEW_REQUIRED",
            "headRefName":"fix","baseRefName":"main"}"#;
        let ways = r#"{"mergeCommitAllowed":true,"squashMergeAllowed":true,
            "rebaseMergeAllowed":false,"viewerDefaultMergeMethod":"SQUASH"}"#;
        let read = merging(said, ways).unwrap();
        assert_eq!(read.ways, [Way::Squash, Way::Merge]);
        assert!(read.unapproved);
        assert_eq!((read.from.as_str(), read.into.as_str()), ("fix", "main"));
        let free = said.replace("REVIEW_REQUIRED", "");
        assert!(!merging(&free, ways).unwrap().unapproved);
        assert!(!read.unsettled);
        let asked = said.replace("MERGEABLE", "UNKNOWN");
        assert!(merging(&asked, ways).unwrap().unsettled);
    }

    #[test]
    fn a_remote_names_its_repository_however_it_is_reached() {
        for url in [
            "git@github-work:Me/r.git",
            "https://github.com/me/r",
            "ssh://git@github.com:22/me/r.git/",
        ] {
            assert!(names_repository(url, "me/r"), "{url}");
            assert!(!names_repository(url, "them/r"), "{url}");
        }
    }

    #[test]
    fn a_pull_request_goes_into_the_branch_named_or_the_default() {
        let into = |into| create_args("x", into, "t", "b").join(" ");
        assert_eq!(
            into(Some("develop")),
            "pr create --draft --head x --base develop --title t --body b"
        );
        assert_eq!(into(None), "pr create --draft --head x --title t --body b");
    }

    #[test]
    fn a_rollup_reads_as_checks_that_pass_only_on_success() {
        let json = r#"[{"url":"u","number":7,"state":"OPEN","isDraft":true,"headRefOid":"abc",
            "mergeable":"CONFLICTING","reviewDecision":"","statusCheckRollup":[
            {"__typename":"CheckRun","name":"Build","status":"COMPLETED","conclusion":"SUCCESS",
             "detailsUrl":"https://github.com/o/r/actions/runs/1/job/42"},
            {"__typename":"CheckRun","name":"Lint","status":"COMPLETED","conclusion":"CANCELLED"},
            {"__typename":"CheckRun","name":"Test","status":"IN_PROGRESS","conclusion":""},
            {"__typename":"StatusContext","context":"ci/ext","state":"PENDING","targetUrl":""},
            {"__typename":"StatusContext","context":"ci/old","state":"ERROR"}]}]"#;
        let pr = pull_requests(json).unwrap().remove(0);
        assert_eq!((pr.number, pr.state, pr.draft), (7, PrState::Open, true));
        assert!(!pr.approved);
        assert!(pr.conflicting);
        let states: Vec<_> = pr
            .checks
            .iter()
            .map(|c| (c.name.as_str(), c.state))
            .collect();
        assert_eq!(
            states,
            [
                ("Build", CheckState::Passed),
                ("Lint", CheckState::Failed),
                ("Test", CheckState::Pending),
                ("ci/ext", CheckState::Pending),
                ("ci/old", CheckState::Failed),
            ]
        );
        assert_eq!(pr.checks[3].link, None, "an empty link is no link");
        assert_eq!(pull_requests("[]").unwrap(), Vec::new());
    }

    /// Found by its branch, a fork's is somebody else's; read by its address,
    /// it is the one asked for.
    #[test]
    fn a_forks_pull_request_is_read_only_by_its_address() {
        let row = |cross: bool, review: &str| {
            format!(
                r#"{{"url":"u","number":7,"state":"OPEN","isDraft":false,"headRefOid":"a",
                "isCrossRepository":{cross},"reviewDecision":"{review}"}}"#
            )
        };
        let listed = format!("[{},{}]", row(true, ""), row(false, "APPROVED"));
        let found = pull_requests(&listed).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].approved);
        assert_eq!(
            pull_request_at(&row(true, "REVIEW_REQUIRED"))
                .unwrap()
                .number,
            7
        );
        assert!(
            !pull_request_at(&row(true, "REVIEW_REQUIRED"))
                .unwrap()
                .approved
        );
    }

    /// A create stopped at its limit may have happened; the failure says so,
    /// and a refusal is left in its own words.
    #[test]
    fn a_create_cut_off_says_it_may_have_happened() {
        let cut = create_unsure("gh issue: did not finish within 60s and was stopped".into());
        assert!(cut.contains("may have been created"), "{cut}");
        let refused = create_unsure("GraphQL: title can't be blank".into());
        assert_eq!(refused, "GraphQL: title can't be blank");
    }

    #[test]
    fn an_ssh_origin_is_fetched_over_https_from_the_host_ssh_would_reach() {
        let alias = |host: &str| (host == "github-work").then(|| "github.com".to_string());
        assert_eq!(
            https_url("git@github-work:me/repo.git", alias).as_deref(),
            Some("https://github.com/me/repo.git")
        );
        assert_eq!(
            https_url("ssh://git@github.com:22/me/repo.git", |_| None).as_deref(),
            Some("https://github.com/me/repo.git")
        );
        // Already https: there is nothing different to try.
        assert_eq!(https_url("https://github.com/me/repo", |_| None), None);
    }

    #[test]
    fn a_moment_is_named_by_its_day_the_way_a_search_takes_it() {
        assert_eq!(day_of(0), "1970-01-01");
        assert_eq!(day_of(951_782_400), "2000-02-29");
        assert_eq!(day_of(1_700_000_000), "2023-11-14");
    }

    fn said(title: &str, body: &str, open: bool, labels: &[&str]) -> Snapshot {
        Snapshot {
            title: title.into(),
            body: body.into(),
            open,
            labels: labels.iter().map(|l| l.to_string()).collect(),
        }
    }

    #[test]
    fn issues_for_sync_are_read_with_their_state_and_labels() {
        let json = r#"[{"number":7,"title":"Crash","body":"a\r\nb","state":"OPEN","labels":[{"name":"bug"}]},
                       {"number":8,"title":"Old","state":"CLOSED","labels":[]}]"#;
        let found = remote_issues(json).unwrap();
        assert_eq!(found[0].key, "7");
        assert_eq!(found[0].reference, "#7");
        assert_eq!(found[0].snapshot, said("Crash", "a\nb", true, &["bug"]));
        assert!(!found[1].snapshot.open);
        assert!(remote_issues("nope").is_err());
    }

    #[test]
    fn a_created_issue_is_known_by_the_number_its_url_ends_in() {
        assert_eq!(
            created_number("Creating issue\nhttps://github.com/a/b/issues/123\n"),
            Some(123)
        );
        assert_eq!(created_number("nothing useful"), None);
    }

    #[test]
    fn a_label_with_a_comma_or_a_quote_stays_one_label() {
        assert_eq!(
            label_list(&["bug", "a,b", "say \"hi\""]),
            r#"bug,"a,b","say ""hi""""#
        );
    }

    #[test]
    fn an_edit_sends_only_what_changed() {
        let from = said("a", "x", true, &["bug", "old"]);
        assert_eq!(edit_args("7", &from, &from), None);
        let to = said("b", "x", true, &["bug", "new"]);
        assert_eq!(
            edit_args("7", &from, &to).unwrap(),
            [
                "issue",
                "edit",
                "7",
                "--title",
                "b",
                "--add-label",
                "new",
                "--remove-label",
                "old"
            ]
        );
        let only_body = said("a", "y", true, &["bug", "old"]);
        assert_eq!(
            edit_args("7", &from, &only_body).unwrap(),
            ["issue", "edit", "7", "--body", "y"]
        );
    }

    #[test]
    fn a_remote_names_its_host_in_every_form_git_accepts() {
        for url in [
            "https://github.com/jarviisha/onehand.git",
            "https://user:token@github.com/jarviisha/onehand",
            "git@github.com:jarviisha/onehand.git",
            "ssh://git@github.com/jarviisha/onehand.git",
            "ssh://git@github.com:22/jarviisha/onehand.git",
        ] {
            assert_eq!(remote_host(url), Some("github.com"), "{url}");
        }
        assert_eq!(remote_host("git@gitlab.com:a/b.git"), Some("gitlab.com"));
        assert_eq!(remote_host("/srv/git/local.git"), None);
    }

    #[test]
    fn only_a_github_remote_can_be_worked() {
        let none = |_: &str| None;
        assert_eq!(github_remote("https://github.com/a/b", none), Ok(()));
        let why = github_remote("git@gitlab.com:a/b.git", none).unwrap_err();
        assert!(
            why.contains("gitlab.com") && why.contains("not GitHub"),
            "{why}"
        );
        assert!(github_remote("/srv/git/local.git", none).is_err());
    }

    /// An ssh host alias — how one machine keeps two GitHub accounts apart — is
    /// whatever ssh's own configuration says it is, not the word in the URL.
    #[test]
    fn an_ssh_alias_is_judged_by_the_host_it_stands_for() {
        let config = |host: &str| (host == "github-work").then(|| "github.com".to_string());
        assert_eq!(github_remote("git@github-work:me/repo.git", config), Ok(()));
        assert_eq!(
            github_remote("ssh://git@github-work/me/repo.git", config),
            Ok(())
        );
        // An alias for somewhere else is still somewhere else, and says where.
        let elsewhere = |_: &str| Some("gitlab.com".to_string());
        let why = github_remote("git@work:me/repo.git", elsewhere).unwrap_err();
        assert!(why.contains("gitlab.com"), "{why}");
        // https has no alias to resolve.
        let never = |_: &str| -> Option<String> { panic!("https is not resolved through ssh") };
        assert!(github_remote("https://example.com/a/b", never).is_err());
    }

    #[test]
    fn ssh_names_the_host_an_alias_resolves_to() {
        let said = "user git\nhostname github.com\nport 22\n";
        assert_eq!(ssh_hostname(said), Some("github.com"));
        assert_eq!(ssh_hostname("port 22\n"), None);
    }

    #[test]
    fn a_github_account_that_cannot_be_used_says_what_to_do() {
        assert_eq!(Account::SignedIn("me".into()).problem(), None);
        assert!(
            Account::Missing
                .problem()
                .unwrap()
                .contains("not installed")
        );
        assert!(
            Account::SignedOut
                .problem()
                .unwrap()
                .contains("gh auth login"),
            "the fix is named"
        );
        assert!(
            Account::Unreachable("timeout".into())
                .problem()
                .unwrap()
                .contains("timeout")
        );
    }
}
