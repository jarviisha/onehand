//! A Neovim the Workbench runs, asked what it holds edited and not saved.
//!
//! It is a program of the person's own in a terminal, so nothing on screen or
//! on disk says which of its files are changed. It is started listening at a
//! socket of its own, and answers there whatever it is in the middle of, but
//! for a prompt that waits for a key: then it says nothing, and what it holds
//! is not known.

use crate::process::{output_within, Failure};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How long one is given to answer; one that does takes milliseconds.
const LIMIT: Duration = Duration::from_secs(2);

/// The full names of its files with changes not written, one a line: no
/// buffer without a name, and none that is no file (a help page, a terminal).
const UNSAVED: &str = r#"join(map(filter(getbufinfo({"bufmodified":1}),{_,b->b.name!=""&&getbufvar(b.bufnr,"&buftype")==""}),{_,b->b.name}),"\n")"#;

/// A Neovim running on a project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neovim {
    /// The folder it was opened on.
    pub folder: PathBuf,
    /// The socket it listens at.
    pub server: PathBuf,
    program: PathBuf,
}

impl Neovim {
    /// One about to be started on `folder`, with a socket nobody has.
    pub fn on(folder: &Path) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|dir| !dir.is_empty());
        let runtime = runtime.map_or_else(std::env::temp_dir, PathBuf::from);
        Self {
            folder: folder.to_path_buf(),
            server: runtime.join(format!("onehand-nvim-{}-{seq}.sock", std::process::id())),
            program: "nvim".into(),
        }
    }

    /// The files it holds edited and not saved, or why it could not be asked,
    /// as a sentence with no period. Blocking, [`LIMIT`] at most.
    pub fn unsaved_blocking(&self) -> Result<Vec<PathBuf>, String> {
        let mut ask = Command::new(&self.program);
        ask.arg("--server").arg(&self.server);
        ask.args(["--remote-expr", UNSAVED]);
        let out = output_within(&mut ask, LIMIT).map_err(|why| match why {
            Failure::TimedOut(_) => {
                "Neovim is waiting for a key here: answer it, then try again".to_string()
            }
            Failure::Missing | Failure::Unstarted(_) | Failure::Cancelled => {
                format!("Neovim here could not be asked what is not saved: nvim {why}")
            }
        })?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            let said = said.lines().next().unwrap_or("it did not say why").trim();
            return Err(format!(
                "Neovim here could not be asked what is not saved: {said}"
            ));
        }
        let names = String::from_utf8_lossy(&out.stdout);
        Ok(names
            .lines()
            .filter(|name| !name.is_empty())
            .map(PathBuf::from)
            .collect())
    }
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;

    /// A Neovim on `folder` played by a script in `dir`, `body` what it does
    /// when asked.
    pub(crate) fn played(dir: &Path, folder: &Path, body: &str) -> Neovim {
        let program = dir.join("nvim-played");
        // Written by another process: a program this one had open to write, a
        // test starting something meanwhile may hold open, and it cannot run.
        let made = Command::new("sh")
            .args([
                "-c",
                "printf '#!/bin/sh\n%s\n' \"$1\" >\"$0\" && chmod +x \"$0\"",
            ])
            .args([program.as_os_str(), body.as_ref()])
            .status();
        assert!(made.unwrap().success());
        Neovim {
            program,
            ..Neovim::on(folder)
        }
    }

    #[test]
    fn what_it_holds_is_read_and_silence_is_no_answer() {
        let dir = std::env::temp_dir().join(format!("onehand-neovim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let asked = |body: &str| played(&dir, &dir, body).unsaved_blocking();
        assert_eq!(asked("exit 0"), Ok(Vec::new()));
        assert_eq!(
            asked("printf '/p/a b\\n/p/c'"),
            Ok(vec!["/p/a b".into(), "/p/c".into()])
        );
        // At its own socket, with the question.
        let said = asked("[ \"$1\" = --server ] && [ \"$3\" = --remote-expr ] && printf %s \"$2\"");
        let at = said.unwrap().remove(0);
        assert!(at.to_string_lossy().contains("onehand-nvim-"), "{at:?}");
        let gone = asked("echo 'E247: refused' >&2; echo more >&2; exit 2").unwrap_err();
        assert!(gone.ends_with("not saved: E247: refused"), "{gone}");
        let silent = asked("sleep 30").unwrap_err();
        assert!(silent.contains("waiting for a key"), "{silent}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_two_listen_at_one_socket() {
        let (a, b) = (Neovim::on(Path::new("/p")), Neovim::on(Path::new("/p")));
        assert_ne!(a.server, b.server);
    }
}
