//! Each row builder at work in a small scene of the screen that uses it: a
//! press does here what it does there (a fold row opens, a pick moves the
//! detail, a switch flips, a folder opens), on sample values the storybook
//! keeps, and a line under the scene says what the last press did.
//!
//! A scene is a shape of its screen, not the screen: what the app would do
//! next (open a schedule, resume a session) is only said.

use crate::frame::{Handles, Part, Storybook};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, WeakEntity, div,
};
use onehand_ui::tokens::{CHROME_TEXT, TITLE_WEIGHT};
use onehand_ui::{
    FOLD_ROW_INDENT, Icon, Layout as _, Paint as _, PartInk, Press, cut_name, fold_row, glyph,
    lead_row, list_box, mark_slot, meta_line, named_row, page_card, pick_row, toggle, tree_row,
    under_title,
};
use std::rc::Rc;

/// The schedules a Schedules page lists: a name and when it runs.
const SCHEDULES: [(&str, &str); 3] = [
    ("Nightly build", "Every day at 02:00"),
    ("Weekly report", "Mondays at 09:00"),
    ("Sync issues", "Every 15 minutes"),
];

/// The past conversations a resume picker offers: a title and its facts.
const CONVERSATIONS: [(&str, &str); 3] = [
    ("Fix the login bug", "2h ago · 14 items"),
    ("Add dark mode to settings", "1d ago · 32 items"),
    ("Why the build fails on CI", "3d ago · 6 items"),
];

/// A step visit of a run: its step, how it ended, and when and for how long.
type Visit = (&'static str, &'static str, &'static str);

/// A task's earlier runs: a name, how it ended, when, and the step visits
/// it opens onto.
const RUNS: [(&str, &str, &str, [Visit; 2]); 3] = [
    (
        "Run 3",
        "Stopped: 3 tests failed",
        "2h ago",
        [
            ("Plan", "Planned the change", "2h ago · 4m"),
            ("Check", "3 tests failed", "2h ago · 2m"),
        ],
    ),
    (
        "Run 2",
        "Passed",
        "1d ago",
        [
            ("Plan", "Planned the change", "1d ago · 6m"),
            ("Check", "Every test passed", "1d ago · 3m"),
        ],
    ),
    (
        "Run 1",
        "Passed",
        "3d ago",
        [
            ("Plan", "Nothing to change", "3d ago · 1m"),
            ("Check", "Every test passed", "3d ago · 2m"),
        ],
    ),
];

/// The issues a list pane lists: a number, a title and what it says.
const ISSUES: [(&str, &str, &str); 3] = [
    (
        "#214",
        "Tabs come back in the wrong order",
        "After a restart the Workbench opens its tabs in the order they were made, not the order they were left in.",
    ),
    (
        "#209",
        "The terminal loses its scroll on resize",
        "Making the dock narrower jumps the terminal back to its last line.",
    ),
    (
        "#198",
        "Long branch names push the badge off the row",
        "A branch name with no spaces runs past the row and hides its badge.",
    ),
];

/// A folder or a file of the sample tree, its depth and its folder.
#[derive(Clone, Copy)]
struct Entry {
    name: &'static str,
    folder: bool,
    parent: Option<usize>,
}

const TREE: [Entry; 6] = [
    Entry {
        name: "src",
        folder: true,
        parent: None,
    },
    Entry {
        name: "main.rs",
        folder: false,
        parent: Some(0),
    },
    Entry {
        name: "lib.rs",
        folder: false,
        parent: Some(0),
    },
    Entry {
        name: "docs",
        folder: true,
        parent: None,
    },
    Entry {
        name: "README.md",
        folder: false,
        parent: Some(3),
    },
    Entry {
        name: "Cargo.toml",
        folder: false,
        parent: None,
    },
];

/// Where each builder is used in the app, in the words of its screens.
pub(crate) fn used_in(part: Part) -> Option<&'static str> {
    match part {
        Part::NamedRow => Some("Used in Tasks, Schedules, the board and an issue's work"),
        Part::LeadRow => Some(
            "Used in a project's page, the resume picker, a host's folders and an issue's files",
        ),
        Part::FoldRow => Some("Used in a task's runs and visits"),
        Part::PickRow => Some("Used in the Issues list"),
        Part::TreeRow => Some("Used in Files, Markdown and the terminal's shells"),
        Part::NavRow => Some("Used in the rail and Settings' list of pages"),
        Part::ReadingLine => {
            Some("Used in the transcript: a block of work, a thought, a changed file, a subagent")
        }
        Part::PageHead | Part::TabChip => None,
    }
}

/// What the scenes hold between frames: the samples as the presses left
/// them, and what each scene's last press did.
pub(crate) struct Scenes {
    on: [bool; 3],
    runs_open: [bool; 3],
    /// The issue read beside the list: none until one is picked.
    issue: Option<usize>,
    folders_open: [bool; 6],
    file: Option<usize>,
    said: [Option<SharedString>; 5],
}

impl Default for Scenes {
    fn default() -> Self {
        Self {
            on: [true, false, true],
            runs_open: [true, false, false],
            issue: None,
            folders_open: [true, false, false, false, false, false],
            file: Some(1),
            said: Default::default(),
        }
    }
}

