# UI builders: one pass over the roles that still repeat

Status: design, awaiting the owner's approval. Removed by the last PR of this work, its
behaviour by then written into `docs/ui-patterns.md`, `DESIGN.md` and the `ui` skill's catalog.

## Why

PR #499 added role builders (`named_row`, `cut_name`) and PR #500 closed the seam: `crates/ui`
is the only crate reaching gpui-kit and names every part by its onehand role. The owner's aim
for the builders is that an agent building UI makes fewer mistakes, and that fewer rules have
to live as prose an agent must read and apply. A builder guarantees what it promises; it does
not leave the caller a rule to remember. The owner will later replace gpui-kit with a set of
their own on Zed's gpui, serving onehand only, so `onehand_ui`'s API is that future set's API.

A census of the app and feature crates (2026-12-03) found the roles that still repeat by hand,
each drawn a little differently at each site:

- 52 places say a cap left items out, in eight phrasings ("N more", "+N more", "and N more",
  "… N more not shown", "N older, not shown"), with the line above the list at two sites, in
  four inks and six insets; 14 sites can print "1 more workflows".
- About 18 local helpers draw one muted meta line (`muted_line`, `said`, `note`, `meta`,
  `line`), plus ~130 inline `text_xs` + muted pairs; three settings sites use the chrome size
  instead.
- A page box with its title, count, empty line, hairline rows and cap line is assembled by
  hand at six sites; `page_card` and `ruled` live in `crates/app`, so the Plugins crate
  hand-rolls its own box and hairlines.
- 12 files are excepted from `rows_are_drawn_by_their_builders`. One is stale, one is a kit
  rather than a row, and the guard misses a bare `row(` import entirely
  (`crates/issues/src/view/detail.rs:640`). Several excepted rows take no focus and no keys
  (K-24, W-11 gaps).
- Dialogs take their width through library knobs (`.w`, `.width`, `.max_w`); their title and
  footer are composed in `crates/app/src/dialogs.rs` (`title_row`, `footer_row`), and the
  approval dialogs and retry alerts compose their own.
- A form's blocking problem is one inline danger line at nine dialog sites; page forms show
  problems three different ways; `dialogs/agent.rs` shows none (K-29).
- A danger item in a menu is hand-drawn at 10 sites; a danger-worded *Remove…* button at 8.

## Decided with the owner

- **One large PR**, holding as much as can be gathered.
- **Visible changes are accepted** in exchange for real uniformity: wording, insets, inks and
  row heights converge on one shape per role, and the owner looks over every touched screen
  in one long handover at the end. No builder grows a knob to keep a site's old pixels.
- **Approach A: one role at a time, done whole.** Each role is one commit: its builder in
  `crates/ui`, every caller moved, its guard tightened, its rules in `docs/ui-patterns.md`
  shortened to what the builder now holds. The handover is still grouped by screen.

Approaches considered:

- A. Role by role (picked): each builder is designed once with all its call sites in view, so
  its API does not churn and its commit reads on its own. A screen is touched by several
  commits; the handover regroups by screen.
- B. Screen by screen: easier to look at, but the first screen shapes each builder before the
  other sites are seen, inviting rework or a knob per site.
- C. Census first, as a commit: the census belongs to this design, not to the build; it was
  run for it.

## Goals

- Every role below drawn by one builder in `crates/ui`, every caller moved to it.
- `ROW_BUILDERS` shrunk to the exceptions listed here, each with its reason beside it, and the
  guard closed against the bypass.
- Each `docs/ui-patterns.md` rule a builder now holds rewritten to name the builder, its
  *Checked by* naming the guard or test that holds it (or `api` where the type system does),
  its prose cut to what the builder does not already guarantee.
- The open minors of PR #500 closed.
- `.claude/skills/ui/catalog.md` lists each new builder; nothing proposed is listed.

## Non-goals

- Replacing gpui-kit. The seam stays as #500 left it.
- New builders for buttons, labels or inputs (the owner's rule from #499); a role method on an
  existing type (`Action`, `Menu`) is in scope where the census found 5+ sites.
- Roles with fewer than five sites: the run summary of K-31 (3 sites), the workspace tile
  (1), the issues page's table row (1), the fixed-width lead slot alone (2).
- The settings group box (`settings::section`, 20 sites) against the page box: K-01 names
  them as two containers, so they stay two.
- Settings' `list_row` (title, about, control; 12 sites): a setting row is a form part, not a
  listed thing. It stays in `crates/app`.
- New behaviour. A row gaining focus and keys where it had none is the existing contract
  (K-24, W-11) reached, not a new feature.

## Anti-goals

- A builder that takes layout from its caller: no width, padding, gap, ink or alignment
  setter. Setters say what the part holds (a title, lines, a count, acts); a size is chosen by
  role (`.form()`), never by number.
- One mega-row: `named_row` and `lead_row` do not absorb every excepted row. A shape that is a
  different role gets its own builder or stays an exception.
- A library type in `onehand_ui`'s public API (`the_ui_crate_exposes_no_library_item`).
- Prose that restates what a builder guarantees.

## The roles, in commit order

Each commit leaves the tree green (`make lint`, `make clippy CLIPPY_EXTRA="-- -D warnings"`,
`cargo test`) and the size census agreeing.

### 1. The minors of PR #500

- `lead_row`'s callers stop minting a fresh focus handle each frame when they run past their
  kept handles (focus on a handle that dies next frame is lost). The review suggested
  `Option<&FocusHandle>`; that would write rows the keyboard cannot reach into the contract
  (W-11), so instead each caller keeps handles for every row up to its list's cap, and the
  builder keeps taking `&FocusHandle`. Same check for `named_row`'s callers. (Builder's call.)
