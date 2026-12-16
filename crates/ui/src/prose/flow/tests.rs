use super::{CODE_PAD, Setting};
use crate::prose::inline::{CODE_SCALE, Highlight};
use gpui::{HighlightStyle, Hsla, TestAppContext, px};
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
