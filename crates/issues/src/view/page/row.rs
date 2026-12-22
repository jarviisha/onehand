//! One issue of the page's list, as a row on one line.

use super::super::detail::moment;
use super::super::detail::priority::{priority, priority_icon, priority_name};
use super::super::detail::work::work_mark;
use super::super::list::chip;
use super::IssuesView;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement, Rems,
    SharedString, StatefulInteractiveElement as _, Styled, div, relative, rems,
};
use onehand_core::issues::LabelKind;
use onehand_core::task::work::list::Row;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Short as _;
use onehand_ui::row_parts::surface as row_surface;
use onehand_ui::{action, meta_ink, status_ink};

/// How many labels a row draws before it counts the rest.
const ROW_LABELS: usize = 3;

/// The reference's slot: room for a five-digit number or *Draft*, so every
/// title starts on one edge. A longer reference widens its own row only.
const REFERENCE_W: Rems = rems(3.);

/// The project's slot at the row's end, so the labels before it and the age
/// after it line up down the list whatever the name.
const PROJECT_W: Rems = rems(9.);

/// The age's slot, room for *11mo*, so every age ends on the row's edge.
const UPDATED_W: Rems = rems(2.5);

/// A row: a step over a list's row, holding a mark and badges on one line
/// with room above and below them.
const ISSUE_ROW_H: Rems = rems(2.5);

/// The widest the note beside a title gets, so a long one leaves the title
/// room to be read.
const NOTE_MAX: Rems = rems(14.);

/// The most of its line that note takes, where the row is narrow.
const NOTE_SHARE: f32 = 0.36;

/// The labels' column: as wide on every row, so the head names it, and no
/// wider, so three long ones leave the title room; what runs over is cut.
const LABELS_W: Rems = rems(12.);

/// The page's width, in rems, below which a row keeps only its title, its
/// line and its age: the labels and the project would leave the title too
/// little to be read beside that line.
pub(super) const COLUMNS_MIN: f32 = 56.;

/// Where a row stands among the others, and how it is drawn there.
pub(super) struct Place {
    /// Its issue is the one picked: the arrow keys move it, and its fill
    /// alone says where they are, with no ring over it.
    pub(super) picked: bool,
    /// The page is wide enough for the labels and the project.
    pub(super) columns: bool,
    /// While the list chooses: whether it is chosen, and what keeps it from
    /// being. A press then chooses it.
    pub(super) choice: Option<(bool, Result<(), String>)>,
}

