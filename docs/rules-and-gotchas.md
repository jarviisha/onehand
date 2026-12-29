# Rules and gotchas

The reasons behind the short rules and gotchas in `AGENTS.md`. The longer reasons live beside the
code, guard or lint that holds each one.

## Rules

- **Icons are SVGs synced from `assets/icons/manifest.toml`.** An unresolved icon
  draws nothing, and `scripts/sync-icons.sh` refetches every checked-in SVG, so a hand edit is
  lost; `crates/ui/src/icon.rs` says how one is added.
- **Code describes; it never cites.** A citation decays when the document is reorganized, and it
  lets a comment gesture at a reason instead of giving one. The guard's name list keeps retired
  documents on purpose, since a stale comment points at exactly those.
- **Sizes are rems; colours come from the palette.** Zoom overrides the rem base per panel, so a
  pixel size does not follow it, and a literal colour does not follow the palette.
- **Reuse `onehand_ui` before building.** A hand-rolled part follows neither the palette nor the
  focus rules, and is one more part to maintain.
- **Split a file around 1000 code lines**, along a seam that stands alone (a strip, a dialog, a
  parser), never mid-thought; tests move to `foo/tests.rs` first. The guard fails only past 1200,
  so a file a little past the mark waits for its seam; the change that crosses 1200 splits it.
- **The agent does not run the app; the owner looks.** Opening the owner's app could change their
  data; a headless session of the agent's own costs a great deal per change and still misses what
  the owner sees at once. A rule held by the owner's look stays unchecked until they have looked.

## Guard coverage

The source guards catch recurring mistakes; passing them does not establish the whole contract.
Each guard says in its own doc comment what it catches; this is what it does not, to review
when changing the area:

| Rule | Still needs review |
| --- | --- |
| A shared part stays closed to a style | `Styled` written by a macro; a closed type handing out its `Div`; a button's children; a box that scales, fades or clips a part; `crates/ui` itself |
| A button is not restyled on an event | A button held in a variable or from a helper; a `div` drawn like one |
| A space is on the scale | A space reaching the call through a variable, a field or a function, or as a sum of steps |
| Exhaustive handling of our events | Partial `if let`, wildcard match arms, aliases and other enum declarations |
| Code does not cite documents | Block comments, runtime strings and citations outside those patterns |
| Fields have readers | Collection mutation counted as a read and unrelated fields sharing a name |
| English documents | Other languages and quoted data; the untracked `localDocs/` |
| Core is GUI- and transport-free | A dependency reached through a registry crate rather than a path, and anything other than those names |
| No flag is only ever lowered | A flag raised through a struct literal, a constructor or a method the scan does not read as an assignment |
| An archived conversation is adopted in one place | A loader reached through an alias |
| An atomic write is written in one place | A rename spelled another way, or reached through another API |
| A scrolling box is not a flex column | A flex set through a helper, a variable or `.map`, or on a line that also opens a nested element |
| A colour is made in the palette (lint) | `transparent_black` and `transparent_white` are free, since they draw nothing; a colour made by a gpui helper the list does not name |
| The pointer comes from the shared builders (lint) | Where no statement holds the call (it stands in the function's returned chain or in a closure inside it), the `expect` is on the whole function: `add_project`, `new_session_row`, `schedule_row`, `about_section`, `outside_section`, `telegram_section`, `fold_line`, `opens`, `subagent`, `activity_row`, `card` and `installed_row` |
| The toolkit stays out (lock and source guard) | A fork re-published under another crate name; a toolkit file copied in without its name |
| A colour is written in the palette alone | A three-digit hex; a hex code inside a longer string; a colour built from numbers some other way. A pattern or a rest on `Hsla {` (`Hsla { h, .. }`, `..ink`) is flagged and takes a rewrite |
| A size is written once, in a constant | A call written over several lines, a helper of another name (`*_px(`), a size computed from numbers, a bare `f32`, the spacing and type steps; a `=` inside a const's type (`Foo<Item = Rems>`) is taken for the start of its value, and a `;` inside a string over several lines ends the const early |
| The size census | A size typed as a bare `f32` outside `tokens`; a size held inside a constant of another type (`const P: Pad = Pad { w: px(4.) }`), which the size guard also passes |
| A button says what it does | A label held in a variable or built from parts; any other word that only agrees |
| Words on screen take no dash | A string continued from the line before; core's words, which reach the screen through the app; a dash written as an escape; the quotes read wrong after a `'"'` character or a raw string ending in a backslash on the same line |
| A cap's words are made in one place | A cap phrased another way (*N more* alone); a string built from parts |
| A line standing for content is the UI crate's | A copy under another name |
| A row is drawn by its builder | A row put together from `div`s without the parts |
| An app module is private, a library warns on `unreachable_pub` | A `pub` item reached through a `pub use` re-export |
| Words the glossary avoids stay off screen | The glossary's common words (task, job, chat, status), left to review; core's words that reach the screen through the app |
| A drive reads no clock and touches no disk | Files not named `drive.rs`; a clock or a file reached through a helper; `host/route/drive.rs`, listed with its reason |
| `git` is started in the listed files alone | A program name held in a variable; git inside a script sent to a host; a call split over lines |
| A git command has a limit | Core's host modules, whose files also run `ssh` and `rsync`; a limit too long to help |
| Core's git names no layer above it | A `use crate::{` group written over several lines; a layer reached through `super::super::super` or a type handed in |
| No file passes 1200 code lines | A block comment counts as code |
| The documents are a closed set within their budgets | Whether the words are needed: a document under its budget can still restate code; prose in a doc comment, a skill outside `.claude/skills/` or a file not ending `.md` |
| Theme, bounded rendering, module size and the UI contract | Corner, icons, motion and the rest of the contract, by review; nothing synchronizes documentation with code |

The guards on colour and size read production code only; `crates/app/src/guards/visual.rs`'s
`without_tests` says what it takes for a test and where it misreads one. An `expect` for any lint
licenses every banned call in the item or statement it sits on. clippy keeps its last result and
does not notice a changed `clippy.toml`: touch a source to re-lint locally. CI starts clean.

Add a targeted check when a concrete failure justifies it, and describe its limits rather than
treating a source scan as a Rust parser.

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
- **A Vietnamese IME can swallow a typed `/` on Linux.** The composer's `+` menu entries that
  insert `@` and `/` from code (`Composer::insert_trigger`) are the only way in for that user;
  keep them, and keep them naming the character.
