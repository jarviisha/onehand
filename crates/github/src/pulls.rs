//! Pull requests as `gh pr list --json` prints them: one opened from a
//! branch, or one by its address, each with its checks and its review.

use onehand_core::connector::{Check, CheckState, PrState, PullRequest};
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
