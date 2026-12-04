# Rules and gotchas

The reasons behind the short rules and gotchas in `AGENTS.md`. The longer reasons live beside the
code, guard or lint that holds each one.

## Rules

- **Icons are `onehand_ui::Icon`, SVGs only.** The library renames shapes, an unresolved icon
  draws nothing, and some bundled SVGs bake in a stroke colour; `crates/ui/src/icon.rs` says
  what may be added and how. A missing shape goes in the `icons!` macro's `picked` list; a brand
  mark or a `-light` fork goes through `assets/icons/manifest.toml` and `scripts/sync-icons.sh`,
  which refetches every checked-in SVG, so a hand edit is lost. Tests fail when the registry and
  the manifest disagree.
- **Code describes; it never cites.** A citation decays when the document is reorganized, and it
  lets a comment gesture at a reason instead of giving one. Pointing at code is fine: it is
  checkable. The guard's name list keeps retired documents on purpose, since a stale comment
  points at exactly those.
- **Every `.md` file is English.** The documents are contracts read beside English source and
  quote identifiers and compiler messages; quoted non-English data stays as it is.
- **Never hard-code a colour, radius or size; sizes are rems.** Zoom overrides the rem base per
  panel, so a pixel size does not follow it, and a literal colour does not follow the palette.
- **Reuse the library inside `crates/ui` before building.** A hand-rolled part follows neither
  the theme nor the focus rules, and becomes ours to maintain.
- **Keep rendering bounded**, and say on screen when a bound bites.
- **Split a file before about 800 lines of production code.** A reader should understand a strip,
  dialog or parser without loading the rest; split in the change that crosses the line, along a
  seam, never mid-thought. No guard counts lines.
- **The agent does not run the app; the owner looks.** Opening the owner's app could change their
  data; a headless session of the agent's own costs a great deal per change and still misses what
  the owner sees at once. A rule held by the owner's look stays unchecked until they have looked.

## Guard coverage

The source guards catch recurring mistakes; passing them does not establish the whole contract.
Review the uncovered part when changing the relevant area:

