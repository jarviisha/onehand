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
make dev | make showcase | make storybook  # see `make help`; the agent never runs them (below)
cargo test -p onehand-core          # core only (fast, no GUI); `cargo test <substring>` for one
cargo test -p onehand --lib guards  # the source guards: the rules below that a check holds
make fmt                            # never bare `cargo fmt`: vendor/ must stay upstream + our patches
make clippy CLIPPY_EXTRA="-- -D warnings"  # what CI runs
```

- **The app's chrome without an API key:** the Mock UI agent (`crates/core/examples/mock_ui_agent.js`;
  its header lists the words that change its play), added in Settings ▸ Agents or `onehand.toml`:
  `[[agents]] name = "Mock UI", command = "node", args = ["crates/core/examples/mock_ui_agent.js"]`.
- **CI** is `.github/workflows/ci.yml`, all `--locked`. Nothing goes to crates.io.

## Repo layout

Each member's `src/lib.rs` header says what it holds; `Cargo.toml` lists them. Two seams to know:
`crates/core` is GUI-free logic (models, drives, the workflow engine); `crates/ui` (`onehand_ui`)
is what every crate draws with and the only door to gpui-component. Workbench modes are one crate
each, composed by hand in `crates/app/src/features.rs`; there is no plugin system ("Plugins" in the
UI means Claude Code's plugins).

## Invariants

These are held by CI's `cargo tree` steps, the guards and `clippy.toml`; a failing check names the
rule. What the checks cannot hold:

- **Core dictates no async runtime.** Blocking functions, thin async wrappers. GPUI runs on smol
  with no tokio reactor; tokio I/O on the UI executor panics. `onehand-io`'s runtimes drive tokio
  on runtimes of their own and cross to GPUI over a `futures` channel.
- **Rules and what happens next live in core, never in the app.** What is true is the model's
  (`Chat::apply`); what happens next is a drive's (`SessionDrive`, `RunDrive`), and the app only
  carries it out. New code changes application state only through a drive; no drive changes
  another drive's model; the app matches on core's enums, never on the labels core shows. The
  standard is [docs/drives.md](docs/drives.md); what a front end still keeps is in
  [docs/known-gaps.md](docs/known-gaps.md).
- **A method on an `onehand_ui` type names the role it plays**, never a library knob (`.small()`).
  A builder lacking a role gets the method in `crates/ui`, never the library reached around it.
- **Remove a guard only** after a probe shows a lint covers it, or when its rule is dropped. Their
  blind spots are in [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#guard-coverage).

## GPUI model

- State lives in entities (`Entity<T>`), mutated via `cx.update`/`cx.listener` and published with
  `cx.notify()`. A panel asks its owner by emitting an event (`EventEmitter` + `cx.subscribe`).
- Updating an entity already being updated panics; defer (`cx.defer` / `Window::defer`) when
  reaching into a parent or another window's shell.
- Async work is `cx.spawn` plus `cx.background_executor()`. Native dialogs, directory scans and file
  reads never run inline in a render or action handler.
- Sessions connect lazily, on first show. The open windows are `crate::windows`'s alone: reach
  another window's shell, a session by uid or a project's windows through it.

## Rules

- **Draw with `onehand_ui` before building**; reuse its builders (`crates/ui/src/lib.rs`).
- **Sizes are rems, colours come from `cx.palette()`.** A shared size or palette value changes
  only when the owner asked; a new local size is said in the PR.
- **Keep rendering bounded**: a named cap per list, and say on screen when it bites.
- **Code describes; it never cites** a document. Documents point at code, never the reverse.
- **Update the owning document** with a behaviour change, and take a closed gap off
  `docs/known-gaps.md`.
- **The agent does not run the app; the owner looks.** No GUI, headless session, screenshot or
  storybook window of the agent's own; it runs builds, lints and tests and hands the owner what to
  look at, as the `ui` skill says. `/drive` runs only when the owner explicitly asks.

## Gotchas

Reasons, and the gotchas of single areas, are in
[docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#gotchas).

- **Key bindings beat `on_key_down`**: a binding can silently steal a key a PTY needs. Anything
  mounting a live grid takes the `Terminal` context, or the editor's save fires over `:w`.
- **`with_rem_size` goes in all three element phases** (layout, prepaint, paint).
- **Font families fail silently**; pick from `all_font_names()`.
- **Text selection spans the window**: wrap a region of selectable text in `text_drag::region`.
- **Dock panels track their own focus**: a panel's `render` calls `track_focus`.
- **Closing a panel that holds focus kills the whole keymap.** Call `ChatPane::reclaim_focus`
  *before* the panel leaves the frame.
- **Overlay layers** are copied into a window root when it is built: `onehand_ui::init` runs before
  the first window, which is built through `onehand_ui::window_root`.
- **"expected gpui::App, found App"** means a second gpui: `gpui` moves only with the `gpui-pre`
  gpui-component pins, in `[workspace.dependencies]`.
- **Terminal pitfalls:** before changing `vendor/gpui-terminal/**`, `crates/terminal-ui/**`,
  `crates/app/src/terminal.rs` or `crates/neovim/**`, read
  [.claude/rules/terminal.md](.claude/rules/terminal.md).
- **Telegram token** is never in `onehand.toml`: `$ONEHAND_TELEGRAM_TOKEN` or
  `<config_dir>/onehand/telegram.token` (0600), never shown back.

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
