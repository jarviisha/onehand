//! Overlapping styled ranges laid flat: runs in order, side by side, that
//! cover a whole range once.

use gpui::HighlightStyle;
use std::collections::BTreeSet;
use std::ops::Range;

/// `styles` laid flat over `whole`.
///
/// Where ranges overlap, each style lays over the ones that started before
/// it (or, starting together, came before it in `styles`), field by field.
/// Pieces of one look side by side join into one run, except where some
/// range ended between them.
pub(super) fn flatten(
    whole: &Range<usize>,
    styles: &[(Range<usize>, HighlightStyle)],
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut order: Vec<usize> = (0..styles.len())
        .filter(|&i| !styles[i].0.is_empty())
        .collect();
    if order.is_empty() {
        return Vec::new();
    }
    // Who lays over whom: by start, then by place in `styles`.
    order.sort_by_key(|&i| (styles[i].0.start, i));

    let ends: BTreeSet<usize> = order.iter().map(|&i| styles[i].0.end).collect();
    let mut cuts: BTreeSet<usize> = order
        .iter()
        .flat_map(|&i| [styles[i].0.start, styles[i].0.end])
        .collect();
    cuts.insert(whole.start);
    cuts.insert(whole.end);

    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let cuts: Vec<usize> = cuts.into_iter().collect();
    for pair in cuts.windows(2) {
        let piece = pair[0]..pair[1];
        let mut look = HighlightStyle::default();
        for &i in &order {
            let range = &styles[i].0;
            if range.start <= piece.start && piece.end <= range.end {
                lay_over(&mut look, &styles[i].1);
            }
        }
        match runs.last_mut() {
            Some((last, last_look))
                if last.end == piece.start
                    && *last_look == look
                    && !ends.contains(&piece.start) =>
            {
                last.end = piece.end;
            }
            _ => runs.push((piece, look)),
        }
    }
    runs
}

/// `over` laid on `look`: each field `over` sets wins.
fn lay_over(look: &mut HighlightStyle, over: &HighlightStyle) {
    look.color = over.color.or(look.color);
    look.font_weight = over.font_weight.or(look.font_weight);
    look.font_style = over.font_style.or(look.font_style);
    look.background_color = over.background_color.or(look.background_color);
    look.underline = over.underline.or(look.underline);
    look.strikethrough = over.strikethrough.or(look.strikethrough);
    look.fade_out = over.fade_out.or(look.fade_out);
}
