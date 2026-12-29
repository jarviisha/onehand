# AGENTS.md

`onehand` is a Rust desktop GUI (**GPUI**) that hosts AI coding agents: a left
**rail**, a central **agent pane** (a native chat), a right **Workbench** dock (editor, file tree, changes,
Markdown, Neovim, Issues, Plugins) and a bottom **terminal** dock. A *workspace* groups
*projects*; each project runs *sessions*, and every session is an ACP agent
([Agent Client Protocol](https://agentclientprotocol.com)).

## Read by task

Nothing here is read in full by default: open what the change touches.

| Changing | Read first |
|---|---|
| Anything visible: a region, page, row, control, colour, size, key, word on screen | the `ui` skill ([.claude/skills/ui/](.claude/skills/ui/SKILL.md)); it names the rules to read in [DESIGN.md](DESIGN.md) and [docs/ui-patterns.md](docs/ui-patterns.md) |
| What a region holds, its order, where it leads | [docs/screens.md](docs/screens.md), or the feature's own document |
| Behaviour: a new state, command or effect, anything a drive decides | [docs/drives.md](docs/drives.md) |
| A feature as built | its document in `docs/`: [workflows](docs/workflows.md), [tasks](docs/tasks.md), [agents](docs/agents.md), [control](docs/control.md), [schedules](docs/schedules.md), [board](docs/board.md), [hosts](docs/hosts.md); its `Code:` line names the modules |
| A word in a name, a doc or on screen | [GLOSSARY.md](GLOSSARY.md), never its _Avoid_ words |
| The terminal grid, Neovim, `vendor/gpui-terminal` | [.claude/rules/terminal.md](.claude/rules/terminal.md) |
| A rule's reason, or what a guard does not catch | [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md) |
| Whether something is missing on purpose | [docs/known-gaps.md](docs/known-gaps.md) |

Each module's header says how it is built; `crates/app/src/lib.rs` and `crates/core/src/lib.rs`
list the modules.

## Authority and scope

- The user's task decides the change; the documents constrain how. `GLOSSARY.md` owns words,
  `DESIGN.md` the UI, a feature document its behaviour. Code shows what is built, not permission
  to rewrite a contract to fit it: surface a conflict, and update the owning document with an
  authorized behaviour change. A known gap is not a request to build it.
- `CHANGELOG.md` is history; `docs/proposals/` and `localDocs/` are not requirements, and a built
  proposal moves into its owning documents in the same PR. Keep a rule in one document and link
  to it.
- Hold a rule with a test, lint or type before writing it down; never restate code. The
  documents are a closed set with a size each (`DOCUMENT_BUDGETS` in `guards/docs.rs`): a new
  document, skill or rule, or a bigger budget, needs the owner's ask. Plans, specs
  and mock-ups go in `localDocs/`, whatever a skill says.
- A skill's availability does not authorize its side effects. `drive` runs only when the owner
  explicitly asks. No npm, Husky, Prettier or TypeScript setup here: the Makefile and Cargo.

## Delivery

One feature is one usable outcome: one branch, one writer, one pull request, one squash merge. Split
only for a release, rollback, compatibility, dependency or integration reason in the approved plan,
never for size or context alone. A change of one checkpoint needs no plan.

- **Plan**, in the main checkout's `localDocs/`: boundary and wider effects, acceptance criteria,
  invariants, checkpoints, dependencies, their checks, feature checks, final review, delivery.
  Approved, it allows commits, pushes and the pull request, not the merge.
- **Checkpoint**: narrow checks, commit, push, go on without CI. Its body: done, checked, left, risks;
  the first adds the approved scope. Saved data, async lifetimes and crate boundaries also need
  their users' tests and an independent review. Visible work takes `ui-try`'s checks and a handover,
  and stops only where the plan says; a trial the owner asked for follows `ui-try` and `ui-ship`.
- **Resume** from plan, log and diffs; without the approved scope, change nothing and ask.
- **Deliver**: merge origin/main in, run the guards and CI's checks for each crate reached, review
  the whole diff, finish as `ui` says. A pass stands until what it covers changes. A failed push
  stops no local work, only a handoff or the pull request.
- **Merge** the head the owner approved, never past a rule, with `--match-head-commit`. An edit needs
  approval again, a clean merge of main does not. Turn auto-merge off before a push.

## Commands

```bash
cargo run --bin onehand [-- /path]  # the app; the arg is its first project
make dev | make showcase | make storybook  # see `make help`; the agent never runs them
make test PKG=onehand-core T=workflow  # one crate, one name; PKG also for check
cargo test -p onehand --lib guards  # the source guards
make fmt                            # never bare `cargo fmt`: vendor/ must stay upstream + our patches
make clippy CLIPPY_EXTRA="-- -D warnings"  # what CI runs
```

- **The app's chrome without an API key:** the header of
  `crates/core/examples/mock_ui_agent.js` says how to add the Mock UI agent and steer it.
- **CI** is `.github/workflows/ci.yml`, all `--locked`. Nothing goes to crates.io.

## Repo layout

Each member's `src/lib.rs` header says what it holds; `Cargo.toml` lists them. Two seams to know:
`crates/core` is GUI-free logic (models, drives, the workflow engine); `crates/ui` (`onehand_ui`)
is what every crate draws with, on GPUI alone. Workbench modes are one crate
each, composed by hand in `crates/app/src/features.rs`; there is no plugin system ("Plugins" in the
UI means Claude Code's plugins).

## Invariants

Held whole by a check: core, io and host link no GUI (CI's `cargo tree` steps); no crate, dev or
vendored, pulls the gpui-kit toolkit back (lock guard); the app exposes only `assets` and `shell`; every
library warns on `unreachable_pub`; no file passes 1200 code lines (split around 1000).

Held in part. The guards are source scans that see only the spelling they look for, so the rule
still binds where they do not look: colours and sizes (`clippy.toml`, `guards/visual.rs`), our
events matched whole (a `matches!` on an event enum only: no `_` arm or partial `if let` either),
words on screen, and a drive reading no clock or disk (files named `drive.rs` only). Each guard's
blind spots are in [docs/rules-and-gotchas.md](docs/rules-and-gotchas.md#guard-coverage); remove a
guard only after a probe shows a lint covers it, or when its rule is dropped.

Held by no check, so by the author and review:

- **Core dictates no async runtime.** Blocking functions, thin async wrappers. GPUI runs on smol
  with no tokio reactor; tokio I/O on the UI executor panics. `onehand-io`'s runtimes drive tokio
  on runtimes of their own and cross to GPUI over a `futures` channel.
- **Rules and what happens next live in core, never in the app.** What is true is the model's
  (`Chat::apply`); what happens next is a drive's (`SessionDrive`, `RunDrive`), and the app only
  carries it out. New code changes application state only through a drive; no drive changes
  another drive's model; the app matches on core's enums, never on the labels core shows. The
  standard is [docs/drives.md](docs/drives.md); what a front end still keeps is in
  [docs/known-gaps.md](docs/known-gaps.md).
- **A method on an `onehand_ui` type names the role it plays**, never a size knob (`.small()`).
  A builder lacking a role gets the method in `crates/ui`, never a raw style reached around it.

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
- **Take a closed gap off** `docs/known-gaps.md`.
- **The agent does not run the app; the owner looks.** No GUI, headless session, screenshot or
  storybook window; it runs builds, lints and tests and says what to look at (`ui` skill).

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
- **`onehand_ui::init` runs before the first window**: it binds the keys and installs the palette
  every window's layers use; a window is built through `onehand_ui::window_root`.
- **"expected gpui::App, found App"** means a second gpui: `gpui` and `gpui_platform` move together,
  pinned once in `[workspace.dependencies]`.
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
