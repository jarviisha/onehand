# The UI seam: `onehand_ui` as the one door to the component library

Date: 2026-12-03. Status: draft, awaiting the owner's approval.

## Intent

Two reasons, in the owner's words: make an AI that builds onehand's UI get it wrong less often,
and cut rules and prose documents that only exist because nothing in the code holds them.

A third reason shapes the design: the owner will keep moving to each new gpui-kit
(`gpui-component`) release, and later replace gpui-kit entirely with a component set of their
own, built on Zed's gpui and maintained by them, serving onehand alone. So the public API of
`crates/ui` (`onehand_ui`) is the API of that future set. Today gpui-kit sits behind it; later
the owner's code does; the app does not change either time.

PR #499 (`named_row`, `cut_name`) is the pilot: a caller says what a row holds, the builder owns
the layout, keys, cuts and menu, and a rule the review used to hold is held by the builder and
its tests.

## Goals

- Outside `crates/ui`, no crate names `gpui-component`, `gpui-base` or `gpui-kit-assets`.
  The compiler holds this: those crates leave every other member's `Cargo.toml`.
- Everything the app draws or reads from the library goes through `onehand_ui` types and
  functions of onehand's own, saying onehand's roles. No library type, trait or enum is
  re-exported as is at the end of the work.
- The rows a page still assembles by hand move onto role builders (`named_row`, and at most one
  or two more row builders).
- Rules the API now makes impossible to break shrink in the documents to a line naming the
  builder; their detail lives in the builder's doc comment and tests.

## Non-goals

- Replacing gpui-kit. That is a later project, brainstormed on its own once this lands.
- Changing what anything looks like. Apart from the rows moved onto role builders (below), the
  app draws and behaves exactly as before.
- Hiding gpui itself. `div`, `Styled`, `InteractiveElement`, `Entity`, `Window`, `App`, `rems`
  stay gpui's and are used directly everywhere; gpui is the base the future set builds on too.
- Renaming the palette's slots or retuning any value.
- A general-purpose component library. There is no generic tier under the roles.

## Anti-goals

- **A pass-through API.** A wrapper whose methods mirror the library's (`.variant()`,
  `.size()`, `.compact()`, `.with_size()`) bakes gpui-kit's API into the future set and makes the
  AI learn two APIs. A method exists because onehand has a role or rule for it, and is named for
  that role (`.quiet(cx)`, `.short()`, `.refuses(why)`, `.answer(waits)`).
- **A god builder.** A builder's setters say what a thing holds, never how it is laid out. When a
  new caller needs a setter that changes the layout, it is a different role: a new builder, or a
  question to the owner whether the two designs should become one.
- Wrapping for its own sake: a family used once, with no rule attached, gets the thinnest
  onehand type that hides the library, not a new design.

## Constraints

- One PR, at the owner's request. It is built as one commit per family below, each compiling
  and passing `cargo test`, `make lint` and the guards, so the PR reads family by family and a
  bisect lands on one family.
- The invariants in `AGENTS.md` hold: core stays GUI-free, nothing new is `pub` that nothing
  names, files split before ~800 lines, no hard-coded colour or size, the size census agrees.
- `vendor/gpui-terminal` keeps its diff against upstream exactly our patches; it does not use
  gpui-component today and is out of scope.
- The overlay layers (`Root` plugins: sheet, dialog, toast, `KeyRelease`) keep their order and
  registration before the first window.
- Every UI change follows the `ui` skill: checks, an independent code review, and a handover the
  owner checks in the running app. Because the whole app is touched, the handover covers every
  region, both palettes and 150% zoom.

## Approaches considered

1. **Route first, then close family by family (picked).** First route every library use through
   `onehand_ui` and drop the library from every other crate's manifest, so nothing new can reach
   it; then replace each re-export with an onehand type, family by family. The open re-exports
   sit in one list in `crates/ui`, which is also the to-do list of the later replacement.
2. Close one family at a time from the start. Never leaks, but the dependency can only leave the
   other manifests at the very end, so new code keeps reaching the library meanwhile.
3. Role builders first, let primitive uses dry up, ban last. Shrinks documents fastest where it
   lands, but theme, icons, dock and scrolling have no repeated role and would never move.

The owner picked 1, delivered in a single PR, and the fully closed seam (no library type left in
the API) over a seam closed only where bumps broke things, because of the replacement plan.

## Evidence the design rests on

