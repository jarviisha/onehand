# Agents

Every session is an ACP agent, started from an entry in the agent list (`[[agents]]` in
`onehand.toml`, edited in Settings ▸ Agents). An entry is one of two kinds.

| | **Built-in agent** | **Declared agent** |
|---|---|---|
| Which | Claude Code, Codex, Copilot | any other ACP agent |
| Written as | `preset = "<id>"`, the command left to onehand | `name`, `command`, `args`, written out |
| Adapter or agent version | chosen and tried by onehand | the person's |
| Promise | everything below | what the protocol gives, plus onehand's generic guesses |

## What built-in promises

Code: `crates/core/src/config/agent.rs`, `crates/io/src/acp.rs`, `crates/core/examples/acp_smoke.rs`

- **Each release's pinned adapter was tried against its agent** with the smoke test
  (`cargo run -p onehand-core --example acp_smoke`), by hand before a pin moves. No scheduled
  check: the agent updates without a release, so a break shows up as a report, fixed by moving the
  pin. An agent that speaks ACP itself has no adapter and no pin; each release names the version
  it was tried with.
- **The agent is the person's own.** The adapter is installed without its bundled agent
  (`npm_config_omit=optional`) and pointed at the binary on `PATH`, so a session runs the same agent
  as the person's terminal, and an agent update needs no onehand release.
- **A missing binary is said before anything starts**: `` `codex` is not on this machine:
  install it again, or remove Codex in Settings ▸ Agents ``, since one adapter would hang at the
  first prompt and another die with its reason on stderr only.
- **Transcript, diffs, permission and question cards, Permissions and Plan, the model/effort/fast chips, resume,
  workflow steps and lead workers work alike for both**, but for the known differences below.

## Presets

Code: `crates/core/src/config/agent.rs`

Each preset's shown name, adapter and its pin (or the version an agent that speaks ACP itself was
tried with), binary, the variable pointing the adapter at it, modes (`Native`), effort and fast
groups, session store, install and login commands are `PRESETS`, in code: the config names one by
id and never copies its command, or the first save would freeze the adapter version. A save writes
only what it changed, so comments and a newer build's keys stay.

## The config

Code: `crates/core/src/config.rs`, `crates/core/src/config/agent.rs`, `crates/core/src/config/agent_facts.rs`, `crates/core/src/config/drive.rs`, `crates/app/src/settings/agents.rs`

```toml
[[agents]]
preset = "claude-code"                      # name defaults to "Claude Code"

[[agents]]
preset = "claude-code"
name = "Claude Code (work)"
env = { CLAUDE_CONFIG_DIR = "/home/me/.claude-work" }

[[agents]]
preset = "codex"
version = "latest"                          # leave the pin; Settings says it runs outside it

[[agents]]                                  # a declared agent
name = "Gemini"
command = "gemini"
args = ["--experimental-acp"]
env = { SOME_VAR = "x" }
```

- **A preset may appear more than once**, each with its own `name` and `env`: two accounts of one
  agent. Names are unique across the list.
- **`env`** is set after onehand's own variables, so it can override either. **`version`** runs
  that adapter version instead of the pin.
- **The first entry is the default**, marked *Default* in Settings: what *New session*, a new
  project's first session, and a task or step naming no agent use.
- **A `preset` this build does not know** keeps its entry: Settings shows *Not supported by this
  build of onehand* with only *Delete…*, and it refuses to start. A save keeps its id and the fields
  this build knows; a key only the newer build knows is lost. With no `name` it is called, and
  saved, by its id.
- **Settled on every read, and a save writes the settled list** (`AppConfig::settle`): a preset
  with no name takes its shown name, a taken name gets ` (2)`, ` (3)`…. An entry written out in
  full stays the person's own, whatever it runs, and has no preset's modes.

**What each agent offered** (its modes, config groups with their values in force, `/` commands) is
kept by agent name in `agents-seen.toml` in the config directory, updated whenever it changes, so
a project's page offers model, effort and fast before any session of it runs. One that does
not parse is kept as `agents-seen.toml.bad`. An agent renamed in Settings starts with nothing kept.

## First launch

Code: `crates/core/src/config.rs`, `crates/core/src/config/agent.rs`, `crates/app/src/chat/pane/project_page/no_agent.rs`, `crates/app/src/settings/agents.rs`, `crates/app/src/shell/settings_page.rs`

With no config file, or one naming no `agents`, the list is the built-in agents installed on the
machine, Claude Code first, looked up while the config loads (so no save races it) and written at
the first save. A list the person wrote, even `agents = []`, is never looked up again.

- **No agent in the list:** the agent pane says *No agent is set up*, offers each installed
  built-in with *Add*, shows each missing one's install command, and
  links to Settings ▸ Agents, so a restart after installing is enough even when the empty list was
  already saved.
- **Installed later:** built-ins on the machine are looked up once at start; Settings ▸ Agents
  offers each with no entry (*Codex is on this machine*, *Add*). Opening Settings reads nothing on
  disk.
