//! A document kept as its text comes: a small replacement read at once, a
//! larger one and every addition read on the background executor, the
//! additions that wait while a read runs merged into the next one.

use super::doc::Doc;
use gpui::{Context, Task};
use std::sync::Arc;

/// A replacement this long or shorter is read at once, so it draws whole on
/// its first frame.
const READ_AT_ONCE: usize = 4 * 1024;
/// The most waiting changes one background read takes.
const MERGED: usize = 64;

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
                Ok(doc) => {
                    let doc = Arc::new(doc);
                    self.base = doc.clone();
                    self.doc = doc;
                    self.error = None;
                }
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

    fn read_on(&mut self, cx: &mut Context<Self>) {
        if self.reading.is_some() || self.waiting.is_empty() {
            return;
        }
        let take = self.waiting.len().min(MERGED);
        let changes: Vec<Change> = self.waiting.drain(..take).collect();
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
                        Ok(doc) => {
                            let doc = Arc::new(doc);
                            this.base = doc.clone();
                            this.doc = doc;
                            this.error = None;
                        }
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
