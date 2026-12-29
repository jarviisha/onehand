//! What happens next as a person merges a pull request: it is read as it
//! stands, a draft is marked ready, they press, it is merged, and what came of
//! it is said.
//!
//! **What is begun is answered**, a merge or marking it ready. Nothing calls it
//! off, and the form stays until it is known what came of it.

use super::{Came, Merging, Way};
use crate::base::{Stop, UnderWay};
use crate::connector::PrState;
use std::path::{Path, PathBuf};

/// What the front end carries out, each off the UI loop.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Read it ([`super::read_blocking`]), and report [`Input::Read`]. A late
    /// answer is **dropped** by `stop`: the form was closed.
    Read {
        root: PathBuf,
        url: String,
        stop: Stop,
    },
    /// Take it out of draft ([`super::ready_blocking`]), and report
    /// [`Input::Readied`]. A late answer is **dropped** by `stop`: the window
    /// has gone.
    Ready {
        root: PathBuf,
        url: String,
        stop: Stop,
    },
    /// Merge it ([`super::merge_blocking`]), and report [`Input::Came`]. A
    /// late answer is **dropped** by `stop`: the window has gone.
    Merge {
        root: PathBuf,
        shown: Box<Merging>,
        way: Way,
        stop: Stop,
    },
    /// Have whoever shows the pull request at this address read it now.
    Refresh(String),
    Say(Say),
}

/// What is said to the person, in these words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Say {
    /// It is merged.
    Merged(String),
    /// It is out of the person's hands, and not merged yet.
    Waits(String),
}

/// What the front end reports back.
#[derive(Debug)]
pub enum Input {
    Read {
        stop: Stop,
        found: Result<Merging, String>,
    },
    Readied {
        stop: Stop,
        readied: Result<(), String>,
    },
    Came {
        stop: Stop,
        came: Came,
    },
}

/// Said where the branch moved on as it was merged.
const MOVED: &str = "Its branch moved on, and nothing was merged: look at it again";

#[derive(Debug, Default)]
enum Doing {
    #[default]
    Nothing,
    Reading(UnderWay),
    Readying(UnderWay),
    Merging(UnderWay),
}

/// The form of one merge.
#[derive(Debug)]
pub struct Form {
    root: PathBuf,
    url: String,
    shown: Option<Merging>,
    way: Option<Way>,
    why: Option<String>,
    /// What came of the last press, said once it was read again.
    came: Option<String>,
    doing: Doing,
}

impl Form {
    /// The pull request; none until it is read.
    pub fn shown(&self) -> Option<&Merging> {
        self.shown.as_ref()
    }

    /// The way it is to be merged; none until it is read.
    pub fn way(&self) -> Option<Way> {
        self.way
    }

    /// Why the last read or merge came to nothing.
    pub fn why(&self) -> Option<&str> {
        self.why.as_deref()
    }

    pub fn reading(&self) -> bool {
        match self.doing {
            Doing::Reading(_) => true,
            Doing::Nothing | Doing::Readying(_) | Doing::Merging(_) => false,
        }
    }

    pub fn merging(&self) -> bool {
        match self.doing {
            Doing::Merging(_) => true,
            Doing::Nothing | Doing::Reading(_) | Doing::Readying(_) => false,
        }
    }

    pub fn readying(&self) -> bool {
        match self.doing {
            Doing::Readying(_) => true,
            Doing::Nothing | Doing::Reading(_) | Doing::Merging(_) => false,
        }
    }

    /// Something was asked of the forge that nothing calls off.
    pub fn acting(&self) -> bool {
        self.merging() || self.readying()
    }

    fn read(&mut self) -> Vec<Effect> {
        let going = UnderWay::default();
        let stop = going.0.clone();
        self.doing = Doing::Reading(going);
        self.why = None;
        vec![Effect::Read {
            root: self.root.clone(),
            url: self.url.clone(),
            stop,
        }]
    }
}

/// One window's merge. See the module header.
#[derive(Debug, Default)]
pub struct MergeDrive {
    form: Option<Form>,
}

impl MergeDrive {
    pub fn form(&self) -> Option<&Form> {
        self.form.as_ref()
    }

