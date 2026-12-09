//! What the boards hold, as the tasks are read at boot: said, so the cap
//! that runs as the tasks land lets none of it go.

use super::{BoardDrive, Effect};

impl BoardDrive {
    /// The tasks every board holds: those its work column's entries name.
    pub(super) fn say_held(&self) -> Effect {
        Effect::Held {
            tasks: self.boards.held(),
        }
    }
}

#[cfg(test)]
mod tests;
