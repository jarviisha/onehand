//! A routed program an agent names by its path: `/usr/bin/cargo build`, or
//! `make CARGO=/usr/bin/cargo`. Named so, it never meets its shim, which
//! stands only on PATH, and runs on this machine; onehand cannot stop it, so
//! it says it, once it knows where the command would have gone.

use std::path::Path;

use super::{would_route, Machine};
use crate::host::build::cli::project_of_blocking;
use crate::workspace::HostName;

/// A routed program a command names by its path.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Bypass {
    pub program: String,
    /// The words after it, or `None` when it is named through a variable
    /// (`CARGO=/usr/bin/cargo`), whose words are another program's to give.
    pub args: Option<Vec<String>>,
}

/// Programs that run the command after them, as their own words.
const WRAPPERS: &[&str] = &["env", "exec", "command", "time", "nice", "nohup", "sudo"];

/// Shells whose `-c` word is a command line of its own.
const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash"];

/// The first of `programs` that `command`, a shell command line as the agent
/// wrote it, names by a path: as a command's program, or as the value of a
/// `NAME=` word. A path given as an argument (`ls /usr/bin/cargo`) is not
/// one, and neither is anything a script or a Makefile runs.
pub(crate) fn named_by_path(command: &str, programs: &[String]) -> Option<Bypass> {
    simple_commands(command)
        .iter()
        .find_map(|words| in_command(words, programs))
}

/// What one simple command, as words, names by a path.
fn in_command(words: &[String], programs: &[String]) -> Option<Bypass> {
    let routed = |word: &str| -> Option<String> {
        let name = Path::new(word).file_name()?.to_str()?;
        (word.contains('/') && programs.iter().any(|p| p == name)).then(|| name.to_string())
    };
    let through_variable = |word: &String| {
        let (name, value) = word.split_once('=')?;
        let program = (!name.is_empty() && !name.contains('/')).then(|| routed(value))??;
        Some(Bypass {
            program,
            args: None,
        })
    };
    let mut rest = words;
    // Leading `NAME=value` words and wrappers come before the program.
    while let Some((first, after)) = rest.split_first() {
        if let Some(bypass) = through_variable(first) {
            return Some(bypass);
        }
        let assignment = first.contains('=') && !first.starts_with('-');
        if !assignment && !WRAPPERS.contains(&first.as_str()) {
            break;
        }
        rest = after;
    }
    let (program, args) = rest.split_first()?;
    if let Some(program) = routed(program) {
        return Some(Bypass {
            program,
            args: Some(args.to_vec()),
        });
    }
    let shell = Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SHELLS.contains(&name));
    if shell {
        let script = args
            .iter()
            .position(|word| word.starts_with('-') && !word.starts_with("--") && word.contains('c'))
            .and_then(|at| args.get(at + 1));
        if let Some(bypass) = script.and_then(|line| named_by_path(line, programs)) {
            return Some(bypass);
        }
    }
    args.iter().find_map(through_variable)
}

/// `line` cut into simple commands, each its words with the quotes taken
/// off: cut at `;`, `|`, `&`, a new line, a bracket or a backtick outside
/// quotes. Enough to find a program's name, not a shell.
fn simple_commands(line: &str) -> Vec<Vec<String>> {
    let (mut commands, mut words, mut word) = (Vec::new(), Vec::new(), None::<String>);
    let mut quote = None;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.get_or_insert_with(String::new).push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_with(String::new);
            }
            (None, c) if c.is_whitespace() || ";|&()`\n".contains(c) => {
                words.extend(word.take());
                if !c.is_whitespace() || c == '\n' {
                    commands.push(std::mem::take(&mut words));
                }
            }
            (None, c) => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    commands.push(words);
    commands.retain(|words| !words.is_empty());
    commands
}

/// Where a command of a session working in `cwd` would have gone, named
/// plainly: what the session's agent runtime is given to ask.
pub fn host_of(cwd: std::path::PathBuf) -> crate::acp::HostOf {
    std::sync::Arc::new(move |program: &str, args: Option<&[String]>| {
        let bypass = Bypass {
            program: program.to_string(),
            args: args.map(<[String]>::to_vec),
        };
        host_of_blocking(&cwd, &bypass).map(|host| host.0)
    })
}

/// The build host `bypass` would have gone to from `cwd`, named plainly, as
/// the switch, the project's pick and its routed commands stand now; `None`
/// where it would have run here anyway. Blocking: it finds the project.
fn host_of_blocking(cwd: &Path, bypass: &Bypass) -> Option<HostName> {
    let found = project_of_blocking(&crate::config::config_dir(), cwd);
    let declared = crate::config::AppConfig::load_resolved().0.hosts;
    let hosts_on = super::drive::route_drive().hosts_on();
    would_route(
        found,
        hosts_on,
        &Machine::this(&declared),
        &bypass.program,
        bypass.args.as_deref(),
    )
}

#[cfg(test)]
mod tests;
