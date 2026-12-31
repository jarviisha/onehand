//! What every crate of Onehand draws with: a button that answers the
//! pointer, the derivation of status ink, the surface a dock is drawn on, the
//! shared sizes, and the pieces a page repeats.
//!
//! Shared rather than the app's own because the feature crates draw too and
//! cannot reach into the binary: one wrapper here is what keeps a button in
//! the Editor and a button in Settings the same button.

// Nothing here is `pub` unless the binary names it: `dead_code` stops at a
// `pub` item in a library, so one that lost its last caller looks exactly like
// a working feature.
#![warn(unreachable_pub)]

mod badge;
mod boxed;
mod boxes;
mod button;
mod choice;
mod choice_mark;
mod confirm;
mod control_size;
mod cut_words;
mod diff;
mod dock;
mod field;
mod fold_row;
pub mod fonts;
mod highlight;
mod icon;
mod inert;
mod ink;
mod layout;
mod lead_row;
mod lines;
mod list_detail;
mod list_popup;
mod menu;
mod motion;
mod named_row;
mod nav_row;
mod notice;
mod overlay;
mod page;
mod palette;
mod parts;
mod path_link;
mod pick_row;
mod picker_row;
mod plate;
mod prose;
mod reading_line;
mod resize;
mod row;
mod row_actions;
mod row_frame;
mod selection;
mod stepper;
mod strip;
mod surface;
mod tabs;
pub mod toast;
mod toggle;
pub mod tokens;
mod tooltip;
pub mod wait;
mod whole;
pub mod zoom;
pub use badge::{Badge, BadgeTone, badge, count_badge, label_badge, label_ink};
pub use boxed::{
    Boxed, InputSurface, PressCard, card_box, float_panel, form_box, input_surface, list_frame,
    press_card, record_box, waiting_box, waiting_edge,
};
pub use boxes::{
    CardTitle, ListBox, card_title, list_box, note_bar, page_card, problems, problems_bar, ruled,
    under_title,
};
pub use button::{Action, Named, Quiet, Refuses, action, fold_toggle};
pub use choice::{
    SegmentFills, choice, choice_track, locked_switch, picker, segment, switch, warned_picker,
    warned_segment,
};
pub use choice_mark::choice_mark;
pub use confirm::{Answer, Confirm, confirm_either_on, confirm_on};
pub use control_size::{ControlSize, Short, ShortIcon, Tall, TallIcon};
pub use diff::{LongLine, diff_row, diff_rows, line_counts};
#[doc(hidden)]
pub use dock::__private;
pub use dock::{Dock, DockPanel, Side};
pub use field::{
    AreaField, BoxEvent, CodeBuffer, Field, FieldEscape, INPUT_CONTEXT, OnFieldEscape, TextArea,
    TextAreaSpec, TextBox, TextBoxSpec, Typed, Typing, code_buffer_view, field, on_typed,
    on_typed_in, search_input, text_area, text_input,
};
pub use fold_row::{FOLD_ROW_INDENT, FoldRow, fold_row};
pub use icon::{Assets, Glyph, Icon, glyph, glyph_at};
pub use ink::{StatusInk, change_ink, faint_rule, meta_ink, status_hue, status_ink, tint_over};
pub(crate) use ink::{Tint, chosen_fill, chosen_ink, middle_ink, tint};
pub use layout::{Layout, h_flex, v_flex};
pub use lead_row::{LeadRow, lead_row};
pub use lines::{cut_line, meta_line, problem_line, waiting_line};
pub use list_detail::{
    ListDetail, ListWidths, back_link, crumb_link, crumbs, fits_beside, list_detail,
};
pub use list_popup::{list_popup, popup_list};
pub use menu::{
    ContextMenu, Menu, MenuBelow, MenuCx, MenuEntry, MenuRow, Popup, key_hint, menu_below,
    menu_command, menu_entry, menu_item, menu_removal, menu_row, popup, split_action,
};
pub use motion::choose_reduce_motion;
pub use named_row::{LineInk, NamedRow, named_row, named_row_group};
pub use nav_row::{NavRow, nav_row};
pub use notice::{hint, status_line};
pub use onehand_core::cut::{Cut, Noun, shown_of};
pub use onehand_core::git::worktree::removal::Process;
pub use overlay::{
    Alert, Dialog, DialogActions, DialogBody, DialogRole, Overlays, Sheet, TitleBar, Toast,
    dialog_actions, hear_key_up, init, root_view, title_bar, window_frame, window_options,
    window_root,
};
#[cfg(any(test, feature = "test-support"))]
pub use overlay::{add_root_window, toasts_shown};
pub use page::{page_head, page_search, page_top, surface_title};
pub use palette::{
    Mode, Paint, Palette, Syntax, composer_lift, hue_ink, inset, install, raised, set_mode,
    set_mono_family,
};
#[cfg(any(test, feature = "test-support"))]
pub use parts::OnLanded;
pub use parts::{
    FloatingSurface, KeyCap, PromptBubble, Waiting, key_cap, key_cap_for, progress_ring,
    prompt_bubble, spinner,
};
pub use path_link::path_link;
pub use pick_row::{PartInk, PickRow, pick_row, row_muted};
pub use picker_row::{PickerRow, picker_row};
pub use plate::{Plate, THUMB_H, THUMB_W, plate};
pub use prose::{
    CodeBlock, Markdown, MarkdownState, MarkdownStyle, Table, markdown, markdown_view,
};
pub use reading_line::{ReadingLine, reading_line};
pub use resize::{Split, SplitPanel, SplitState, h_resizable, split_panel, v_resizable};
pub use row::{cut_name, mark_slot, tree_close, tree_row};
pub use row_actions::{HoverSlot, Press, RowAct, row_menu_items, row_more};
pub(crate) use row_frame::row_frame;
pub use row_frame::{RowFrame, RowKeys};

/// A row's frame, the fills it can be showing and the slot its hidden actions
/// stand in, for a row no builder here draws (the rail's, a table's). Under a module of their own,
/// which a path, a `use` and an alias each name, so a row put together from
/// them anywhere else is seen.
pub mod row_parts {
    pub use crate::row_actions::hover_slot;
    pub use crate::row_frame::{row_fills as fills, row_frame as frame};
}
#[cfg(any(test, feature = "test-support"))]
pub use selection::selected_text;
pub use selection::{InSelectionScope, SelectionScope};
pub use stepper::{STEP_LINE_H, StepMark, step_dot, step_line};
pub use strip::{mode_strip, strip, strip_control, workbench_strip};
pub use surface::{
    Bar, Capped, RowScroll, Rows, Scrolled, Scrolls, Travel, afloat, capped, dock_surface,
    end_fade, foot_fade, region, scroll_mask, scroll_mask_sideways, scrollbar,
    scrollbar_horizontal, top_fade, well,
};
pub use tabs::{
    Measured, TAB_MAX_W, measure_width, panel_tab_frame, tab_bar, tab_chip, tab_close, tab_select,
    unmeasured,
};
pub use toggle::{Locked, Toggle, labelled_toggle, toggle};
pub(crate) use tooltip::{Tip, held_tip};
pub use tooltip::{keyed_tip, lines_tip, path_tip, put_tooltips_away, tip, tooltip_guard};
pub use whole::{FitRow, fit_row};