- 177 files outside `crates/ui` name `gpui_component`; 6 name `gpui_base`. The heaviest:
  `StyledExt` (112 files), `ActiveTheme` (104), `ButtonVariants` (57), `IconName` (54), `Icon`
  (48), `WindowExt` (35), `Sizable` (32), `InputState` (27), `Button` (16), `Tooltip` (14),
  `TextareaState` (11), `Dialog` (9), menus (7), resizable (6), dock (6+), `TextView` (5).
  Crates depending on gpui-component today: app, editor, files, issues, markdown, neovim,
  claude-plugins, terminal-ui, ui.
- The move to gpui-component 0.8 (#228) touched 67 files; of the 34 in `crates/app` and
  `crates/ui`, 6 were in `crates/ui`. What broke outside it: scrolling
  (`overflow_y_scroll` → `overflow_y_scrollbar` and `ScrollableElement`), `TextView::markdown`,
  the dock's `Panel` trait and module, crate and module renames, `Switch` and `Sizable` imports.
- Today's wrappers (`action`, `text_input`, `search_input`, `text_area`, `toggle`, `menu_item`,
  `badge`) return the library's own type, so callers chain library methods: 334 `action(` call
  sites, ~190 `.label(`, 39 `.primary(`, 32 `.small(`, 32 `.xsmall(`. Only `Button::new` and
  `Disableable::disabled` are banned (`clippy.toml`).
- Rows still assembled by hand from `row` + `hover_slot` + `focus_visible` + `context_menu`:
  the two Plugins row kinds (`crates/claude-plugins/src/view/rows.rs`), a project page's past
  conversations (`crates/app/src/chat/pane/project_page.rs`), a host's sessions
  (`project_page/host.rs`), the host project dialog (`dialogs/host_project.rs`), the terminal's
  shells (`terminal/shells.rs`), the workspace page (`workspace_page.rs`), the Issues page rows
  (`crates/issues/src/view/page/row.rs`, `list/`).

## The design

### The end state

- `gpui-component`, `gpui-base` and `gpui-kit-assets` (with the editor's tree-sitter features)
  are dependencies of `crates/ui` alone. A guard beside the GUI-free check asserts no other
  member reaches them, so a manifest edit cannot quietly undo the seam.
- `onehand_ui`'s public items are onehand types. A guard scans `crates/ui/src` for `pub use`
  of a library path and fails, listing them; the list is empty when this PR lands.
- The app's `assets` (icons served from `gpui-kit-assets`) and `init` (`gpui_component::init`,
  the theme configs, `Root`) move behind `onehand_ui` calls: one `onehand_ui::init(cx)` and one
  window root builder.

### The families, in commit order

Each family names what the app gets instead. The builder keeps today's look and behaviour.

1. **Route.** `onehand_ui` re-exports, temporarily, every library item the app uses; every
   import outside `crates/ui` switches to `onehand_ui`; the library leaves the other manifests;
   the dependency guard lands. Mechanical, no behaviour change. The re-export guard lands
   listing what is still open and goes green in the last commit.
2. **Layout and type helpers.** An onehand trait in place of `StyledExt` carrying only what the
   app calls (`h_flex`, `v_flex`, the allowed weights); free `h_flex()`/`v_flex()`. The banned
   weights simply do not exist on it, which retires their `clippy.toml` entries.
3. **Theme.** `onehand_ui::palette(cx)` (or a trait method on `App`) returning an onehand struct
   with the slots the app reads, under today's names; the theme configs and mode switching move
   into `crates/ui`. `status_ink`, `meta_ink` and the other inks stay.
4. **Icons.** An onehand `Icon` enum naming exactly the shapes the app draws (today's
   `IconName` uses plus `crate::icons`' picked ones), served from `crates/ui`. `crate::icons`
   and the `icons!` macro move there.
5. **Buttons.** `action` returns an onehand button. Its methods are the roles in use: words,
   icon, tooltip and named tooltip, `.quiet(cx)`, `.quiet_icon`, `.short()`, `.short_icon()`,
   `.tall()`, `.tall_label`, `.tall_icon()`, primary, danger, link, `.loading`, `.selected`,
   `.refuses(why)`, the dropdown caret, `on_click`. Every `.small()`/`.xsmall()` in use maps to
   the role it stands for; where it maps to none, the commit says so and the owner decides in
   the review. `Disableable::disabled`'s ban becomes the method not existing.
6. **Fields.** An onehand text box entity (single line, search, several lines) in place of
   `InputState`/`TextareaState`, with the reads and writes the app uses, the typed event the
   `on_typed` work introduced, IME composition kept; `text_input`, `search_input`, `text_area`
   draw it. The Editor's buffer (`EditorState` with line numbers, no soft wrap, tree-sitter
   languages) becomes an onehand code buffer in `crates/ui` with the same few calls.
