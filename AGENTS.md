# AGENTS.md

`onehand` is a Rust desktop GUI (**GPUI** + gpui-component) that hosts AI coding agents: a left
**rail**, a central **agent pane** (a native chat), a right **Workbench** dock (editor, file tree,
Markdown, Neovim, Issues, Plugins) and a bottom **terminal** dock. A *workspace* groups
*projects*; each project runs *sessions*, and every session is an ACP agent
([Agent Client Protocol](https://agentclientprotocol.com)).

## Where the rest lives

Read the relevant one **before** changing the area it covers. These routes are not optional.

- [CONTEXT.md](CONTEXT.md): the glossary; use its terms, never the words it says to avoid.
- [DESIGN.md](DESIGN.md): the **binding** UI overview (principles, layout of every region,
  transcript, visual system). It is the contract; implementation may lag it.
- [docs/screens.md](docs/screens.md): what each region holds, in what order, and where it leads;
  binding as DESIGN.md is.
- [docs/ui-patterns.md](docs/ui-patterns.md): the patterns every screen repeats and how they behave.
- **Every UI change** follows the `ui` skill ([.claude/skills/ui/](.claude/skills/ui/) when your
  host does not load skills): checks, a code review (a small change takes none), a handover for
  the owner's look. Contract-only work takes the skill's contract path.
- [docs/drives.md](docs/drives.md): where behaviour lives; **every change that adds or moves
  behaviour** follows it.
- [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md): the reasons behind the rules and
  gotchas below, and what the guards do not cover.
- [docs/known-gaps.md](docs/known-gaps.md): what this build does not do, by choice or not yet.
- Features spanning core and app, as built: [workflows](docs/workflows.md), [tasks](docs/tasks.md),
  [agents](docs/agents.md), [control](docs/control.md) (the instance socket and onehand's tools),
  [schedules](docs/schedules.md), [board](docs/board.md), [hosts](docs/hosts.md).

**From an area to its rules and code.** Start at the section; its `Code:` line names the modules,
and each module's header says how it is built.

| Area | Section | Code to start from |
|---|---|---|
| Title bar, command palette | [screens.md#title-bar](docs/screens.md#title-bar) | `crates/app/src/shell/frame.rs` |
| Rail | [screens.md#rail](docs/screens.md#rail) | `crates/app/src/rail.rs` |
| Agent pane header | [screens.md#agent-pane-header](docs/screens.md#agent-pane-header) | `crates/app/src/chat/pane/` |
| A prompt's controls, a fork | [screens.md#a-prompts-controls](docs/screens.md#a-prompts-controls) | `crates/app/src/chat/transcript/user.rs`, `crates/app/src/shell/fork.rs` |
| Transcript | [DESIGN.md#transcript](DESIGN.md#transcript) | `crates/app/src/chat/transcript.rs`, `crates/core/src/chat/model.rs` |
| Composer, pinned cards | [screens.md#composer](docs/screens.md#composer) | `crates/app/src/chat/composer.rs`, `crates/core/src/chat/drive.rs` |
| Workbench modes, terminal dock | [screens.md#docks](docs/screens.md#docks), [terminal rule](.claude/rules/terminal.md) | `crates/app/src/workbench/`, `crates/app/src/terminal.rs` |
| Pages without a session | [screens.md#pages-without-a-session](docs/screens.md#pages-without-a-session) | `crates/app/src/workspace_page.rs`, `crates/app/src/chat/pane/project_page.rs` |
| A setting, new or changed | [screens.md#settings](docs/screens.md#settings) | `crates/app/src/settings.rs`, `crates/core/src/config.rs` |
| Keys | [ui-patterns.md#keys-and-focus](docs/ui-patterns.md#keys-and-focus) | `crates/app/src/keymap.rs` |
| Colour, type, sizes | [DESIGN.md#type-space-and-shape](DESIGN.md#type-space-and-shape), [#colour-and-state](DESIGN.md#colour-and-state) | `crates/ui/src/tokens.rs`, `crates/ui/src/palette/setup.rs` |
| Tasks; Retry and Resume | [tasks.md](docs/tasks.md#what-a-person-gets); [#retry-and-resume](docs/tasks.md#retry-and-resume) | `crates/app/src/shell/retry.rs`, `crates/core/src/task.rs` |
| A run, the workflow engine | [workflows.md#the-engine](docs/workflows.md#the-engine) | `crates/core/src/workflow/run.rs`, `crates/core/src/task/drive.rs` |
| Board | [board.md](docs/board.md) | `crates/core/src/board/drive.rs` |
| Schedules | [schedules.md](docs/schedules.md) | `crates/core/src/schedule.rs` |
| Hosts, routed builds | [hosts.md](docs/hosts.md) | `crates/core/src/host/`, `crates/host/src/` |
| onehand's tools, the socket | [control.md#the-tools](docs/control.md#the-tools) | `crates/core/src/control/catalogue.rs` |
| Agents' config | [agents.md#the-config](docs/agents.md#the-config) | `crates/core/src/config/agent.rs` |
| Issues: the tab, the page | [screens.md#docks](docs/screens.md#docks), [#pages-without-a-session](docs/screens.md#pages-without-a-session) | `crates/issues/src/`, `crates/app/src/shell/issues_page.rs`, `crates/core/src/issues/` |
| Remote bridge, Telegram | its settings: [screens.md#settings](docs/screens.md#settings) (Connections); its behaviour has no document yet | `crates/core/src/remote/`, `crates/telegram/src/` |

Everything else keeps its reasons in comments beside its code, starting from each module's
header; `crates/app/src/lib.rs` and `crates/core/src/lib.rs` list the modules.

## Authority and scope

- The user's task decides the change; repository contracts constrain how.
- `CONTEXT.md` owns vocabulary, `DESIGN.md` the UI overview, feature documents their behaviour.
  Code shows what is built, not permission to rewrite a contract to fit it: surface a conflict,
  keep the contract unless the task authorizes changing it, and update the owning document with
  an authorized behaviour change.
- A known gap is not a request to build it. `CHANGELOG.md` is history. `docs/proposals/` (shared)
  and `localDocs/` (local) are not requirements: consult one only when the task calls for it, and
  a proposal that is built moves into its owning documents and leaves `docs/proposals/` in the
  same PR.
- `docs/superpowers/` holds only the spec and plans of work under way; its last PR removes them.
- Keep a rule in one owning document and link to it.

## Skills and plugins

Availability does not authorize a skill's side effects.

| Tool or workflow | Fit for this repository |
|---|---|
| `ui` | Any visible change, and its checks, review and handover before it is finished. |
| `drive` | Only when the owner explicitly asks to run, drive or picture the app; never as a step of other work. Unrelated to the glossary's *drive*. |
| Matt Pocock review, debugging, domain modeling | For the requested concern, keeping the glossary and document ownership. Tracker workflows publish to this repo's GitHub issues; a spec gets `ready-for-agent`. |
| Matt Pocock `setup-pre-commit`, TypeScript setup | Never: no npm/Husky/Prettier/TypeScript here. Use the Makefile and Cargo. |
| `ponytail` | Simplify within the requested behaviour; keep module seams, guards, rendering bounds and deliberate exceptions. |
| Commit/push/PR commands | Only for the Git operations requested, after the relevant checks. |

## Commands

```bash
cargo run --bin onehand [-- /path]  # the app; the arg seeds the workspace's first project
make dev [ROOT=/path]            # a debug build beside the app in use, data root ~/onehand-dev
make showcase                    # the app on scratch projects + the Mock UI agent, data root ~/onehand-showcase
make storybook                   # onehand_ui's parts side by side and under strain, in a window of their own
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

- **Why the Makefile:** `vendor/` is a workspace member and bare cargo fmt/clippy would rewrite
  it; its diff against upstream must stay exactly our patches.
- **The app's chrome without an API key:** add the Mock UI agent in Settings ▸ Agents or
  `onehand.toml`. A prompt plays a whole transcript (every block kind, a parked permission and
  question cards) over about 12s; every other turn ends on a deliberate JSON-RPC error. Words in
  the prompt change the play: `fast`, `slow [N]`, `work` (a turn at work for about 45s), `limit`
  (ends at its output limit; *Continue* plays the rest), `delete` (a deleting permission),
  `worker` (opens two workers once *Agent controls onehand* is on in the composer's `+` menu).

  ```toml
  [[agents]]
  name = "Mock UI"
  command = "node"
  args = ["crates/core/examples/mock_ui_agent.js"]
  ```
- **Tests** live in `#[cfg(test)]` modules, inline or in `foo/tests.rs` beside `foo.rs`; there is
  no `tests/` directory.
- **CI:** fmt, core tests, tests of every other member (vendor included) and clippy, all
  `--locked`: `Cargo.lock` is the only pin under the UI stack. A `v*` tag cuts a GitHub
  pre-release tarball. Nothing goes to crates.io.

## Repo layout

| Path | Crate | What |
|---|---|---|
| `crates/app` | `onehand` | GPUI front end + binary (`main.rs` is ~25 lines; logic lives in the lib) |
| `crates/core` | `onehand-core` | GUI-free logic: config, workspace tree, ACP client, chat model, remote bridge, connectors, issues, the Editor's files, Claude Code's plugin command line, git status, worktrees, the workflow engine, tasks, the Workbench mode contract's GUI-free half (`workbench`) |
| `crates/ui` | `onehand-ui` | what every crate draws with, and the one crate that depends on gpui-component: onehand's own types for every part (`Action`, `TextBox`, `Menu`, `Icon`, `Palette`, `Dock`, `Markdown`, …), the role builders (`named_row`, `lead_row`, `page_head`, …), the overlays, the shared sizes |
| `crates/workbench` | `onehand-workbench` | how a Workbench mode is mounted in GPUI: `WorkbenchMode`, `Asker`, re-exporting core's `WorkbenchModeSpec`, `ModeId`, `Request` (what the panel tells its modes) and `Ask` (what a mode asks of the panel) |
| `crates/storybook` | `onehand-storybook` | the owner's window onto `onehand_ui`: rows, heads and strips, controls, boxes, dialogs and toasts, lines and marks, splits side by side, layouts put together as screens (a list beside its detail, a page's top over its content, a form) at a roomy and a narrow width, and one part at a time as a strain matrix (long names, narrow, 150%) narrowed by a bar to one width, zoom or case; plain samples, no app, model or drive; opened by `make storybook` |
| `crates/terminal-ui` | `onehand-terminal-ui` | PTY/grid ownership shared by the terminal dock and Neovim |
| `crates/editor`, `files`, `markdown`, `neovim`, `issues`, `claude-plugins` | `onehand-<name>` | the Workbench modes, one crate each (Files lives inside Editor; `claude-plugins` is the Plugins mode, which manages Claude Code's plugins); composed in `crates/app/src/features.rs` |
| `crates/host` | `onehand-host` | the service that runs sessions on a host reached over SSH; built from core alone, never links GPUI |
| `crates/io` | `onehand-io` | the runtimes onehand's I/O runs on, apart from any front end: the agent runtime (`acp`), the attach to a host (`host`), the remote channel (`remote`) and the instance socket (`socket`); never links GPUI |
| `crates/github`, `crates/telegram` | `onehand-github`, `onehand-telegram` | the GitHub `Connector` and the Telegram `RemoteChannel`, implementing core's traits; composed in `crates/app/src/features.rs` |
| `vendor/gpui-terminal` | `gpui-terminal` | vendored terminal grid + our `onehand patch` interaction layer |

## Invariants

- **Core is GUI-free:** `cargo tree -p onehand-core -i gpui-pre` must error with "did not match
  any packages". `gpui-pre` is what the workspace's `gpui` resolves to; `-i gpui` matches nothing
  and always passes. Use `-i`, not `| grep gpui`: the checkout path contains `gpui`.
  `onehand-io` and `onehand-host` are held to the same check.
- **Only `crates/ui` reaches the component library.** No other member names `gpui-component`,
  `gpui-base` or `gpui-kit-assets`, and `onehand_ui`'s public items name none of the library's,
  so a library release or replacement changes `crates/ui` alone. Held by the guards
  `only_the_ui_crate_reaches_the_component_library` and `the_ui_crate_exposes_no_library_item`.
  A method on an `onehand_ui` type names the role it plays, never a library knob (`.small()`,
  `.variant()`).
- **Core dictates no async runtime.** Blocking functions, thin async wrappers. GPUI runs on smol
  with no tokio reactor; tokio I/O on the UI executor panics. `onehand-io`'s runtimes drive their
  tokio side on runtimes of their own and cross to GPUI over a `futures` channel.
- **Nothing in core is `pub` unless something outside the crate names it.** First-party libraries
  other than the app carry `#![warn(unreachable_pub)]`, so `dead_code` can reach private items.
- **In `crates/app` only `assets` and `shell` are `pub`; keep new modules private.**
- **There is no plugin system.** Every crate is compiled into the one binary and composed by hand
  in `crates/app/src/features.rs`. "Plugins" in the UI means Claude Code's plugins.
- **Rules and what happens next live in core, never in the app.** What is true is the model's
  (`Chat::apply`, `GitStatus::label`); what happens next is a drive's (`SessionDrive`,
  `RunDrive`), and the app's carriers only carry it out. New code changes application state only
  through a drive, with no exceptions; no drive changes another drive's model; reads go to the
  model. What a front end still keeps is listed in [docs/known-gaps.md](docs/known-gaps.md). The
  app matches on core's enums, never on the labels core shows. The standard is
  [docs/drives.md](docs/drives.md).
- **`crates/app/src/guards.rs` checks recurring violations rustc cannot catch.** They are partial
  source scans; their gaps are in
  [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#guard-coverage). Match our own event enums
  exhaustively, without wildcard arms or partial `if let`. Remove a guard only after a probe shows
  a lint covers it, or when its rule is dropped. `clippy.toml` and the guards hold where a colour,
  a size, a button and the pointer are written; every other UI rule names what holds it: a test,
  the owner's look, or review.

## GPUI model

- State lives in entities (`Entity<T>`), mutated via `cx.update`/`cx.listener` and published with
  `cx.notify()`. A new entity holding application state holds it as a drive and carries out what
  the drive answers. A panel asks its owner by emitting an event (`EventEmitter` +
  `cx.subscribe`): the chat emits `ChatPaneEvent::OpenFile` and the shell decides where it goes.
- An entity renders where it is mounted, once. Updating an entity already being updated panics;
  defer (`cx.defer` / `Window::defer`) when reaching into a parent or another window's shell.
- Async work is `cx.spawn` plus `cx.background_executor()`, results back through
  `entity.update`. Native dialogs, directory scans and file reads never run inline in a render or
  action handler.
- Data model: `Shared` (the process-wide global: agent menu, recents, keymap, ACP runtime, remote
  bridge, …) → `Shell` per window → `Workspace { roots }` → `ProjectRoot { sessions }` →
  `Session { spec, uid }`. Sessions connect lazily, on first show. The open windows are
  `crate::windows`'s alone: reach another window's shell, a session by uid or a project's windows
  through it.

## Rules

- **Icons:** every icon is an `onehand_ui::Icon` (an SVG, never a Unicode or emoji glyph), drawn
  with `onehand_ui::glyph`. How to add one, and what to check after bumping `gpui-kit-assets`, is
  in `crates/ui/src/icon.rs`'s header; never hand-edit a synced SVG.
- **Code describes; it never cites.** No comment, doc comment or runtime string names a document
  (AGENTS.md, DESIGN.md, anything under `docs/`, a section or item code). Give the reason in the
  comment's own words. Pointing at code is fine. Documents point at code, never the reverse.
- **Every `.md` file is written in English.** Quoted non-English data stays as it is.
- **Never hard-code a colour, radius or size.** Read `cx.palette()` (DESIGN.md's *Colour and
  state*); sizes are rems, because zoom overrides the rem base per panel. A shared size or palette
  value changes only when the owner asked; a new local size is said in the PR, and the size census
  among the guards fails until its list agrees.
- **Draw with `onehand_ui` before building.** Every part is an `onehand_ui` builder or type, and a
  row is one of its row builders (`named_row`, `lead_row`, `fold_row`, `pick_row`, `tree_row`). A
  builder lacking a role gets the method in `crates/ui`, never the library reached around it.
  Inside `crates/ui`, reuse the library before building.
- **Keep rendering bounded**: a named cap per list, and say on screen when it bites.
- **Split a file before it passes about 800 lines of code** (tests not counted), along a seam that
  stands alone (a strip, a dialog, a page section, a parser), into a sibling module (`foo.rs` +
  `foo/bar.rs`). Tests move to `foo/tests.rs` first. Split in the PR that would cross the line;
  never mid-thought.
- **The agent does not run the app; the owner looks.** The agent never opens the owner's app or
  desktop, and starts no GUI, headless session, screenshot or picture review of its own; the
  storybook is a GUI like the app, so this holds for it too: only its tests run. It runs
  the build, lints and tests, and hands the owner what to open and look at, as the `ui` skill says.
  `/drive` runs only when the owner explicitly asks.

## Load-bearing specifics

- **Key contexts:**
  - Window commands are bound `Shell && !Dialog`.
  - `Ctrl+S` is bound `Shell && !Terminal && !Dialog && !Settings`, so a PTY keeps it and the
    Settings page, which hides the editor, does not reach through to it.
  - Anything mounting a live grid, Neovim included, must take the `Terminal` context, or the
    editor's save fires over `:w`.
  - The terminal toggle is plain `` Ctrl+` ``, because shift+backtick cannot be typed.
  - Commands live in `crates/app/src/keymap.rs`; overrides persist under `[keymap]`.
- **Overlay layers:** `onehand_ui::init` registers the sheet, dialog and toast layers on the
  window root, and a root copies the layers registered when it is built: `init` and the key
  release every window hears (`onehand_ui::hear_key_up`) run before the first window, which is
  built through `onehand_ui::window_root`. The layers sit beside the shell, not in it.
- **Transcripts:** `items.jsonl` is append-only and written at every turn end. A rename writes
  metadata only (`Chat::flush_meta`).
- **Telegram token:** never in `onehand.toml`, as no credential is
  ([where a setting goes](docs/screens.md#a-new-setting)). It comes from `$ONEHAND_TELEGRAM_TOKEN`
  (renamed by `token_env`) or `<config_dir>/onehand/telegram.token`, the one file Settings writes
  it to, owner-only (0600), and never shows it back. A chat not on `allowed_chats` gets no reply at all.

## Gotchas

One line each; reasons, and the gotchas of single areas (the terminal, the composer, list rows,
fields), are in [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#gotchas).

- **Key bindings beat `on_key_down`**, matched against the focus context stack first. A binding
  can silently steal a key a PTY needs. `!Ctx` means "nowhere in the stack".
- **`with_rem_size` goes in all three element phases** (layout, prepaint, paint).
- **Font families fail silently.** The app ships Be Vietnam Pro and JetBrains Mono
  (`onehand_ui::fonts`); pick any other family from `all_font_names()`. Never assume a name resolves.
- **A scrolling box is never a flex column**: its clipping rows shrink to nothing under a visible
  bar. Scroll a plain box; put the `v_flex` inside it.
- **Text selection spans the window**: wrap a region of selectable text in `text_drag::region`.
- **Dock panels track their own focus**: a panel's `render` calls `track_focus`.
- **Closing a panel that holds focus kills the whole keymap.** Call `ChatPane::reclaim_focus`
  *before* the panel leaves the frame.
- **`gpui` is exactly the `gpui-pre` gpui-component pins**, moved together in
  `[workspace.dependencies]`; any other is a second gpui ("expected gpui::App, found App").
- **Terminal pitfalls:** before changing `vendor/gpui-terminal/**`, `crates/terminal-ui/**`,
  `crates/app/src/terminal.rs` or `crates/neovim/**`, read
  [.claude/rules/terminal.md](.claude/rules/terminal.md), even when the host does not load
  path-scoped rules.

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