    /// Ask to merge the pull request at `url`, of the project at `root`.
    /// Nothing while a form is up.
    #[must_use = "its effects are to be carried"]
    pub fn open(&mut self, root: &Path, url: &str) -> Vec<Effect> {
        if self.form.is_some() {
            return Vec::new();
        }
        let form = self.form.insert(Form {
            root: root.to_path_buf(),
            url: url.to_string(),
            shown: None,
            way: None,
            why: None,
            came: None,
            doing: Doing::Nothing,
        });
        form.read()
    }

    /// Merge it `way`, one of those its repository allows.
    pub fn pick(&mut self, way: Way) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let allowed = |shown: &Merging| shown.ways.contains(&way);
        if !form.acting() && form.shown.as_ref().is_some_and(allowed) {
            form.way = Some(way);
        }
    }

    /// The form's button: merge what it shows, mark it ready while it is a
    /// draft, or, where nothing could be read, read again.
    #[must_use = "its effects are to be carried"]
    pub fn press(&mut self) -> Vec<Effect> {
        let Some(form) = self.form.as_mut() else {
            return Vec::new();
        };
        match form.doing {
            Doing::Reading(_) | Doing::Readying(_) | Doing::Merging(_) => return Vec::new(),
            Doing::Nothing => {}
        }
        let Some(shown) = form.shown.clone() else {
            return form.read();
        };
        if shown.draft() {
            let going = UnderWay::default();
            let stop = going.0.clone();
            form.doing = Doing::Readying(going);
            (form.why, form.came) = (None, None);
            return vec![Effect::Ready {
                root: form.root.clone(),
                url: form.url.clone(),
                stop,
            }];
        }
        // A queue merges its own way, whichever is named to it.
        let way = form.way.or(shown.queue.then_some(Way::Merge));
        let Some(way) = way.filter(|_| shown.refuses().is_none()) else {
            return Vec::new();
        };
        let going = UnderWay::default();
        let stop = going.0.clone();
        form.doing = Doing::Merging(going);
        (form.why, form.came) = (None, None);
        vec![Effect::Merge {
            root: form.root.clone(),
            shown: Box::new(shown),
            way,
            stop,
        }]
    }

    /// Put the form away; nothing while the forge is to answer an act.
    pub fn cancel(&mut self) {
        self.form.take_if(|form| !form.acting());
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
                match found {
                    Ok(shown) => {
                        let kept = form.way.filter(|way| shown.ways.contains(way));
                        form.way = kept.or(shown.ways.first().copied());
                        // Ready after all, whatever was said as it was marked.
                        let was_draft = form.shown.as_ref().is_some_and(Merging::draft);
                        let readied = was_draft && shown.pull.state == PrState::Open;
                        form.why = form.came.take().filter(|_| !readied || shown.draft());
                        // Whoever still shows it open is behind.
                        let over = shown.pull.state != PrState::Open;
                        form.shown = Some(shown);
                        if over {
                            return vec![Effect::Refresh(form.url.clone())];
                        }
                    }
                    Err(why) => (form.shown, form.why) = (None, Some(why)),
                }
                Vec::new()
            }
            // Shown as it is now, and merged by a press of its own.
            (Input::Readied { stop, readied }, Doing::Readying(going)) if going.0 == stop => {
                form.came = readied.err();
                let mut effects = form.read();
                effects.push(Effect::Refresh(form.url.clone()));
                effects
            }
            (Input::Came { stop, came }, Doing::Merging(going)) if going.0 == stop => {
                form.doing = Doing::Nothing;
                let url = form.url.clone();
                let named = form.shown.as_ref().map(Merging::named).unwrap_or_default();
                let queue = form.shown.as_ref().is_some_and(|shown| shown.queue);
                let said = match came {
                    Came::Merged => Say::Merged(format!("Merged {named}")),
                    Came::Taken => Say::Waits(match queue {
                        true => format!("Queued to merge: {named}"),
                        false => format!("The forge took {named}, and has not merged it yet"),
                    }),
                    // What stands in the way is on the forge: it is read
                    // again, and the form shows it as it is now.
                    Came::Moved => {
                        form.came = Some(MOVED.to_string());
                        return form.read();
                    }
                    Came::Failed(why) => {
                        form.came = Some(why);
                        return form.read();
                    }
                };
                self.form = None;
                vec![Effect::Say(said), Effect::Refresh(url)]
            }
            (Input::Read { .. } | Input::Readied { .. } | Input::Came { .. }, _) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
