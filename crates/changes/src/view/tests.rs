//! The mode against real repositories: when it reads, what holds its place
//! while they change, and its parts under strain.

use super::plan::{Body, Item};
use super::{ChangesView, OVERDRAW};
use gpui::{
    Bounds, Context, Entity, IntoElement, ListOffset, Modifiers, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};
use onehand_core::base::StartFrom;
use onehand_core::changes::{Comparison, FILES_SHOWN};
use onehand_core::diff::Row;
use onehand_core::git::start::{Began, Start, stood_blocking};
use onehand_ui::Layout as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::Duration;

fn git(dir: &Path, args: &[&str]) {
    let run = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// A repository of a test's own, gone with it.
pub(super) struct Repo(PathBuf);

impl std::ops::Deref for Repo {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A repository of one commit holding `files`, one per `case`.
pub(super) fn repository(case: &str, files: &[(&str, &str)]) -> Repo {
    let dir = std::env::temp_dir().join(format!("onehand-changes-{case}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    for (path, text) in files {
        write(&dir, path, text);
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-q", "-m", "first", "--allow-empty"]);
    Repo(dir)
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// The panel around the view: a width, a zoom, and whether the mode shows.
struct Panel {
    view: Entity<ChangesView>,
    wide: f32,
    zoom: f32,
    shown: bool,
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16. * self.zoom));
        let view = self.shown.then(|| self.view.clone());
        div().w(px(self.wide)).h(px(400.)).v_flex().children(view)
    }
}

fn mounted<'a>(
    cx: &'a mut TestAppContext,
    root: &Path,
) -> (
    Entity<ChangesView>,
    Entity<Panel>,
    &'a mut VisualTestContext,
) {
    cx.update(onehand_ui::init);
    cx.executor().allow_parking();
    let base_of: crate::BaseOf = Rc::new(|_, _| StartFrom::Default);
    // A session begun as the test does.
    let began = Began::At(Start {
        at: onehand_core::Now::read().secs,
        stood: stood_blocking(root),
    });
    let session_of: crate::SessionOf = Rc::new(move |_, _| Some(began.clone()));
    let view = cx.update(|cx| ChangesView::new(Rc::new(|_, _, _| {}), base_of, session_of, cx));
    view.update(cx, |view, cx| view.set_root(root, cx));
    let held = view.clone();
    let (panel, cx) = cx.add_window_view(move |_, _| Panel {
        view: held,
        wide: 480.,
        zoom: 1.,
        shown: true,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(&view, cx);
    (view, panel, cx)
}

/// Draw it again, twice, so what one frame measured the next one reads.
fn draw(view: &Entity<ChangesView>, cx: &mut VisualTestContext) {
    for _ in 0..2 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
}

/// Let the clock ring, and what it reads land.
fn tick(view: &Entity<ChangesView>, cx: &mut VisualTestContext) {
    // Longer than a slow machine's reads hold the clock back.
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    draw(view, cx);
}

fn press(part: &'static str, view: &Entity<ChangesView>, cx: &mut VisualTestContext) {
    let at = bounds(part, cx).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    draw(view, cx);
}

fn bounds(part: &'static str, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(part)
        .unwrap_or_else(|| panic!("{part} is drawn"))
}

/// The files listed, and whether each is open.
fn files(view: &Entity<ChangesView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    view.read_with(cx, |view, _| {
        let sections = view.plan.sections.iter();
        sections
            .map(|section| {
                let open = !matches!(section.body, Body::Shut);
                (section.file.path.display().to_string(), open)
            })
            .collect()
    })
}

/// The line at the top of the list, and how far into it the list stands.
fn top(view: &Entity<ChangesView>, cx: &mut VisualTestContext) -> (String, Pixels) {
    view.read_with(cx, |view, _| {
        let top = view.list.logical_scroll_top();
        let (section, place) = view.plan.find(top.item_ix).expect("an item");
        let section = &view.plan.sections[section];
        let words = match section.item(place) {
            Item::Line(Row::Added(words) | Row::Removed(words) | Row::Context(words)) => {
                words.clone()
            }
            other => format!("{} {other:?}", section.file.path.display()),
        };
        (words, top.offset_in_item)
    })
}

/// `count` lines, each its own.
fn lines(count: usize) -> String {
    (0..count).map(|n| format!("line {n}\n")).collect()
}

#[gpui::test]
fn what_changed_is_listed_shut_and_opens_on_a_press(cx: &mut TestAppContext) {
    let repo = repository("listed", &[("src/a.txt", "one\n"), ("b.txt", "b\n")]);
    write(&repo, "src/a.txt", "two\n");
    let (view, _, cx) = mounted(cx, &repo);
    assert_eq!(files(&view, cx), [("src/a.txt".to_string(), false)]);
    press("changes-file-src/a.txt", &view, cx);
    assert_eq!(files(&view, cx), [("src/a.txt".to_string(), true)]);
    let rows = view.read_with(cx, |view, _| match &view.plan.sections[0].body {
        Body::Open(lines) => lines.text.rows.clone(),
        Body::Shut | Body::Waiting => panic!("its lines are read at once"),
    });
    assert_eq!(rows, [Row::Removed("one".into()), Row::Added("two".into())]);

    // One that comes in later is listed, shut, in its place.
    write(&repo, "c.txt", "new\n");
    tick(&view, cx);
    let now = [
        ("c.txt".to_string(), false),
        ("src/a.txt".to_string(), true),
    ];
    assert_eq!(files(&view, cx), now);

    view.update(cx, |view, cx| view.collapse_all(cx));
    draw(&view, cx);
    assert!(files(&view, cx).iter().all(|(_, open)| !open));
}

#[gpui::test]
fn a_view_that_is_not_drawn_reads_nothing(cx: &mut TestAppContext) {
    let repo = repository("hidden", &[("a.txt", "one\n")]);
    let (view, panel, cx) = mounted(cx, &repo);
    let show = |shown: bool, cx: &mut VisualTestContext| {
        panel.update(cx, |panel, cx| {
            panel.shown = shown;
            cx.notify();
        });
        cx.run_until_parked();
    };
    show(false, cx);
    write(&repo, "a.txt", "two\n");
    for _ in 0..3 {
        tick(&view, cx);
    }
    let listed = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.drive.listing().unwrap().files.len())
    };
    assert_eq!(listed(cx), 0);
    show(true, cx);
    draw(&view, cx);
    assert_eq!(listed(cx), 1);
}

#[gpui::test]
fn what_comes_in_above_moves_nothing_being_read(cx: &mut TestAppContext) {
    let repo = repository("anchor", &[("m.txt", "")]);
    write(&repo, "m.txt", &lines(200));
    let (view, _, cx) = mounted(cx, &repo);
    press("changes-file-m.txt", &view, cx);
    view.update(cx, |view, cx| {
        view.list.scroll_to(ListOffset {
            item_ix: 60,
            offset_in_item: px(5.),
        });
        cx.notify();
    });
    draw(&view, cx);
    let read = top(&view, cx);
    assert_eq!(read, ("line 58".to_string(), px(5.)));
    assert!(
        cx.debug_bounds("changes-pinned").is_some(),
        "its header stands"
    );

    // Another file above, then lines above in its own, then both ends of it
    // changed in one read.
    write(&repo, "a.txt", &lines(30));
    tick(&view, cx);
    assert_eq!(files(&view, cx).len(), 2);
    assert_eq!(top(&view, cx), read);
    write(&repo, "m.txt", &format!("new\nnewer\n{}", lines(200)));
    tick(&view, cx);
    assert_eq!(top(&view, cx), read);
    write(&repo, "m.txt", &format!("{}end\n", lines(200)));
    tick(&view, cx);
    assert_eq!(top(&view, cx), read);

    // Its header goes back to its row; shut, the list stands on it.
    press("changes-pinned", &view, cx);
    assert_eq!(top(&view, cx).0, "m.txt File");
    assert!(cx.debug_bounds("changes-pinned").is_none());
    assert_eq!(
        held(&view, cx).as_deref(),
        Some("m.txt"),
        "the keys are on it"
    );
}

/// The file whose row holds the keys.
fn held(view: &Entity<ChangesView>, cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, cx| {
        let rows = &view.read(cx).rows;
        let held = rows.iter().find(|(_, row)| row.is_focused(window));
        held.map(|(path, _)| path.display().to_string())
    })
}