/// One issue on one line: whether it is open, the reference, the title, the
/// priority's mark, the work's mark and the line it reads as, or where it
/// went if it stopped matching; at the end its labels, its project and how
/// long ago it changed.
pub(super) fn issue_row(
    i: usize,
    place: Place,
    row: &Row<'_>,
    project: SharedString,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let theme = cx.palette();
    // Every quieter ink on the picked row is taken under the selected fill's
    // own ink, so it stays a step quieter there rather than sinking into it.
    let muted = onehand_ui::row_muted(place.picked, cx);
    let ink = status_ink(cx);
    let issue = row.item.issue;
    let (root, number) = (row.item.root.to_path_buf(), issue.number());

    // The reference leads the title in machine type and the middle ink:
    // context for the title, not a name of its own. On the picked row the step
    // is taken under the selected fill's ink, so it stays a step there.
    let reference = issue
        .reference()
        .map_or_else(|| "Draft".to_string(), str::to_string);
    let reference_ink = match place.picked {
        true => muted,
        false => meta_ink(cx),
    };
    let project = div()
        .flex_none()
        .w(PROJECT_W)
        .h_flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(muted)
        .child(onehand_ui::glyph(Icon::Folder).beside_meta())
        .child(div().min_w_0().truncate().child(project));
    // Whether it is open, in the hue of its state, the one coloured mark on
    // the line: open in the success ink, closed in the closed ink; the word
    // in its tooltip and its name.
    let (glyph, hue) = match issue.open() {
        true => (Icon::CircleDot, ink.success),
        false => (Icon::CircleCheck, ink.closed),
    };
    let said_state = if issue.open() { "Open" } else { "Closed" };
    let state = div()
        .id(("issues-page-state", i))
        .role(gpui::accesskit::Role::Image)
        .aria_label(said_state)
        .tooltip(onehand_ui::tip(move |window, cx| {
            onehand_ui::Tip::new(said_state).build(window, cx)
        }))
        .child(onehand_ui::glyph(glyph).beside_chrome().text_color(hue));
    // The title is what the row is, so it takes weight, as the age does; the
    // reference, the note and the project are context, in the regular weight
    // and the quieter inks.
    let title = onehand_ui::cut_name(("issues-page-title", i), issue.title().to_string())
        .flex_initial()
        .debug_selector(move || format!("issues-page-title-{i}"))
        .font_medium();
    let priority = priority(issue.body()).map(|said| {
        let name = priority_name(&said).to_string();
        let said_name = format!("Priority: {name}");
        div()
            .id(("issues-page-priority", i))
            .flex_none()
            .role(gpui::accesskit::Role::Image)
            .aria_label(said_name.clone())
            .tooltip(onehand_ui::tip(move |window, cx| {
                onehand_ui::Tip::new(said_name.clone()).build(window, cx)
            }))
            .child(
                onehand_ui::glyph(priority_icon(&said))
                    .beside_meta()
                    .text_color(muted),
            )
    });
    // Where a row that stopped matching went, after the title; else, while
    // the list chooses, what keeps an open issue from being chosen; else what
    // its work reads as. Whole in its tooltip, being cut.
    let said = (place.choice.as_ref())
        .filter(|_| issue.open())
        .and_then(|(_, can)| can.clone().err())
        .or_else(|| row.item.next.said.clone());
    let note = match (row.left.clone(), said) {
        (Some(left), _) => Some(
            div()
                .id(("issues-page-left", i))
                .text_color(muted)
                .child(left),
        ),
        (None, Some(why)) => {
            let said = why.clone();
            Some(
                div()
                    .id(("issues-page-said", i))
                    .debug_selector(move || format!("issues-page-said-{i}"))
                    .text_color(muted)
                    .tooltip(onehand_ui::tip(move |window, cx| {
                        onehand_ui::Tip::new(said.clone()).build(window, cx)
                    }))
                    .child(why),
            )
        }
        (None, None) => None,
    };
    let chosen = place.choice.as_ref().map(|(chosen, _)| *chosen);
    let changed = issue.changed();
    let age_ink = match place.picked {
        true => onehand_ui::chosen_ink(cx),
        false => meta_ink(cx),
    };
    let updated = div()
        .id(("issues-page-updated", i))
        .flex_none()
        .w(UPDATED_W)
        .h_flex()
        .justify_end()
        // Weighted as the title is, and a step over the muted ink: the middle
        // one, or on the picked row that fill's own ink. How fresh an issue
        // is is read down the column as the titles are.
        .font_medium()
        .text_xs()
        .text_color(age_ink)
        .tooltip(onehand_ui::tip(move |window, cx| {
            onehand_ui::Tip::new(moment(changed)).build(window, cx)
        }))
        .child(onehand_core::age(onehand_core::issues::now(), changed));

    let more = issue.labels().len().saturating_sub(ROW_LABELS);
    let hidden = issue
        .labels()
        .iter()
        .skip(ROW_LABELS)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    // A neutral label is drawn on the bubble's grey; on the picked row it
    // takes the well instead, a step clearer of that row's fill.
    let well = theme.muted;
    let labels = div()
        .h_flex()
        .flex_none()
        .w(LABELS_W)
        .overflow_hidden()
        .gap_1()
        .children(issue.labels().iter().take(ROW_LABELS).map(|label| {
            let neutral = LabelKind::of(label) == LabelKind::Category;
            chip(label.clone(), cx)
                .flex_initial()
                .min_w_0()
                .truncate()
                // Its edge stays: it is drawn from the label's ink, which the
                // well does not change.
                .when(place.picked && neutral, |chip| chip.bg(well))
        }))
        .when(more > 0, |labels| {
            labels.child(
                div()
                    .id(("issues-page-more-labels", i))
                    .flex_none()
                    .text_xs()
                    .text_color(muted)
                    .tooltip(onehand_ui::tip(move |window, cx| {
                        onehand_ui::Tip::new(hidden.clone()).build(window, cx)
                    }))
                    .child(format!("+{more}")),
            )
        });

    // The whole row at the meta size, the reference and the title with it:
    // many issues read down the list at a glance, and the title stands out by
    // its ink, not its size.
    let line = div()
        .h(ISSUE_ROW_H)
        .text_xs()
        .h_flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .children(chosen.map(|chosen| {
                    div()
                        .flex_none()
                        .child(onehand_ui::choice_mark(chosen, false, cx))
                }))
                .child(div().flex_none().child(state))
                .child(
                    div()
                        .flex_none()
                        .min_w(REFERENCE_W)
                        .text_color(reference_ink)
                        .font_family(theme.mono_font_family.clone())
                        .child(reference),
                )
                .child(title)
                .children(priority)
                .children(
                    (row.item.next.mark)
                        .map(|mark| work_mark(("issues-page-work", i), mark, muted, cx)),
                )
                .children(note.map(|note| {
                    // A share of the line, so a long title gives way first and
                    // a narrow row still leaves it most of the room.
                    div()
                        .h_flex()
                        .flex_none()
                        .max_w(relative(NOTE_SHARE))
                        .child(note.min_w_0().max_w(NOTE_MAX).truncate().text_xs())
                })),
        )
        .when(place.columns, |line| line.child(labels).child(project))
        .child(updated);

    row_surface(place.picked, cx)
        .id(("issues-page-row", i))
        .v_flex()
        .when(row.outside, |column| {
            column.child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1()
                    .pt_1()
                    .text_xs()
                    .text_color(muted)
                    .child(div().flex_1().child("Outside current filters"))
                    .child(
                        action(("issues-page-clear", i))
                            .short()
                            .quiet(cx)
                            .label("Clear filters")
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                // The row under it picks the issue; this only
                                // clears the filters.
                                cx.stop_propagation();
                                view.clear_filters(window, cx)
                            })),
                    ),
            )
        })
        .child(line)
        .on_click(cx.listener(
            move |view, _: &ClickEvent, window, cx| match view.choosing() {
                true => {
                    view.focus_page(window, cx);
                    view.choose(root.clone(), number, cx)
                }
                false => view.pick(root.clone(), number, window, cx),
            },
        ))
        .into_any_element()
}

