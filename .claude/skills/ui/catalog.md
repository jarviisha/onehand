# What draws what

Reuse what is listed here before writing a builder of your own. When this file is out of date, fix
it in the same change.

This is an implementation inventory. Choose the container through
[UI patterns](../../../docs/ui-patterns.md#choose-the-container), then find its builder here.
An existing use may still need migration to the contract; copying it is not a consistency check.

## The UI crate is the one door

Only `crates/ui` depends on gpui-component; every other crate draws with `onehand_ui`, whose
public items name none of the library's. Each type's rustdoc says its roles; this map says where
to look.

| Part | Types and builders | Where |
|---|---|---|
| Buttons | `Action` (from `action`), its role traits `Quiet`, `Short`, `ShortIcon`, `Tall`, `TallIcon`, `TallLabel`, `Named`, `Refuses` | `button.rs`, `control_size.rs` |
| Text boxes | `TextBox`, `TextArea`, `CodeBuffer` (handles a view keeps), `BoxEvent`, `on_typed`; drawn by `text_input`, `search_input`, `text_area` (`Field`, `AreaField`), `code_buffer_view` | `field.rs`, `field/boxes.rs` |
| Icons | `Icon` (every shape the app draws), `glyph`, `glyph_at`, `Glyph::beside_meta`/`beside_chrome`, `Assets` | `icon.rs` |
| Palette | `cx.palette()` (`Paint`), `Palette`, `Mode`, `set_mode`, `set_mono_family`, `install` | `palette.rs`, `palette/setup.rs` |
| Layout | `Layout` (`h_flex`, `v_flex`, the weights), `h_flex()`, `v_flex()` | `layout.rs` |
| Menus | `Menu`, `MenuRow`, `MenuCx`, `MenuBelow`, `Popup`, `ContextMenu`, `Action::menu` | `menu.rs` |
| Small parts | `Tip`, `KeyCap`/`key_cap_for`, `Waiting` (`spinner`), `Badge`, `progress_ring`, `PromptBubble`, `FloatingSurface`, `SelectionScope` | `parts.rs`, `badge.rs` |
| Overlays | `Overlays` on `Window` (`toast`, `open_dialog`, `open_alert`, `open_sheet`), `Dialog` (`size(DialogSize, window)`, `titled`, `actions`), `DialogBody` (`titled`, `form`), `Alert` (`title`, `actions`), `dialog_actions` (`DialogActions`), `Sheet`, `Toast`, `init`, `window_root`, `title_bar`, `hear_key_up` | `overlay.rs`, `overlay/dialog.rs`, `toast.rs`, `confirm.rs` |
| Scrolling, splits | `scrollbar` (`Bar`), `Scrolls`, `scroll_mask`; `h_resizable` (`Split`), `split_panel`, `SplitState` | `surface.rs`, `resize.rs` |
| Markdown | `MarkdownState`, `MarkdownStyle`, `markdown`, `markdown_view` (`Markdown`) | `prose.rs` |
| The dock | `Dock`, `Side`, `DockPanel` and `dock_panel!` | `dock.rs` |
| Rows | `named_row`, `lead_row`, `fold_row`, `pick_row`, `tree_row`, `tree_close`, `RowAct`; `row_parts` (`surface`, `hover_slot`) for the few rows the guard lists | `named_row.rs`, `lead_row.rs`, `fold_row.rs`, `pick_row.rs`, `row.rs`, `row_actions.rs` |
| Boxes and lines | `list_box`, `page_card`, `card_title`, `ruled`; `meta_line`, `waiting_line`, `problem_line`, `cut_line` over `Cut`, `Noun`, `shown_of`; `problems`, `problems_bar`, `note_bar` | `boxes.rs`, `lines.rs`; the cap words in `crates/core/src/cut.rs` |

A test in another crate drives a box (`compose`, `type_text`), a window root (`add_root_window`,
`toasts_shown`) or a part's bounds (`OnLanded`) through `onehand-ui`'s `test-support` feature.

Draw none of these by hand: a `div` that looks like a button, a label, a key cap spelled in text.

## The app and its UI crate (`crates/ui`)

| Need | Use | Where |
|---|---|---|
| Any button | `action` (sets the pointer and the theme's corner) | `crates/app/src/controls.rs` (the app), `crates/ui/src/button.rs` (a feature crate) |
| Any text field | `text_input(&state, cx)` (the library's edged field, at the theme's corner, with no focus ring or focus edge) | `crates/app/src/controls.rs` (the app), `crates/ui/src/field.rs` (a feature crate) |
| A search field | `search_input(&state, cx)`: a `text_input` with the search mark and the clear button; the caller sizes it; a search framed by a bar's own lines takes `.appearance(false)` and `.h_full()` (the Issues tab's filter bar). A page's search is `page_search(&state, cx)`: `.short()`, its width between its least and its cap | `crates/ui/src/field.rs`, re-exported by `crates/app/src/controls.rs`; the title bar's palette is a `text_input` with the clear button and no mark |
| A field of several lines | `text_area(&state, cx)`: the library's `Textarea` without its appearance, its fill and edge drawn by the wrapper so focus changes nothing, and a disabled one's fill from `disabled_field_fill(cx)`; the composer's and a pinned card's typed answer take `.bg(cx.theme().transparent)` and `.border_0()`, since their card or well is the field | `crates/ui/src/field.rs`, re-exported by `crates/app/src/controls.rs` |
| An icon alone in dense chrome or a page's head, beside `.short()` | `.short_icon()` (the `ShortIcon` trait): square at `CONTROL_H`, the library's small icon, no padding; the library's `.small()` stands two pixels taller, and `.short()` on an icon alone shrinks it and cuts its sides | `crates/ui/src/control_size.rs` |
| An icon alone at a page form's scale | `.tall_icon()` (the `TallIcon` trait): square at `FIELD_H`, no padding; `.tall()` on an icon alone squeezes it to a few pixels | `crates/ui/src/control_size.rs` |
| A page form's button with words | `.tall()` and `.tall_label(words)` (the `TallLabel` trait): the words at `CHROME_TEXT`, and the button's accessible name; the library's `.label` letters a small button at 14, past what a size on the button reaches. A builder taking a `ControlSize` does this itself | `crates/ui/src/control_size.rs` |
| A control at a dialog's, a form's or a dock filter bar's scale | `.short()` (the `Short` trait, for a button or a field; re-exported by `crates/app/src/controls.rs`) | `crates/ui/src/control_size.rs` |
| An icon-only button's name | `.named(name)` or `.named_with_action(name, action, context)`: the tooltip and the accessible name in one call (the `Named` trait, re-exported by `crates/app/src/controls.rs`) | `crates/ui/src/button.rs` |
| A button whose words are its children | `.accessibility_label(words)` beside `.child(..)`: the library names a button by its `.label` alone, so words drawn as children say nothing to a screen reader (the composer's chips, `tab_select`, a card's answers) | `crates/app/src/chat/composer/card.rs` |
| A ghost button | `.quiet(cx)`; an icon with no words `.quiet_icon(on, cx)`, the library's ghost marked selected while `on` (the `Quiet` trait, re-exported by `crates/app/src/controls.rs`) | `crates/ui/src/button.rs` |
| A region's toggle in the title bar (the rail's at the start; the terminal's and the Workbench's at the end, in `toggle_order`) | `panel_toggle`: a `.quiet(cx)` ghost at `.short_icon()` with no fill at rest, open shown by its glyph's ink alone (`foreground` while open, `muted_foreground` while closed), its key in its tooltip | `crates/app/src/shell/frame.rs` |
| A tooltip on anything that is not a library control | `.tooltip(tip(|window, cx| Tip::new(words).build(window, cx)))`: gpui's own tooltip, kept away while a press rests where it landed | `crates/ui/src/tooltip.rs` |
| A waiting line in place of content | `wait::hold(key, busy, cx, line)`: the line once the read has run a moment, held unseen in its place until then, kept its least over content that came meanwhile; `wait::line` for the three states, `wait::waiting` for a line or a status word that only delays | `crates/ui/src/wait.rs` |
| A tooltip whose words can run long (a refusing menu row's reason, a title cut short) | `.tooltip(wrapping_tip(words))`: `tip` around words that wrap at a menu's least width; several lines, one under another, `lines_tip(lines)` | `crates/ui/src/tooltip.rs` |
| A button that can refuse | `.refuses(why)`: refusing while `why` is `Some`, its reason the tooltip; called after the control's own tooltip (the `Refuses` trait, re-exported by `crates/app/src/controls.rs`) | `crates/ui/src/button.rs` |
| A small label, a badge | `badge(text, tint)`: the library's `Tag` at `radius`, micro words at medium weight on a slim inset, edged in `badge_edge`, in a `Tint`'s fill and ink (`tint(base, cx)` for a hue, `neutral_tint(cx)` for none) | `crates/ui/src/badge.rs` |
| The name of a thing a person opens or picks, cut where its room ends | `cut_name(id, name)`: one line, cut, said whole in a wrapping tooltip (L-13); the caller gives its share of the line (`flex_1`, a basis) and its weight. Not for a path cut from its start or middle, nor for a row whose own tooltip says more | `crates/ui/src/row.rs` |
| A mark down a column (an icon, a state's mark, a dot) | `mark_slot(mark)`: one icon wide, centred, so marks share a line and labels an edge | `crates/ui/src/row.rs` |
| A row pressed whole (a past conversation, a session on a page, a host's session, an issue on the Workspace page, a folder in a host's browser, a file an issue names) | `lead_row(name, &focus, title)`, then `.lead(mark)` or `.lead_words(words)` (an age or a number in a column of its own), `.badges(badges)`, `.facts(element)`, `.tip(words)` (its name whole when none), `.opens(press)`, `.acts(what, acts)`: the whole row and Enter (a dialog's own included) open it; where it runs short the badges give way first, then its facts, each whole, the name keeping its least | `crates/ui/src/lead_row.rs` |
| A row's actions shown on hover, in a row the guard lists | `row_parts::hover_slot(group, shown, child)`, then `.focus(&row_handle)`: a trailing slot keeping its width, visible while the row named `group` is hovered, while the keyboard holds the row, or while `shown` (selected, or its action running). A hidden slot's controls are not tab stops, so the row itself is one | `crates/ui/src/row_actions.rs` |
| A row's `⋯` and its right-click, one list of acts for both | `RowAct` (`.danger()`, `.refuses(why)`, `.tip(words)`, `.loading(bool)`, `.answer(waits)`), `row_more`, `row_menu_items` (with `context_menu`) | `crates/ui/src/row_actions.rs` |
| An issue's label | `label_badge(label, cx)`: a badge tinted by the label's kind; `label_tint(label, cx)` the kind's tint, whose ink writes a label inside a line of meta text | `crates/ui/src/badge.rs` |
| A block held folded | `fold_toggle(id, label, open)`: the chevron first, on the secondary fill, `.short()` | `crates/ui/src/button.rs` |
| A region's box (the agent pane, the Workbench, the terminal) | `region(cx)`: `size_full`, `background`, `radius_lg`, in a `border` hairline, clipped; the dock area draws one per panel, inset `REGION_GAP` along its left and top | `crates/ui/src/surface.rs` |
| A box on a page | `card_box(cx)`: a control's edge (`input`) at `radius_lg`, no fill, `p_3`, `gap_2` | `crates/ui/src/surface.rs` |
| A radio or checkbox at a choice row's head | `choice_mark(on, single, cx)`: drawn in ink, round for one choice and square for several, so it shows on the selected step where the library's ring vanishes | `crates/ui/src/choice_mark.rs` |
| A picker's trigger | `picker(id, label, set, size, cx)`: a ghost in the muted ink naming what it picks, on the secondary fill once set (in a form, whatever it holds), with the caret | `crates/ui/src/choice.rs` |
| A list or table row's surface, for a row the guard lists | `row_parts::surface(picked, cx)`: `ROW_H`, `px_2`, the hover and picked fills with their inks; the caller lays it out. Every other row is one of the row builders | `crates/ui/src/row.rs` |
| A row the list's keys pick (the Issues tab's list) | `pick_row(name, picked, title)`, then `.done(bool)`, `.part(words, PartInk::…)` (parted by ` · `; only a `PartInk::Own` part gives way, the rest kept whole), `.mark(element)`, `.picks(press)`: no tab stop, the title cut at two lines, every quieter ink taken once under the pick (`row_muted(picked, cx)` for a row drawn by hand) | `crates/ui/src/pick_row.rs` |
| A row in a box that opens what is under it (a run, a visit, a changed file) | `fold_row(name, &focus, title)`, then `.detail(words)`, `.time(words)`, `.facts(element)`, `.code_title()`, `.in_timeline()`, `.toggles(open, press)`: press, Enter or Space toggle; without `toggles` its chevron's column stays empty and it is no tab stop; what it opens onto starts `FOLD_ROW_INDENT` in | `crates/ui/src/fold_row.rs` |
| A row naming one thing a box or a detail lists and opens (a task, a schedule, a board's issue or task, a task in an issue's Work tab) | `named_row(name, &focus, title)`, then what it holds: `.line(words)` or `.line_in(words, LineInk::…)`, `.opens(press)`, `.acts(what, acts)` (an act marked `.answer(waits)` is also its button), `.control(switch)`, `.drags(value, ghost)`, `.lands(mark, drop)`. It lays the row out, its keys, cuts, tooltip and answers included; `named_row_group(name)` is its hover group, for a drop mark keyed on it. Not for a row pressed whole (`lead_row`), a tree's or a rail's row | `crates/ui/src/named_row.rs` |
| A tree's row (Files, Markdown) | `tree_row(id, depth, picked, cx)`: a `row` at `TREE_ROW_H` a pitch, its fill `TREE_ROW_FILL` tall and `ROW_GUTTER` off the dock's side edges, its content at `ROW_INSET` and `TREE_INDENT` per level; the caller adds the mark slot, the name and one trailing slot; a close that shows on hover is `tree_close(group, &focus, close)` | `crates/ui/src/row.rs` |
| A menu, its rows, a menu under its control | `menu_item`, `menu_row`, `menu_below` (its trigger a button or a sidebar header, as the workspace control in the title bar is a button; one that fills its slot takes `flex_1`/`min_w_0` through `trigger_style`); `menu_command(label, action, context)` for a row that runs a keymap command and shows its key; `key_hint(kbd)` for a key at a row's end, bare as a menu row's (a question card's choices); `menu_still` for a row that refuses or is only read, `menu_refused(label, why)` for a worded one that refuses saying why in its tooltip anywhere on the row, `menu_label` for a group's heading, `Menu::cut(&cut)` for what the menu leaves out, `Menu::removal(label, press)` for a row that removes, in the danger ink (never the library's `label`, `PopupMenuItem::new` or bare `element`, which letter a step larger); every row's words at `CHROME_TEXT` | `crates/ui/src/menu.rs` |
| An action joined to a menu of its alternatives (a project page's *New session* and its caret) | `split_action(id, main, caret, surface, anchor, build)`: both halves built by the caller through `action` at their role's size and one variant, joined with square inner corners and parted by a seam in `surface`, the fill under it, the caret's menu opened below it; it keeps its own width unless the caller widens the pair and grows `main` | `crates/ui/src/menu.rs` |
| A strip along the top of a region, and its icon control | `strip(cx)`, `strip_control(id, icon, on, cx)`; a bar inside the Workbench `workbench_strip(cx)`, inset `ROW_INSET`, with a line under it; a mode's own bar under it `mode_strip(cx)`, `MODE_BAR_H` tall | `crates/ui/src/strip.rs` |
| One of a few choices, the taken one filled (filter chips only, never inside a track) | `choice` (a `quiet` ghost button, `selected` when taken, at the `ControlSize` its role takes) | `crates/ui/src/choice.rs` |
| One choice inside a track | `segment(id, label, on, size, cx)`: chosen, a step lighter than the track (`segment_fills`: the page fill by day, `accent` by night) in the prose ink under a tight lift, pressing it changing nothing; unchosen, the muted ink on the track, its hover a step between the track and the pick | `crates/ui/src/choice.rs` |
| A setting turned on or off | `toggle(id, on)`: the library's `Switch` at `.small()`; with words beside it `labelled_toggle(id, on, words, locked, change, cx)`, the words at `CHROME_TEXT` and flipping it too, since the library letters its own label at 14; with no focus ring a pointer press would leave; `.locked(bool)` for a switch a person cannot flip now | `crates/ui/src/toggle.rs` |
| A split, or a dock's edge | `h_resizable`, `v_resizable`, `edge_handle`: nothing drawn at rest or under the pointer, one `ring` line while held; `seam_line` for a skin that draws that line elsewhere in its band (the dock area, down the middle of the gap between boxes) | `crates/ui/src/resize.rs` |
| Rendered Markdown | `markdown(id, text)` or `markdown_view(&state)`: code blocks unlabelled unless the caller fills their corner (`code_block_actions`), `MarkdownStyle::unedged()` for a view with no style of its own, `MarkdownStyle::document(rem)` for a document's headings | `crates/ui/src/prose.rs` |
| A choice between a few views, or a dialog form's few kinds, every one the same width | `switch` (a `segment` per view at `flex_1`, in one track on the `muted` fill with no edge, at the `ControlSize`'s height, its segments held in `SEGMENT_INSET` (3px) and parted `gap_0p5`) | `crates/ui/src/choice.rs` |
| One of more choices than a switch holds, each at its own width (a setting's values) | `choice_track` (`segment`s in the switch's filled track, inset and parted as a switch's, as wide as its choices, wrapping) | `crates/ui/src/choice.rs` |
| An agent's setting picked from what it offers (a mode, a model, an effort): a first choice leaving it to what runs, the values, one not offered marked | `setting_row(id, none_label, offered, current, strict, refused, pick, cx)` (a `choice_track`, capped, *N more*) | `crates/app/src/controls/setting_row.rs` |
| Tabs and the bars that hold them | `tab_chip` (a tab inside content), `tab_bar` and `panel_tab_frame` (a dock's bar, no fill and a line under it, the Editor's alone with no line and the Editor's own `top_fade` (`crates/editor/src/buffers.rs`) over the file under it, and its tab, the open one a rounded `secondary` fill, its press a button), `tab_close`, `tab_select` (the current one named, with the picker's caret, the caller's popup under it: the Workbench's modes' menu when narrow; the Editor's open file, over a `Popover` holding a *Close file* head row and a second Files tree, `onehand_files::Mode::dropdown_view`, capped at its rows' height), `measure_width` | `crates/ui/src/tabs.rs` |
| A list beside its detail, or one at a time | `list_detail`, `ListWidths`, `back_link`; `fits_beside` alone for a list nobody drags (Settings' nav) | `crates/ui/src/list_detail.rs` |
| A page's trail back to the list it was opened from (a task, a workflow, a schedule) | `crumbs` over a `crumb_link` | `crates/ui/src/list_detail.rs` |
| A vertical stepper of rows the caller draws (a task's visits, a workflow's steps) | `step_line(first, last, step_dot(StepMark, cx), content, cx)`, `STEP_LINE_H` | `crates/ui/src/stepper.rs` |
| A box that waits on the person (a run's approval) | `card_box` with the warning ink on its mark and title, as a waiting card carries it | `crates/app/src/tasks_page/detail.rs` |
| A line filling an empty panel | `hint` | `crates/ui/src/notice.rs` |
| A condition standing under a view | `status_line(message, ink)`, in the ink of its state | `crates/ui/src/notice.rs` |
| Status ink, the middle ink, a dock's surface | `status_ink`, `meta_ink` (`middle_ink` on a fill), `dock_surface` | `crates/ui/src/ink.rs`, `crates/ui/src/surface.rs` |
| Chat or Workbench in the area | `presentation` | `crates/app/src/shell/presentation.rs` |
| A toast | `toast::failed(what, why)`, `toast::failed_then(what, why, then, press)` for a failure with its one way out (a button saying `then`, the toast kept until answered or closed), `toast::error`, `warning`, `success`, `info` | `crates/ui/src/toast.rs`; the app says `crate::toast` |
| A confirmation | `Confirm` with `confirm_on`, or `Shell::confirm` from the shell; with a lesser way ahead (`Confirm::alt`), `confirm_either_on` or `Shell::confirm_either` | `crates/ui/src/confirm.rs`; `crates/app/src/shell/confirm.rs` |
| A change shown at once and saved in the order made, a failure one toast | `OrderedWriter`, `Saving` and `Saves`, as `ChatPane::save_title` uses them; `saves::write_config` for `onehand.toml`, `Shell::save_workspace_soon` for the workspace file | `crates/core/src/saving.rs`; `crates/app/src/chat/pane/sessions.rs`, `crates/app/src/saves.rs`, `crates/app/src/shell/storage.rs` |
| A dialog's size | `Dialog::size(DialogSize::Question \| Form \| Viewer \| Table, window)`, held inside the window | `crates/ui/src/overlay/dialog.rs` |
| A dialog's title row, its close muted and named | `DialogBody::titled(name, cx)`, or `Dialog::titled` for a dialog laying its body out itself | `crates/ui/src/overlay/dialog.rs` |
| A dialog's content: its title, then a body that scrolls when the window is too short, title and foot kept in view | `DialogBody::form(id, name, body, window, cx)` | `crates/ui/src/overlay/dialog.rs` |
| The title of a surface the library frames (an alert, a sheet), and a page's in its head | `surface_title(words)`: `TITLE_TEXT` at `TITLE_WEIGHT` | `crates/ui/src/page.rs` |
| A form field | `field` (its line about the setting in meta text) | `crates/ui/src/field.rs`, re-exported by `crates/app/src/settings.rs` |
| A Settings group, a box at `radius_lg` with its heading inside (`lead_section` the same, for the first), a Settings row (its controls wrap under its words when narrow), a group's rows parted by hairlines | `section`, `lead_section`, `list_row`, `list_rows` | `crates/app/src/settings.rs` |
| A page's head, and the top it stays in over what scrolls | `page_head(title, line, actions, cx)`, `page_top(width, parts)` | `crates/ui/src/page.rs`, re-exported by `crates/app/src/page_parts.rs` |
| A chip's trailing words shown whole or not at all (the page composer's *Agent's default*) | No builder: the chip and the words in a box on one line that wraps (`flex_wrap`, `overflow_hidden`, each part `h_full`), the words `flex_none`; what does not fit goes to the second line, out of sight. A row's facts do this inside `lead_row` | `crates/app/src/chat/pane/page_draft.rs` |
| A page's box listing things: its title and count, its empty line, its rows parted by hairlines, its cut, a waiting line, a failed read, a note | `list_box(title)`, then `.count(n)`, `.control(..)`, `.rows(..)`, `.empty(words)`, `.cut(cut)`, `.waiting(line)`, `.failed(words)`, `.note(words)` | `crates/ui/src/boxes.rs` |
| A page's box that is not a list, its title row, rows parted by hairlines | `page_card`, `card_title`, `ruled(rows, cx)` | `crates/ui/src/boxes.rs` |
| Two boxes to a row | `pair` | `crates/app/src/page_parts.rs` |
| One line standing where content would: facts or nothing to show, content on its way, what blocks a dialog's form | `meta_line(words, cx)`, `waiting_line`, `problem_line`; the container sets its inset | `crates/ui/src/lines.rs` |
| What a list's cap left out, or how much a filter shows | `Cut::more(n)` or `Cut::earlier(n)` with `.of(Noun::new(one, many))`, `.hint(words)`, `.above()`; drawn by `cut_line(&cut, cx)`, `Menu::cut`, `ListBox::cut`; `shown_of(shown, total)` | `crates/core/src/cut.rs`, `crates/ui/src/lines.rs` |
| A page's project filter: *All projects*, then each project, the one in force checked | `project_filter(id, name, projects, current, size, pick, cx)` (a `picker` over `menu_below`), `ALL_PROJECTS` | `crates/app/src/page_parts.rs` |
| A page form's problems along the page's foot, or that it is only read | `problems_bar(lines, cx)` (nothing while there are none), `note_bar(lines, cx)` | `crates/ui/src/boxes.rs` |
| A page form's problems in its body, above what they are about | `problems(lines, cx)`: the danger tint and the warning mark in a box at a box's corner; nothing while there are none | `crates/ui/src/boxes.rs` |
| A dialog's actions: the dismissing one, the primary, a third at the start | `dialog_actions(dismiss).primary(action).third(action)`, on `Dialog::actions` or `Alert::actions` | `crates/ui/src/overlay/dialog.rs` |
| A button that removes, offered beside others | `.removes(cx)`: the secondary fill, its words in the danger ink | `crates/ui/src/button.rs` |
| A part of a dialog's body that scrolls by itself, its thumb in the dialog's padding | `scrolled` | `crates/app/src/dialogs.rs` |
| A run dialog's sections parted by hairlines; a preflight finding with its state's mark | `sections`, `finding_line` | `crates/app/src/dialogs.rs` |
| A Settings sub-page's scope line | `page_head` | `crates/app/src/settings.rs` |
| A scrollbar on a region the app scrolls itself, down or (for one that scrolls on x alone) across | `scrollbar`, `scrollbar_horizontal` (the thumb at `SCROLLBAR_THUMB` on both) | `crates/ui/src/surface.rs` |
| Text running past a field's end melting into what follows (the Issues tab's search) | `end_fade(cx)`: the box's fill fading in over `BAR_FADE`, absolute over a `relative` parent | `crates/ui/src/surface.rs` |
| A sunk box of machine text | `well` (sets the code text size; callers set padding) | `crates/ui/src/surface.rs` |
| A mono well on a page | `mono_well`, built on `well` | `crates/app/src/tasks_page/detail.rs` |
| Shared sizes and the floating shadow | `tokens` | `crates/ui/src/tokens.rs` |
| A transcript well, a folding block (bare: no edge, no fill), a pinned card, a row's note | `plain_box`, `fold_box()`, `floating_card(pinned, cx)` (neutral, hairline-edged; on the composer's fill and its lift while pinned), `row_note` | `crates/app/src/chat/transcript/parts.rs` |
| The words of what still runs, a band of brighter ink crossing them | `working_text(id, runs, cx)` over `WorkingRun::words` / `WorkingRun::mono` | `crates/app/src/chat/transcript/parts/working.rs` |
| What a row opens into: a command over a hairline, lines scrolling in both axes under a cap, Copy in the corner, a count and *Open* under it | `detail_box(DetailBox { .. }, cx)`, `command_head`, `box_count` | `crates/app/src/chat/transcript/parts/detail_box.rs` |
| A prompt | the library's `Bubble` with `BubbleVariant::Muted`, its size on a `BubbleContent` | `crates/app/src/chat/transcript/user.rs` |
| Transcript sizes | the constants | `crates/app/src/chat/transcript/metrics.rs` |
| The composer card | `card` | `crates/app/src/chat/composer/card.rs` |
| A chip in the composer's row for the turn's helpers (a lead's workers, the turn's subagents) | `status_chip(id, mark, counts, name, cx)`: the composer's chip with a mark, then a count per state in the rail's mark and ink, its words in `name` (tooltip and accessible name) | `crates/app/src/chat/composer/card.rs` |
| An attached file's plate (a picture's preview), pressable; a picture whole in a dialog | `plate`, `opens`; `show_image` | `crates/app/src/chat/transcript/user.rs`, `image_view.rs` |
| The composer popup and its parts; `popup_surface` and `popup_row` also draw the title bar's palette | `popup_surface`, `popup_row`, `popup_header`, `popup_title`, `candidate_row`, `choice_row` | `crates/app/src/chat/composer/popup.rs`, `rows.rs` |
| A rail row's fills, inks and controls | `row_surfaces`, `row_inks`, `hover_fill`, `chosen_fill`, `key_ring`, `row_control`, `meta_control`, `menu_button` | `crates/app/src/rail/row.rs` |
| A page row (the rail's pages, Settings' nav), at the medium weight chosen or not | `page_fill(row, on, cx)` | `crates/app/src/rail/row.rs` |

A page part not listed above: take the nearest one, and when a second page needs the same
thing, lift it into `page_parts.rs` in that change rather than copying it.

## Keys and focus

How a key and a focus are wired (the rules: UI patterns, *Keys and focus*):

- A new command goes into `COMMANDS` in `crates/app/src/keymap.rs` (id, label, default keys,
  action, context), never into an `on_key_down` arm.
- A window command's context starts `Shell`, and its key has a modifier. A region's starts with
  its own context (`Rail`, `Issues`, `TasksPage`, `WorkflowsPage`, `PluginList`,
  `QuestionCard`, `PermissionCard`, `ShellRow`): a key without a modifier adds `&& !Input`, and Escape
  `&& !Dialog && !Input`. One key serves one command per region; `validate` refuses the rest.
- A control bound to one shows its key through the library's lookup, so a rebound key shows:
  `.tooltip_with_action(tip, &action, None)` on a button, a `Tip::new(tip).action(&action,
  None)` built in `.tooltip(tip(…))` on anything else.
- An element you draw that takes focus tracks it and rings for the keyboard only:
  `.track_focus(&handle).focus_visible(|s| s.border_color(cx.palette().ring))`. Esc a field
  lets pass reaches the view through `.on_field_escape(…)` (`OnFieldEscape`).

## Patterns

The screen to build from for each pattern in [UI patterns](../../../docs/ui-patterns.md); it may
need migrating itself.

| Building | Pattern | Example |
|---|---|---|
| Fields, boxes or one thing read in full, in the agent pane | Column page | `tasks_frame` in `crates/app/src/tasks_page.rs` |
| One long list to scan, filter and pick from, in the agent pane | List page | the Issues page, `crates/issues/src/view/page.rs` |
| The top of a page: its head, then its search and filters | The top of a page, Filter bar | `crates/issues/src/view/page/head.rs`; `tasks_frame` for a top with no search |
| Related fields or a subsection | Plain section | `field`s stacked with no box, as a dialog's form stands them (*Run a workflow*), `crates/app/src/dialogs.rs` |
| The facts about one thing on a page | Box | `page_card` (`onehand_ui`); `pair` in `crates/app/src/page_parts.rs` |
| A bar along the top of a region | Strip | `strip` and `strip_control` (`onehand_ui`) |
| Rows to pick from | List | the Files tree, `crates/files/src/view.rs` |
| Things a page's box lists, each opened from its row | List in a box | `list_box` holding `named_row`s, the Tasks page, `crates/app/src/tasks_page.rs` |
| Items opened one at a time, each with its own actions | Grid of boxes | `grid_page` in `crates/app/src/workflows_page/grid.rs` |
| A list beside its detail | List and detail | `list_detail` in `crates/ui/src/list_detail.rs`; the Markdown mode |
| Inputs and a submit | Form | `field` in `crates/app/src/settings.rs`; the Workflows form |
| A modal question or form | Dialog | `crates/app/src/dialogs.rs` |
| One thing read in full | Detail | the issue, `crates/issues/src/view/detail.rs` |