/// The slot of `part`'s last press.
fn slot(part: Part) -> usize {
    match part {
        Part::NamedRow => 0,
        Part::LeadRow => 1,
        Part::FoldRow => 2,
        Part::PickRow => 3,
        Part::TreeRow | Part::NavRow | Part::ReadingLine | Part::PageHead | Part::TabChip => 4,
    }
}

impl Scenes {
    fn say(&mut self, part: Part, words: String) {
        self.said[slot(part)] = Some(words.into());
    }

    pub(crate) fn open_schedule(&mut self, i: usize) {
        self.say(Part::NamedRow, format!("Opened {}", SCHEDULES[i].0));
    }

    pub(crate) fn flip_schedule(&mut self, i: usize, on: bool) {
        self.on[i] = on;
        let state = if on { "on" } else { "off" };
        self.say(
            Part::NamedRow,
            format!("Switched {} {state}", SCHEDULES[i].0),
        );
    }

    pub(crate) fn resume(&mut self, i: usize) {
        self.say(Part::LeadRow, format!("Resumed {}", CONVERSATIONS[i].0));
    }

    pub(crate) fn fold(&mut self, i: usize) {
        self.runs_open[i] = !self.runs_open[i];
        let state = if self.runs_open[i] {
            "Opened"
        } else {
            "Closed"
        };
        self.say(Part::FoldRow, format!("{state} {}", RUNS[i].0));
    }

    pub(crate) fn pick_issue(&mut self, i: usize) {
        self.issue = Some(i);
        self.say(Part::PickRow, format!("Picked {}", ISSUES[i].0));
    }

    pub(crate) fn press_entry(&mut self, i: usize) {
        if !self.shows(i) {
            return;
        }
        let entry = TREE[i];
        if entry.folder {
            self.folders_open[i] = !self.folders_open[i];
            let state = if self.folders_open[i] {
                "Opened"
            } else {
                "Closed"
            };
            self.say(Part::TreeRow, format!("{state} {}", entry.name));
        } else {
            self.file = Some(i);
            self.say(Part::TreeRow, format!("Picked {}", entry.name));
        }
    }

    /// Whether the tree shows entry `i`: every folder it stands in is open.
    fn shows(&self, i: usize) -> bool {
        let mut at = TREE[i].parent;
        while let Some(parent) = at {
            if !self.folders_open[parent] {
                return false;
            }
            at = TREE[parent].parent;
        }
        true
    }
}

/// A press that changes the scenes by `change` and draws them again.
fn press(this: &WeakEntity<Storybook>, change: impl Fn(&mut Scenes) + 'static) -> Press {
    let this = this.clone();
    Rc::new(move |_, _, cx| {
        this.update(cx, |storybook, cx| {
            change(storybook.scenes_mut());
            cx.notify();
        })
        .ok();
    })
}

/// `part` at work in its scene, over the line saying what its last press
/// did, or `None` for a part that is not a row.
pub(crate) fn scene(
    part: Part,
    this: &Entity<Storybook>,
    scenes: &Scenes,
    handles: &Handles,
    cx: &App,
) -> Option<AnyElement> {
    let this = this.downgrade();
    let drawn = match part {
        Part::NamedRow => schedules(&this, scenes, handles, cx),
        Part::LeadRow => conversations(&this, handles, cx),
        Part::FoldRow => runs(&this, scenes, handles, cx),
        Part::PickRow => issues(&this, scenes, cx),
        Part::TreeRow => files(&this, scenes, cx),
        Part::NavRow | Part::ReadingLine | Part::PageHead | Part::TabChip => return None,
    };
    let said = scenes.said[slot(part)]
        .clone()
        .unwrap_or_else(|| "Press a row to see what it does".into());
    let marked = format!("scene-{}", part.label());
    let said_marked = format!("scene-{}-said", part.label());
    Some(
        div()
            .debug_selector(move || marked)
            .v_flex()
            .gap_2()
            .text_size(CHROME_TEXT)
            .child(drawn)
            .child(
                div()
                    .debug_selector(move || said_marked)
                    .child(meta_line(said, cx)),
            )
            .into_any_element(),
    )
}

