use super::{CODE_PAD, STAND_IN, Setting};
use crate::prose::inline::{CODE_SCALE, Highlight};
use gpui::{HighlightStyle, Hsla, TestAppContext, px, size};
use std::rc::Rc;

/// A code span stands a step smaller, padded on both sides inside its fill;
/// the fill spans the padded piece and reaches past the capitals by an
/// eighth of the code's size and half its descent, above and below. Words
/// around it stay at the body's size, with no fill.
#[gpui::test]
fn code_stands_padded_in_its_fill(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let ink = Hsla::red();
    let window = cx.add_empty_window();
    window.update(|window, _| {
        let text = "a `b` c".replace('`', "");
        let code = Highlight {
            style: HighlightStyle {
                background_color: Some(ink),
                ..Default::default()
            },
            family: Some("mono".into()),
            scale: Some(CODE_SCALE),
        };
        let setting = Setting {
            text: text.clone().into(),
            highlights: Rc::new(vec![(2..3, code)]),
            images: Rc::default(),
            style: window.text_style(),
            rem: window.rem_size(),
        };
        let size = setting.font_size();
        let laid = setting.lay_out(None, window);
        let ranges: Vec<_> = laid.pieces.iter().map(|p| p.range.clone()).collect();
        assert_eq!(ranges, [0..2, 2..3, 3..5]);
        let [before, code, after] = &laid.pieces[..] else {
            unreachable!()
        };
        assert_eq!(before.line.font_size, size);
        assert_eq!(code.line.font_size, size * CODE_SCALE);
        assert!(before.fill.is_none() && after.fill.is_none());
        assert_eq!(code.pad, CODE_PAD);
        assert_eq!(code.origin.x, before.line.width());
        assert_eq!(
            after.origin.x,
            code.origin.x + code.line.width() + CODE_PAD * 2.
        );
        let (fill, fill_ink) = code.fill.unwrap();
        assert_eq!(fill_ink, ink);
        assert_eq!(fill.origin.x, code.origin.x);
        assert_eq!(fill.size.width, code.line.width() + CODE_PAD * 2.);
        let baseline = code.origin.y
            + (code.height - code.line.ascent - code.line.descent) / 2.
            + code.line.ascent;
        let reach = size * CODE_SCALE * 0.125 + code.line.descent / 2.;
        let cap = fill.size.height - reach * 2.;
        assert!(cap > px(0.));
        assert!((fill.origin.y - (baseline - cap - reach)).abs() < px(0.01));
    });
}

/// An image among words stands as wide and high as it was measured, the
/// words after it moved past it, its middle on the middle of the body's line
/// as far as it fits above the words' baseline; one taller than the line
/// grows the line.
#[gpui::test]
fn an_image_stands_centred_on_its_line(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let window = cx.add_empty_window();
    window.update(|window, _| {
        let text = format!("a {STAND_IN} b");
        let at = 2..2 + STAND_IN.len();
        let style = window.text_style();
        let rem = window.rem_size();
        let line = window.pixel_snap(style.line_height.to_pixels(style.font_size, rem));
        for (width, height) in [(px(9.), line * 0.75), (px(30.), line * 2.)] {
            let setting = Setting {
                text: text.clone().into(),
                highlights: Rc::default(),
                images: Rc::new(vec![(at.clone(), size(width, height))]),
                style: style.clone(),
                rem,
            };
            let laid = setting.lay_out(None, window);
            let [before, image, after] = &laid.pieces[..] else {
                unreachable!()
            };
            assert_eq!(image.image, Some(0));
            assert_eq!(image.range, at);
            assert_eq!((image.width, image.height), (width, height));
            assert_eq!(image.origin.x, before.line.width());
            assert_eq!(after.origin.x, image.origin.x + width);
            // Its middle on the body's line box, as far as it fits above the
            // words' baseline, standing on that baseline.
            let (ascent, descent) = (before.line.ascent, before.line.descent);
            let baseline = before.origin.y + (before.height - ascent - descent) / 2. + ascent;
            let body = (line - ascent - descent) / 2. + ascent;
            let base = (height / 2. + body - line / 2.).max(px(0.)).min(height);
            assert!(
                (image.origin.y + base - baseline).abs() < px(0.01),
                "{height:?}"
            );
            assert!(laid.size.height >= height.max(line));
        }
    });
}

/// A paragraph with code in it, drawn again unchanged, is not laid out
/// again; changed, it is.
#[gpui::test]
fn a_flow_drawn_again_unchanged_keeps_its_layout(cx: &mut TestAppContext) {
    use crate::prose::state::Prose;
    use crate::prose::view::View;
    use gpui::{
        AppContext as _, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    };

    struct Page(Entity<Prose>);
    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let read = self.0.read(cx);
            div()
                .w(px(300.))
                .child(View::new(read.doc.clone(), read.error.clone()))
        }
    }
    cx.update(crate::init);
    let (page, cx) = cx.add_window_view(|_, cx| {
        let prose = cx.new(|cx| Prose::new("words with `code` in them\n", cx));
        Page(prose)
    });
    cx.run_until_parked();
    let laid = || super::LAID_OUT.get();
    let before = laid();
    assert!(before > 0, "laid out once drawn");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(laid(), before, "drawn again, unchanged");
    let prose = page.read_with(cx, |page, _| page.0.clone());
    cx.update(|_, cx| prose.update(cx, |prose, cx| prose.set_text("other `code`\n", cx)));
    cx.run_until_parked();
    assert!(laid() > before, "changed");
}
