//! The form a new issue or an edit is written in, and how it is drawn.

use super::IssuesView;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, Context, IntoElement, ParentElement, SharedString, Styled, Window,
    div,
};
use onehand_core::issues::drive::Change;
use onehand_core::issues::template::{self, IssueTemplate};
use onehand_core::issues::{self, Draft};
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::Quiet as _;
use onehand_ui::Refuses as _;
use onehand_ui::Short as _;
use onehand_ui::text_area;
use onehand_ui::text_input;
use onehand_ui::{action, field};

/// The form a new issue or an edit is written in.
pub(super) struct Form {
    /// The issue being edited, or `None` for a new one.
    editing: Option<u64>,
    /// How the issue being edited is named on its forge; `None` for a draft
    /// or a new issue.
    editing_reference: Option<String>,
    title: onehand_ui::TextBox,
    labels: onehand_ui::TextBox,
    body: onehand_ui::TextArea,
    /// What the three said when the form opened, so a form nobody changed is
    /// dropped without asking.
    opened: (String, String, String),
}

impl Form {
    /// Whether anything was typed since the form opened.
    pub(super) fn changed(&self, cx: &App) -> bool {
        let now = (
            self.title.value(cx).to_string(),
            self.labels.value(cx).to_string(),
            self.body.value(cx).to_string(),
        );
        now != self.opened
    }
}

impl IssuesView {
    /// Open the form, empty for a new issue or holding what issue `editing`
    /// says now, once a draft already open with changes in it has been asked
    /// about.
    pub(super) fn open_form(
        &mut self,
        editing: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.unless_drafting(window, cx, move |view, window, cx| {
            view.open_form_now(editing, window, cx)
        });
    }

    fn open_form_now(&mut self, editing: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let current = editing.and_then(|n| self.issues_of(&root, cx)?.get(n).cloned());
        let (title, labels, body) = match &current {
            Some(issue) => (
                issue.title().to_string(),
                issue.labels().join(", "),
                issue.body().to_string(),
            ),
            None => Default::default(),
        };
        let opened = (title.clone(), labels.clone(), body.clone());
        let form = Form {
            opened,
            editing,
            editing_reference: current
                .as_ref()
                .and_then(|issue| issue.reference().map(str::to_string)),
            title: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder("Title").default_value(title)
            }),
            labels: onehand_ui::TextBox::new(window, cx, |b| {
                b.placeholder("bug, docs").default_value(labels)
            }),
            body: onehand_ui::TextArea::new(window, cx, |b| {
                b.placeholder("What is it about? Markdown is fine.")
                    .default_value(body)
            }),
        };
        form.title.focus(window, cx);
        if let Some(state) = self.state_mut() {
            state.form = Some(form);
        }
        self.detail = true;
        self.status = None;
        cx.notify();
    }

    /// The templates the active project offers: its own, or the shipped
    /// ones until its own are read or when it keeps none.
    fn templates(&self, cx: &App) -> Vec<IssueTemplate> {
        self.root
            .as_ref()
            .and_then(|root| self.roots.get(root))
            .map_or_else(onehand_core::issues::template::shipped, |state| {
                state.file.read(cx).templates.clone()
            })
    }

    /// Fill the new issue's body from the project's template `at`, and add the
    /// labels it carries to those typed. Only a body still empty, or still
    /// another template's untouched, is filled: nothing typed is replaced.
    fn apply_template(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let templates = self.templates(cx);
        let Some(form) = self.state_mut().and_then(|state| state.form.as_ref()) else {
            return;
        };
        let Some(template) = templates.get(at).cloned() else {
            return;
        };
        let body = form.body.value(cx).to_string();
        let typed = issues::parse_labels(&form.labels.value(cx));
        let Some((body, labels)) = template::fill(&body, typed, &template, &templates) else {
            return;
        };
        form.body.set_value(body, window, cx);
        form.labels.set_value(labels.join(", "), window, cx);
        cx.notify();
    }

    pub(super) fn cancel_form(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.state_mut() {
            state.form = None;
            cx.notify();
        }
    }

    /// Save the form; a new issue then `queue`d to run, as the form says it,
    /// asked in `window`.
    pub(super) fn save_form(&mut self, queue: bool, window: &Window, cx: &mut Context<Self>) {
        let Some(form) = self.state_mut().and_then(|state| state.form.as_ref()) else {
            return;
        };
        let editing = form.editing;
        let draft = Draft {
            title: form.title.value(cx).to_string(),
            body: form.body.value(cx).to_string(),
            labels: issues::parse_labels(&form.labels.value(cx)),
        };
        let seen = (draft.title.clone(), draft.body.clone());
        let change = match editing {
            Some(number) => Change::Edit { number, draft },
            None => Change::Create(draft),
        };
        let queue = queue.then(|| (seen, window.window_handle()));
        self.change_then(change, queue, cx);
    }
}

