//! A row of a list picked from while the keyboard stays elsewhere: a
//! composer's candidates, the command palette, the prompts of a conversation.

use crate::button::{Action, Colors};
use crate::{Icon, Layout as _, Paint as _, Refuses, action, tokens};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, Interactivity, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Styled as _, Window,
};

/// What [`picker_row`] makes.
///
/// **Two facts, two marks.** `highlighted` is the row Enter would take now,
/// which the arrow keys move: it stands on the chosen grey. `selected` is the
/// value in force, which outlives the list: a check at the row's end, or a
/// choice mark at its start where a list is answered by marks. A list
/// opens on its value in force, so the two meet on one row, and it then says
/// both. The pointer over another row lays the fainter hover grey, so two rows
/// never look equally about to be taken.
#[derive(IntoElement)]
pub struct PickerRow {
    row: Action,
    height: Option<Pixels>,
    selected: bool,
    /// Whether one is picked or several, where a choice mark leads the row.
    choice: Option<bool>,
    wraps: bool,
    acts: bool,
    children: Vec<AnyElement>,
}

/// A row of a picker's list, `highlighted` while the list's keys are on it.
/// It draws only: the list keeps its keys, and says what a press does.
pub fn picker_row(id: impl Into<ElementId>, highlighted: bool, cx: &App) -> PickerRow {
    let p = cx.palette();
    PickerRow {
        row: action(id)
            .custom_step(
                Colors::new(cx)
                    .foreground(p.foreground)
                    .hover(p.list_hover)
                    .active(p.selected),
            )
            .highlighted(highlighted),
        height: None,
        selected: false,
        choice: None,
        wraps: false,
        acts: false,
        children: Vec::new(),
    }
}

impl PickerRow {
    /// Whether it is the value in force.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Led by a choice mark, round where `single` one is picked, in place of the
    /// check at its end: a list whose rows are answers, marked before they
    /// are sent.
    pub fn choice(mut self, single: bool) -> Self {
        self.choice = Some(single);
        self
    }

    /// Its content takes the lines it needs, and the row grows with it: words
    /// the app did not write.
    pub fn wraps(mut self) -> Self {
        self.wraps = true;
        self
    }

    /// It does something of its own rather than being one of the list's values,
    /// and is named a button, not an option.
    pub fn acts(mut self) -> Self {
        self.acts = true;
        self
    }

    /// `height` high, for a list that counts its rows in pixels; a row's
    /// height without it.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// What it says on a hover.
    pub fn tooltip(mut self, words: impl Into<SharedString>) -> Self {
        self.row = self.row.tooltip(words);
        self
    }

    /// Its accessible name, which its children do not give it.
    pub fn accessibility_label(mut self, name: impl Into<SharedString>) -> Self {
        self.row = self.row.accessibility_label(name);
        self
    }

    /// What a press runs.
    pub fn on_click(
        mut self,
        press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.row = self.row.on_click(press);
        self
    }
}

impl Refuses for PickerRow {
    fn refuses(mut self, why: Option<impl Into<SharedString>>) -> Self {
        self.row = self.row.refuses(why);
        self
    }
}

impl ParentElement for PickerRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements)
    }
}

impl InteractiveElement for PickerRow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.row.interactivity()
    }
}

impl RenderOnce for PickerRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let height = match self.height {
            Some(height) => gpui::DefiniteLength::from(height),
            None => tokens::ROW_H.into(),
        };
        let (selected, wraps) = (self.selected, self.wraps);
        let row = match wraps {
            true => self.row.wraps().styled(|style| style.min_h(height).px_3()),
            false => self.row.styled(|style| style.h(height).px_2()),
        };
        let row = match self.acts {
            true => row,
            false => row.option(self.selected),
        };
        // The gap of a list's row, wider than the one inside a button.
        let content = gpui::div()
            .h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .children(self.choice.map(|single| {
                gpui::div()
                    .flex_none()
                    .pr_1()
                    .child(crate::choice_mark(selected, single, cx))
            }))
            .children(self.children)
            .children((selected && self.choice.is_none()).then(|| {
                gpui::div()
                    .flex_none()
                    .debug_selector(|| "picker-check".into())
                    .child(crate::glyph(Icon::Check).beside_chrome())
            }));
        row.fills().child(content)
    }
}

#[cfg(test)]
mod tests;
