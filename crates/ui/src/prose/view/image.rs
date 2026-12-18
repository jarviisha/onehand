//! Images in Markdown: alone in their paragraph, one under another at their
//! own size, or among words, a line's height and a stand-in in the text.

use super::Frame;
use crate::prose::{
    doc::{Image, Inline},
    flow::{Flow, Picture, STAND_IN, picture},
    inline::{OnLink, Targets, marks, open_link},
};
use gpui::{
    AnyElement, ClickEvent, ImageSource, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use std::{cell::RefCell, collections::HashMap, hash::Hasher as _, ops::Range, sync::Arc};

/// The most images written as `data:` URLs kept read.
const KEPT_IMAGES: usize = 32;

thread_local! {
    static READ: RefCell<HashMap<u64, Option<Arc<gpui::Image>>>> = RefCell::new(HashMap::new());
}

fn hash(of: impl std::hash::Hash) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// What `url` shows: an image written into the text as a `data:` URL, read
/// once and kept; anything else loaded from where it points.
pub(super) fn source(url: &str) -> ImageSource {
    if url.starts_with("data:") {
        let key = hash(url);
        let image = READ.with(|read| read.borrow().get(&key).cloned());
        // A URL that does not read is kept as such, so it is not read again.
        let image = image.unwrap_or_else(|| {
            let image = decode(url);
            READ.with(|read| {
                let mut read = read.borrow_mut();
                // ponytail: dropped whole when full, as the other caches.
                if read.len() >= KEPT_IMAGES {
                    read.clear();
                }
                read.insert(key, image.clone());
            });
            image
        });
        if let Some(image) = image {
            return ImageSource::Image(image);
        }
    }
    url.into()
}

/// Whether `url` has been read, as an image or as none.
#[cfg(test)]
pub(super) fn was_read(url: &str) -> bool {
    READ.with(|read| read.borrow().contains_key(&hash(url)))
}

/// A `data:` URL whose type names an image GPUI reads; anything else stays
/// a URL, so the loader says it failed.
fn decode(url: &str) -> Option<Arc<gpui::Image>> {
    let data = data_url::DataUrl::process(url).ok()?;
    let mime = data.mime_type();
    let format = gpui::ImageFormat::from_mime_type(&format!("{}/{}", mime.type_, mime.subtype))?;
    let (bytes, _) = data.decode_to_vec().ok()?;
    Some(Arc::new(gpui::Image::from_bytes(format, bytes)))
}

/// `range` of the words moved past every stand-in before it: a range
/// starting where an image stands starts after it, one ending there ends
/// before it.
pub(super) fn moved(images: &[(usize, Image)], range: Range<usize>) -> Range<usize> {
    let past = |byte: usize, start: bool| {
        byte + STAND_IN.len()
            * images
                .iter()
                .filter(|(offset, _)| *offset < byte || (start && *offset == byte))
                .count()
    };
    past(range.start, true)..past(range.end, false)
}

impl Frame {
    /// Where `image`'s link goes, a reference looked up.
    fn target(&self, image: &Image) -> Option<SharedString> {
        let link = image.link.as_ref()?;
        let url = link
            .reference
            .as_ref()
            .and_then(|id| self.doc.links.get(id))
            .map_or(&link.url, |definition| &definition.url);
        Some(SharedString::from(url.clone()))
    }

    /// Images with no words beside them, one under another at their own
    /// size; one standing in a link opens it.
    #[expect(
        clippy::disallowed_methods,
        reason = "an image standing in a link is a press no button draws; this view gives it the pointer"
    )]
    pub(super) fn images(&self, words: &Inline) -> AnyElement {
        div()
            .children(words.images.iter().enumerate().map(|(ix, (_, image))| {
                let drawn = picture(source(&image.url), hash((&image.url, ix)));
                match self.target(image) {
                    None => drawn.into_any_element(),
                    Some(url) => {
                        let open = |on_link: Option<OnLink>, url: SharedString| {
                            move |click: &ClickEvent,
                                  window: &mut gpui::Window,
                                  cx: &mut gpui::App| {
                                cx.stop_propagation();
                                open_link(&on_link, &url, click, window, cx);
                            }
                        };
                        drawn
                            .cursor_pointer()
                            .on_click(open(self.on_link.clone(), url.clone()))
                            .on_aux_click(open(self.on_link.clone(), url))
                            .into_any_element()
                    }
                }
            }))
            .into_any_element()
    }

    /// Words with images among them: each image a stand-in in the text,
    /// the marks and links moved past the stand-ins before them, and an
    /// image standing in a link a link over its stand-in.
    pub(super) fn among(&self, words: &Inline, after: &'static str) -> AnyElement {
        let (highlights, links) = marks(words, &self.doc.links, &self.inks);
        let mut text = String::with_capacity(words.text.len() + words.images.len() * 3);
        let mut pictures = Vec::with_capacity(words.images.len());
        let mut targets: Targets = Vec::new();
        let mut at = 0;
        for (offset, image) in &words.images {
            text.push_str(&words.text[at..*offset]);
            at = *offset;
            let start = text.len();
            pictures.push(Picture {
                at: start,
                source: source(&image.url),
                key: hash((&image.url, start)),
            });
            text.push_str(STAND_IN);
            if let Some(url) = self.target(image) {
                targets.push((start..text.len(), url));
            }
        }
        text.push_str(&words.text[at..]);
        let highlights = highlights
            .into_iter()
            .map(|(range, highlight)| (moved(&words.images, range), highlight))
            .collect();
        targets.extend(
            links
                .into_iter()
                .map(|(range, url)| (moved(&words.images, range), url)),
        );
        Flow::new(
            SharedString::from(text),
            highlights,
            targets,
            self.on_link.clone(),
            self.selectable,
            self.code_radius,
        )
        .pictures(pictures)
        .copied_with(after)
        .into_any_element()
    }
}
