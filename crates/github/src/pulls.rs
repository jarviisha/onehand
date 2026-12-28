//! Pull requests as `gh pr list --json` prints them: one opened from a
//! branch, or one by its address, each with its checks and its review.

use onehand_core::connector::{Check, CheckState, PrState, PullRequest};
use onehand_core::merge::{Merging, Way};
use serde::Deserialize;

/// What a pull request is read by.
pub(super) const FIELDS: &str = "url,number,title,state,isDraft,headRefOid,mergeable,\
     statusCheckRollup,isCrossRepository,reviewDecision";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    context: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    conclusion: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    details_url: Option<String>,
    #[serde(default)]
    target_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    url: String,
    number: u64,
    #[serde(default)]
    title: String,
    state: String,
    is_draft: bool,
    head_ref_oid: String,
    #[serde(default)]
    mergeable: String,
    #[serde(default)]
    status_check_rollup: Vec<Entry>,
    #[serde(default)]
    is_cross_repository: bool,
    #[serde(default)]
    review_decision: Option<String>,
}

/// `gh pr list --json` with [`FIELDS`], a fork's left out.
pub(super) fn pull_requests(json: &str) -> Result<Vec<PullRequest>, String> {
    let rows: Vec<Row> = serde_json::from_str(json)
        .map_err(|err| format!("gh printed something unreadable: {err}"))?;
    // A fork's pull request on a branch of the same name is somebody else's:
    // the name is predictable from the issue, so anyone could open one.
    Ok(rows
        .into_iter()
        .filter(|row| !row.is_cross_repository)
        .map(read)
        .collect())
}

/// One row as a pull request.
///
/// A rollup holds two kinds of entry: an Actions check run, which has a
/// status and, once completed, a conclusion; and a commit status, which has a
/// state alone. Only success, neutral and skipped pass — a cancelled or timed
/// out check is no evidence the change works.
fn read(row: Row) -> PullRequest {
    let checks = row
        .status_check_rollup
        .into_iter()
        .map(|e| {
            let state = match (
                e.status.as_deref(),
                e.conclusion.as_deref(),
                e.state.as_deref(),
            ) {
                (Some(status), _, _) if status != "COMPLETED" => CheckState::Pending,
                (Some(_), Some("SUCCESS" | "NEUTRAL" | "SKIPPED"), _) => CheckState::Passed,
                (Some(_), _, _) => CheckState::Failed,
                (None, _, Some("SUCCESS")) => CheckState::Passed,
                (None, _, Some("PENDING" | "EXPECTED") | None) => CheckState::Pending,
                (None, _, Some(_)) => CheckState::Failed,
            };
            Check {
                name: e.name.or(e.context).unwrap_or_default(),
                state,
                link: e.details_url.or(e.target_url).filter(|l| !l.is_empty()),
            }
        })
        .collect();
    PullRequest {
        url: row.url,
        number: row.number,
        title: row.title,
        state: state(&row.state),
        draft: row.is_draft,
        approved: row.review_decision.as_deref() == Some("APPROVED"),
        head: row.head_ref_oid,
        conflicting: row.mergeable == "CONFLICTING",
        checks,
    }
}

/// `gh pr view --json` with [`FIELDS`]: the one asked for by a person or kept
/// by its address, a fork's too.
pub(super) fn pull_request_at(json: &str) -> Result<PullRequest, String> {
    serde_json::from_str(json)
        .map(read)
        .map_err(|err| format!("gh printed something unreadable: {err}"))
}

fn state(said: &str) -> PrState {
    match said {
        "MERGED" => PrState::Merged,
        "CLOSED" => PrState::Closed,
        _ => PrState::Open,
    }
}

/// What merging one asks for besides [`FIELDS`].
pub(super) const MERGING_FIELDS: &str = "headRefName,baseRefName";

/// What is asked of its repository.
pub(super) const WAYS_FIELDS: &str =
    "mergeCommitAllowed,squashMergeAllowed,rebaseMergeAllowed,viewerDefaultMergeMethod";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Branches {
    head_ref_name: String,
    base_ref_name: String,
    #[serde(default)]
    review_decision: Option<String>,
    #[serde(default)]
    mergeable: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ways {
    merge_commit_allowed: bool,
    squash_merge_allowed: bool,
    rebase_merge_allowed: bool,
    #[serde(default)]
    viewer_default_merge_method: Option<String>,
}

/// A pull request `said` by `gh pr view`, with the `ways` its repository
/// merges one, the person's own first.
pub(super) fn merging(said: &str, ways: &str) -> Result<Merging, String> {
    let odd = |err| format!("gh printed something unreadable: {err}");
    let branches: Branches = serde_json::from_str(said).map_err(odd)?;
    let ways: Ways = serde_json::from_str(ways).map_err(odd)?;
    let own = match ways.viewer_default_merge_method.as_deref() {
        Some("MERGE") => Way::Merge,
        Some("REBASE") => Way::Rebase,
        Some(_) | None => Way::Squash,
    };
    let mut allowed: Vec<Way> = [
        (ways.squash_merge_allowed, Way::Squash),
        (ways.merge_commit_allowed, Way::Merge),
        (ways.rebase_merge_allowed, Way::Rebase),
    ]
    .into_iter()
    .filter_map(|(allowed, way)| allowed.then_some(way))
    .collect();
    allowed.sort_by_key(|way| *way != own);
    let review = branches.review_decision.as_deref().unwrap_or_default();
    let pull = pull_request_at(said)?;
    Ok(Merging {
        // One merged or closed is worked out no more.
        unsettled: branches.mergeable == "UNKNOWN" && pull.state == PrState::Open,
        pull,
        queue: false,
        from: branches.head_ref_name,
        into: branches.base_ref_name,
        // With no rule asking for a review, GitHub says nothing of one.
        unapproved: !matches!(review, "" | "APPROVED"),
        ways: allowed,
    })
}