/// Put away and brought back across a read, as a stash is, an open file comes
/// back open, at the line that was being read.
#[gpui::test]
fn a_file_that_leaves_for_a_read_comes_back_as_it_was(cx: &mut TestAppContext) {
    let repo = repository("stash", &[("a.txt", "one\n"), ("m.txt", "one\n")]);
    write(&repo, "m.txt", &lines(200));
    write(&repo, "a.txt", "two\n");
    let (view, _, cx) = mounted(cx, &repo);
    press("changes-file-m.txt", &view, cx);
    let to = |item_ix: usize, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| {
            view.list.scroll_to(ListOffset {
                item_ix,
                offset_in_item: px(3.),
            });
            cx.notify();
        });
        draw(&view, cx);
    };
    to(70, cx);
    let read = top(&view, cx);
    git(&repo, &["stash", "-q"]);
    tick(&view, cx);
    assert!(files(&view, cx).is_empty());
    git(&repo, &["stash", "pop", "-q"]);
    tick(&view, cx);
    tick(&view, cx);
    let open = [("a.txt".to_string(), false), ("m.txt".to_string(), true)];
    assert_eq!(files(&view, cx), open);
    assert_eq!(top(&view, cx), read);

    // Moved meanwhile, the list stays where it was put.
    write(&repo, "m.txt", "one\n");
    tick(&view, cx);
    write(&repo, "b.txt", &lines(100));
    tick(&view, cx);
    press("changes-file-b.txt", &view, cx);
    to(9, cx);
    let moved = top(&view, cx);
    write(&repo, "m.txt", &lines(200));
    tick(&view, cx);
    tick(&view, cx);
    assert_eq!(top(&view, cx), moved);
}

