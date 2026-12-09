//! Where one folder of a project builds: pinned to one of its build hosts,
//! to this machine, or following the project's pick.

use super::{Effect, ProjectsDrive, Thing, Value};
use crate::project::{BuildPin, ProjectId};
use std::path::Path;

impl ProjectsDrive {
    /// Pin `folder` of project `id`, its own or a recorded worktree's, to
    /// `pin`; none to follow the project. Refused, in words, for a host the
    /// project does not build on and a folder that is not the project's. A
    /// pin is always a new pick, never marked removed. Written now;
    /// unchanged, nothing happens.
    pub fn pin_folder(
        &mut self,
        id: &ProjectId,
        folder: &Path,
        pin: Option<BuildPin>,
    ) -> Result<Vec<Effect>, String> {
        let Some(project) = self.projects.get(id) else {
            return Ok(Vec::new());
        };
        let pin = match pin {
            Some(BuildPin::Host { host, .. }) => {
                if !project.builds.iter().any(|b| b.host == host) {
                    return Err(format!("{} does not build on {host}", project.name));
                }
                Some(BuildPin::Host {
                    host,
                    removed: false,
                })
            }
            other => other,
        };
        let Some(before) = project.pin_of(folder) else {
            return Err(format!(
                "{} is not a folder of {}",
                folder.display(),
                project.name
            ));
        };
        let before = before.cloned();
        if before == pin {
            return Ok(Vec::new());
        }
        self.put_pin(id, folder, pin.clone());
        let folder = folder.to_path_buf();
        Ok(self.change(
            id,
            Thing::Pin(folder.clone()),
            Value::Pin {
                folder: folder.clone(),
                pin: before,
            },
            Value::Pin { folder, pin },
            false,
        ))
    }

    pub(super) fn put_pin(&mut self, id: &ProjectId, folder: &Path, pin: Option<BuildPin>) {
        let Some(project) = self.projects.get_mut(id) else {
            return;
        };
        if project.path == folder {
            project.build_pin = pin;
        } else if let Some(worktree) = project.worktrees.iter_mut().find(|w| w.path == folder) {
            worktree.build_pin = pin;
        }
    }
}
