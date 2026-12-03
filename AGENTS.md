# AGENTS.md

`onehand` is a Rust desktop GUI (**GPUI** + gpui-component, from [GPUI Kit](https://github.com/longbridge/gpui-kit))
that hosts AI coding agents. Window: a left navigation **rail**, a central **agent pane** (a native
chat), a right **Workbench** dock (editor, file tree, Markdown, Neovim, Issues, Plugins) and a bottom
**terminal** dock. A *workspace* groups *projects*; each project runs *sessions*, and **every
session is an ACP agent** ([Agent Client Protocol](https://agentclientprotocol.com)).

## Where the rest lives

Read the relevant one **before** changing the area it covers.
This is the shared guide for all coding agents; `AGENTS.md` routes here without
duplicating the rules. Automatic skill discovery is optional; the reading routes below are not.

How the repository is held together:

- [CONTEXT.md](CONTEXT.md): the glossary; use its terms and never the words it says to avoid.
- [DESIGN.md](DESIGN.md): the **binding** UI overview (principles, window frame, transcript,
  visual system), structure and behaviour only. It defines onehand's own visual language;
  implementation may lag the contract and must not be treated as its authority.
- [docs/screens.md](docs/screens.md): what each region of the window holds and in what order,
  binding at the level written, as DESIGN.md is.
- [docs/ui-patterns.md](docs/ui-patterns.md): the patterns every screen repeats (pages, boxes,
  lists, forms, dialogs) and how they behave (waiting, empty, failing, confirming, keys, words).
- **Every UI change** follows the `ui` skill: checks, a code review, and a handover the owner
  checks in the running app.
  Read [.claude/skills/ui/](.claude/skills/ui/) when your host does not load skills.
  Contract-only work follows the skill's contract path; it does not imply a UI migration.
- [docs/drives.md](docs/drives.md): drives and carriers, the standard for where behaviour lives;
  **every change that adds or moves behaviour** follows it.
- [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md): the full reasons behind the short rules
  and gotchas below.
- [docs/known-gaps.md](docs/known-gaps.md): what this build deliberately does not do yet, and why.

The features that span core and app, each as built:

- [docs/workflows.md](docs/workflows.md): workflows, the run engine, and the run's drive and carrier.
- [docs/tasks.md](docs/tasks.md): the Tasks page and the task model behind it.
- [docs/agents.md](docs/agents.md): built-in and declared agents, presets and their migration.
- [docs/control.md](docs/control.md): the socket beside the instance lock, a second launch, and
  onehand's tools for an outside program or a session's agent.
- [docs/schedules.md](docs/schedules.md): schedules, the clock, and the tasks they start.
- [docs/board.md](docs/board.md): a project's board, its Backlog and To do, and how its team pulls them.
- [docs/hosts.md](docs/hosts.md): host projects, the host service, attaching, builds and the
  journal a host session is read back from.

Everything else (chat pane, Workbench, rail, terminal, persistence, config) keeps its reasons in
the comments beside its code, starting from each module's header; `crates/app/src/lib.rs` and
`crates/core/src/lib.rs` list the modules.

## Authority and scope

- The user's explicit task determines the change. Repository contracts constrain the
  implementation; generic skills and plugin defaults must be adapted to those contracts.
- `CONTEXT.md` owns vocabulary, `DESIGN.md` owns the UI overview, and feature documents own
  their detailed behaviour. Code and tests show what is implemented, not permission to rewrite
  a contract to fit it. Surface a conflict; preserve the contract unless the requested change
  authorizes changing it. Update the owning document alongside an authorized behaviour change.
- `docs/known-gaps.md` records deliberate omissions; listing one does not request implementing it.
  `CHANGELOG.md` is history. `docs/proposals/` holds shared proposals, and `localDocs/` local
  proposals and superseded notes; neither is a current requirement. Consult a proposal only when
  the task explicitly calls for it, and reconcile it with the current contracts before
  implementation. A proposal that is built moves into its owning documents and leaves
  `docs/proposals/` in the same PR.
- `docs/superpowers/` holds the spec and the plans of work under way, and nothing else: they
  say how a change is to be built, never what the build does. The last PR of that work removes
  them, its behaviour by then written into the owning documents; git history keeps them.
- Keep a rule in one owning document. Link to it from entrypoints and skills rather than
  copying it or creating a competing design system.

## Skills and plugins

These are applicability rules, not a list of tools every contributor must install.
Availability or installation does not authorize a skill's side effects.

| Tool or workflow | Fit for this repository |
|---|---|
| `ui` | Any visible change (tokens, controls, layout, states, keys and words) and, before it is finished, the checks, a code review and the handover for the owner's look. |
| `drive` | Only when the owner explicitly asks to run, drive or picture the app; never as a step of a feature, a fix or a review. It runs onehand in a headless sway session of its own and drives it end to end. Unrelated to a *drive*, the glossary's term. |
| Matt Pocock review, debugging, domain modeling | Use for the requested concern; keep the existing glossary and document ownership. Tracker/triage workflows publish to this repository's GitHub issues: a spec gets `ready-for-agent`. A proposal under `docs/proposals/` keeps its own table of which step has a spec. |
| Matt Pocock `setup-pre-commit`, TypeScript setup | Do not apply npm/Husky/Prettier or TypeScript defaults to this Rust workspace. Use the Makefile and Cargo checks. |
| `ponytail` | Simplify within the requested behaviour. Preserve the module seams, guards, rendering bounds and deliberate exceptions; fewer files is not a reason to bypass them. |
| Commit/push/PR commands | Use only for the Git operations requested. Run relevant checks before invoking a command-only workflow; it is not a validation step. |

## Commands

```bash
cargo run --bin onehand [-- /path]  # the app; the arg seeds the workspace's first project
make dev [ROOT=/path]            # a debug build beside the app in use, data root ~/onehand-dev
make showcase                    # the app on scratch projects + the Mock UI agent, data root ~/onehand-showcase
cargo check                      # fast type-check
cargo test                       # everything; `cargo test <substring>` for one test
cargo test -p onehand-core       # core only (fast, no GUI)
make fmt                         # NOT bare `cargo fmt`
make lint                        # fmt check + clippy (warnings allowed locally)
make clippy CLIPPY_EXTRA="-- -D warnings"  # what CI runs: warnings denied
cargo build --release            # LTO; target/release/onehand

# Headless ACP smoke test; ACP_CMD swaps the adapter
cargo run -p onehand-core --example acp_smoke
ACP_CMD="node crates/core/examples/mock_terminal_agent.js" cargo run -p onehand-core --example acp_smoke go
ACP_CMD="node crates/core/examples/mock_ask_agent.js" cargo run -p onehand-core --example acp_smoke go
```

- **Why the Makefile:** `vendor/` is a workspace member, and bare cargo fmt/clippy would rewrite
  it. Its diff against upstream must stay exactly our patches.
- **The app's chrome without an API key:** add this agent in Settings ▸ Agents or `onehand.toml`.
  One prompt plays a whole transcript over about 12s: every block kind, a parked permission and
  question cards. Every other turn ends on a JSON-RPC error on purpose. `fast` in the prompt
  lands it at once; `slow` plays it four times slower, `slow 8` eight. `work` in the prompt plays a turn at work instead, held for about
  45s: a live thought, a plan with an item in hand, a command left running, then the answer.
  `limit` plays a short turn the agent ends at its output limit, and its *Continue* plays the rest.
  `delete` asks its permission as work that deletes.
  `worker` opens two workers on the window's other projects through onehand's tools, one at work
  and one waiting on a permission, once *Agent controls onehand* is on in the composer's `+` menu.

  ```toml
  [[agents]]
  name = "Mock UI"
  command = "node"
  args = ["crates/core/examples/mock_ui_agent.js"]
  ```
- **Tests:** unit tests live in `#[cfg(test)]` modules, inline or in a file of their own beside
  the module (`foo.rs` + `foo/tests.rs`); there is still no `tests/` directory.
- **CI:** fmt, core tests, tests of every other workspace member (feature crates and vendor included),
  and clippy. Dependency-resolving commands use `--locked`, because `Cargo.lock` is the
  only pin for everything under the UI stack. A `v*` tag cuts a GitHub pre-release tarball.
  Nothing goes to crates.io.

## Repo layout

| Path | Crate | What |
|---|---|---|
| `crates/app` | `onehand` | GPUI front end + binary (`main.rs` is ~25 lines; logic lives in the lib) |
| `crates/core` | `onehand-core` | GUI-free logic: config, workspace tree, ACP client, chat model, remote bridge, connectors, issues, the Editor's files, Claude Code's plugin command line, git status, worktrees, the workflow engine, tasks, the Workbench mode contract's GUI-free half (`workbench`) |
| `crates/ui` | `onehand-ui` | what every crate draws with, and the one crate that depends on gpui-component: onehand's own types for every part (`Action`, `TextBox`, `Menu`, `Icon`, `Palette`, `Dock`, `Markdown`, …), the role builders (`named_row`, `lead_row`, `page_head`, …), the overlays, the shared sizes |
| `crates/workbench` | `onehand-workbench` | how a Workbench mode is mounted in GPUI: `WorkbenchMode`, `Asker`, re-exporting core's `WorkbenchModeSpec`, `ModeId`, `Request` (what the panel tells its modes) and `Ask` (what a mode asks of the panel) |
| `crates/terminal-ui` | `onehand-terminal-ui` | PTY/grid ownership shared by the terminal dock and Neovim |
| `crates/editor`, `files`, `markdown`, `neovim`, `issues`, `claude-plugins` | `onehand-<name>` | the Workbench modes, one crate each (Files lives inside Editor; `claude-plugins` is the Plugins mode, which manages Claude Code's plugins); composed in `crates/app/src/features.rs` |
| `crates/host` | `onehand-host` | the service that runs sessions on a host reached over SSH; built from core alone, never links GPUI |
| `crates/io` | `onehand-io` | the runtimes onehand's I/O runs on, apart from any front end: the agent runtime (`acp`), the attach to a host (`host`), the remote channel (`remote`) and the instance socket (`socket`); never links GPUI |
| `crates/github`, `crates/telegram` | `onehand-github`, `onehand-telegram` | the GitHub `Connector` and the Telegram `RemoteChannel`, implementing core's traits; composed in `crates/app/src/features.rs` |
| `vendor/gpui-terminal` | `gpui-terminal` | vendored terminal grid + our `onehand patch` interaction layer |

## Invariants

- **Core is GUI-free:** `cargo tree -p onehand-core -i gpui-pre` must error with "did not match
  any packages". `gpui-pre` is the package the workspace's `gpui` resolves to; `-i gpui` matches
  nothing and so always passes. Use `-i`, not `| grep gpui`: the checkout path contains `gpui`.
  `onehand-io` and `onehand-host` are held to the same check.
- **Only `crates/ui` reaches the component library.** No other member names `gpui-component`,
  `gpui-base` or `gpui-kit-assets`, and `onehand_ui`'s public items name none of the library's,
  so a library release, or the library's replacement, changes `crates/ui` alone. Held by the
  guards `only_the_ui_crate_reaches_the_component_library` and
  `the_ui_crate_exposes_no_library_item`. A method on an `onehand_ui` type names the role it
  plays, never a library knob (`.small()`, `.variant()`).
- **Core dictates no async runtime.** Blocking functions, thin async wrappers. GPUI runs on smol
  with no tokio reactor; tokio I/O on the UI executor panics. `onehand-io`'s runtimes drive
  their tokio side on runtimes of their own and cross to GPUI over a `futures` channel.
- **Nothing in core is `pub` unless something outside the crate names it.** First-party
  libraries other than the app carry `#![warn(unreachable_pub)]`. Keeping internal items
  private lets `dead_code` reach them; publicly reachable items can hide unused code.
- **In `crates/app` only `assets` and `shell` are `pub`; keep new modules private.**
- **There is no plugin system.** Every crate is compiled into the one binary and composed by
  hand in `crates/app/src/features.rs`; nothing is loaded at run time. "Plugins" in the UI means
  Claude Code's plugins, which the `claude-plugins` crate manages.
- **Rules and what happens next live in core, never in the app.** What is true is the model's
  (`Chat::apply`, `GitStatus::label`); what happens next is a drive's (`SessionDrive`,
  `RunDrive`), and the app's carriers only carry it out. New code changes application state
  only through a drive, with no exceptions, and no drive changes another drive's model; reads
  go to the model. The little a front end still keeps is listed, with its reason, in
  [docs/known-gaps.md](docs/known-gaps.md). The app matches on core's enums,
  never on the labels core shows. The standard is [docs/drives.md](docs/drives.md).
- **`crates/app/src/guards.rs` checks recurring violations rustc cannot catch.** These source
  scans are partial checks, not proof of every rule. Their coverage and review gaps are in
  [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#guard-coverage).
  Match our own event enums exhaustively, without wildcard arms or partial `if let` handling.
  Each guard was added after the same mistake appeared in several places. Remove one only
  after a probe shows a lint covers it, or when the rule it holds is dropped. `clippy.toml`
  and the guards hold where a colour, a size, a button and the pointer are written; each
  other UI rule names what holds it: a test, the owner's look in the running app, or review
  (`DESIGN.md`, *How a rule reads*).

## GPUI model

- State lives in entities (`Entity<T>`), which mutate via `cx.update`/`cx.listener` and publish
  with `cx.notify()`. A new entity holding application state holds it as a drive, and carries
  out what the drive answers. A panel asks its owner for things by emitting an event (`EventEmitter` +
  `cx.subscribe`). For example, the chat emits `ChatPaneEvent::OpenFile` and the shell decides
  where it goes.
- An entity renders where it is mounted, once. Updating an entity that is already being updated
  panics. Defer (`cx.defer` / `Window::defer`) when reaching into a parent or another window's
  shell.
- Async work runs as `cx.spawn` plus `cx.background_executor()`, and results come back through
  `entity.update`. Native dialogs, directory scans and file reads never run inline in a render or
  action handler.
- Data model: `Shared` (the process-wide global: agent menu, recents, keymap, ACP runtime,
  remote bridge, among others) → `Shell` per window →
  `Workspace { roots }` → `ProjectRoot { sessions }` → `Session { spec, uid }`. Sessions connect
  lazily, on first show. The open windows are `crate::windows`'s alone: reach another window's
  shell, a session by uid or a project's windows through it.

## Rules

- **Icons:** every icon is an `onehand_ui::Icon`, an SVG, never a Unicode or emoji glyph, drawn
  with `onehand_ui::glyph`. The enum names the bundled shapes the app draws (from
  `gpui-kit-assets`' default bundle, which the window serves whole), the shapes picked from the
  kit's Lucide catalog and the checked-in marks, all in `crates/ui/src/icon.rs`. A missing shape
  is picked by name in the `icons!` macro's `picked` list; a bundled one not yet named goes in
  its `bundled` list; a brand mark or a `-light` fork goes through
  `assets/icons/manifest.toml` + `scripts/sync-icons.sh`, and never hand-edit a synced SVG.
  - Some library icons are renamed: `close` is Lucide's `x`.
  - An icon that fails to resolve draws nothing rather than failing the build.
  - Some bundled SVGs have a hard-coded stroke (`dash.svg`, `resize-corner.svg`). After bumping
    `gpui-kit-assets`, check for `stroke="black"` and `stroke="#`.
- **Code describes; it never cites.** No comment, doc comment or runtime string names a document
  (AGENTS.md, DESIGN.md, anything under `docs/`, a section or item code). Give
  the reason in the comment's own words. Pointing at code is fine. Documents point at code, never
  the reverse.
- **Every `.md` file is written in English.** Quoted non-English data stays as it is.
- **Never hard-code a colour, radius or size.** The palette and its source are in DESIGN.md's
  *Colour and state*. Read `cx.palette()`; sizes are rems, because zoom
  overrides the rem base per panel. A shared size or a palette value changes only when the
  owner asked for it, and a new local size is said in the PR; the size census among the guards
  fails until its list agrees.
- **Draw with `onehand_ui` before building.** Every part is an `onehand_ui` builder or type, and
  a row is one of its row builders (`named_row`, `lead_row`, `fold_row`, `pick_row`,
  `tree_row`); a builder that lacks a role gets the
  method in `crates/ui`, never the library reached around it. Inside `crates/ui`, reuse the
  library before building.
- **Keep rendering bounded**: a named cap per list, and say on screen when it bites.
- **Split a file before it passes about 800 lines of code** (tests not counted). Cut along a
  seam that stands alone: a strip, a dialog, a page section, a parser. It becomes a sibling
  module (`foo.rs` + `foo/bar.rs`, or a file beside it in the same directory). Tests move to
  `foo/tests.rs` first. When a change would push a file past the line, split it in the same PR.
  Never split mid-thought just to hit a number.
- **The agent does not run the app; the owner looks.** The agent never opens the owner's app or
  desktop, and starts no GUI, headless session, screenshot or picture review of its own to
  check a change. It runs the build, lints and tests, and hands the owner what to open and
  look at; the `ui` skill says how. `/drive` ([.claude/skills/drive/](.claude/skills/drive/))
  runs only when the owner explicitly asks for it.

## Load-bearing specifics

- **Key contexts:**
  - Window commands are bound `Shell && !Dialog`.
  - `Ctrl+S` is bound `Shell && !Terminal && !Dialog && !Settings`, so a PTY keeps it and the
    Settings page, which hides the editor, does not reach through to it.
  - Anything mounting a live grid, the Neovim mode included, must take the `Terminal` context,
    or the editor's save fires over `:w`.
  - The terminal toggle is plain `` Ctrl+` ``, because shift+backtick cannot be typed.
  - Commands live in `crates/app/src/keymap.rs`, and overrides persist under `[keymap]`.
- **Overlay layers:** `onehand_ui::init` registers the sheet, dialog and toast layers on the
  window root, and a root copies the layers registered when it is built: `init`, and the key
  release every window hears (`onehand_ui::hear_key_up`), run before the first window, which is
  built through `onehand_ui::window_root`. The layers sit beside the shell, not in it.
- **Transcripts:** `items.jsonl` is append-only and written at every turn end. A rename writes
  metadata only (`Chat::flush_meta`).
- **Telegram token:** never in `onehand.toml`, which settings write into and people paste into reports. It comes from
  `$ONEHAND_TELEGRAM_TOKEN` (renamed by `token_env`) or `<config_dir>/onehand/telegram.token`, the one file
  Settings writes it to, owner-only (0600), and never shows it back. A chat not on `allowed_chats` gets no reply at all.

## Gotchas (one line each; full reasons in docs/rules-and-gotchas.md)

- **Key bindings beat `on_key_down`**, matched against the focus context stack first. A binding
  can silently steal a key a PTY needs. `!Ctx` means "nowhere in the stack".
- **`with_rem_size` goes in all three element phases** (layout, prepaint, paint).
- **Font families fail silently.** The app ships Be Vietnam Pro and JetBrains Mono (`crate::fonts`); any
  other family is picked from `all_font_names()` (`use_installed_mono` (`shell/boot.rs`),
  `config::resolve_monospace`). Never assume a name resolves.
- **`mx_auto` does nothing in a `gpui::list` row**, which is its own layout root. Centre with
  `h_flex().justify_center()` around a `max_w` child.
- **A scrolling box is never a flex column**: its clipping rows shrink to nothing under a
  visible bar. Scroll a plain box; put the `v_flex` inside it.
- **Text selection spans the window.** Wrap a region holding selectable text in
  `text_drag::region`, or a drag crosses into it from its neighbours.
- **Dock panels track their own focus.** The dock's tab group tracks its panel's handle, and
  every panel's `render` calls `track_focus` too, so `contains_focused` holds wherever the panel
  is drawn. A new panel does the same, or panel keys can hit the wrong panel.
- **Closing a panel that holds focus kills the whole keymap.** Call `ChatPane::reclaim_focus`
  *before* the panel leaves the frame.
- **Zoom factors snap to the step**, or float drift leaves `Ctrl+0` the only way back to 100%.
- **`gpui` is the `gpui-pre` version gpui-component pins**, exactly. Both, with `gpui_platform`,
  `gpui-base` and `gpui-kit-assets`, are pinned once in `[workspace.dependencies]` and move
  together; any other gpui is a second one in the graph ("expected gpui::App, found App").
- **A Vietnamese IME can swallow a typed `/`.** Keep the composer's `+` menu entries that
  insert `@` and `/` from code (`Composer::insert_trigger`).
- **Terminal pitfalls:** before changing `vendor/gpui-terminal/**`, `crates/terminal-ui/**`,
  `crates/app/src/terminal.rs` or `crates/neovim/**`, read
  [.claude/rules/terminal.md](.claude/rules/terminal.md). This is required even when the host
  does not load path-scoped rules automatically.

## House style

This repo follows jarviisha/house-style (https://github.com/jarviisha/house-style),
adopted on 2026-10-24 in #226. Claude: use the house-style skill.

- Squash merge only. PR title = commit title: `type(scope): summary`.
- PR body is plain text: short paragraphs and `-` bullets, no `##` headings,
  no emoji, no "Generated with" line. It becomes the squash commit body.
- Branches: `type/short-slug`.
- Workflows: ci.yml, release.yml, deploy.yml.
- Releases: tag vX.Y.Z, release title = tag, body = CHANGELOG section.
- Everything in English.

History before 2026-10-24 does not follow these rules. Do not copy the style
of older commits, PR bodies, branches or releases, and do not rewrite or
rename them.
