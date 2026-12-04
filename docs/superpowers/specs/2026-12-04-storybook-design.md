# Storybook: the owner's window onto `onehand_ui`

## Why

About a third of the UI rules (roughly 35 of 123 in DESIGN.md and docs/ui-patterns.md) are
checked by *look*: nothing but the owner's eyes holds them. Today the owner looks in `make dev`
or `make showcase` and has to reach each state by hand. The hard states are where an agent goes
wrong, and they are also the hardest to reach: a refusal, a 200-character name, the narrowest
width, 150% zoom. The aim is for the owner to control what the app looks like by seeing it, not
only by writing rules for agents to follow.

The storybook is a window of its own. It draws `onehand_ui`'s parts side by side and under
strain, in the app's real fonts and palette, and opens in seconds without a workspace, an agent
or a config.

## Goals

- Peers side by side. Parts that play the same role stand in one column with the same sample
  data, so a row a few pixels off its peers' text axis, height or inset shows at a glance.
- A strain matrix. One part is drawn in every hard case at once, in a grid, instead of being
  switched from state to state.
- The real thing. The app's two bundled families, its palette in both modes and its per-panel
  zoom (the rem base overridden for a subtree), so the window shows what the app shows.
- `make storybook` opens it.

## Non-goals (follow-ups, not this work)

- Views of the app's own screens (composer, rail row, task card, project head). Each would
  first need its drawing split from its entity into a function of plain data. That is done
  only when the owner wants a particular screen in the storybook.
- An X-ray overlay of bounds and guides. A follow-up tries gpui's own `inspector` feature
  (`gpui-pre 0.3.9` has one) before anything is written for it.
- The ink and type ladder over every surface, and a guard that every builder has a story.
  Both are follow-ups.
- Both palettes drawn at once. The palette is a global, so the window shows one mode at a
  time with a switch.

## Anti-goals

- An agent running the storybook or taking pictures of it to judge a change. The rule that the
  agent never starts a GUI to check its work stands unchanged. The storybook is the owner's
  tool, and a passing story is not a look.
- Fake business state: no fake ACP, git, filesystem, drives or models. A story passes the
  builders plain sample values, and its handlers do nothing.
- A second design system. The storybook draws only with `onehand_ui` and follows every rule
  and guard the app follows. It invents no part the app does not have.
- Rot. A story that stops compiling or stops drawing fails CI.

## Approaches

- **A. A crate of its own (`crates/storybook`). Chosen by the owner.** The app's fonts and the
  zoom element move into `crates/ui`, where how things are drawn belongs, and the app keeps
  using them from there. The storybook stays out of the app: it opens fast and never
  touches the app's state.
- B. A `--storybook` flag on the app binary. Nothing moves, but the storybook is tied to the
  app's build and pulls toward the shell and I/O it is meant to avoid. Rejected.

## Design

### What the storybook may depend on

The boundary is architectural, not a count of crates. The storybook never depends on the app
(`onehand`) or on a feature crate, and builds no model, drive, session or I/O. It may depend
directly on:

