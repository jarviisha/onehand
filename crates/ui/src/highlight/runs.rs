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
    let mut ends: Vec<(usize, usize)> = order.iter().map(|&i| (styles[i].0.end, i)).collect();
    ends.sort_unstable();
    let ended: BTreeSet<usize> = ends.iter().map(|&(end, _)| end).collect();

    // Sweep the cuts in order, keeping the styles over the piece ahead in
    // the order they lay over one another.
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = Vec::new();
    let mut over: Vec<usize> = Vec::new();
    let (mut starts, mut stops) = (order.iter().peekable(), ends.iter().peekable());
    let mut at = whole.start;
    loop {
        while let Some(&&(end, i)) = stops.peek()
            && end <= at
        {
            over.retain(|&j| j != i);
            stops.next();
        }
        while let Some(&&i) = starts.peek()
            && styles[i].0.start <= at
        {
            over.push(i);
            starts.next();
        }
        let next = [
            starts.peek().map(|&&i| styles[i].0.start),
            stops.peek().map(|&&(end, _)| end),
            Some(whole.end),
        ]
        .into_iter()
        .flatten()
        .filter(|&cut| cut > at)
        .min();
        let Some(next) = next else {
            return runs;
        };
        let mut look = HighlightStyle::default();
        for &i in &over {
            lay_over(&mut look, &styles[i].1);
        }
        match runs.last_mut() {
            Some((last, last_look))
                if last.end == at && *last_look == look && !ended.contains(&at) =>
            {
                last.end = next;
            }
            _ => runs.push((at..next, look)),
        }
        at = next;
    }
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