/// Every file is reached by the keys, those past the panel's foot too, and
/// the lines of an open one are paged through.
#[gpui::test]
fn the_keys_go_from_file_to_file_and_page_the_lines(cx: &mut TestAppContext) {
    let repo = repository("steps", &[("00.txt", "one\n")]);
    write(&repo, "00.txt", &lines(300));
    for n in 1..40 {
        write(&repo, &format!("{n:02}.txt"), "new\n");
    }
    let (view, _, cx) = mounted(cx, &repo);
    cx.update(|window, cx| view.read(cx).own.clone().focus(window, cx));
    cx.run_until_parked();
    for n in 0..40 {
        cx.dispatch_action(crate::FileDown);
        draw(&view, cx);
        assert_eq!(held(&view, cx), Some(format!("{n:02}.txt")));
    }
    let row = bounds("changes-file-39.txt", cx);
    assert!(row.bottom() <= px(400.), "in sight: {row:?}");
    cx.dispatch_action(crate::FileDown);
    draw(&view, cx);
    assert_eq!(
        held(&view, cx).as_deref(),
        Some("39.txt"),
        "there is no next"
    );
    for _ in 0..39 {
        cx.dispatch_action(crate::FileUp);
        draw(&view, cx);
    }
    assert_eq!(held(&view, cx).as_deref(), Some("00.txt"));

    press("changes-file-00.txt", &view, cx);
    cx.dispatch_action(crate::Scroll {
        to: onehand_ui::Travel::PageDown,
    });
    draw(&view, cx);
    let (first, _) = top(&view, cx);
    assert!(first.starts_with("line "), "{first}");
    // From its lines the next file is one step on, and its own row one back.
    cx.dispatch_action(crate::FileDown);
    draw(&view, cx);
    assert_eq!(held(&view, cx).as_deref(), Some("01.txt"));
    cx.dispatch_action(crate::Scroll {
        to: onehand_ui::Travel::Start,
    });
    draw(&view, cx);
    assert_eq!(top(&view, cx).0, "00.txt File");
}

/// The keys on the header go to its file's row as the list moves from under
/// it, never out of the mode.
#[gpui::test]
fn the_header_hands_the_keys_on_as_it_goes(cx: &mut TestAppContext) {
    let repo = repository("header", &[("a.txt", "one\n")]);
    write(&repo, "a.txt", &lines(200));
    let (view, _, cx) = mounted(cx, &repo);
    press("changes-file-a.txt", &view, cx);
    view.update(cx, |view, cx| {
        view.list.scroll_by(px(300.));
        cx.notify();
    });
    draw(&view, cx);
    cx.update(|window, cx| view.read(cx).head.clone().focus(window, cx));
    view.update(cx, |view, cx| {
        view.list.scroll_to(ListOffset::default());
        cx.notify();
    });
    draw(&view, cx);
    assert_eq!(held(&view, cx).as_deref(), Some("a.txt"));
}

