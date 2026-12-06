# What draws what

A lookup: reuse what is listed here before writing a builder of your own, and fix this file in
the same change when it is out of date. How each builder behaves is in its doc comment; read it
there. Choose the container through [UI patterns](../../../docs/ui-patterns.md#choose-the-container)
first. An existing use may still need migration to the contract; copying it is not a
consistency check.

## The UI crate is the one door

Only `crates/ui` depends on gpui-component; every other crate draws with `onehand_ui`. Paths
below are under `crates/ui/src` unless they start `crates/`.

| Part | Types and builders | Where |
|---|---|---|
| Buttons | `Action` (`action`); traits `Quiet`, `Short`, `ShortIcon`, `Tall`, `TallIcon`, `TallLabel`, `Named`, `Refuses` | `button.rs`, `control_size.rs` |
| Text boxes | `TextBox`, `TextArea`, `CodeBuffer`, `BoxEvent`, `on_typed`; `text_input`, `search_input`, `text_area`, `code_buffer_view` | `field.rs`, `field/boxes.rs` |
| Icons | `Icon`, `glyph`, `glyph_at`, `Glyph::beside_meta`/`beside_chrome`, `Assets` | `icon.rs` |
| Palette | `cx.palette()` (`Paint`), `Palette`, `Mode`, `set_mode`, `set_mono_family`, `install` | `palette.rs`, `palette/setup.rs` |
| Layout | `Layout`, `h_flex()`, `v_flex()` | `layout.rs` |
| Menus | `Menu`, `MenuRow`, `MenuCx`, `MenuBelow`, `Popup`, `ContextMenu`, `Action::menu` | `menu.rs` |
| Small parts | `Tip`, `KeyCap`/`key_cap_for`, `Waiting` (`spinner`), `Badge`, `progress_ring`, `PromptBubble`, `FloatingSurface`, `SelectionScope` | `parts.rs`, `badge.rs` |
| Overlays | `Overlays` on `Window` (`toast`, `open_dialog`, `open_alert`, `open_sheet`), `Dialog`, `DialogBody`, `Alert`, `dialog_actions`, `Sheet`, `Toast`, `init`, `window_root`, `title_bar`, `hear_key_up` | `overlay.rs`, `overlay/dialog.rs`, `toast.rs`, `confirm.rs` |
| Scrolling, splits | `scrollbar`, `Scrolls`, `scroll_mask`; `h_resizable`, `split_panel`, `SplitState` | `surface.rs`, `resize.rs` |
| Markdown | `MarkdownState`, `MarkdownStyle`, `markdown`, `markdown_view` | `prose.rs` |
| The dock | `Dock`, `Side`, `DockPanel`, `dock_panel!` | `dock.rs` |
| Rows | `named_row`, `lead_row`, `fold_row`, `pick_row`, `tree_row`, `tree_close`, `RowAct`; `row_parts` for the rows the guard lists | `named_row.rs`, `lead_row.rs`, `fold_row.rs`, `pick_row.rs`, `row.rs`, `row_actions.rs` |
| Boxes and lines | `list_box`, `page_card`, `card_title` (titled by `CardTitle`: words it cuts and tips, or a heading drawn by its caller, which it clips), `ruled`; `meta_line`, `waiting_line`, `problem_line`, `cut_line` over `Cut`, `Noun`, `shown_of`; `problems`, `problems_bar`, `note_bar` | `boxes.rs`, `lines.rs`; cap words in `crates/core/src/cut.rs` |

A test in another crate drives a box, a window root or a part's bounds through `onehand-ui`'s
`test-support` feature. Draw none of these by hand: a `div` that looks like a button, a label,
a key cap spelled in text.

## Builders by need

| Need | Use | Where |
|---|---|---|
| Any button | `action` (the app's re-export in `crates/app/src/controls.rs`) | `button.rs` |
| A ghost button | `.quiet(cx)`; icon alone `.quiet_icon(on, cx)` | `button.rs` |
| A button that can refuse | `.refuses(why)`, after the control's own tooltip | `button.rs` |
| A button that removes, beside others | `.removes(cx)` | `button.rs` |
| An icon-only button's name | `.named(name)`, `.named_with_action(name, action, context)` | `button.rs` |
| A button whose words are its children | `.accessibility_label(words)` (the library names a button by `.label` alone) | e.g. `crates/app/src/chat/composer/card.rs` |
| A block held folded | `fold_toggle(id, label, open)` | `button.rs` |
| A control at a dialog's, form's or dock filter bar's scale | `.short()` | `control_size.rs` |
| An icon alone in dense chrome or a page head | `.short_icon()` (never `.short()` or the library's `.small()` on an icon alone) | `control_size.rs` |
| An icon alone at a page form's scale | `.tall_icon()` | `control_size.rs` |
| A page form's button with words | `.tall()` + `.tall_label(words)` | `control_size.rs` |
| Any text field | `text_input(&state, cx)` | `field.rs` |
| A search field; one a bar's lines frame; a page's search | `search_input(&state, cx)`; `.unframed()`; `page_search(&state, cx)` | `field.rs` |
| A field of several lines | `text_area(&state, cx)`; `disabled_field_fill(cx)` | `field.rs` |
| Esc a field lets pass | `.on_field_escape(…)` (`OnFieldEscape`) | `field.rs` |
| A form field with its line | `field` | `field.rs` |
| A tooltip on a non-library element | `.tooltip(tip(…))` with `Tip::new(words)`; long words `wrapping_tip`, several lines `lines_tip` | `tooltip.rs` |
| A waiting line in place of content | `wait::hold`, `wait::line`, `wait::waiting`; `wait::said` (`Said`) when its words change while it waits and must stand past it | `wait.rs` |
| A badge | `badge(text, tint)`, `tint`, `neutral_tint`; an issue label `label_badge`, `label_tint` | `badge.rs` |
| A name cut where its room ends | `cut_name(id, name)` | `row.rs` |
| A mark down a column | `mark_slot(mark)` | `row.rs` |
| A row pressed whole | `lead_row` | `lead_row.rs` |
| A row naming one thing a box lists and opens | `named_row`, `named_row_group` | `named_row.rs` |
| A row in a box that opens what is under it | `fold_row` | `fold_row.rs` |
| A row the list's keys pick | `pick_row`; `row_muted` for a row drawn by hand | `pick_row.rs` |
| A tree's row (Files, Markdown) | `tree_row`, `tree_close` | `row.rs` |
| A row's surface, for a row the guard lists | `row_parts::surface` | `row.rs` |
| A row's hover actions, in a row the guard lists | `row_parts::hover_slot` | `row_actions.rs` |
| A row's `⋯` and right-click from one list | `RowAct`, `row_more`, `row_menu_items` | `row_actions.rs` |
| A menu, its rows, one under its control | `menu_item`, `menu_row`, `menu_below`, `menu_command`, `key_hint`, `menu_still`, `menu_refused`, `menu_label`, `Menu::cut`, `Menu::removal` (never the library's `label` or `PopupMenuItem::new`) | `menu.rs` |
| An action joined to a menu of alternatives | `split_action` | `menu.rs` |
| A picker's trigger | `picker` | `choice.rs` |
| A few filter chips | `choice` | `choice.rs` |
| A few views, equal widths | `switch` | `choice.rs` |
| More choices, each its own width | `choice_track` | `choice.rs` |
| One choice inside a track | `segment`, `segment_fills` | `choice.rs` |
| A radio or checkbox at a choice row's head | `choice_mark` | `choice_mark.rs` |
| A setting on or off | `toggle`, `labelled_toggle`, `.locked(bool)` | `toggle.rs` |
| An agent setting picked from what it offers | `setting_row` | `crates/app/src/controls/setting_row.rs` |
| A strip along a region's top | `strip`, `strip_control`; in the Workbench `workbench_strip`, `mode_strip` | `strip.rs` |
| A region's toggle in the title bar | `panel_toggle` | `crates/app/src/shell/frame.rs` |
| Tabs and their bars | `tab_chip`, `tab_bar`, `panel_tab_frame`, `tab_close`, `tab_select`, `measure_width` | `tabs.rs` |
| A split, a dock's edge | `h_resizable`, `v_resizable`, `edge_handle`, `seam_line` | `resize.rs` |
| A list beside its detail | `list_detail`, `ListWidths`, `back_link`; `fits_beside` for a list nobody drags | `list_detail.rs` |
| A page's trail back | `crumbs`, `crumb_link` | `list_detail.rs` |
| A vertical stepper | `step_line`, `step_dot`, `STEP_LINE_H` | `stepper.rs` |
| Rendered Markdown | `markdown`, `markdown_view`, `MarkdownStyle::unedged`/`document`, `code_block_actions` | `prose.rs` |
| A region's box | `region(cx)` | `surface.rs` |
| A box on a page | `card_box(cx)`; a waiting one takes the warning ink, as `crates/app/src/tasks_page/detail.rs` | `surface.rs` |
| A page's box listing things | `list_box(title)` | `boxes.rs` |
| A page's box that is not a list | `page_card`, `card_title`, `ruled` | `boxes.rs` |
| A form's problems at the foot; read-only note | `problems_bar`, `note_bar` | `boxes.rs` |
| A form's problems in its body | `problems` | `boxes.rs` |
| One line standing where content would | `meta_line`, `waiting_line`, `problem_line` | `lines.rs` |
| What a cap left out, or a filter shows | `Cut::more`/`earlier` with `Noun`, `cut_line`, `ListBox::cut`, `Menu::cut`; `shown_of` | `crates/core/src/cut.rs`, `lines.rs` |
| A line filling an empty panel | `hint` | `notice.rs` |
| A condition under a view | `status_line(message, ink)` | `notice.rs` |
| Status ink, the middle ink, a dock's surface | `status_ink`, `meta_ink`, `middle_ink`, `dock_surface` | `ink.rs`, `surface.rs` |
| A scrollbar the app drives | `scrollbar`, `scrollbar_horizontal` | `surface.rs` |
| Text melting into a field's end | `end_fade(cx)` | `surface.rs` |
| A sunk box of machine text | `well`; on a page `mono_well` (`crates/app/src/tasks_page/detail.rs`) | `surface.rs` |
| Shared sizes, the floating shadow | `tokens` | `tokens.rs` |
| A page's head and its pinned top | `page_head`, `page_top` (also a Settings sub-page's scope line) | `page.rs` |
| A surface title (alert, sheet, page head) | `surface_title` | `page.rs` |
| A dialog's size, title, scrolling form | `Dialog::size(DialogSize::…)`, `DialogBody::titled`/`Dialog::titled`, `DialogBody::form` | `overlay/dialog.rs` |
| A dialog's actions | `dialog_actions(dismiss).primary(..).third(..)` | `overlay/dialog.rs` |
| A dialog part that scrolls by itself; run dialog sections | `scrolled`; `sections`, `finding_line` | `crates/app/src/dialogs.rs` |
| A toast | `toast::failed`, `failed_then`, `error`, `warning`, `success`, `info` (app: `crate::toast`) | `toast.rs` |
| A confirmation | `Confirm`, `confirm_on`, `Confirm::alt`, `confirm_either_on`; from the shell `Shell::confirm`, `confirm_either` | `confirm.rs`, `crates/app/src/shell/confirm.rs` |
| A change shown at once, saved in order | `OrderedWriter`, `Saving`, `Saves` (as `ChatPane::save_title`); `saves::write_config`; `Shell::save_workspace_soon` | `crates/core/src/saving.rs`, `crates/app/src/saves.rs`, `crates/app/src/shell/storage.rs` |
| Settings groups and rows | `section`, `lead_section`, `list_row`, `list_rows` | `crates/app/src/settings.rs` |
| Two boxes to a row; a page's project filter | `pair`; `project_filter`, `ALL_PROJECTS` | `crates/app/src/page_parts.rs` |
| A chip's trailing words whole or not at all | no builder: a one-line wrapping box, words `flex_none` (`lead_row`'s facts do this) | `crates/app/src/chat/pane/page_draft.rs` |
| Chat or Workbench in the area | `presentation` | `crates/app/src/shell/presentation.rs` |
| Transcript parts | `plain_box`, `fold_box`, `floating_card`, `row_note`; `working_text`; `detail_box`, `command_head`, `box_count`; sizes in `crates/app/src/chat/transcript/metrics.rs` | `crates/app/src/chat/transcript/parts*` |
| A prompt; an attached file's plate | the library's `Bubble` (`BubbleVariant::Muted`); `plate`, `opens`, `show_image` | `crates/app/src/chat/transcript/user.rs`, `crates/app/src/chat/transcript/image_view.rs` |
| The composer card, its helper chips | `card`, `status_chip` | `crates/app/src/chat/composer/card.rs` |
| The composer popup (also the title bar's palette) | `popup_surface`, `popup_row`, `popup_header`, `popup_title`, `candidate_row`, `choice_row` | `crates/app/src/chat/composer/popup.rs`, `crates/app/src/chat/composer/rows.rs` |
| A rail row's parts; a page row | `row_surfaces`, `row_inks`, `hover_fill`, `chosen_fill`, `key_ring`, `row_control`, `meta_control`, `menu_button`; `page_fill` | `crates/app/src/rail/row.rs` |

A page part not listed: take the nearest; when a second page needs it, lift it into
`page_parts.rs` in that change.

## Keys and focus

The rules are UI patterns [`W-01`](../../../docs/ui-patterns.md#w-01-every-key-that-does-something-is-a-command) to [`W-13`](../../../docs/ui-patterns.md#w-13-counts-units-and-separators-read-one-way). The wiring:

- A command goes into `COMMANDS` in `crates/app/src/keymap.rs`, never an `on_key_down` arm.
- A window command's context starts `Shell` and its key has a modifier. A region's starts with
  its own (`Rail`, `Issues`, `TasksPage`, `WorkflowsPage`, `PluginList`, `QuestionCard`,
  `PermissionCard`, `ShellRow`); a key without a modifier adds `&& !Input`, Escape
  `&& !Dialog && !Input`. One key per command per region; `validate` refuses the rest.
- A bound control shows its key through the library's lookup: `.tooltip_with_action(tip,
  &action, None)` on a button, `Tip::new(tip).action(&action, None)` elsewhere.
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
| Strip | `strip`, `strip_control` |
| List | the Files tree, `crates/files/src/view.rs` |
| List in a box | `list_box` of `named_row`s, `crates/app/src/tasks_page.rs` |
| Grid of boxes | `grid_page`, `crates/app/src/workflows_page/grid.rs` |
| List and detail | `list_detail`; the Markdown mode |
| Form | `field` in `crates/app/src/settings.rs`; the Workflows form |
| Dialog | `crates/app/src/dialogs.rs` |
| Detail | the issue, `crates/issues/src/view/detail.rs` |