7. **Menus, tooltips, keys, small parts.** Popup and dropdown menus, context menus, `tip` with
   its own tooltip builder (callers no longer call `Tooltip::new`), `Kbd`, `Spinner`, `Tag`
   (`badge`), `ProgressCircle`, `Popover`, `Bubble`.
8. **Overlays.** Dialogs (`open_dialog`, `open_alert_dialog`, `DialogFooter`, `DialogClose`,
   `Confirm`), toasts (`push_notification`), sheets: onehand functions on `Window`, built on
   today's `form`, `footer_row`, `toast::*`, `Confirm`. `WindowExt` is not visible outside.
9. **Scrolling, splits, Markdown.** A scrolling box and its bar (`scrollbar`,
   `scrollbar_horizontal` and the `ScrollableElement` uses), `h_resizable`/`v_resizable` and
   their state, `TextView` as an onehand Markdown view with `no_code_label` and `unedged_code`
   built in.
10. **Dock and title bar.** The dock area, its panels, layout and events, and `TitleBar`,
    behind an onehand dock API; `crate::shell::dock_skin` moves into `crates/ui` as the dock's
    own drawing. The shell keeps deciding what goes where; the dock module owns how.
11. **Rows onto role builders.** The hand-assembled rows above move onto `named_row`, or onto
    one second row builder for a row with a lead column, facts on its title's line or a press of
    the whole row (a project page's history, a host's sessions). The Plugins and Issues page rows
    move only if they fit one of the two without a layout setter; otherwise they keep their own
    builder, now inside their crate on onehand types, and the PR says why. Behaviour these rows
    gain (keys, cut titles said whole) is written into the contract, as #499 did.
12. **Documents and close.** The re-export guard goes green. Documents shrink (below).

### Documents

- `DESIGN.md`'s *How a rule reads* gains a checker, **api**: the only way to draw it is the
  builder, so it cannot be broken from outside `crates/ui`. A rule held by api keeps its id and
  shrinks to its *When* and one line naming the builder; its detail moves into the builder's
  doc comment, its tests named under it as today.
- `catalog.md` becomes a short map of `onehand_ui`'s modules by role; the per-item prose that
  rustdoc on the builder now says is deleted, not moved.
- `AGENTS.md` and `docs/rules-and-gotchas.md`: the *Icons* rule, *Reuse gpui-component before
  building*, and the pinning gotcha are rewritten for the seam (the library is `crates/ui`'s
  business; the app reaches `onehand_ui`). C-01 in `DESIGN.md` likewise.
- The `ui` skill's checks name the two new guards.

## Left to the builder

- Exact names of the new types and methods, within the anti-goals above.
- Where in `crates/ui` each family lives, and the files it splits into.
- Whether `palette` is a function or a trait method.
- How the temporary re-exports in commit 1 are grouped.
- Which rules move to the api checker, judged rule by rule against what the API now prevents.
- The second row builder's shape, if one is needed at all.

## Settled after the builder check (the author's calls)

- The dependency guard checks each member's direct dependencies, dev-dependencies included.
- `onehand-terminal-ui` gains a dependency on `onehand-ui` in commit 1 (no cycle: `onehand-ui`
  depends on core alone).
- Tests in feature crates that call `gpui_component::init`, `Root` or `ElementExt` move to
  `onehand_ui::init`, the window root, and a small test helper `onehand_ui` exports.
- The keymap's `"Input"` key context becomes an onehand-owned constant; saved `[keymap]`
  overrides name onehand's commands and are unaffected.
- The dock's layout is not saved through the library (`crates/app/src/shell/docks.rs`), so
  wrapping the dock breaks no saved state.
- The three `.ghost()` uses and the `.custom(...)` in `crates/app/src/chat/pane/build_chip.rs`
  get a named role keeping today's look, or are flagged in the review like `.small()`.
- "Closed" means no library type in any public signature of `onehand_ui`, as the goals say; the
  `pub use` scan is a partial check of it, as the other guards are.

## Open questions

None.
