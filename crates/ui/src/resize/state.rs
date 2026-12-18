//! Where a split's dividers stand: each panel's size along the split, the box
//! the split and each panel were last laid out in, and the drag under way.
//!
//! A panel is drawn at the size held here once it has one; until then flex
//! lays it out and its first measure becomes its size. When the split itself
//! grows or shrinks, a fixed panel keeps its size and the rest share what is
//! left in the shares they had.

use gpui::{Along as _, Axis, Bounds, Pixels, px};
use std::ops::Range;

/// The least a panel is laid out or dragged to when it names no range.
pub(crate) const PANEL_MIN: Pixels = px(100.);

/// One panel as last laid out.
#[derive(Clone, Debug, Default)]
pub(super) struct Slot {
    /// The size it is drawn at, once one is known.
    pub(super) size: Option<Pixels>,
    /// The size last asked of it (its first, a drag's, an owner's): a new
    /// length is shared out by these, so a squeeze that held a panel at its
    /// least gives the shares back as the split grows.
    share: Option<Pixels>,
    bounds: Bounds<Pixels>,
    range: Range<Pixels>,
    fixed: bool,
}

/// Every panel of one split, and the split's own box.
#[derive(Debug)]
pub(crate) struct Sizes {
    axis: Axis,
    slots: Vec<Slot>,
    bounds: Bounds<Pixels>,
    /// The divider being dragged: the one after panel `n`.
    pub(super) resizing: Option<usize>,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            axis: Axis::Horizontal,
            slots: Vec::new(),
            bounds: Bounds::default(),
            resizing: None,
        }
    }
}

impl Sizes {
    /// Each panel's size along the split, first to last; nothing for one not
    /// yet measured.
    pub(super) fn sizes(&self) -> Vec<Pixels> {
        self.slots
            .iter()
            .map(|slot| slot.size.unwrap_or_default())
            .collect()
    }

    pub(super) fn slot(&self, ix: usize) -> Option<&Slot> {
        self.slots.get(ix)
    }

    /// Where panel `ix` starts along the split, as last laid out.
    pub(super) fn lead(&self, ix: usize) -> Pixels {
        self.slots
            .get(ix)
            .map(|slot| slot.bounds.origin.along(self.axis))
            .unwrap_or_default()
    }

    /// Take `sizes` from an owner that keeps its own record of them; true when
    /// that changed anything. Given every size and a length, they are shares
    /// of it; a size given as none leaves the panel to be measured again.
    pub(super) fn adopt(&mut self, sizes: &[Option<Pixels>]) -> bool {
        if self.slots.len() < sizes.len() {
            self.slots.resize_with(sizes.len(), Slot::default);
        }
        let total: f32 = sizes.iter().flatten().copied().map(f32::from).sum();
        let room = f32::from(self.room());
        let scale = match room > 0. && total > 0. && sizes.iter().all(Option::is_some) {
            true => room / total,
            false => 1.,
        };
        let mut changed = false;
        for (slot, size) in self.slots.iter_mut().zip(sizes) {
            let size = size.map(|size| px(f32::from(size) * scale));
            changed |= slot.size != size;
            slot.size = size;
            slot.share = size;
        }
        changed
    }

    /// Whether the split was last laid out in `bounds`.
    pub(super) fn bounds_are(&self, bounds: Bounds<Pixels>) -> bool {
        self.bounds == bounds
    }

    fn room(&self) -> Pixels {
        self.bounds.size.along(self.axis)
    }

    /// Hold `count` panels laid along `axis`; true when that changed anything.
    pub(super) fn hold(&mut self, axis: Axis, count: usize) -> bool {
        if self.axis == axis && self.slots.len() == count {
            return false;
        }
        self.axis = axis;
        self.slots.resize_with(count, Slot::default);
        self.fit();
        true
    }

    /// Whether [`Self::measure`] with these would change anything: a panel
    /// reports its box every frame it is drawn, and the same box again is no
    /// news to anyone reading the sizes.
    pub(super) fn measure_changes(
        &self,
        ix: usize,
        bounds: Bounds<Pixels>,
        range: &Range<Pixels>,
        fixed: bool,
    ) -> bool {
        self.slots.get(ix).is_none_or(|slot| {
            slot.size.is_none()
                || slot.bounds != bounds
                || slot.range != *range
                || slot.fixed != fixed
        })
    }

    /// Panel `ix` laid out in `bounds`: a panel's first measure is its size.
    pub(super) fn measure(
        &mut self,
        ix: usize,
        bounds: Bounds<Pixels>,
        range: Range<Pixels>,
        fixed: bool,
    ) {
        let axis = self.axis;
        let Some(slot) = self.slots.get_mut(ix) else {
            return;
        };
        if slot.size.is_none() {
            slot.size = Some(bounds.size.along(axis));
            slot.share = slot.size;
        }
        slot.bounds = bounds;
        slot.range = range;
        slot.fixed = fixed;
    }

