//! What happens next as a person pushes a branch: what would go is read, they
//! press, it is sent, and what came of it is said.
//!
//! **A push begun is answered.** Cancelling before it closes the form;
//! cancelling during it stops git, and the form stays until it is known
//! whether the commits landed.
//!
//! **The push goes first, then its pull request.** One landed and the other
//! not, the form stays with nothing left to send, to open it again. Where the
//! pull request stands is read beside the form, which waits on it for nothing.

use super::request::Standing;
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
    /// Read where its pull request stands ([`super::request::look_blocking`]),
    /// and report [`Input::Looked`]. A late answer is **dropped** by `stop`:
    /// another plan was read since, or the form was closed.
    Look {
        folder: PathBuf,
        plan: Box<Plan>,
        stop: Stop,
    },
    /// Put these words in the fields of the draft offered.
    Fill { title: String, body: String },
    /// Open the draft ([`super::request::open_blocking`]), and report
    /// [`Input::Opened`]. A late answer is **dropped** by `stop`: the window
    /// has gone.
    Open {
        folder: PathBuf,
        plan: Box<Plan>,
        title: String,
        body: String,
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
    Looked {
        stop: Stop,
        standing: Standing,
    },
    /// The number of the pull request, or a sentence saying what came of it.
    Opened {
        stop: Stop,
        opened: Result<u64, String>,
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
    Opening(UnderWay),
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
    /// Where its pull request stands, and the reading of it.
    standing: Option<Standing>,
    looking: Option<UnderWay>,
    /// A draft is to be opened once the push landed.
    wanted: bool,
    /// The branch the draft's fields were filled for: once, as what a person
    /// wrote there since is theirs.
    filled: Option<String>,
    /// What the press asked for after the push: a draft of these words.
    asked: Option<(String, String)>,
    /// What the push that landed came to, its pull request still to open.
    landed: Option<String>,
}

impl Form {
    /// What would go; none until it is read.
    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// The folder its branch is checked out in.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Why the last read or push came to nothing.
    pub fn why(&self) -> Option<&str> {
        self.why.as_deref()
    }

    pub fn reading(&self) -> bool {
        match self.doing {
            Doing::Reading(_) => true,
            Doing::Nothing | Doing::Sending(_) | Doing::Opening(_) => false,
        }
    }

    pub fn sending(&self) -> bool {
        match self.doing {
            Doing::Sending(_) => true,
            Doing::Nothing | Doing::Reading(_) | Doing::Opening(_) => false,
        }
    }

    /// Its pull request is being opened, which nothing calls off.
    pub fn opening(&self) -> bool {
        match self.doing {
            Doing::Opening(_) => true,
            Doing::Nothing | Doing::Reading(_) | Doing::Sending(_) => false,
        }
    }

    /// Where its pull request stands; none until it is read.
    pub fn standing(&self) -> Option<&Standing> {
        self.standing.as_ref()
    }

    /// A draft can be opened from here, and is to be.
    pub fn wanted(&self) -> bool {
        match &self.standing {
            Some(Standing::None { .. }) => self.wanted,
            Some(
                Standing::NotOffered
                | Standing::Open { .. }
                | Standing::Several(_)
                | Standing::Elsewhere
                | Standing::Unread(_),
            )
            | None => false,
        }
    }

    /// Why the button refuses, the draft's title being `title`.
    pub fn refuses(&self, title: &str) -> Option<String> {
        let plan = self.plan.as_ref()?;
        let nothing_goes = plan.refuses();
        match self.wanted() {
            false => nothing_goes,
            true if plan.is_behind() => nothing_goes,
            true => (title.trim().is_empty()).then(|| "Give the pull request a title".to_string()),
        }
    }

    fn open(&mut self, (title, body): (String, String)) -> Vec<Effect> {
        let Some(plan) = self.plan.clone() else {
            return Vec::new();
        };
        let going = UnderWay::default();
        let stop = going.0.clone();
        self.doing = Doing::Opening(going);
        vec![Effect::Open {
            folder: self.folder.clone(),
            plan: Box::new(plan),
            title,
            body,
            stop,
        }]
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
            standing: None,
            looking: None,
            wanted: false,
            filled: None,
            asked: None,
            landed: None,
        });
        form.read()
    }

    /// Whether a draft is to be opened with the push.
    pub fn want(&mut self, on: bool) {
        if let Some(form) = self.form.as_mut() {
            form.wanted = on;
        }
    }

    /// The form's button: send what it shows, then open the draft saying
    /// `title` and `body` where one is wanted; or, where nothing could be
    /// read, read again.
    #[must_use = "its effects are to be carried"]
    pub fn press(&mut self, title: String, body: String) -> Vec<Effect> {
        let Some(form) = self.form.as_mut() else {
            return Vec::new();
        };
        match form.doing {
            Doing::Reading(_) | Doing::Sending(_) | Doing::Opening(_) => return Vec::new(),
            Doing::Nothing => {}
        }
        let Some(plan) = form.plan.clone() else {
            return form.read();
        };
        if form.refuses(&title).is_some() {
            return Vec::new();
        }
        let words = (title.trim().to_string(), body.trim().to_string());
        // Settled by what the button said as it was pressed.
        form.asked = form.wanted().then_some(words);
        // Everything is there already: the draft alone is left.
        if plan.refuses().is_some() {
            form.why = None;
            return match form.asked.take() {
                Some(words) => form.open(words),
                None => Vec::new(),
            };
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
            Doing::Opening(_) => {}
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
                        let going = UnderWay::default();
                        let stop = going.0.clone();
                        (form.standing, form.looking) = (None, Some(going));
                        form.plan = Some(plan.clone());
                        return vec![Effect::Look {
                            folder: form.folder.clone(),
                            plan: Box::new(plan),
                            stop,
                        }];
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
                        let asked = form.asked.take();
                        let Some(plan) = form.plan.as_mut() else {
                            return Vec::new();
                        };
                        let said = landed(plan, newer);
                        let Some(words) = asked else {
                            self.form = None;
                            return vec![Effect::Say(said)];
                        };
                        plan.sent();
                        form.landed = Some(said);
                        form.open(words)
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
            (Input::Looked { stop, standing }, _)
                if (form.looking.as_ref()).is_some_and(|going| going.0 == stop) =>
            {
                form.looking = None;
                let branch = form.plan.as_ref().map(|plan| plan.branch.clone());
                let filled = form.filled.is_some() && form.filled == branch;
                let fill = match &standing {
                    Standing::None { .. } if filled => Vec::new(),
                    Standing::None { title, body } => {
                        form.filled = branch;
                        vec![Effect::Fill {
                            title: title.clone(),
                            body: body.clone(),
                        }]
                    }
                    Standing::NotOffered
                    | Standing::Open { .. }
                    | Standing::Several(_)
                    | Standing::Elsewhere
                    | Standing::Unread(_) => Vec::new(),
                };
                form.standing = Some(standing);
                fill
            }
            (Input::Opened { stop, opened }, Doing::Opening(going)) if going.0 == stop => {
                form.doing = Doing::Nothing;
                match opened {
                    Ok(number) => {
                        let pull = format!("pull request #{number}");
                        let said = match form.landed.take() {
                            Some(landed) => format!("{landed} · {pull} is open"),
                            None => format!("Pull request #{number} is open"),
                        };
                        self.form = None;
                        vec![Effect::Say(said)]
                    }
                    Err(why) => {
                        let landed = form.landed.as_ref().map(|landed| format!("{landed}. "));
                        form.why = Some(format!("{}{why}", landed.unwrap_or_default()));
                        Vec::new()
                    }
                }
            }
            (
                Input::Read { .. }
                | Input::Sent { .. }
                | Input::Looked { .. }
                | Input::Opened { .. },
                _,
            ) => Vec::new(),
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
