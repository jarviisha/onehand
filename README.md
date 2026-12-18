# onehand

Native desktop host for AI coding agents over the
[Agent Client Protocol](https://agentclientprotocol.com). Rust on [GPUI](https://github.com/zed-industries/zed)
alone, drawn by its own parts with no UI library, many concurrent sessions per project, with a
quick editor and terminal built in.

> [!WARNING]
> **Early and unstable. Not ready to depend on.**
>
> `v0.1.0` is a pre-release, and nothing here is covered by a stability promise —
> window layout, the config file format, the on-disk transcript format and the
> keymap have all changed without migration and will again. Expect rough edges
> and breakage on update. It has only been exercised on Linux.

## What it is

Most editors treat an agent as a panel bolted onto the side. onehand inverts
that: the conversation **is** the window, and the editor and the terminal are
what open when you need them.

Work is a tree. A *workspace* groups one or more *projects*, and each project
runs one or more *sessions* — a session being one agent bound to that project. A
project can hold several at once, and the left rail lists them by conversation
rather than by agent, so switching is one click.

Every session speaks ACP, so the agent is whatever you point it at. Claude Code
is the default; anything that implements the protocol should work. Commands the
agent runs come back over ACP's terminal extension and render inline in the
transcript.

Beside the conversation:

- **Workbench**, a dock on the right with an editor and file tree, a Markdown
  reader, Neovim, the project's Issues and a Plugins mode for Claude Code's
  plugins.
- **Workflows**: a brief taken through named steps (plan, approve, implement,
  run the check, push, open a pull request, wait for its status checks), each
  judged by what git and the transcript show rather than by what the agent says.
- **Tasks**: one page for what is running, what needs you and what finished,
  with each run's steps, output and diffs, and Resume and Retry.
- **Schedules**: work started by the clock while onehand is open, each start a
  task like any other.
- **Lead and workers**: a session's agent that has been given onehand's tools
  can open other sessions to work for it, listed under it in the rail.
- **Hosts**: a project whose sessions run on another machine reached over SSH,
  and keep going while this one is off.
- **Control from outside**: a socket beside the instance lock, which a second
  launch and, when Settings allows, an outside program reach onehand's tools
  through.
- **A Telegram bridge** for following and answering sessions away from the
  machine.

## Install

Prebuilt Linux x86_64 tarballs are on the
[releases page](https://github.com/jarviisha/onehand/releases). Unpack one and
run the installer beside the binary — it registers the desktop entry and the
icon, which is what gives the window a name and a picture:

```bash
tar xf onehand-v0.1.0-linux-x86_64.tar.gz
cd onehand-v0.1.0-linux-x86_64
./install-desktop.sh          # desktop entry + icon, into ~/.local/share
./onehand /path/to/project
```

The entry points at wherever the folder was unpacked, so unpack it somewhere it
can stay and re-run the installer if it moves.

## Requirements

To run a release build:

- Linux, X11 or Wayland. Nothing here is Linux-only by design, but the platform
  features are built for it and no other platform has been tried.
- The shared libraries a desktop app links: fontconfig, freetype, libxkbcommon,
  and X11 or Wayland. On Debian and Ubuntu those are `libfontconfig1`,
  `libfreetype6`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libasound2`.
- Node, for the default agent: it launches through `npx`. Point the config at a
  different command and this goes away.

To build it, additionally:

- A recent Rust toolchain — the app crate is edition 2024.
- The `-dev` half of the libraries above, plus `pkg-config`, `cmake` and
  `clang`. The CI workflow's package list is the tested one.

## Build and run

```bash
cargo run                       # the positional argument seeds the first project
cargo run -- /path/to/project
cargo build --release           # binary at target/release/onehand

make desktop                    # install the desktop entry + icon (Linux)
```

There is a headless smoke test that connects to an agent, sends a prompt and
prints the reply, with no window involved:

```bash
cargo run -p onehand-core --example acp_smoke
```

## Keyboard shortcuts

Open **Settings → Shortcuts** (or press `Ctrl+,`) to edit app shortcuts. Changes
apply immediately to every window and persist in the resolved app config.
Choose **Edit**, enter a combination such as `ctrl-shift-j`, then **Save**.
Separate alternative shortcuts with spaces; leave the field empty to unassign.
**Reset** restores that command's defaults. Invalid or conflicting shortcuts are
rejected before saving; terminal copy/paste and Tab routing remain fixed.

- `Ctrl+Shift+J` hides Workbench immediately, regardless of focus, or reopens its
  previous mode. It preserves buffers and running processes.
- `Ctrl+Shift+E / M / N` open and focus Editor / Markdown / Neovim. Repeating a
  mode shortcut keeps that mode visible.
- ``Ctrl+` `` shows or hides the terminal.
- `Ctrl+Shift+O` starts a new session on the current project with the default
  agent.
- `Ctrl+Shift+R` restarts the agent; `Ctrl+Shift+W` closes the session. During a
  running turn, confirmation requires releasing and pressing the shortcut again.

Overrides use stable command IDs in the existing TOML config. Omitted commands
keep their defaults; an empty array unassigns a command:

```toml
[keymap]
toggle_workbench = ["alt-j"]
restart = []
```

Contexts remain attached to commands: saving stays outside the terminal, and
completion stays in the composer.

## Known gaps

What this build does not do yet, with the reason for each, is listed in
[docs/known-gaps.md](docs/known-gaps.md).

## Layout

The crates are the workspace members in `Cargo.toml`, each `src/lib.rs` saying
what it holds. `crates/core` has no dependency on any UI framework, deliberately: it is the half that
survived one front-end rewrite. `crates/ui` (`onehand_ui`) is what every crate draws with: its
palette, controls, overlays, text fields, code highlighting and Markdown, on GPUI and nothing
between. Every feature is a crate built into the same
binary and composed at compile time; there is no plugin system: no plugin
process, dynamic loading, IPC or marketplace. The Plugins mode manages Claude
Code's plugins, not onehand's.

## Documentation

- [GLOSSARY.md](GLOSSARY.md): the glossary.
- [DESIGN.md](DESIGN.md): the UI's binding overview, with
  [docs/screens.md](docs/screens.md) and [docs/ui-patterns.md](docs/ui-patterns.md)
  under it.
- [docs/](docs/): each feature as built (workflows, tasks,
  agents, control, schedules, hosts), where behaviour lives
  ([drives.md](docs/drives.md)), the known gaps, and the reasons behind the
  repository's rules.
- [AGENTS.md](AGENTS.md): working in the repository, and which document owns
  what.
- [CHANGELOG.md](CHANGELOG.md): what changed in each release.

## Licence

Dual licensed under either

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option. This is the Rust ecosystem's usual pair, and it is what the
vendored terminal already carried.

Unless you state otherwise, any contribution you deliberately submit for
inclusion in this work is licensed the same way, with no additional terms.

The vendored terminal keeps its upstream licences in `vendor/gpui-terminal/`,
and the checked-in icons carry their own notices in `assets/icons/licenses/`; a
release ships the icons' licence in its `licenses/` folder. A few files in
`crates/ui`, and its highlight queries, are adapted from gpui-component and
gpui-base 0.8.0 or from GPUI's examples, all Apache-2.0; each says so at its head.