    /// The split laid out in `bounds`; true when its length along the split
    /// changed, which shares the new room out again.
    pub(super) fn set_bounds(&mut self, bounds: Bounds<Pixels>) -> bool {
        let resized = self.bounds.size.along(self.axis) != bounds.size.along(self.axis);
        self.bounds = bounds;
        if resized {
            self.fit();
        }
        resized
    }

    /// Share the split's room out again: fixed panels keep their sizes, the
    /// rest take what is left in the shares they had, none below its least
    /// (one held there gives the others its share). Nothing moves while a
    /// panel has no size yet (flex fits those already), or while the fixed
    /// panels alone overfill the room, so the shares survive till it grows.
    fn fit(&mut self) {
        if self.room() == px(0.) || self.slots.iter().any(|slot| slot.size.is_none()) {
            return;
        }
        let total = |fixed: bool| -> f32 {
            self.slots
                .iter()
                .filter(|slot| slot.fixed == fixed)
                .filter_map(|slot| slot.size)
                .map(f32::from)
                .sum()
        };
        let (kept, shared) = (total(true), total(false));
        let mut left = f32::from(self.room()) - kept;
        if !shared.is_finite() || shared <= 0. || left <= 0. {
            return;
        }
        let mut sharing: Vec<usize> = (0..self.slots.len())
            .filter(|&ix| !self.slots[ix].fixed)
            .collect();
        let was: Vec<f32> = (self.slots.iter())
            .map(|slot| slot.share.or(slot.size).map(f32::from).unwrap_or_default())
            .collect();
        let leasts: Vec<f32> = (self.slots.iter())
            .map(|slot| f32::from(slot.range.start))
            .collect();
        let least = |ix: usize| leasts[ix];
        // Each round holds at their least the panels a share would take
        // below it, until the rest all keep above theirs.
        loop {
            let shared: f32 = sharing.iter().map(|&ix| was[ix]).sum();
            let held: Vec<usize> = (sharing.iter().copied())
                .filter(|&ix| shared <= 0. || left * was[ix] / shared < least(ix))
                .collect();
            if held.is_empty() {
                for &ix in &sharing {
                    self.slots[ix].size = Some(px(left * was[ix] / shared));
                }
                return;
            }
            for ix in held {
                self.slots[ix].size = Some(px(least(ix)));
                left -= least(ix);
                sharing.retain(|&other| other != ix);
            }
            if sharing.is_empty() {
                return;
            }
        }
    }

    /// Drag the divider after panel `ix` so that panel is `size` long.
    ///
    /// Growing, it takes the room from the panels after it, each down to its
    /// least, a fixed one only when it is the very next. Shrinking, it stops
    /// at its own least and the rest of the way comes out of the panels
    /// before it (not fixed ones), each down to its least; the next panel
    /// takes what was given up. A total over the split's room comes off the
    /// dragged panel, down to its least.
    pub(super) fn resize_at(&mut self, ix: usize, size: Pixels) {
        if ix + 1 >= self.slots.len() {
            return;
        }
        let old: Vec<Pixels> = self.sizes();
        if size == old[ix] {
            return;
        }
        let range = self.slots[ix].range.clone();
        let wanted = size.min(range.end).max(range.start);
        let mut new = old.clone();
        new[ix] = wanted;
        let slots = &self.slots;
        if size > old[ix] {
            let after = (ix + 1..new.len()).filter(|&i| !slots[i].fixed || i == ix + 1);
            take(&mut new, slots, after, wanted - old[ix]);
        } else {
            let before = (0..ix).rev().filter(|&i| !slots[i].fixed);
            let owed = take(&mut new, slots, before, wanted - size);
            new[ix + 1] += old[ix] - size - owed;
        }
        let total = px(new.iter().copied().map(f32::from).sum());
        if total > self.room() {
            new[ix] = (new[ix] - (total - self.room())).max(range.start);
        }
        for (slot, size) in self.slots.iter_mut().zip(new) {
            slot.size = Some(size);
            slot.share = Some(size);
        }
    }
}

/// Take up to `owed` from the panels `order` names, in turn, each down to its
/// least; what could not be taken.
fn take(
    sizes: &mut [Pixels],
    slots: &[Slot],
    order: impl Iterator<Item = usize>,
    mut owed: Pixels,
) -> Pixels {
    for i in order {
        if owed <= px(0.) {
            break;
        }
        let give = owed.min((sizes[i] - slots[i].range.start).max(px(0.)));
        sizes[i] -= give;
        owed -= give;
    }
    owed
}