| Rule | Automated coverage | Still needs review |
|---|---|---|
| Exhaustive handling of our events | Finds `matches!` naming discovered `pub enum *Event` types in UI sources | Partial `if let`, wildcard match arms, aliases and other enum declarations |
| Code does not cite documents | Checks `//` lines against document names and citation patterns | Block comments, runtime strings and citations outside those patterns |
| Fields have readers | Scans field-name uses; comments in the guard explain exceptions | Collection mutation counted as a read and unrelated fields sharing a name |
| English documents | Detects selected Vietnamese diacritics | Other languages and quoted data; the untracked `localDocs/` |
| Core is GUI- and transport-free | Walks every manifest reachable from `crates/core` by path and refuses `gpui`, `gpui_platform`, `gpui-component`, `gpui-base`, `gpui-kit-assets`, `gpui-pre`, `gpui-pre-platform`, `gpui-terminal`, `reqwest` and `rustls`, under their real or renamed package names | A dependency reached through a registry crate rather than a path, and anything other than those names |
| No flag is only ever lowered | Finds a `bool` field assigned `false` somewhere and `true` nowhere, across every first-party crate | A flag raised through a struct literal, a constructor or a method the scan does not read as an assignment |
| An archived conversation is adopted in one place | Finds the model's loader called anywhere but `ChatSession::adopt` | A loader reached through an alias |
| An atomic write is written in one place | Counts the files containing `fs::rename(` and insists on one, `config::write_atomic`'s | A rename spelled another way, or reached through another API |
| A scrolling box is not a flex column | Finds `.v_flex()` or `.flex_col()` in the builder chain of an `overflow_y_scroll` or `overflow_scroll` call, in UI sources: the call's line, its head and the calls at its indent, stepping over the lines that close an argument | A flex set through a helper, a variable or `.map`, or on a line that also opens a nested element |
| A colour is made in the palette (lint) | `clippy.toml` bans `gpui::rgb`, `rgba`, `hsla` and the named colours (`black`, `white`, `red`, `green`, `blue`, `yellow`, `opaque_grey`) outside the palette in `crates/ui/src/palette/setup.rs` and the lift in `onehand_ui::tokens`; each lawful site carries an `expect` | `transparent_black` and `transparent_white` are free, since they draw nothing; a colour made by a library helper the list does not name |
| A button is made by the wrapper (lint) | Bans `gpui_component::button::Button::new` outside `onehand_ui::action`, inside `crates/ui`, the one crate that reaches the library | A button made by another of the library's constructors |
| The pointer comes from the shared builders (lint) | Bans `gpui::Styled::cursor_pointer` outside the builders in `crates/ui`; each hand-made row that still sets it carries an `expect` with its reason, on the statement holding the call where one does | Where no statement holds the call (it stands in the function's returned chain or in a closure inside it), the `expect` is on the whole function: `add_project`, `new_session_row`, `schedule_row`, `about_section`, `outside_section`, `telegram_section`, `fold_line`, `opens`, `subagent`, `activity_row`, `card`, `installed_row` and `reference_link` |
| A button refuses, it is not disabled (lint) | Bans `gpui_component::Disableable::disabled`, which every `Disableable` type shares: a button refuses through `Refuses::refuses`, a switch is locked through `Locked::locked` | A menu item's and a field's `disabled` are their own and are not seen |
| A colour is written in the palette alone | Finds a hex string of six or eight digits, or an `Rgba {`/`Hsla {` literal, in UI production code outside `crates/ui/src/palette/setup.rs` and `crates/terminal-ui/src/ansi.rs` | A three-digit hex; a hex code inside a longer string; a colour built from numbers some other way. A pattern or a rest on `Hsla {` (`Hsla { h, .. }`, `..ink`) is flagged and takes a rewrite |
| A size is written once, in a constant | Finds a number other than zero, suffixed or not, in `px(`, `rems(` or a tuple `Pixels(`/`Rems(` outside a `const` item, in UI production code; a constant ends at the first `;` after its `=` | A call written over several lines, a helper of another name (`*_px(`), a size computed from numbers, a bare `f32`, the spacing and type steps; a `=` inside a const's type (`Foo<Item = Rems>`) is taken for the start of its value, and a `;` inside a string over several lines ends the const early |
| The size census | Lists every constant whose type names `Rems` or `Pixels` in UI production code (`Size<Pixels>`, `Edges<Rems>` and arrays of them included), every constant of `onehand_ui::tokens` and every palette slot, and compares the list with `crates/app/src/guards/sizes.txt`, a line written twice counted twice; a failure prints the lines to add and to drop | A size typed as a bare `f32` outside `tokens`; a size held inside a constant of another type (`const P: Pad = Pad { w: px(4.) }`), which the size guard also passes |
| A button says what it does | Finds a string that is `OK`, `Ok`, `Yes`, `No`, `Submit`, `Confirm` or `Done` whole, in UI production code; a board's *Done* column is let through | A label held in a variable or built from parts; any other word that only agrees |
| Words on screen take no dash | Finds an em dash inside quotes on a line of UI production code, a string left open at the line's end read to its end; leaves out `control.rs`, whose words go to an agent or a program | A string continued from the line before; core's words, which reach the screen through the app; a dash written as an escape; the quotes read wrong after a `'"'` character or a raw string ending in a backslash on the same line |
| A cap's words are made in one place | Finds `not shown` or `Showing ` inside quotes on a production line of the UI sources and of `crates/core/src` outside `cut.rs`; lets through the statements it names (no count, a file's lines, words to an agent) | A cap phrased another way (*N more* alone); a string built from parts |
| A line standing for content is the UI crate's | Finds a closure `let muted_line =` or a `fn muted_line(` outside `crates/ui` | A copy under another name |
| A row is drawn by its builder | Finds the word `row_parts` in the code (not a `//` line) of a UI source outside `crates/ui` and the files `ROW_BUILDERS` lists with their reason, so a path, a `use` and an alias of the module are each seen, and fails on a listed file that no longer draws from them | A row put together from `div`s without the parts |
| Theme, bounded rendering, module size and the UI contract | Dedicated tests cover individual behaviours; the lints and guards above hold colour, size, buttons and the pointer | Corner, icons, motion and the rest of the contract, by review; nothing synchronizes documentation with code |

