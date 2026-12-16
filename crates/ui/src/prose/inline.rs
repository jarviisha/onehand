//! A run of Markdown's words drawn: its marks as runs of one shaped text,
//! its links in the link ink, opened on a release over them.

use super::doc::{Inline, Link, Mark};
use gpui::{
    App, Bounds, ClickEvent, CursorStyle, Element, ElementId, FontStyle, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId,
    MouseButton, MouseClickEvent, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    SharedString, StrikethroughStyle, StyledText, TextLayout, TextRun, TextStyle, UnderlineStyle,
    Window, px,
};
use std::{collections::HashMap, ops::Range, rc::Rc, sync::Arc};

/// What a press on a link runs, with the link's target.
pub(crate) type OnLink =
    Arc<dyn Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync>;

/// Link underlines at this share of the link's ink.
const LINK_UNDERLINE_INK: f32 = 0.4;
/// Strike and link underlines are this thick.
const MARK_LINE: Pixels = px(1.);

/// Each mark's highlight over its bytes.
pub(crate) type Highlights = Vec<(Range<usize>, Highlight)>;
/// Each link's target over its bytes.
pub(crate) type Targets = Vec<(Range<usize>, SharedString)>;

/// The inks and faces marks are drawn in.
#[derive(Clone)]
pub(crate) struct Inks {
    pub(crate) link: Hsla,
    pub(crate) inline_code: HighlightStyle,
    pub(crate) mono: SharedString,
}

/// Inline code is set at this share of the words around it.
pub(crate) const CODE_SCALE: f32 = 0.875;

/// A mark's highlight: its style, the family code is set in, and the share
/// of the body's size it takes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Highlight {
    pub(crate) style: HighlightStyle,
    pub(crate) family: Option<SharedString>,
    pub(crate) scale: Option<f32>,
}

/// `words`' highlights and links, a reference's target looked up in `links`.
pub(crate) fn marks(
    words: &Inline,
    links: &HashMap<String, Link>,
    inks: &Inks,
) -> (Highlights, Targets) {
    let mut highlights = Vec::new();
    let mut targets = Vec::new();
    for (range, mark) in &words.marks {
        let mut highlight = highlight(mark, inks);
        if let Some(link) = &mark.link {
            highlight.style.color = Some(inks.link);
            highlight.style.underline = Some(UnderlineStyle {
                thickness: MARK_LINE,
                color: Some(inks.link.opacity(LINK_UNDERLINE_INK)),
                wavy: false,
            });
            let url = link
                .reference
                .as_ref()
                .and_then(|id| links.get(id))
                .map_or(&link.url, |definition| &definition.url);
            targets.push((range.clone(), SharedString::from(url.clone())));
        }
        highlights.push((range.clone(), highlight));
    }
    (highlights, targets)
}

fn highlight(mark: &Mark, inks: &Inks) -> Highlight {
    let mut style = HighlightStyle::default();
    if mark.bold {
        // Strong words take the heaviest weight there is, the title's, as the
        // library sets them.
        style.font_weight = Some(crate::tokens::TITLE_WEIGHT);
    }
    if mark.italic {
        style.font_style = Some(FontStyle::Italic);
    }
    if mark.strike {
        style.strikethrough = Some(StrikethroughStyle {
            thickness: MARK_LINE,
            color: None,
        });
    }
    let (mut family, mut scale) = (None, None);
    if mark.code {
        style = style.highlight(inks.inline_code);
        family = Some(inks.mono.clone());
        scale = Some(CODE_SCALE);
    }
    Highlight {
        style,
        family,
        scale,
    }
}

/// The runs `len` bytes of text are shaped in: each highlight over `base`.
pub(crate) fn runs(
    len: usize,
    base: &TextStyle,
    highlights: &[(Range<usize>, Highlight)],
) -> Vec<TextRun> {
    let mut runs = Vec::with_capacity(highlights.len() * 2 + 1);
    let mut at = 0;
    for (range, highlight) in highlights {
        if at < range.start {
            runs.push(base.to_run(range.start - at));
        }
        let mut run = base.clone().highlight(highlight.style).to_run(range.len());
        if let Some(family) = &highlight.family {
            run.font.family = family.clone();
        }
        runs.push(run);
        at = range.end;
    }
    if at < len {
        runs.push(base.to_run(len - at));
    }
    runs
}