/// The table's head over the rows: each column's name in the meta ink, in
/// the slots the rows draw theirs in, so every name stands over its column.
pub(super) fn head_row(columns: bool, choosing: bool, cx: &mut Context<IssuesView>) -> AnyElement {
    let name = |text: &'static str| div().flex_none().child(text);
    div()
        // The row's own inset, so the names start where the rows' content does.
        .px_2()
        .h(ISSUE_ROW_H)
        .text_xs()
        .text_color(meta_ink(cx))
        .h_flex()
        .items_center()
        .gap_3()
        .child(
            div()
                .h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                // The choice's slot while choosing, and the state mark's,
                // held empty.
                .when(choosing, |head| {
                    head.child(
                        div()
                            .flex_none()
                            .invisible()
                            .child(onehand_ui::choice_mark(false, false, cx)),
                    )
                })
                .child(
                    div()
                        .flex_none()
                        .invisible()
                        .child(onehand_ui::glyph(Icon::CircleCheck).beside_chrome()),
                )
                .child(div().flex_none().min_w(REFERENCE_W).child("Issue"))
                .child(name("Title")),
        )
        .when(columns, |head| {
            head.child(name("Labels").w(LABELS_W))
                .child(name("Project").w(PROJECT_W))
        })
        .child(name("Updated").w(UPDATED_W).h_flex().justify_end())
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::super::super::work::tests::{TWO_OPEN, rig_on};
    use super::*;
    use gpui::{Entity, TestAppContext, Window, px};
    use onehand_core::issues::IssueKey;
    use onehand_core::issues::work::ByNumber;
    use onehand_core::task::work::Next;
    use onehand_core::task::work::list::Item;

    /// The page's first row in a box `width` rems wide, its line `said`.
    struct Drawn {
        said: &'static str,
        view: Entity<IssuesView>,
        root: std::path::PathBuf,
        width: f32,
    }

    impl gpui::Render for Drawn {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let columns = self.width >= COLUMNS_MIN;
            let row = self.view.update(cx, |view, cx| {
                let issue = view.issues_of(&self.root, cx).unwrap().get(1).unwrap();
                let issue = issue.clone();
                let mut next: Next = view.next_of(&issue, None);
                next.said = Some(self.said.into());
                let item = Item {
                    root: &self.root,
                    key: IssueKey {
                        file: self.root.clone(),
                        number: 1,
                    },
                    issue: &issue,
                    next,
                };
                let row = Row {
                    item: &item,
                    left: None,
                    outside: false,
                };
                let place = Place {
                    picked: false,
                    columns,
                    choice: None,
                };
                issue_row(0, place, &row, "a-project-with-a-long-name".into(), cx)
            });
            div().w(rems(self.width)).child(row)
        }
    }

    /// Beside its line a long title keeps room to be read at every width,
    /// and neither runs into the other.
    #[gpui::test]
    fn a_long_title_is_read_beside_its_line(cx: &mut TestAppContext) {
        cx.update(onehand_ui::init);
        let long = "a title long enough to be cut at any width the page is drawn at ".repeat(4);
        let issues = TWO_OPEN.replace("\"one\"", &format!("\"{long}\""));
        let rig = rig_on("row-strain", &issues, ByNumber::new(), None, &[], cx);
        let mut whole = None;
        for (said, width) in [
            ("Verify failed: the command ended with code 101", 24.),
            ("Verify failed: the command ended with code 101", 30.),
            ("Verify failed: the command ended with code 101", 55.9),
            ("Verify failed: the command ended with code 101", 56.),
            ("Pull request #81 opened", 80.),
            ("Pull request #81 opened", 56.),
            ("Pull request #81 opened", 45.),
        ] {
            let (view, root) = (rig.view.clone(), rig.project.clone());
            let drawn = Drawn {
                said,
                view,
                root,
                width,
            };
            let (_, cx) = cx.add_window_view(move |_, _| drawn);
            cx.run_until_parked();
            let title = cx.debug_bounds("issues-page-title-0").unwrap();
            let note = cx.debug_bounds("issues-page-said-0").unwrap();
            assert!(title.size.width >= px(7. * 16.), "{width}: {title:?}");
            assert!(title.right() <= note.left(), "{width}");
            assert!(note.size.width > px(4. * 16.), "{width}: {note:?}");
            assert!(note.right() <= px(width * 16.), "{width}");
            // A short line is never cut for a long title.
            if said.starts_with("Pull") {
                let whole = *whole.get_or_insert(note.size.width);
                assert_eq!(note.size.width, whole, "{width}");
            }
        }
    }
}
