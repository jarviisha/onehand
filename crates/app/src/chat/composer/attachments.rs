use super::popup::{edge_scrolled, more_slot, popup_header, popup_surface};
use super::{Composer, ComposerEvent, Overlay};
use crate::controls::Named as _;
use crate::controls::Quiet as _;
use crate::controls::Short as _;
use crate::tokens::ROW_H;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, InteractiveElement, IntoElement, ParentElement, Rems, SharedString,
    StatefulInteractiveElement, Styled, Window, div, rems,
};
use onehand_core::attachment::{
    AttachmentDelivery, AttachmentId, AttachmentKind, AttachmentSource, StagedAttachment,
};
use onehand_ui::Action;
use onehand_ui::Icon;
use onehand_ui::Layout;
use onehand_ui::Paint;
use onehand_ui::ShortIcon as _;

/// How far the cut end of the tray fades out over the chips it hides.
pub(super) const TRAY_FADE: Rems = rems(3.);
/// Attachment chips drawn before the tray starts counting instead.
const MAX_TRAY_CHIPS: usize = 12;
/// Rows the attachment manager lists, as many as any list of the composer's
/// popup. Removing a visible row reveals the next one, so every item remains
/// manageable, and the line under the list says how many wait.
const MAX_ATTACHMENT_MANAGER_ROWS: usize = super::popup::POPUP_MAX_ROWS as usize;

impl Composer {
    /// Stage paths that arrived from somewhere other than the picker.
    pub(super) fn stage(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        source: AttachmentSource,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        self.attachments.extend(
            paths
                .into_iter()
                .map(|path| StagedAttachment::inspect(path, source)),
        );
        cx.notify();
    }

    /// What a paste into the prompt does, whichever way it arrives: a key or
    /// the field's own menu. Whether it was taken here.
    ///
    /// The clipboard holds *entries*, and only one kind of them is text. An
    /// image copied out of a screenshot tool and a file copied out of a file
    /// manager both arrive here, and both are things to attach rather than
    /// things to type — pasted into the buffer they produced nothing at all,
    /// which is a paste that looks broken.
    ///
    /// Anything else is left to the field, so ordinary text paste keeps working
    /// exactly as it did, undo history and all.
    pub(super) fn attach_pasted(
        &mut self,
        item: &gpui::ClipboardItem,
        window: gpui::AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut mine = false;
        for entry in item.entries() {
            match entry {
                gpui::ClipboardEntry::Image(image) => {
                    mine = true;
                    self.stage_pasted_image(image.clone(), window, cx);
                }
                gpui::ClipboardEntry::ExternalPaths(paths) => {
                    mine = true;
                    self.stage(paths.paths().to_vec(), AttachmentSource::Clipboard, cx);
                }
                gpui::ClipboardEntry::String(_) => {}
            }
        }
        mine
    }