/// Words drawn as one shaped text, wrapped to their box.
pub(crate) struct Words {
    text: SharedString,
    highlights: Vec<(Range<usize>, Highlight)>,
    links: Rc<Vec<(Range<usize>, SharedString)>>,
    on_link: Option<OnLink>,
    selectable: bool,
    styled: StyledText,
}

impl Words {
    pub(crate) fn new(
        text: SharedString,
        highlights: Vec<(Range<usize>, Highlight)>,
        links: Vec<(Range<usize>, SharedString)>,
        on_link: Option<OnLink>,
        selectable: bool,
    ) -> Self {
        Self {
            styled: StyledText::new(text.clone()),
            text,
            highlights,
            links: Rc::new(links),
            on_link,
            selectable,
        }
    }
}

/// The link at `position` over `layout`, if any.
fn link_at(
    layout: &TextLayout,
    links: &[(Range<usize>, SharedString)],
    position: gpui::Point<Pixels>,
) -> Option<usize> {
    let index = layout.index_for_position(position).ok()?;
    links.iter().position(|(range, _)| range.contains(&index))
}

/// `url` opened as a press on a link opens it: by the caller's handler, else
/// in the browser for a left or middle press.
pub(crate) fn open_link(
    on_link: &Option<OnLink>,
    url: &SharedString,
    click: &ClickEvent,
    window: &mut Window,
    cx: &mut App,
) {
    if let Some(on_link) = on_link {
        on_link(url, click, window, cx);
        return;
    }
    let opens = match click {
        ClickEvent::Mouse(mouse) => {
            matches!(mouse.up.button, MouseButton::Left | MouseButton::Middle)
        }
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(tap) => !tap.long_press,
    };
    if opens {
        cx.open_url(url);
    }
}

impl IntoElement for Words {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Words {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let runs = runs(self.text.len(), &window.text_style(), &self.highlights);
        self.styled = StyledText::new(self.text.clone()).with_runs(runs);
        self.styled.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        self.styled
            .prepaint(id, inspector_id, bounds, &mut (), window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.styled.layout().clone();
        if self.selectable {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }
        // Only words under the pointer read where it is, so a view of many
        // answers is not drawn again on every move of the pointer.
        let hovered = hitbox
            .is_hovered(window)
            .then(|| link_at(&layout, &self.links, window.mouse_position()))
            .flatten();
        if hovered.is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        self.styled
            .paint(id, inspector_id, bounds, &mut (), &mut (), window, cx);
        if self.links.is_empty() {
            return;
        }
        let view = window.current_view();
        window.on_mouse_event({
            let (hitbox, layout, links) = (hitbox.clone(), layout.clone(), self.links.clone());
            let mut hovered = hovered;
            move |event: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let now = link_at(&layout, &links, event.position);
                if now != hovered {
                    hovered = now;
                    cx.notify(view);
                }
            }
        });
        window.on_mouse_event({
            let (hitbox, links, on_link) =
                (hitbox.clone(), self.links.clone(), self.on_link.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if !phase.bubble() || !hitbox.is_hovered(window) {
                    return;
                }
                let Some(ix) = link_at(&layout, &links, event.position) else {
                    return;
                };
                cx.stop_propagation();
                let click = ClickEvent::Mouse(MouseClickEvent {
                    down: MouseDownEvent {
                        button: event.button,
                        position: event.position,
                        modifiers: event.modifiers,
                        click_count: event.click_count,
                        first_mouse: false,
                    },
                    up: event.clone(),
                });
                open_link(&on_link, &links[ix].1, &click, window, cx);
            }
        });
    }
}
