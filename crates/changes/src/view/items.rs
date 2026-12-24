//! The list's items: a file's row, and what an open one shows under it.

use super::ChangesView;
use super::plan::{Body, Item, Section};
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Context, Div, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Rems, SharedString, Styled as _, div, rems,
};
use onehand_core::changes::File;
use onehand_core::diff::lines_of;
use onehand_core::git::status::FileChange;
use onehand_ui::{
    Icon, Layout as _, LongLine, Named as _, Paint as _, Press, Quiet as _, ShortIcon as _, action,
    change_ink, cut_line, cut_name, diff_row, fold_row, line_counts, meta_line, path_link, tokens,
    waiting_line,
};
use onehand_workbench::Ask;
use std::path::Path;
use std::rc::Rc;

/// Where the rows start: with a row's own inset, on the strip's.
pub(super) const GUTTER: Rems = rems(0.5);

/// The column a change's letter stands in, so the letters share an axis.
const LETTER_W: Rems = rems(0.75);

impl ChangesView {
    /// Item `at` of the list.
    pub(super) fn item(&mut self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some((section, place)) = self.plan.find(at) else {
            return div().into_any_element();
        };
        let section = &self.plan.sections[section];
        let file = &section.file;
        let drawn = match section.item(place) {
            // The gap over a row parts it from the lines of the one before.
            Item::File => div().pt_1().child(self.row(section, cx)),
            Item::Tools => self.tools(section, cx),
            Item::Waiting => {
                let line = band(cx)
                    .px_3()
                    .py_1()
                    .child(waiting_line("Reading the lines…", cx));
                match self.late.contains(&file.path) {
                    true => line,
                    false => line.invisible(),
                }
            }
            Item::Nothing => band(cx)
                .px_3()
                .pb_1()
                .child(meta_line("No lines to show", cx)),
            Item::Line(line) => {
                let number = match &section.body {
                    Body::Open(lines) => lines.number(place),
                    Body::Shut | Body::Waiting => None,
                };
                band(cx).child(diff_row(line, number, file.is_new(), LongLine::Wraps, cx))
            }
            Item::Cut(left_out) => {
                let lines = onehand_ui::Noun::new("diff line", "diff lines");
                let cut = onehand_ui::Cut::more(left_out).of(lines);
                band(cx).px_3().py_1().children(cut_line(&cut, cx))
            }
        };
        div()
            .w_full()
            .pl(GUTTER)
            .pr(tokens::SCROLLBAR_W)
            .child(drawn)
            .into_any_element()
    }

    /// A file's row in the list, opening what is under it.
    fn row(&self, section: &Section, cx: &mut Context<Self>) -> AnyElement {
        let path = section.file.path.clone();
        let name = format!("changes-file-{}", path.display());
        let Some(focus) = self.rows.get(&path) else {
            return div().into_any_element();
        };
        let press = Rc::new(
            cx.listener(move |view: &mut Self, _: &ClickEvent, _, cx| view.toggle(&path, cx)),
        );
        self.file_row(name.into(), focus, section, press, cx)
    }

    /// A file's row: its name, then its folder and what else to know of it,
    /// its lines counted and its change's letter kept at its end.
    pub(super) fn file_row(
        &self,
        name: SharedString,
        focus: &FocusHandle,
        section: &Section,
        press: Press,
        cx: &App,
    ) -> AnyElement {
        let file = &section.file;
        let updated = self.updated(file);
        let muted = cx.palette().muted_foreground;
        let counts = match file.lines.words() {
            Some(words) => Some(div().text_color(muted).child(words)),
            None => match file.lines {
                onehand_core::changes::Lines::Counted { added, removed } => {
                    line_counts(added, removed, cx)
                }
                onehand_core::changes::Lines::Binary
                | onehand_core::changes::Lines::TooLarge
                | onehand_core::changes::Lines::BinaryOrTooLarge
                | onehand_core::changes::Lines::NotYet
                | onehand_core::changes::Lines::None => None,
            },
        };
        let letter = div()
            .w(LETTER_W)
            .flex_none()
            .text_center()
            .text_color(change_ink(file.change, cx))
            .child(file.change.badge());
        // A filled dot, the mark a tree draws on a folder with changes in it.
        let dot = updated.then(|| {
            div()
                .debug_selector(|| "changes-updated".into())
                .size_1p5()
                .flex_none()
                .rounded_full()
                .bg(cx.palette().info)
        });
        let facts = div()
            .h_flex()
            .items_center()
            .gap_2()
            .children(dot)
            .children(counts)
            .child(letter);
        let row = fold_row(name, focus, title(&file.path))
            .code_title()
            .detail(detail(file))
            .facts(facts)
            .tip(tip(file, updated));
        match (file.opens(), &section.body) {
            (true, Body::Shut) => row.toggles(false, press),
            (true, Body::Waiting | Body::Open(_)) => row.toggles(true, press),
            (false, _) => row,
        }
        .into_any_element()
    }