The three guards on colour and size read production code only: they leave out a `tests.rs`, anything
under a `tests/` directory, a module its parent declares under a plain `#[cfg(test)]` on
`mod NAME;` (doc comments and attributes between them allowed), and each item under
`#[cfg(test)]`, a field included. They do not see a test-only module declared some other way
(through a `#[path]`, or a cfg expression that is not plain `test`), and an unbalanced bracket
in a string or char inside a `#[cfg(test)]` item, or inside an attribute written over several
lines, throws off where it ends; a test-only field written over several
lines, or a last field with no trailing comma, hides the production lines after it.
An `expect` for any of the four lints licenses every banned call in the item or statement it
sits on, not only the one it was written for. clippy keeps its last result and does not notice a changed `clippy.toml`: touch a source to
re-lint locally. CI starts clean.

Keep the checks that catch real regressions. Add a targeted check when a concrete failure
justifies it, and describe its limits rather than treating a source scan as a Rust parser.

## Gotchas

The terminal's own are in `.claude/rules/terminal.md`, with the reasons beside the code in
`vendor/gpui-terminal` (`view.rs`, `render.rs`, `box_drawing.rs`).

- **Key bindings beat `on_key_down`.** Bindings match against the focus context stack before a
  focused element sees the key, so a binding can silently take a key a PTY needs. `!Ctx` means
  "nowhere in the stack".
- **`with_rem_size` goes in all three element phases**, or a subtree is measured at one size and
  painted at another (`crates/ui/src/zoom.rs`).
- **Font families fail silently.** A family that does not resolve draws in another face with no
  error; pick from `all_font_names()` (`use_installed_mono`, `config::resolve_monospace`), and
  write the family through `Theme::update` so rendered Markdown sees it.
- **`Input::h` sizes a multi-line field only.** Call `gpui::Styled::h(field, …)` by name.
- **`mx_auto` does nothing in a `gpui::list` row**: each row is a layout root. Centre with
  `h_flex().justify_center()` around a `max_w` child.
- **A scrolling box is never a flex column**: clipping rows shrink to nothing under a visible
  bar. Scroll a plain box with the `v_flex` inside; the guard says more.
- **Text selection spans the window.** Wrap a region holding selectable text in
  `text_drag::region`, or drags cross into it (`text_drag.rs`).
- **Dock panels track their own focus.** A panel whose `render` tracks nothing answers no to
  `contains_focused`, and panel keys (maximize, zoom) hit the wrong panel.
- **Closing a panel that holds focus kills the whole keymap**: with nothing focused, the shell's
  actions are unreachable. Call `ChatPane::reclaim_focus` before the panel leaves the frame.
- **Zoom factors snap to the step**, or float drift leaves `Ctrl+0` the only way back to 100%.
- **`gpui` is the exact `gpui-pre` gpui-component pins.** It moves with `gpui_platform`,
  `gpui-component`, `gpui-base` and `gpui-kit-assets` in `[workspace.dependencies]`; any other
  gpui is a second one in the graph.
- **A Vietnamese IME can swallow a typed `/` on Linux.** The composer's `+` menu entries that
  insert `@` and `/` from code (`Composer::insert_trigger`) are the only way in for that user;
  keep them, and keep them naming the character.
