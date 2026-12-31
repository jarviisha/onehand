# What draws what

Reuse what is built before writing a builder of your own. Every `onehand_ui` part is exported by
`crates/ui/src/lib.rs` and says what it is for in its doc comment; read it there. Choose the
container through [UI patterns](../../../docs/ui-patterns.md#choose-the-container) first. An
existing use may still need migration to the contract; copying it is not a consistency check.

## What the exports do not tell

| Need | Use | Where |
|---|---|---|
| A button whose words are its children | `.accessibility_label(words)` (a button is named by `.label` alone) | e.g. `crates/app/src/chat/composer/card.rs` |
| An agent setting picked from what it offers | `setting_row` | `crates/app/src/controls/setting_row.rs` |
| A region's toggle in the title bar | `panel_toggle` | `crates/app/src/shell/frame.rs` |
| A sunk box of machine text on a page | `mono_well` | `crates/app/src/tasks_page/detail.rs` |
| A dialog part that scrolls by itself; run dialog sections | `scrolled`; `sections`, `finding_line` | `crates/app/src/dialogs.rs` |
| A confirmation from the shell | `Shell::confirm`, `confirm_either` | `crates/app/src/shell/confirm.rs` |
| A change shown at once, saved in order | `OrderedWriter`, `Saving`, `Saves` (as `ChatPane::save_title`); `saves::write_config`; `Shell::save_workspace_soon` | `crates/core/src/saving.rs`, `crates/app/src/saves.rs`, `crates/app/src/shell/storage.rs` |
| Settings groups and rows | `section`, `lead_section`, `list_row`, `list_rows` | `crates/app/src/settings.rs` |
| Two boxes to a row; a page's project filter | `pair`; `project_filter`, `ALL_PROJECTS` | `crates/app/src/page_parts.rs` |
| A chip's trailing words whole or not at all | no builder: a one-line wrapping box, words `flex_none` (`lead_row`'s facts do this) | `crates/app/src/chat/pane/page_draft.rs` |
| Chat or Workbench in the area | `presentation` | `crates/app/src/shell/presentation.rs` |
| Transcript parts | `plain_box`, `fold_box`, `float_panel`, `row_note`; `working_text`; `detail_box`, `command_head`, `box_count`; sizes in `crates/app/src/chat/transcript/metrics.rs` | `crates/app/src/chat/transcript/parts*` |
| A prompt; what a file's plate opens | `prompt_bubble`; `Plate::opens`, `show_image` | `crates/app/src/chat/transcript/user.rs`, `crates/ui/src/plate.rs`, `crates/app/src/chat/transcript/image_view.rs` |
| The composer card, its helper chips | `card`, `status_chip` | `crates/app/src/chat/composer/card.rs` |
| The composer popup (also the title bar's palette) | `list_popup`, `popup_list`, `picker_row`, `popup_header`, `popup_title`, `candidate_row`, `choice_row` | `crates/app/src/chat/composer/popup.rs`, `crates/app/src/chat/composer/rows.rs` |
| A row no builder fits | `row_parts::frame`; on the rail with `row_control`, `meta_control`, `menu_button` | `crates/ui/src/row_frame.rs`, `crates/app/src/rail/row.rs` |

A page part not listed: take the nearest; when a second page needs it, lift it into
`page_parts.rs` in that change.

## Keys and focus

The rules are UI patterns `W-01` to `W-13`; the keymap's own tests hold where a key may be bound.

- A bound control shows its key through gpui's key lookup: `.tooltip_with_action(tip,
  &action, None)` on a button, `keyed_tip(words, Some(&action))` elsewhere.
- An element you draw that takes focus: `.track_focus(&handle).focus_visible(|s|
  s.border_color(cx.palette().ring))`.

## Patterns

The screen to build from for each pattern in UI patterns; it may need migrating itself.

| Pattern | Example |
|---|---|
| Column page | `tasks_frame`, `crates/app/src/tasks_page.rs` |
| List page | the Issues page, `crates/issues/src/view/page.rs` |
| The top of a page, filter bar | `crates/issues/src/view/page/head.rs`; `tasks_frame` with no search |
| Plain section | stacked `field`s, *Run a workflow* in `crates/app/src/dialogs.rs` |
| Box | `page_card`; `pair` in `crates/app/src/page_parts.rs` |
| Strip, tabs | `strip`, `strip_control`; `tab_list` of `tab`s |
| List | the Files tree, `crates/files/src/view.rs` |
| List in a box | `list_box` of `named_row`s, `crates/app/src/tasks_page.rs`; one composed by hand: `under_title` |
| Grid of boxes | `grid_page`, `crates/app/src/workflows_page/grid.rs` |
| List and detail | `list_detail`; the Markdown mode |
| Choosing several rows | the Issues list's *Queue several*, `crates/issues/src/view/choose.rs` |
| Form | `field` in `crates/app/src/settings.rs`; the Workflows form |
| Dialog | `crates/app/src/dialogs.rs` |
| Detail | the issue, `crates/issues/src/view/detail.rs` |