- **Test** beside an agent looks for its command as a session start would (from the project on
  screen for a relative one) and asks a built-in's binary its version, starting nothing. Its result
  is the process's, shown in every window, filed under the command line, so a rename keeps it and
  an edit of the line drops it. A second press while one runs starts nothing.

## Not logged in

Code: `crates/core/src/acp/client/wire.rs`, `crates/core/src/acp/types.rs`, `crates/core/src/chat/model/apply.rs`, `crates/core/src/config/agent.rs`

An agent answering with ACP's `auth_required` (`-32000`) is not logged in (Codex at `session/new`,
Claude Code at its first prompt). The transcript says it once, in place of the failure that
follows:

- a built-in: *Codex is not logged in. Run codex login in a terminal, then restart the agent*,
  with its preset's login command; when `env` sets the preset's account variable the command
  carries it, single-quoted when a shell would split it. Drawn as text, so no backticks;
- a declared agent: its own words when it describes a login at the handshake (`authMethods`,
  backticks dropped): *OpenCode is not logged in. Run opencode auth login in the terminal*; else
  *Gemini needs you to log in*.

Logging in inside onehand (ACP `authenticate`) is not built.

## Switching agent

Code: `crates/core/src/chat/drive/switch.rs`, `crates/app/src/chat/session/switch.rs`

*Switch agent…* (the header menu, `/agent <name>`, the limit line) replaces a session's adapter
and keeps its conversation. It is refused while a run works in the session, on a build host, for
the entry already running, and when the session's agent changed since the ask was read.

The old adapter is let go of first: a running turn is lost, its working cards settle as
interrupted, and everything unsaved is saved before the target starts. The same preset keeping
its sessions in the same place loads the session, its replay unheard; any other target starts
fresh and is owed a hand-off. The next person's prompt carries it, the transcript written to a
file of its own under the project's `.onehand/continued/` (git-ignored); Retry and Continue are refused until then, and a failed
write keeps it owed.

The switch is committed once the conversation's meta lands; a rename or settings change meanwhile
waits for it. Until then a failing target rolls back to the old entry, which loads its session
again. A restart stops a target still starting and waits out the commit.

## Reading an agent

Code: `crates/core/src/acp/parse.rs`, `crates/core/src/acp/client/replay.rs`

- **By what it sends, never by its name.** The client reads a field or a `_meta` key wherever it
  comes from; no branch asks which agent is speaking. A difference below is one agent sending
  something the others do not.
- **Honest about what is missing.** What an agent does not report is not drawn: no empty meter,
  no exit code read back from text, no state guessed from a timer or a silence, no permission
  answered for it.
- **Held by recordings.** A conversation recorded from each built-in agent plays back through the
  client and the chat model; how one is read moves its transcript there.

## Known differences

- **Free-text answers:** a question's *Other* box takes Claude Code's and Codex's shapes alike, so
  a declared agent sending either gets the same card.
- **Activity shown.** Claude Code: context meter, limit meter (five-hour or weekly), background
  work, and may stop one item. Codex: context and background work, no limit meter. Copilot, and a
  declared agent reporting none: nothing, no empty meter or button.
- **Subagents.** Claude Code and Codex send them, each a card where work was handed off, saved
  whole once ended, *interrupted* if closed mid-subagent. Copilot sends none.
- **Forking.** Claude Code and Codex offer *Fork from here* on a prompt, naming the agent message
  just before it; Claude Code saves the fork and onehand loads it, Codex opens it in answering.
  Copilot offers none.
- **Codex has no plan block.** It writes its steps as text; with `collaboration_mode = plan` it
  writes the plan, then asks *Implement this plan?* as a permission request.
- **Codex runs its commands itself**: a tool call with its output, no live terminal.
- **The Plugins mode is in the Workbench only where a Claude Code agent is set up**, managing
  Claude Code's plugins for the default account only (onehand's own `CLAUDE_CONFIG_DIR`, else
  `~/.claude`), whichever entry a session uses. Codex's plugins and skills are Codex's, not managed
  here.
- **Each level is the agent's closest mode, never a looser one.** Manual, Allow edits, Auto, Bypass:
  Claude Code `default`, `acceptEdits`, `auto`, `bypassPermissions`, *Plan* its `plan` mode; Codex
  `read-only`, `workspace-write`, `agent`, `agent-full-access`, *Plan* its `collaboration_mode`;
  Copilot `#agent` up to Auto (onehand answering its cards at Allow edits), `#autopilot` at Bypass,
  *Plan* `#plan` (ids under `https://agentclientprotocol.com/protocol/session-modes`). Auto where the agent has
  none runs at Manual, and says so. A declared agent keeps its own mode; onehand answers its cards
  at the level.
  What each level means per agent is `Native::meaning`, shown in the composer's list, on a
  project's page and under a board's *Runs may*, read from runs of each mode: an edit, a read-only command, the network, a write outside the folder, a
  push. A lowered mode binds at the agent's next turn; Codex keeps a turn's mode to its end.
- **Copilot offers an *Allow All* switch** (`allow_all`), and no effort or fast group. A switch an
  agent files under `permissions` stays off on a board below *Everything*.