    /// Write a pasted image out and stage the file it became.
    ///
    /// The write is a real one and goes to the background executor; the id is
    /// the clipboard's own content hash, so pasting the same image twice
    /// rewrites one file instead of littering the temp directory.
    fn stage_pasted_image(
        &mut self,
        image: gpui::Image,
        window: gpui::AnyWindowHandle,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |composer, cx| {
            let written = cx
                .background_executor()
                .spawn(async move {
                    onehand_core::attachment::write_clipboard_image(
                        image.id,
                        image.format.extension(),
                        &image.bytes,
                    )
                })
                .await;
            let path = match written {
                Ok(path) => path,
                Err(why) => {
                    // A toast and not a line in the card: nothing said about
                    // the composer may move it.
                    let _ = cx.update(|cx| {
                        window
                            .update(cx, |_, window, cx| {
                                onehand_ui::Overlays::toast(
                                    window,
                                    crate::toast::failed("Attaching the pasted image", why),
                                    cx,
                                );
                            })
                            .ok()
                    });
                    return;
                }
            };
            let _ = composer.update(cx, |composer: &mut Self, cx| {
                composer.stage(vec![path], AttachmentSource::Clipboard, cx);
            });
        })
        .detach();
    }

    /// Stage files through the native picker.
    ///
    /// Off the UI loop, like every other dialog in the app -- `pick_files` blocks
    /// until the user is done, which on this thread would freeze the window.
    pub(super) fn attach(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |composer, cx| {
            let picked = cx
                .background_executor()
                .spawn(async { rfd::FileDialog::new().pick_files() })
                .await;
            let Some(paths) = picked else {
                return;
            };
            let _ = composer.update(cx, |composer: &mut Self, cx| {
                composer.attachments.extend(
                    paths
                        .into_iter()
                        .map(|path| StagedAttachment::inspect(path, AttachmentSource::Picker)),
                );
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn unstage(
        &mut self,
        id: AttachmentId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Keys on a plate that goes are given to the field, or nothing on
        // screen would hold them.
        let held = (self.plate_focus.iter())
            .any(|(staged, focus)| *staged == id && focus.contains_focused(window, cx));
        if held {
            self.state.focus(window, cx);
        }
        self.attachments.retain(|a| a.id != id);
        if self.attachments.is_empty() && self.overlay == Some(Overlay::Attachments) {
            self.set_overlay(None);
        }
        cx.notify();
    }

    /// The staged files, as one row of plates.
    ///
    /// Bounded like everything else that grows with what the user did: a folder
    /// dropped on the card is however many files it held, and a tray of two
    /// hundred plates is two hundred elements laid out on every keystroke. What
    /// is over the bound is counted rather than dropped silently.
    ///
    /// **A staged picture is shown, not only named**, on the plate the
    /// transcript draws it on once sent, so the wrong screenshot is caught
    /// before it goes rather than after. The tray rests above the composer
    /// card, not in it, so staging a file never moves the field being typed in.
    pub(in crate::chat) fn tray(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        self.tray_as(true, true, cx)
    }

    /// The tray on a project's page: no list of every file to open there, so
    /// a cut row counts what it left out; and no removal while what was sent
    /// is being started, since the files went with it.
    pub(in crate::chat) fn page_tray(
        &mut self,
        locked: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        self.tray_as(!locked, false, cx)
    }

    /// The tray, its plates `removable` or not, a cut row ending on *Show
    /// all* where it `lists_all`, else on how many it left out.
    fn tray_as(
        &mut self,
        removable: bool,
        lists_all: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.attachments.is_empty() {
            return None;
        }
        let staged: Vec<_> = self.attachments.iter().map(|a| a.id).collect();
        self.plate_focus.retain(|(id, _)| staged.contains(id));
        for id in staged {
            if !self.plate_focus.iter().any(|(held, _)| *held == id) {
                self.plate_focus
                    .push((id, cx.focus_handle().tab_stop(true)));
            }
        }
        // The fade ends on the surface the tray rests on, which is the
        // composer's own fill.
        let surface = crate::theme::raised(cx);
        // **One row, never two.** Past the composer's width the row is cut,
        // the cut fades out, and *Show all* opens the list of every staged
        // file. Whether it was cut is last frame's measurement, a frame nobody
        // sees go by.
        let scroll = self.tray_scroll.clone();
        let overflowed = scroll.max_offset().x > gpui::px(0.);
        let cut = overflowed || self.attachments.len() > MAX_TRAY_CHIPS;
        // Gone at the row's end, where nothing more is under it.
        let fades = overflowed && scroll.offset().x > -scroll.max_offset().x;
        // Laid out after the chips, so it reads this frame's measurement and
        // asks for one more frame only when it changed: nothing else redraws a
        // tray that has just been cut.
        let remeasure = {
            let scroll = scroll.clone();
            let plates: Vec<_> = (self.attachments.iter().take(MAX_TRAY_CHIPS))
                .filter_map(|a| self.plate_focus.iter().find(|(id, _)| *id == a.id))
                .map(|(_, focus)| focus.clone())
                .collect();
            gpui::canvas(
                move |_, window, cx| {
                    // The plate the keys reach is brought into the row's view.
                    let at = (plates.iter()).position(|f| f.contains_focused(window, cx));
                    if let Some(at) = at.filter(|_| window.last_input_was_keyboard())
                        && let Some(plate) = scroll.bounds_for_item(at)
                    {
                        let (offset, view) = (scroll.offset(), scroll.bounds());
                        let plate = plate + offset;
                        // Clear of the fade, where the row has room beside it.
                        let fade = TRAY_FADE.to_pixels(window.rem_size());
                        let right = match plate.size.width + fade <= view.size.width {
                            true => view.right() - fade,
                            false => view.right(),
                        };
                        let by = match () {
                            _ if plate.left() < view.left() => view.left() - plate.left(),
                            _ if plate.right() > right => right - plate.right(),
                            _ => gpui::px(0.),
                        };
                        let to = (offset.x + by).clamp(-scroll.max_offset().x, gpui::px(0.));
                        if to.round() != offset.x.round() {
                            scroll.set_offset(gpui::point(to, offset.y));
                            window.defer(cx, |window, _| window.refresh());
                        }
                    }
                    let fade = scroll.offset().x > -scroll.max_offset().x;
                    let over = scroll.max_offset().x > gpui::px(0.);
                    if over != overflowed || (over && fade) != fades {
                        // After this frame: a refresh asked for mid-draw is
                        // dropped.
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        };
        let chips = div()
            .id("attachment-tray")
            .h_flex()
            .gap_2()
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .children(
                self.attachments
                    .iter()
                    .take(MAX_TRAY_CHIPS)
                    .enumerate()
                    .map(|(i, a)| {
                        let id = a.id;
                        // An unreadable file blocks Send entirely, so it has
                        // to look wrong here rather than fail silently at
                        // the moment the user hits Enter.
                        let unavailable = a.delivery == AttachmentDelivery::Unavailable;
                        let picture = (a.kind == AttachmentKind::Image && !unavailable)
                            .then(|| a.path.clone());
                        let name = SharedString::from(a.name.clone());
                        // The size, because two screenshots taken a minute
                        // apart have interchangeable names, and because it
                        // is the only warning that a large image will go as
                        // a link instead of inline. On the tooltip, since the
                        // plate's foot holds the name alone.
                        let size = a
                            .bytes
                            .map(|bytes| {
                                format!(" · {}", onehand_core::attachment::size_label(bytes))
                            })
                            .unwrap_or_default();
                        // A real button, not a bare glyph: this one is
                        // small, sits beside the name it destroys, and
                        // needs the hover and the focus ring that say which
                        // of the two the pointer is on. On the secondary
                        // fill, because over a picture a ghost has nothing
                        // to stand on.
                        //
                        // It is one clickable inside another wherever the
                        // plate itself opens, which is what the stop is for:
                        // without it the press that unstages a file also
                        // opens the file just removed.
                        // At the plate's scale rather than the row's: at the
                        // row's it covered a third of the picture.
                        let unstage = crate::controls::action(("unstage", i))
                            .secondary()
                            .on_plate()
                            .icon(onehand_ui::glyph(Icon::Close))
                            .named("Remove this attachment")
                            .on_click(cx.listener(move |composer: &mut Self, _, window, cx| {
                                cx.stop_propagation();
                                composer.unstage(id, window, cx);
                            }));
                        let focus = (self.plate_focus.iter())
                            .find_map(|(held, focus)| (*held == id).then_some(focus));
                        let opened = openable(a);
                        // A plate that opens nothing is no tab stop, so its
                        // focus stands round the button that takes it off.
                        let still = picture.is_none() && opened.is_none();
                        let unstage = gpui::div()
                            .when_some(focus.filter(|_| still), |corner, focus| {
                                corner.track_focus(&focus.clone().tab_stop(false))
                            })
                            .child(unstage);
                        let plate =
                            onehand_ui::plate(("attachment", i), picture.clone(), name.clone())
                                .fault(unavailable.then_some("unreadable"))
                                .when(removable, |plate| plate.corner(unstage));
                        // One that opens is a tab stop; one that only names
                        // itself has nothing to press.
                        let opens = |plate: onehand_ui::Plate| {
                            plate.when_some(focus, |plate, focus| plate.holds(focus))
                        };
                        // A picture opens whole; a text file opens in the
                        // Workbench; anything else only names itself.
                        match (picture, opened) {
                            (Some(path), _) => opens(plate)
                                .tip(format!("Show this image{size}"))
                                .opens(move |window, cx| {
                                    crate::chat::transcript::show_image(
                                        path.clone(),
                                        name.clone(),
                                        window,
                                        cx,
                                    );
                                }),
                            (None, Some(path)) => {
                                let composer = cx.entity().downgrade();
                                opens(plate)
                                    .tip(format!("Open this file in the Workbench{size}"))
                                    .opens(move |_, cx| {
                                        composer
                                            .update(cx, |_, cx| {
                                                cx.emit(ComposerEvent::OpenFile(path.clone()));
                                            })
                                            .ok();
                                    })
                            }
                            (None, None) => plate.tip(match unavailable {
                                true => format!("{name} could not be read; remove it"),
                                false => format!("{name}{size}"),
                            }),
                        }
                        .into_any_element()
                    }),
            );
        Some(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .child(chips)
                        .child(remeasure)
                        .when(fades, |row| {
                            row.child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right_0()
                                    .w(TRAY_FADE)
                                    .bg(gpui::linear_gradient(
                                        90.,
                                        gpui::linear_color_stop(surface.alpha(0.), 0.),
                                        gpui::linear_color_stop(surface, 1.),
                                    )),
                            )
                        }),
                )
                .when(cut && !lists_all, |tray| {
                    let left = self.attachments.len().saturating_sub(MAX_TRAY_CHIPS);
                    tray.children(
                        onehand_ui::cut_line(&onehand_ui::Cut::more(left), cx)
                            .map(|line| div().flex_none().child(line)),
                    )
                })
                .when(cut && lists_all, |tray| {
                    tray.child(
                        crate::controls::action("all-attachments")
                            .quiet(cx)
                            .short()
                            .label(format!("Show all {}", self.attachments.len()))
                            .tooltip("Review or remove staged attachments")
                            .on_click(cx.listener(|composer: &mut Self, _, window, cx| {
                                composer.toggle_attachments(window, cx);
                            })),
                    )
                })
                .into_any_element(),
        )
    }

    pub(super) fn attachments_popup(
        &self,
        room: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let muted = cx.palette().muted_foreground;
        let danger = crate::theme::status_ink(cx).danger;
        let hidden = self
            .attachments
            .len()
            .saturating_sub(MAX_ATTACHMENT_MANAGER_ROWS);

        let list = div()
            .id("attachment-manager")
            .w_full()
            .min_h_0()
            .max_h(room)
            .overflow_y_scroll()
            .track_scroll(&self.attachments_scroll)
            .children(
                self.attachments
                    .iter()
                    .take(MAX_ATTACHMENT_MANAGER_ROWS)
                    .enumerate()
                    .map(|(i, attachment)| {
                        let id = attachment.id;
                        let unavailable = attachment.delivery == AttachmentDelivery::Unavailable;
                        let path = openable(attachment);
                        let detail = attachment
                            .bytes
                            .map(onehand_core::attachment::size_label)
                            .unwrap_or_else(|| "Size unavailable".to_string());
                        let name = attachment.name.clone();
                        let remove = crate::controls::action(("remove-managed-attachment", i))
                            .quiet_icon(false, cx)
                            .short_icon()
                            .icon(onehand_ui::glyph(Icon::Close))
                            .named("Remove this attachment")
                            .on_click(cx.listener(move |composer: &mut Self, _, window, cx| {
                                cx.stop_propagation();
                                composer.unstage(id, window, cx);
                            }));
                        // The mark's slot is there on every row, so every
                        // name starts on one edge whether it is marked or not.
                        let contents = |row: gpui::Div| {
                            row.h_flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .min_w_0()
                                .child(onehand_ui::mark_slot(div().children(unavailable.then(
                                    || {
                                        onehand_ui::glyph(Icon::Info)
                                            .beside_chrome()
                                            .text_color(danger)
                                    },
                                ))))
                        };
                        let row = contents(div())
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::tokens::CHROME_TEXT)
                                    .when(unavailable, |label| label.text_color(danger))
                                    .child(name),
                            )
                            .child(div().flex_none().text_xs().text_color(muted).child(detail))
                            .child(remove);
                        match path {
                            Some(path) => {
                                onehand_ui::picker_row(("open-managed-attachment", i), false, cx)
                                    .acts()
                                    .child(row)
                                    .tooltip("Open this file in the Workbench")
                                    .on_click(cx.listener(move |_: &mut Self, _, _, cx| {
                                        cx.emit(ComposerEvent::OpenFile(path.clone()));
                                    }))
                                    .into_any_element()
                            }
                            None => div().h_flex().h(ROW_H).px_2().child(row).into_any_element(),
                        }
                    }),
            );

        popup_surface(cx)
            // The count rides in the pinned title rather than in a row of its
            // own, which scrolled away once the list was long enough to need it.
            .child(popup_header(
                format!("Attachments · {}", self.attachments.len()).into(),
                cx,
            ))
            .child(edge_scrolled(&self.attachments_scroll, list))
            // Under the list, where the rows it stands for would be: it only
            // exists once there are more attachments than the manager draws.
            .when(hidden > 0, |popup| {
                popup.child(more_slot(
                    onehand_ui::Cut::more(hidden)
                        .hint("remove visible items to reveal them")
                        .words(),
                    cx,
                ))
            })
    }
}

/// Where a staged attachment leads, if it leads anywhere.
///
/// **Only a text file, and only one that could be read.** Three files named
/// `main.rs` are three chips that say `main.rs`, and the only way to tell which
/// one is staged is to look at it — so the chip carries the way to. But the
/// Workbench's editor reads a file as text, so an image handed to it comes back
/// as a decoding error naming a file the user can see is right there, and a
/// file already marked unreadable would fail for the reason the chip is already
/// showing in the danger tint. Neither is worth a second telling, so neither
/// chip offers the press: the pointer appears over the ones that open and
/// nowhere else, which is the only warning a control of this size can carry.
fn openable(attachment: &StagedAttachment) -> Option<std::path::PathBuf> {
    let openable = attachment.kind == AttachmentKind::File
        && attachment.delivery != AttachmentDelivery::Unavailable;
    openable.then(|| attachment.path.clone())
}

/// The shell every control in the composer's row is built from.
///
/// One shape, because they are one *rank* of control: small, quiet things
/// acting on the message being written, sitting in a row under it. Built two
/// ways -- a library `Button` for the icons and a hand-made chip for the
/// selectors -- they came out at two sizes, two inks and two hover fills, and
/// the icons, which carry the smaller job, read as the louder half. Sharing the
/// shell makes them one family structurally rather than by two sets of style
/// rules kept in step by hand.
///
/// A quiet ghost at the small size Send beside it takes, so the row is one
/// height and one size of words: its glyph and its words in one ink, a caret
/// where it opens a picker. One that opens a popup says so with `opened`, and
/// takes the selected fill and that fill's ink while it is open; its caller
/// leaves its tooltip off meanwhile, since the menu opens where it would show.
///
/// Quiet rather than the filled trigger a picker takes elsewhere: a filled
/// chip for each setting would crowd the field they sit under.
pub(in crate::chat) fn chip(id: impl Into<gpui::ElementId>, cx: &App) -> Action {
    crate::controls::action(id).quiet(cx).short()
}

#[cfg(test)]
impl Composer {
    /// Stage `path`, as the picker would.
    pub(in crate::chat) fn stage_picked(
        &mut self,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.stage(vec![path], AttachmentSource::Picker, cx);
    }
}
