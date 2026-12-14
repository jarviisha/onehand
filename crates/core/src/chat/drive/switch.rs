//! Switching the agent a live session runs on.

use crate::config::AgentSpec;
use std::path::PathBuf;

/// Where each side of a switch keeps its sessions, resolved to real paths by
/// the carrier, or why it could not be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Storage {
    pub from: Result<PathBuf, String>,
    pub to: Result<PathBuf, String>,
}

/// Whether `to` can load the session `from` is serving: the same built-in
/// agent, keeping its sessions in the same place.
pub fn continues_natively(from: &AgentSpec, to: &AgentSpec, storage: &Storage) -> bool {
    let same_agent = from.preset().is_some() && from.preset() == to.preset();
    match (&storage.from, &storage.to) {
        (Ok(a), Ok(b)) => same_agent && a == b,
        (Err(_), _) | (_, Err(_)) => false,
    }
}

#[cfg(test)]
mod tests;