- `the_ui_crate_exposes_no_library_item` also catches a public field of a library type, a
  public `impl` of a library trait, and `From<Glyph> for gpui_component::Icon`-style impls.
- DESIGN.md C-14 stops overstating (`Glyph` is `Styled`).
- Stale references: `docs/rules-and-gotchas.md:112,116`, `DESIGN.md:416`.
- Tests: Enter through a dialog's confirm in `lead_row`; `INPUT_CONTEXT` on `TextArea` and
  `CodeBuffer` as well as `TextBox`.

### 2. Meta lines (S-02, S-09, K-29's dialog line)

One builder for one line of meta text, in three roles chosen by function, never by ink:

- `meta_line(words)`: facts or nothing-here, left-aligned at the list's place (S-09).
- `waiting_line(words)`: content on its way (S-02); the builder does not add the ellipsis,
  the words keep it, but the role is named so S-14's delay can live in it later.
- `problem_line(words)`: what blocks a form, in the danger ink (K-29, K-30).

Only lines that stand in a content's place move: an empty line, a waiting line, a blocker, a
cap line, and the local helpers drawing them. A `text_xs` muted part inside a row or a caption
under a title is the row's or the title's and stays (most of the census' ~130 pairs). A line
takes no inset of its own; the container that holds it gives it the text axis of its
neighbours (`list_box` sets it on the axis of its rows' text, K-06). (Builder's call.)

All at the meta size. Every local helper in the census goes; the three settings sites at the
chrome size move to the meta size. `hint` (centred, whole panel) stays as it is.

### 3. Cut words and the cap line (K-26, W-13, L-02)

The words a cap says are made in one place, so they cannot drift:

- `cut(left_out)` with what was left out named by role: *more* (below the list, the default)
  or *earlier* (a history read newest last, whose cap line stands above it), and an optional
  noun with its plural (`Noun::new("step", "steps")`), agreeing with the count (W-13).
  Wording: *N more not shown*, *1 more step not shown*, *N earlier visits not shown*. A hint
  after a semicolon (*; narrow the search*) is content and stays a setter.
- `shown_of(shown, total)`: *Showing N of M* for a list a filter or search narrows.
- Drawn as a meta line in lists (`cut_line`), and as a menu heading in menus (one `Menu`
  method, replacing `.heading`, `menu_label` and `menu_still` for this role).

The words are GUI-free, so `Cut`, `Noun` and `shown_of` live in `onehand-core` (which
`crates/ui` already depends on) and `crates/ui` re-exports them beside `cut_line`; core's own
cap line (`crates/core/src/host/build.rs:444`) uses them, so the guard below covers core too.
*Older messages in this conversation are not shown* (`crates/core/src/chat/store.rs`) has no
count and is a statement, not a cap line; it stays. Markdown's *More documents not shown*
gets its count. (Builder's call, from the check.)

The two `more_not_shown` helpers (`crates/app/src/settings.rs`, `crates/app/src/projects.rs`)
go. "*N older not kept*" in Telegram is a different statement (gone, not hidden) and stays.
The rail's *N more* button, which shows the rest, is an action and stays.

### 4. The page box and its list (K-19, K-25, K-26, S-09)

`page_card`, `card_title` and `ruled` move into `crates/ui`, so the Plugins crate stops
hand-rolling them. On top, the role the six sites repeat:

- `list_box(title)`: a page box listing things. Setters: `.count(n)`, `.control(..)` (one,
  at the title row's end, per K-19), `.rows(..)`, `.empty(words)`, `.cut(Cut)`. It draws the
  title row, then the empty line when there are no rows, else the rows parted by hairlines,
  then the cut line; the caller never lays these out.

A box that is not a list (a conflict notice, a pressable card) keeps `page_card` /
`card_box`.

### 5. Rows (K-21, K-24, W-11, L-04, L-13)

The census sorted the 12 excepted files into shapes:

- **Pressed whole, a lead, a name and its facts** (project home's past conversations, the
  three rows of `dialogs/rows.rs` used by the workspace page, the resume picker's cards, an
  issue's referenced files): `lead_row`. It gains what these sites hold as content: badges
  between the name and its facts (`.badges(..)`), and a lead that holds a fixed column when
  it is a time or an age (`.lead_time(..)`, replacing both copies of the `ROW_LEAD_W` slot).
  The project home's facts wrapping onto a hidden second line goes: facts stay whole and the
  name gives way, as `lead_row` already does. Every caller keeps a focus handle (W-11).
- **A fold row** (the task detail's runs, a visit, a changed file, the binary-file spacer):
  a new `fold_row(name, focus, open)`: the chevron, a name, an optional line, a time kept in
  its column; a press, Enter or Space toggles. It is a list row in a box, not K-23's reading
  line.
- **A selectable row the list's keys move** (the issues dock list): a new
  `pick_row(name, picked)`: no tab stop (the list holds focus, K-17), a title of up to two
  lines, a meta line built from parts the builder joins with ` · ` (W-13), each part in the
  ink its role takes, quietened under the selection fill once, in the builder (the logic
  repeated today in `issues/view/list/row.rs` and `page/row.rs`).
- **A tree row with a close** (the terminal's shells): `tree_row` gains `.closes(press)` for
  the trailing close that shows on hover, in hand or chosen; its arrow keys stay the shells
  list's own commands.

`ROW_BUILDERS` then keeps, each with a one-line reason in the guard:

- `crates/app/src/rail/row.rs`: the rail's kit (drags, fade cut, chosen fill); the rail is
  one region with its own row grammar.
- `crates/issues/src/view/page/row.rs`: a table row with columns; one site.
- `crates/claude-plugins/src/view/rows.rs`: its menu holds sections, checks and submenus and
  its control is a split button, which `RowAct` and `named_row` do not hold.
- `crates/app/src/workspace_page.rs`'s tile: one site.

The guard stops matching on text a rename defeats: the row parts move under one module path
(`onehand_ui::row_parts::{surface, hover_slot}`) that the guard matches, so an import alias
cannot hide them.

### 6. Dialogs (K-30, L-14)

- `Dialog` loses `.w`, `.width` and `.max_w`. Its size is a role: the default (a question,
  `.short()` controls), `.form()` (`DIALOG_FORM`, `.tall()` controls), `.viewer()` (code and
  image, 60rem) and `.table()` (96rem). The prompt viewer's 56rem joins `.viewer()`. Each is
  held under the window (L-14) by the builder.
- The title (`title_row`) and the footer (`footer_row`) move into `crates/ui` as the dialog's
  own: `.title(words)` draws the title with its muted, named close; `.actions(dismiss,
  primary)` draws the footer in K-30's order, with `.third(action)` at its start. No caller
  writes the `flex_1` spacer again.
- An alert stays an alert (K-30's *Unless*, S-13): `Alert` gets its own `.title(words)` and
  `.actions(dismiss, primary)` that keep its look (the library's title size, no close mark),
  and the retry alerts and `Confirm` move onto them. The approval dialogs move onto the
  alert's builders, not the dialog's: they gain no close mark, and *Send it back* stays not
  closable from the backdrop, since a close would let an approval go unanswered, which is
  new behaviour. (Builder's call.)
- `dialogs/agent.rs` gains its blocker line (K-29).

### 7. Page form problems (K-29)

One builder for a page form's problems: `problems(list)`, the danger-tinted box led by the
warning mark, each a sentence; empty draws nothing. `foot_bar` stays for the *Unless* (a
submit in the page head). `issues/view/form.rs`, `keymap/editor.rs`,
`settings/projects/board.rs` and `settings/hosts.rs` move onto it.

### 8. Danger acts (C-05, K-24, W-09)

- A danger item in a menu: one `Menu` method (`.removal(label, press)`), drawn in the danger
  ink and placed last by the builder, replacing the 10 hand-drawn `menu_row`s.
- A danger-worded secondary button: one `Action` role method (`.removes()`), replacing the 8
  `.text_color(ink.danger)` settings buttons.

### 9. Documents

- `docs/ui-patterns.md`: each rule touched above names its builder, says only what the
  builder does not hold, and its *Checked by* names the guard, test or `api`. Rules expected
  to shrink: K-19, K-25, K-26, K-28 (partly), K-29, K-30, S-02, S-09, W-13 (cap words),
  K-21, K-24, W-11 (where the builders hold focus and keys).
- `.claude/skills/ui/catalog.md`: each new builder; the removed helpers gone.
- `DESIGN.md` C-14 and the stale references (commit 1).

## Tests and guards

- Each builder has the tests its role needs: the words of `cut` and `shown_of` for 0, 1 and
  many, with and without a noun; `list_box` drawing the empty line, the rows and the cut line
  in order; `fold_row` toggling on press, Enter and Space; `pick_row` taking no focus;
  `lead_row` with badges keeping its facts whole at the narrowest width (a strain test, per
  the `ui` skill).
- Guards: `rows_are_drawn_by_their_builders` on the module path; a guard that no source
  outside the cut words' module writes "not shown" or "Showing " in a string literal, core
  included, except the one statement named in commit 3; the existing seam guards.
- Each guard tightened is checked by putting the fault back once.

## Left to the builder (the plan)

- Exact names inside each builder beyond those above, as long as they name a role.
- How `Cut` reaches a menu (a `Menu` method or a `MenuRow` constructor).
- Whether `fold_row` shares its body with `lead_row` inside `crates/ui`.
- The order of call-site moves inside a commit, and splitting any file that passes 800 lines
  as a result.
- The handover's screen list, built from the commits' touched views.