/// A Schedules page's box: each schedule opened from its name and switched
/// on and off by its switch.
fn schedules(
    this: &WeakEntity<Storybook>,
    scenes: &Scenes,
    handles: &Handles,
    cx: &App,
) -> AnyElement {
    let rows = SCHEDULES.iter().enumerate().map(|(i, (name, when))| {
        let key = format!("scene-schedule-{i}");
        let focus = handles.of(&key, cx);
        let on = scenes.on[i];
        let flip = this.clone();
        named_row(key.clone(), &focus, *name)
            .line(*when)
            .opens(press(this, move |s| s.open_schedule(i)))
            .control(
                toggle(SharedString::from(format!("{key}-on")), on)
                    .tooltip(if on { "Switch it off" } else { "Switch it on" })
                    .on_click(move |on: &bool, _, cx: &mut App| {
                        let on = *on;
                        flip.update(cx, |storybook, cx| {
                            storybook.scenes_mut().flip_schedule(i, on);
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .into_any_element()
    });
    list_box("Schedules")
        .count(SCHEDULES.len())
        .rows(rows)
        .into_any_element()
}

/// A resume picker: each past conversation resumed by a press anywhere on
/// its row.
fn conversations(this: &WeakEntity<Storybook>, handles: &Handles, cx: &App) -> AnyElement {
    let rows = CONVERSATIONS.iter().enumerate().map(|(i, (title, facts))| {
        let key = format!("scene-conversation-{i}");
        div()
            .debug_selector({
                let key = key.clone();
                move || key
            })
            .child(
                lead_row(key.clone(), &handles.of(&key, cx), *title)
                    .facts(SharedString::from(*facts))
                    .opens(press(this, move |s| s.resume(i))),
            )
            .into_any_element()
    });
    div().v_flex().children(rows).into_any_element()
}

/// A task's earlier runs in a card: each opens onto its step visits,
/// indented to its name, each a fold row of a timeline.
fn runs(this: &WeakEntity<Storybook>, scenes: &Scenes, handles: &Handles, cx: &App) -> AnyElement {
    let mut runs = div().v_flex().gap_2();
    for (i, (name, ended, when, visits)) in RUNS.iter().enumerate() {
        let key = format!("scene-run-{i}");
        let open = scenes.runs_open[i];
        runs = runs.child(
            fold_row(key.clone(), &handles.of(&key, cx), *name)
                .detail(*ended)
                .time(*when)
                .toggles(open, press(this, move |s| s.fold(i))),
        );
        if open {
            let marked = format!("{key}-visits");
            runs = runs.child(
                div()
                    .debug_selector(move || marked)
                    .v_flex()
                    .gap_2()
                    .pl(FOLD_ROW_INDENT)
                    .pr_2()
                    .mr_px()
                    .children(visits.iter().enumerate().map(|(v, (step, why, at))| {
                        let key = format!("{key}-visit-{v}");
                        fold_row(key.clone(), &handles.of(&key, cx), *step)
                            .in_timeline()
                            .detail(*why)
                            .time(*at)
                    })),
            );
        }
    }
    page_card("Earlier runs", Some(RUNS.len()), None, cx)
        .child(under_title(runs))
        .into_any_element()
}

/// The Issues list beside the picked issue read in full: a press on a row
/// picks it, and the detail follows.
fn issues(this: &WeakEntity<Storybook>, scenes: &Scenes, cx: &App) -> AnyElement {
    let rows = ISSUES.iter().enumerate().map(|(i, (number, title, _))| {
        pick_row(format!("scene-issue-{i}"), Some(i) == scenes.issue, *title)
            .part(*number, PartInk::Facts)
            .picks(press(this, move |s| s.pick_issue(i)))
            .into_any_element()
    });
    let detail = div()
        .debug_selector(|| "scene-issue-detail".into())
        .flex_1()
        .min_w_0()
        .v_flex()
        .gap_2()
        .p_4();
    let detail = match scenes.issue {
        Some(i) => {
            let (number, title, words) = ISSUES[i];
            detail
                .child(div().text_lg().font_weight(TITLE_WEIGHT).child(title))
                .child(meta_line(format!("{number} · opened 2h ago"), cx))
                .child(words)
        }
        None => detail.child(meta_line("Pick an issue to read it", cx)),
    };
    div()
        .h_flex()
        .items_start()
        .border_1()
        .border_color(cx.palette().border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .v_flex()
                .p_1()
                .border_r_1()
                .border_color(cx.palette().border)
                .children(rows),
        )
        .child(detail)
        .into_any_element()
}

/// A Files tree: a folder opens and shuts, a file is picked.
fn files(this: &WeakEntity<Storybook>, scenes: &Scenes, cx: &App) -> AnyElement {
    let muted = cx.palette().muted_foreground;
    let rows = TREE
        .iter()
        .enumerate()
        .filter(|(i, _)| scenes.shows(*i))
        .map(|(i, entry)| {
            let depth = usize::from(entry.parent.is_some());
            let mark = match (entry.folder, scenes.folders_open[i]) {
                (true, true) => Icon::ChevronDown,
                (true, false) => Icon::ChevronRight,
                (false, _) => Icon::File,
            };
            let pressed = press(this, move |s| s.press_entry(i));
            let picked = scenes.file == Some(i);
            let mark = glyph(mark)
                .beside_chrome()
                .when(!picked, |mark| mark.text_color(muted));
            tree_row(
                SharedString::from(format!("scene-entry-{i}")),
                depth,
                picked,
            )
            .debug_selector(move || format!("scene-entry-{i}"))
            .on_click(move |event, window, cx| pressed(event, window, cx))
            .child(mark_slot(mark))
            .child(cut_name(format!("scene-entry-{i}-name"), entry.name))
            .into_any_element()
        });
    div()
        .v_flex()
        .py_1()
        .border_1()
        .border_color(cx.palette().border)
        .children(rows)
        .into_any_element()
}

#[cfg(test)]
mod tests;
