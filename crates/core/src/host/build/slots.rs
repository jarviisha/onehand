//! How many builds a host runs at once: the file `max` in its slots folder,
//! read by each build's supervisor as it waits for a slot, so a change
//! reaches the builds already waiting.

use std::path::Path;

use super::shell::Shell;
use crate::host::ssh;
use crate::workspace::HostName;

/// The slots folder, relative to the host's home.
const SLOTS: &str = ".onehand-build/.slots";

/// The most a host runs at once: the supervisor looks at this many slots.
pub const MOST: u32 = 64;

/// Set how many builds `host` runs at once. A build already running keeps
/// its slot; one over the new count drains as it ends.
pub fn set_max_blocking(host: &HostName, max: u32) -> Result<(), String> {
    set_max_in(host, &home()?, max)
}

/// How many builds `host` runs at once: one when never set.
pub fn max_blocking(host: &HostName) -> Result<u32, String> {
    max_in(host, &home()?)
}

fn home() -> Result<std::path::PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "This machine has no home folder".to_string())
}

/// [`set_max_blocking`], `local` keeping its slots under `local_home`.
pub(crate) fn set_max_in(host: &HostName, local_home: &Path, max: u32) -> Result<(), String> {
    if max == 0 {
        return Err("At least one build runs at a time".into());
    }
    if max > MOST {
        return Err(format!("At most {MOST} builds run at a time"));
    }
    // Under the lock the supervisor counts under, written whole.
    let line = format!(
        "mkdir -p {d} && cd {d} && exec 7>>admit && \
         {{ command -v flock >/dev/null 2>&1 && flock 7 || :; }} && \
         echo {max} > max.tmp && mv max.tmp max",
        d = dir(host, local_home)?
    );
    let out = run(host, &line)?;
    match out.status.success() {
        true => Ok(()),
        false => Err(format!(
            "{} could not set how many builds run at once: {}",
            host.0,
            ssh::said(&out.stderr)
        )),
    }
}

/// [`max_blocking`], `local` keeping its slots under `local_home`.
pub(crate) fn max_in(host: &HostName, local_home: &Path) -> Result<u32, String> {
    let line = format!("cat {}/max 2>/dev/null; :", dir(host, local_home)?);
    let out = run(host, &line)?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .ok()
        .filter(|max| (1..=MOST).contains(max))
        .unwrap_or(1))
}

/// The slots folder as the host's shell is told it.
fn dir(host: &HostName, local_home: &Path) -> Result<String, String> {
    match host.addr().local {
        true => Shell::Posix.word(&local_home.join(SLOTS).display().to_string()),
        false => Ok(SLOTS.to_string()),
    }
}

fn run(host: &HostName, line: &str) -> Result<std::process::Output, String> {
    let addr = host.addr();
    let out = ssh::command(&addr, line)
        .output()
        .map_err(|e| format!("ssh: {e}"))?;
    ssh::unreached(&addr, &out.status, &out.stderr)?;
    Ok(out)
}
