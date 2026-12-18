//! A document kept as its text comes: a small replacement read at once, a
//! larger one and every addition read on the background executor, the
//! additions that wait while a read runs merged into the next one.

use super::doc::Doc;
use gpui::{Context, ListAlignment, ListState, Task, px};
use std::{cell::Cell, rc::Rc, sync::Arc};

/// A replacement this long or shorter is read at once, so it draws whole on
/// its first frame.
const READ_AT_ONCE: usize = 4 * 1024;
/// The most waiting changes one background read takes.
const MERGED: usize = 64;
/// How far past its box a scrolling document lays out its blocks.
const OVERDRAW: gpui::Pixels = px(1000.);

/// A document scrolling in a box of its own: its blocks a list, every one
/// measured, and the setting they were measured in.
#[derive(Clone)]
pub(crate) struct Scroll {
    pub(crate) list: ListState,
    setting: Rc<Cell<Option<u64>>>,
}

impl Scroll {
    fn new() -> Self {
        Self {
            list: ListState::new(0, ListAlignment::Top, OVERDRAW).measure_all(),
            setting: Rc::default(),
        }
    }

    /// Every block measured again, keeping its old height until then.
    fn remeasure(&self) {
        let count = self.list.item_count();
        if count > 0 {
            self.list.remeasure_items(0..count);
        }
    }

    /// The list held at `count` blocks, measured again when the words'
    /// `setting` changed: the list sees a width change, not a size or face.
    pub(crate) fn hold(&self, count: usize, setting: u64) {
        if self.list.item_count() != count {
            self.list.reset(count);
        }
        if self
            .setting
            .replace(Some(setting))
            .is_some_and(|was| was != setting)
        {
            self.remeasure();
        }
    }
}

enum Change {
    Add(String),
    Replace(String),
}

/// Markdown text and the document read from it. The document drawn may lag
/// the text by the reads still running; each read that ends is drawn.
pub(crate) struct Prose {
    text: String,
    /// What is drawn.
    pub(crate) doc: Arc<Doc>,
    /// Why the last read failed, drawn in place of the document.
    pub(crate) error: Option<String>,
    /// Bumped by every replacement, so a selection made before it ends.
    pub(crate) replaced: u64,
    /// Where it stands when it scrolls in its own box.
    pub(crate) scroll: Scroll,
    /// Its keys' focus.
    pub(crate) focus: gpui::FocusHandle,
    /// The document the next read starts from: the last read's.
    base: Arc<Doc>,
    waiting: Vec<Change>,
    reading: Option<Task<()>>,
    /// Bumped by a replacement read at once: a read begun before it is
    /// thrown away when it ends.
    generation: u64,
}

impl Prose {
    pub(crate) fn new(text: &str, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            text: String::new(),
            doc: Arc::default(),
            error: None,
            replaced: 0,
            scroll: Scroll::new(),
            focus: cx.focus_handle(),
            base: Arc::default(),
            waiting: Vec::new(),
            reading: None,
            generation: 0,
        };
        this.replace(text, cx);
        this
    }

    /// `more` added at the end.
    pub(crate) fn push_str(&mut self, more: &str, cx: &mut Context<Self>) {
        if more.is_empty() {
            return;
        }
        self.text.push_str(more);
        self.waiting.push(Change::Add(more.to_string()));
        self.read_on(cx);
    }

    /// `text` in place of what it held: an addition when it only extends it.
    pub(crate) fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if text == self.text {
            return;
        }
        if !self.text.is_empty()
            && self.error.is_none()
            && let Some(more) = text.strip_prefix(self.text.as_str())
        {
            let more = more.to_string();
            self.push_str(&more, cx);
            return;
        }
        self.replace(text, cx);
    }

    fn replace(&mut self, text: &str, cx: &mut Context<Self>) {
        self.text = text.to_string();
        self.replaced += 1;
        if text.len() <= READ_AT_ONCE {
            self.generation += 1;
            self.waiting.clear();
            match Doc::parse(text) {
                Ok(doc) => self.commit(Arc::new(doc), true),
                Err(error) => self.error = Some(error),
            }
            cx.notify();
            // A read still running ends into a document already replaced.
            self.read_on(cx);
            return;
        }
        self.waiting.push(Change::Replace(text.to_string()));
        self.read_on(cx);
    }

    /// `doc` drawn: read `whole`, every block measured again; read on from
    /// what was drawn, only the blocks it changed, the scroll place kept.
    fn commit(&mut self, doc: Arc<Doc>, whole: bool) {
        if whole {
            self.scroll.remeasure();
        } else {
            self.splice(&doc);
        }
        self.base = doc.clone();
        self.doc = doc;
        self.error = None;
    }

    /// The list told of blocks added at the end: the blocks from the first
    /// that changed to the old last one measured again, the new ones
    /// spliced in after them. A count that did not grow is left to the
    /// list's reset when drawn.
    fn splice(&self, new: &Doc) {
        let (old, list) = (&self.doc.blocks, &self.scroll.list);
        let (was, now) = (old.len(), new.blocks.len());
        if was == 0 || now <= was || list.item_count() != was {
            return;
        }
        let kept = old
            .iter()
            .zip(&new.blocks)
            .take(was - 1)
            .take_while(|(old, new)| old.span == new.span)
            .count();
        list.remeasure_items(kept..was);
        list.splice(was..was, now - was);
    }

    fn read_on(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() || self.waiting.is_empty() {
            return;
        }
        let take = self.waiting.len().min(MERGED);
        let changes: Vec<Change> = self.waiting.drain(..take).collect();
        let whole = changes
            .iter()
            .any(|change| matches!(change, Change::Replace(_)));
        let base = self.base.clone();
        let generation = self.generation;
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { apply(base, changes) })
                .await;
            this.update(cx, |this, cx| {
                this.reading = None;
                if this.generation == generation {
                    match read {
                        Ok(doc) => this.commit(Arc::new(doc), whole),
                        Err(error) => this.error = Some(error),
                    }
                    cx.notify();
                }
                this.read_on(cx);
            })
            .ok();
        }));
    }
}

/// `changes` made to `base`, in order: additions joined, a replacement
/// starting over from its text.
fn apply(base: Arc<Doc>, changes: Vec<Change>) -> Result<Doc, String> {
    let mut doc = Arc::unwrap_or_clone(base);
    let mut more = String::new();
    for change in changes {
        match change {
            Change::Add(text) => more.push_str(&text),
            Change::Replace(text) => {
                doc = Doc::default();
                more = text;
            }
        }
    }
    doc.append(&more)?;
    Ok(doc)
}

#[cfg(test)]
mod tests;
