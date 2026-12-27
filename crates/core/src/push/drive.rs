//! What happens next as a person pushes a branch: what would go is read, they
//! press, it is sent, and what came of it is said.
//!
//! **A push begun is answered.** Cancelling before it closes the form;
//! cancelling during it stops git, and the form stays until it is known
//! whether the commits landed.

use super::{Plan, Sent, COMMITS};
use crate::base::{StartFrom, Stop, UnderWay};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// What the front end carries out, each off the UI loop.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Read what would go ([`super::read_plan_blocking`]) until `stop`, and
    /// report [`Input::Read`] with it. A late answer is **dropped** by it:
    /// the form was closed.
    Read {
        folder: PathBuf,
        base: StartFrom,
        stop: Stop,
    },
    /// Send it ([`super::send_blocking`]) until `stop`, and report
    /// [`Input::Sent`] with it. A late answer is **dropped** by it: the
    /// window has gone.
    Send {
        folder: PathBuf,
        plan: Box<Plan>,
        stop: Stop,
    },
    /// It landed: say so, in these words.
    Say(String),
}

/// What the front end reports back.
#[derive(Debug)]
pub enum Input {
    Read {
        stop: Stop,
        found: Result<Plan, String>,
    },
    Sent {
        stop: Stop,
        sent: Sent,
    },
}

/// Said where a push was refused for commits that are not there any more.
const OVERTAKEN: &str = "origin changed while it was sent, and nothing was: push again";

/// What is under way, called off when this is let go.
#[derive(Debug, Default)]
enum Doing {
    #[default]
    Nothing,
    Reading(UnderWay),
    Sending(UnderWay),
}

/// The form of one push.
#[derive(Debug)]
pub struct Form {
    folder: PathBuf,
    base: StartFrom,
    plan: Option<Plan>,
    why: Option<String>,
    doing: Doing,
    stopping: bool,
    /// The last push was refused for commits `origin` had by then.
    overtaken: bool,
}

impl Form {
    /// What would go; none until it is read.
    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// Why the last read or push came to nothing.
    pub fn why(&self) -> Option<&str> {
        self.why.as_deref()
    }

    pub fn reading(&self) -> bool {
        match self.doing {
            Doing::Reading(_) => true,
            Doing::Nothing | Doing::Sending(_) => false,
        }
    }

    pub fn sending(&self) -> bool {
        match self.doing {
            Doing::Sending(_) => true,
            Doing::Nothing | Doing::Reading(_) => false,
        }
    }

    /// A push being sent was called off, and what came of it is being read.
    pub fn stopping(&self) -> bool {
        self.stopping
    }

    fn read(&mut self) -> Vec<Effect> {
        let going = UnderWay::default();
        let stop = going.0.clone();
        self.doing = Doing::Reading(going);
        self.why = None;
        vec![Effect::Read {
            folder: self.folder.clone(),
            base: self.base.clone(),
            stop,
        }]
    }
}

/// One window's push. See the module header.
#[derive(Debug, Default)]
pub struct PushDrive {
    form: Option<Form>,
}

impl PushDrive {
    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    /// Ask to push the branch checked out at `folder`, `base` being where the
    /// project's new work starts. Nothing while a form is up.
    #[must_use = "its effects are to be carried"]
    pub fn open(&mut self, folder: &Path, base: StartFrom) -> Vec<Effect> {
        if self.form.is_some() {
            return Vec::new();
        }
        let form = self.form.insert(Form {
            folder: folder.to_path_buf(),
            base,
            plan: None,
            why: None,
            doing: Doing::Nothing,
            stopping: false,
            overtaken: false,
        });
        form.read()
    }

    /// The form's button: send what it shows, or, where nothing could be
    /// read, read again.
    #[must_use = "its effects are to be carried"]
    pub fn press(&mut self) -> Vec<Effect> {
        let Some(form) = self.form.as_mut() else {
            return Vec::new();
        };
        match form.doing {
            Doing::Reading(_) | Doing::Sending(_) => return Vec::new(),
            Doing::Nothing => {}
        }
        let Some(plan) = form.plan.clone() else {
            return form.read();
        };
        if plan.refuses().is_some() {
            return Vec::new();
        }
        let going = UnderWay::default();
        let stop = going.0.clone();
        form.doing = Doing::Sending(going);
        form.why = None;
        vec![Effect::Send {
            folder: form.folder.clone(),
            plan: Box::new(plan),
            stop,
        }]
    }

    /// Put the form away, or, while it sends, stop that.
    pub fn cancel(&mut self) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        match &form.doing {
            Doing::Sending(going) => {
                going.0.store(true, Ordering::SeqCst);
                form.stopping = true;
            }
            Doing::Nothing | Doing::Reading(_) => self.form = None,
        }
    }

    /// What the world reports back.
    #[must_use = "its effects are to be carried"]
    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        let Some(form) = self.form.as_mut() else {
            return Vec::new();
        };
        match (input, &form.doing) {
            (Input::Read { stop, found }, Doing::Reading(going)) if going.0 == stop => {
                form.doing = Doing::Nothing;
                let overtaken = std::mem::take(&mut form.overtaken);
                match found {
                    Ok(plan) => {
                        // Gone again, or the form would look as if nothing
                        // had been pressed.
                        form.why = (overtaken && !plan.is_behind()).then(|| OVERTAKEN.to_string());
                        form.plan = Some(plan);
                    }
                    Err(why) => (form.plan, form.why) = (None, Some(why)),
                }
                Vec::new()
            }
            (Input::Sent { stop, sent }, Doing::Sending(going)) if going.0 == stop => {
                form.doing = Doing::Nothing;
                form.stopping = false;
                match sent {
                    Sent::Landed { newer } => {
                        let plan = form.plan.take();
                        self.form = None;
                        plan.map(|plan| Effect::Say(landed(&plan, newer)))
                            .into_iter()
                            .collect()
                    }
                    // What stands in the way is on `origin`: read it.
                    Sent::Behind => {
                        form.overtaken = true;
                        form.read()
                    }
                    Sent::Failed(why) => {
                        form.why = Some(why);
                        Vec::new()
                    }
                }
            }
            (Input::Read { .. } | Input::Sent { .. }, _) => Vec::new(),
        }
    }
}

fn landed(plan: &Plan, newer: usize) -> String {
    let what = match plan.count {
        0 => plan.branch.clone(),
        n => COMMITS.counted(n),
    };
    let stays = match newer {
        0 => String::new(),
        1 => " · 1 newer commit stays here".to_string(),
        n => format!(" · {n} newer commits stay here"),
    };
    format!("Pushed {what} to origin/{}{stays}", plan.branch)
}

#[cfg(test)]
mod tests;