- `onehand-ui`, for every part it draws;
- `gpui` (and `gpui_platform` for the example's boot), to open the window and, with
  `test-support` as a dev-dependency, for its test;
- `onehand-core`, only for the plain value types a builder takes (`Cut`, `Noun`).

No re-export is added to `onehand_ui` just so the storybook can avoid one of these.
It never names `gpui-component`, `gpui-base` or `gpui-kit-assets`; the seam guard holds that.

### Step 1: fonts and zoom move into `crates/ui` (a refactor, no visible change)

- `crates/app/src/fonts.rs` moves to `crates/ui`: the bundled faces, their registration and
  the two family names. `onehand_ui::install` keeps taking the family names, so the call reads
  as it does today. The `include_bytes!` paths change and the font files stay in
  `assets/fonts/`.
- The zoom factor (`Zoom`: steps, clamp, `scale`, `unscale`) and its element (`Zoomed`) move
  to `crates/ui`. The terminal's half (`TERM_FONT`, `term_font_size`) stays in the app,
  because it sizes a PTY grid, which is the app's concern.
- The app's call sites change only in their paths. The zoom tests move with the code.
- One PR, and a pure move: no API is added, renamed or widened beyond the visibility the
  move needs, no size or value changes, no behaviour changes, no rule changes. That keeps it
  quick to review, and if anything looks different afterwards, the cause is in step 2, not
  here.

### Step 2: the storybook

**Where it lives.** It is a new workspace member, `crates/storybook` (`onehand-storybook`).
The views live in its library, and the window opens from an example (`cargo run -p
onehand-storybook --example storybook`), so the workspace keeps exactly one binary and a bare
`cargo run` still means the app. In `crates/ui`, `Zoom` gains a public way to be made at a
factor, snapped to the step (such as `Zoom::at(1.5)`), so the storybook can draw 150% without
stepping five times. It lands here, not in step 1. *(builder's call)*
The example is one call, `onehand_storybook::run()`, and draws
nothing itself, so every line the guards must see sits in `src/`. `make storybook` wraps the
command. The crate joins the Makefile's `OURS` list, which is what `make fmt` and clippy run
over. The library carries `#![warn(unreachable_pub)]` like every first-party library.

**Boot.** Boot is the app's boot with nothing behind it. The application is built
`.with_assets(onehand_ui::Assets)` (without it, every icon draws nothing). Then come
`onehand_ui::init`, `hear_key_up` (with a hook that does nothing), the fonts registered and the
palette installed, all before the first window. The one window opens through `window_options`
and `window_root`, so the overlay layers exist.

**Frame.** The frame is a fixed-width list of the views, one `pick_row` each, beside the
chosen view. It is not a draggable `list_detail`, which would need a measured split entity for
nothing the owner looks at. *(builder's call)* A strip at the top holds the Light/Dark switch (`set_mode`) and
nothing else, since zoom is drawn by the matrix itself.

**Views in this step:**

1. *Rows.* `named_row`, `lead_row`, `fold_row`, `pick_row` and `tree_row`, one under another
   in one column of one width, each showing the same name. The name goes into a builder's
   title where it has one, and into the child the caller adds where it has none (`tree_row`).
   The meta line goes only to builders that take one. A second group repeats them in the
   states they actually have: picked (`pick_row`, `tree_row`), with trailing actions, with an
   action that refuses, and with an action at work (`named_row`, `lead_row`, through
   `RowAct`). Where a builder lacks a state, its cell says *not applicable*. No builder's API
   is widened, and no state is faked, to make the rows look alike.
2. *Heads and strips.* `page_head`, `page_top`, `strip`, `mode_strip`, `workbench_strip` and
   `tab_bar`, stacked at one width, so their heights, text axes and end actions can be
   compared.
3. *Strain matrix.* The parts it offers are fixed for this work, and these seven alone:
   `named_row`, `lead_row`, `fold_row`, `pick_row`, `tree_row`, `page_head` and `tab_chip`.
   Others join in a follow-up, with the every-builder-has-a-story guard. Picking one draws
   it as a grid. Columns: short name · two hundred characters of words · two
   hundred characters with no break · with an action that refuses · with an action at work.
   The last two appear only for parts that take actions; any other cell says *not applicable*.
   Rows: the part at a wide width and at a narrow one, each at 100% and at 150% zoom.

   *Cell widths.* A cell's width is fixed, set in the window's rem base, outside the zoom.
   `Zoomed` wraps the part inside the cell. So at 150% the part gets the same pixels and
   two-thirds the rems, which strains it harder, as a zoomed panel in a dock of fixed width
   does. Zoom never buys a cell more room. A cell never shrinks or grows to fit (no flex
   shrink, no grow), and clips what overflows its bounds, so an overflow shows as clipping
   instead of being absorbed. The grid is wider than the window at 150%, so it sits in a box
   that scrolls both ways. Per the scrolling rule, that box is a plain box with the grid
   inside it, not a flex column. The three sample names are copies of the strain rig's
   (`crates/app/src/shell/rig/strain.rs`), which is test-only and private to the app. They are
   three literals, so a copy that drifts costs nothing. *(builder's call)*

Hover and keyboard focus are live: the owner moves the pointer or presses Tab. Nothing fakes
them.

**Samples.** Samples are plain values written in the story. Where a builder needs a core type
(a `Cut`, a `Noun`), the story builds the real value; no model or drive is built.

**Bounds.** The views are a fixed set and every list in them is a fixed sample, so nothing
grows without bound. A sample list that stands for a capped list in the app shows the cap's
line, as the app does.

**Rules it is held to.**
- `crates/storybook/src` joins `ui_sources()` in `crates/app/src/guards.rs`, so the colour,
  size, button, pointer and row guards cover it.
- Its local sizes, such as cell widths, are named rems and listed in the size census.
- The seam guard covers it already, because it reads every member's `Cargo.toml`.
- clippy and `make fmt` apply to it as to any member.

**Its check.** The crate takes gpui's `test-support` as a dev-dependency, as `crates/ui`
does. For every view, and for every part the matrix offers, the test mounts the storybook in
a test window and has it run the full frame: layout, prepaint and paint (gpui's
`VisualTestContext::draw` runs all three). It then checks that nothing
panicked. Calling `render()` or building elements alone is not enough: it never reaches
`Zoomed`'s rem override in prepaint and paint, where a mistake would show. This is an automated
check only. Judging how it looks is the owner's. CI runs it with the other members' tests, so a builder change that
breaks a story fails the build.

**Documents.**
- `AGENTS.md`'s commands and the `ui` skill's *To open* line gain `make storybook`. A
  handover for a change to a `crates/ui` builder names the view and the cells to look at.
- AGENTS.md's repo layout gains the crate.
- The rule that the agent does not run the app covers the storybook too, and is reworded so
  it says so.
- A handover for a builder change names the exact path to look at, for example:
  *`make storybook` → Strain matrix → `named_row` → narrow, 150%, unbroken name: check the
  text axis, the clipping and the trailing action.*

## Left to the builder

- The narrow width. The narrowest panes the app gives a row are private constants in the
  feature crates (`LIST` in issues, `TREE` in editor, `DOC_LIST` in markdown). The storybook
  names one narrow width of its own, equal to the narrowest of these, says which one in its
  doc comment, and lists it in the size census. Nothing is moved into `crates/ui` for this.
  The wide width is named the same way.
- The exact names of the moved modules and how `onehand_ui` re-exports them.
- The order of the views in the list, and which states each row builder actually has.
- Whether the storybook crate is one file or several. Split along the views, as the
  file-length rule says.

## Delivery

Two PRs: step 1 (the move), then step 2 (the storybook). The last PR deletes this spec.