/// The templates a new issue can be started from, while its body is still
/// fillable; a template fills in the body only, and adds no field.
fn templates_row(
    form: &Form,
    templates: &[IssueTemplate],
    cx: &mut Context<IssuesView>,
) -> Option<AnyElement> {
    if form.editing.is_some() || !template::fillable(&form.body.value(cx), templates) {
        return None;
    }
    let muted = cx.palette().muted_foreground;
    Some(
        div()
            .h_flex()
            .gap_1()
            .items_center()
            .child(div().text_xs().text_color(muted).child("Template"))
            .children(templates.iter().enumerate().map(|(at, t)| {
                action(("issue-form-template", at))
                    .short()
                    .quiet(cx)
                    .label(t.name.clone())
                    .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
                        view.apply_template(at, window, cx)
                    }))
            }))
            .into_any_element(),
    )
}

/// The form: title, labels, body, then Save and Cancel under what they act on.
/// `project` names where the issue is kept, on the page, where the list spans
/// projects.
pub(super) fn form_view(
    form: &Form,
    project: Option<SharedString>,
    templates: &[IssueTemplate],
    writing: bool,
    queue: Option<Result<(), String>>,
    cx: &mut Context<IssuesView>,
) -> AnyElement {
    let muted = cx.palette().muted_foreground;
    // The one rule core holds a draft to, said above the submit once the
    // person has written something, and the reason the submit refuses.
    let problem = issues::title_problem(&form.title.value(cx));
    let shown = problem.filter(|_| form.changed(cx));
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .v_flex()
        .gap_4()
        .p_4()
        .child(div().text_xs().text_color(muted).child({
            let said = match form.editing {
                Some(_) => match &form.editing_reference {
                    Some(reference) => format!("Editing {reference}"),
                    None => "Editing draft".to_string(),
                },
                None => "New issue".to_string(),
            };
            match project {
                Some(project) => format!("{said} in {project}"),
                None => said,
            }
        }))
        .child(field(
            "Title",
            None,
            text_input(&form.title, cx).short(),
            cx,
        ))
        .child(field(
            "Labels",
            Some("Separated by commas".into_any_element()),
            text_input(&form.labels, cx).short(),
            cx,
        ))
        .children(templates_row(form, templates, cx))
        .child(
            field(
                "Description",
                None,
                div()
                    .flex_1()
                    .min_h_0()
                    .child(text_area(&form.body, cx).h_full()),
                cx,
            )
            .flex_1()
            .min_h_0(),
        )
        .children(onehand_ui::problems(shown, cx))
        .child(
            div()
                .h_flex()
                .gap_2()
                .justify_end()
                .child(
                    action("issue-form-cancel")
                        .short()
                        .quiet(cx)
                        .label("Cancel")
                        .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.cancel_form(cx))),
                )
                .when_some(queue.filter(|_| form.editing.is_none()), |row, queue| {
                    // The draft's problem first: the board's is no use until
                    // there is an issue to queue.
                    let refused = problem
                        .map(SharedString::from)
                        .or(queue.err().map(Into::into));
                    row.child(
                        action("issue-form-save-queue")
                            .short()
                            .secondary()
                            .loading(writing)
                            .label("Create and queue")
                            .tooltip(
                                "Create it, then put it in To do on the board, accepted to run",
                            )
                            .refuses(refused)
                            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                                view.save_form(true, window, cx)
                            })),
                    )
                })
                .child(
                    action("issue-form-save")
                        .short()
                        .primary()
                        .loading(writing)
                        .label(match form.editing {
                            Some(_) => "Save",
                            None => "Create issue",
                        })
                        .refuses(problem)
                        .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                            view.save_form(false, window, cx)
                        })),
                ),
        )
        .into_any_element()
}