    /// The open file's path, which opens it in the editor, and its *Copy*.
    fn tools(&self, section: &Section, cx: &App) -> Div {
        let file = &section.file;
        let path = file.path.display().to_string();
        let top = self
            .drive
            .listing()
            .map(|listing| listing.place.top.clone());
        let there = match file.change {
            FileChange::Deleted => None,
            FileChange::Modified
            | FileChange::Added
            | FileChange::Untracked
            | FileChange::Renamed
            | FileChange::Conflicted => top.map(|top| top.join(&file.path)),
        };
        let words = match there {
            Some(whole) => {
                let ask = self.ask.clone();
                path_link(format!("changes-open-{path}"), path.clone(), cx)
                    .on_click(move |_, window, cx| ask(&Ask::OpenFile(&whole), window, cx))
                    .into_any_element()
            }
            // Gone from the disk, it has nothing to open.
            None => cut_name(format!("changes-gone-{path}"), path.clone())
                .text_color(cx.palette().muted_foreground)
                .into_any_element(),
        };
        let copy = match &section.body {
            Body::Open(lines) => Some((lines.text.clone(), file.is_new())),
            Body::Shut | Body::Waiting => None,
        };
        let copy = copy.map(|(text, fresh)| {
            action(SharedString::from(format!("changes-copy-{path}")))
                .quiet_icon(false, cx)
                .short_icon()
                .flex_none()
                .icon(Icon::Copy)
                .named(match fresh {
                    true => "Copy the file's text",
                    false => "Copy the diff",
                })
                // Whole, also what the cap leaves out of the list.
                .on_click(move |_, _, cx: &mut App| {
                    let lines = lines_of(&text.rows, fresh).join("\n");
                    cx.write_to_clipboard(ClipboardItem::new_string(lines));
                })
        });
        band(cx)
            .h_flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .child(div().flex_1().min_w_0().child(words))
            .children(copy)
    }
}

/// The fill an open file's lines lie on, one band over all its items.
fn band(cx: &App) -> Div {
    onehand_ui::well(cx).rounded_none()
}

/// A file's name, which its row leads with.
fn title(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

/// What gives way beside the name: what else changed, what it was called,
/// and its folder.
fn detail(file: &File) -> String {
    let note = file.note.map(|note| note.words().to_string());
    let was = file
        .was
        .as_ref()
        .map(|was| format!("from {}", was.display()));
    let folder = file
        .path
        .parent()
        .map(|folder| folder.display().to_string());
    let folder = folder.filter(|folder| !folder.is_empty());
    let parts: Vec<String> = note.into_iter().chain(was).chain(folder).collect();
    parts.join(" · ")
}

/// A hover's lines: the path whole, then what the row cuts.
fn tip(file: &File, updated: bool) -> Vec<SharedString> {
    let was = file
        .was
        .as_ref()
        .map(|was| format!("Renamed from {}", was.display()));
    let note = file.note.map(|note| note.words().to_string());
    let updated = updated.then(|| "Changed since you last saw its lines".to_string());
    std::iter::once(file.path.display().to_string())
        .chain(was)
        .chain(note)
        .chain(updated)
        .map(SharedString::from)
        .collect()
}