#[gpui::test]
fn a_file_seen_before_is_marked_once_it_changes(cx: &mut TestAppContext) {
    let repo = repository("updated", &[("a.txt", "one\n"), ("b.txt", "one\n")]);
    write(&repo, "a.txt", "two\n");
    write(&repo, "b.txt", "two\n");
    let (view, _, cx) = mounted(cx, &repo);
    let marked = |cx: &mut VisualTestContext| cx.debug_bounds("changes-updated").is_some();
    press("changes-file-a.txt", &view, cx);
    press("changes-file-a.txt", &view, cx);
    // Never opened, `b.txt` is not marked however it changes.
    write(&repo, "b.txt", "three\n");
    tick(&view, cx);
    assert!(!marked(cx));
    write(&repo, "a.txt", "three\n");
    tick(&view, cx);
    assert!(marked(cx));
    press("changes-file-a.txt", &view, cx);
    assert!(!marked(cx), "seen");
    // On screen, it is seen as it changes.
    write(&repo, "a.txt", "four\n");
    tick(&view, cx);
    assert!(!marked(cx));
}

#[gpui::test]
fn the_keys_open_a_row_and_outlive_it(cx: &mut TestAppContext) {
    let repo = repository("keys", &[("a.txt", "one\n"), ("b.txt", "one\n")]);
    write(&repo, "a.txt", "two\n");
    write(&repo, "b.txt", "two\n");
    let (view, _, cx) = mounted(cx, &repo);
    cx.update(|window, cx| {
        let row = view.read(cx).rows[Path::new("a.txt")].clone();
        row.focus(window, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
    draw(&view, cx);
    assert!(files(&view, cx)[0].1);
    write(&repo, "a.txt", "one\n");
    tick(&view, cx);
    assert_eq!(files(&view, cx).len(), 1);
    let own = cx.update(|window, cx| view.read(cx).own.is_focused(window));
    assert!(own, "its row gone, the view holds the keys");
}

#[gpui::test]
fn another_comparison_keeps_the_summarys_place(cx: &mut TestAppContext) {
    let repo = repository("compared", &[("a.txt", "one\n")]);
    write(&repo, "a.txt", "two\n");
    let (view, _, cx) = mounted(cx, &repo);
    let before = bounds("changes-scope", cx);
    view.update(cx, |view, cx| view.compare(Comparison::Base, cx));
    draw(&view, cx);
    // No remote and no base chosen: it says why, and nothing else.
    let refused = view.read_with(cx, |view, _| view.drive.refused().cloned());
    assert_eq!(refused, Some(onehand_core::changes::Refusal::NoBase));
    assert!(files(&view, cx).is_empty());
    view.update(cx, |view, cx| view.compare(Comparison::Uncommitted, cx));
    draw(&view, cx);
    assert_eq!(bounds("changes-scope", cx), before);
    assert_eq!(files(&view, cx).len(), 1);
}

/// Since the session started: what was committed too, and what the comparison
/// counts in that its name does not say, under a scope that stays in place.
#[gpui::test]
fn since_the_session_started_says_what_it_counts_in(cx: &mut TestAppContext) {
    let repo = repository("session", &[("a.txt", "one\n")]);
    let (view, panel, cx) = mounted(cx, &repo);
    let scope = bounds("changes-scope", cx);
    assert!(cx.debug_bounds("changes-caveat").is_none());
    write(&repo, "a.txt", "two\n");
    git(&repo, &["commit", "-qam", "two"]);
    view.update(cx, |view, cx| view.compare(Comparison::Session, cx));
    draw(&view, cx);
    assert_eq!(files(&view, cx).len(), 1);
    assert_eq!(bounds("changes-scope", cx), scope);
    assert!(bounds("changes-caveat", cx).top() >= scope.bottom());
    // Whole at the narrowest the dock gets, wrapped over the first row.
    for (wide, zoom) in [(384., 1.), (384., 1.5), (900., 1.5)] {
        panel.update(cx, |panel, cx| {
            (panel.wide, panel.zoom) = (wide, zoom);
            cx.notify();
        });
        draw(&view, cx);
        let caveat = bounds("changes-caveat", cx);
        assert!(caveat.right() <= px(wide), "{wide} {zoom}");
        assert!(
            caveat.bottom() <= bounds("changes-file-a.txt", cx).top(),
            "{wide} {zoom}"
        );
    }
}

/// At the narrowest the dock gets and wide, at 100% and 150%, with short, long and unbroken
/// names: a row keeps its height, its facts stay whole and inside it, clear
/// of the scrollbar's lane.
#[gpui::test]
fn a_row_holds_under_strain(cx: &mut TestAppContext) {
    let unbroken = format!("{}.txt", "n".repeat(120));
    let deep = format!(
        "{}/{}.txt",
        "folder".repeat(20),
        "long name ".repeat(12).trim()
    );
    let repo = repository("strain", &[("a.txt", "one\n"), ("gone.bin", "a\0b")]);
    std::fs::remove_file(repo.join("gone.bin")).unwrap();
    write(&repo, "a.txt", &lines(1200));
    write(&repo, &unbroken, &format!("{}\n", "w".repeat(3000)));
    write(&repo, &deep, "one\n");
    let (view, panel, cx) = mounted(cx, &repo);
    view.update(cx, |view, cx| view.toggle(Path::new(&unbroken), cx));
    let names: [&'static str; 4] = [
        "changes-file-a.txt",
        "changes-file-gone.bin",
        format!("changes-file-{deep}").leak(),
        format!("changes-file-{unbroken}").leak(),
    ];
    for (wide, zoom) in [(384., 1.), (384., 1.5), (900., 1.), (900., 1.5)] {
        panel.update(cx, |panel, cx| {
            (panel.wide, panel.zoom) = (wide, zoom);
            cx.notify();
        });
        cx.run_until_parked();
        draw(&view, cx);
        let rem = px(16. * zoom);
        let edge = px(wide) - onehand_ui::tokens::SCROLLBAR_W;
        for name in names {
            let row = bounds(name, cx);
            let height = onehand_ui::tokens::ROW_H.to_pixels(rem);
            assert!((row.size.height - height).abs() <= px(1.), "{row:?}");
            assert!(row.right() <= edge + px(0.5), "{name} at {wide}: {row:?}");
            let facts = format!("{name}-facts").leak();
            let facts = bounds(facts, cx);
            assert!(facts.right() <= row.right() && facts.left() >= row.left());
            // What a row says besides never takes its name's room.
            let title = bounds(format!("{name}-title").leak(), cx);
            assert!(title.size.width >= rem * 2., "{name}: {title:?}");
        }
        let picker = bounds("changes-comparison", cx);
        assert!(picker.right() <= px(wide), "{picker:?} at {wide}, {zoom}");
        assert!(
            picker.size.width >= rem * 4.,
            "{picker:?} at {wide}, {zoom}"
        );
        assert!(bounds("changes-scope", cx).right() <= px(wide));
    }
}

/// None, one, and one past the cap.
#[gpui::test]
fn a_list_past_its_cap_says_so(cx: &mut TestAppContext) {
    let repo = repository("cap", &[]);
    let (view, _, cx) = mounted(cx, &repo);
    assert!(files(&view, cx).is_empty() && cx.debug_bounds("changes-cut").is_none());
    write(&repo, "000.txt", "one\n");
    tick(&view, cx);
    assert!(files(&view, cx).len() == 1 && cx.debug_bounds("changes-cut").is_none());
    for n in 1..=FILES_SHOWN {
        write(&repo, &format!("{n:03}.txt"), "one\n");
    }
    tick(&view, cx);
    assert_eq!(files(&view, cx).len(), FILES_SHOWN);
    let cut = bounds("changes-cut", cx);
    assert!(cut.bottom() <= px(400.) && cut.size.height > px(0.));
    // Laid out no further than its margin.
    let last = view.read_with(cx, |view, _| view.list.bounds_for_item(FILES_SHOWN - 1));
    assert!(last.is_none_or(|last| last.top() < px(400.) + OVERDRAW));
}
