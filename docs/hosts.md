# Hosts

How a project lives on another machine: a host reached over SSH, whose host service runs the
project's sessions and their agents, and keeps them going while the laptop is off. The laptop
attaches, reads each session back from the host's journal and shows it as it shows a local one.

**A host project is sessions, files, git status and terminals, for now.** Its folder lives on the
host and the laptop holds no copy: the tree, the editor and git status read it there and its
terminals run there, but none of onehand's own work (tools, workflows, tasks, issues, worktrees,
the check command) runs on it. See *What a host project does not do*.

## A host

Code: `crates/core/src/host/ssh.rs`, `crates/core/src/host/client/install.rs`

- **Named as `ssh` names it:** an alias from `~/.ssh/config`, or `user@machine`, as typed. `ssh`
  runs with `BatchMode` (a password prompt fails at once rather than wait on nobody) and
  keepalives that notice a host gone.
- **`local`, exactly, is this machine without ssh** (`sh -c`): for trying host projects with no
  machine to reach, the smoke run and the tests.
- **Only Linux x86_64 runs the host service.** The install asks `uname -sm` and refuses anything
  else: *<host> is not a machine this build runs on: …*.

## Declared hosts

Code: `crates/core/src/config/host.rs`, `crates/core/src/host/probe.rs`, `crates/app/src/settings/hosts.rs`

A person declares a host once, for every workspace; a project then names it.

- **Kept in `onehand.toml`** as `[[hosts]]`: `name`, the `os` a probe found (`linux`/`windows`,
  read whatever its case; an unknown one kept as written) and its `arch`. A hand-written entry with
  its name alone reads as Linux `x86_64`.
- **Only Linux `x86_64` runs sessions.** Every other declared host is build-only: no session, file
  or terminal opens on it.
- **Added, and checked, by a probe** over the person's own ssh (ten seconds to connect, thirty per
  answer): what the host is (`uname -sm`, or `ver`), then which of `git`, `tar`, `cargo`, `rustc`
  and `dotnet` it finds (of the login shell on Linux, so a profile's `PATH` counts; of `cmd.exe` on
  Windows). Only what follows the probe's own mark is read, so startup-file output is never the
  answer; an answer with no mark is *<host> did not say what it has: …*, never a host with nothing.
- **What the probe finds is declared**, replacing what was; written even when unchanged, so a write
  that failed before is mended; dropped for a host removed meanwhile. A failure declares nothing
  and says why. A second ask while one runs starts nothing. No host is probed unasked.
- **A host a project names that nobody declared is listed**, as Linux `x86_64`, marked *Not
  declared*; its *Check* declares it. Nothing it does changes.
- **Only `git` and `tar` are required;** toolchains are told, never required. A Linux probe also
  warns when the build folder shares `/`'s disk, and when `flock` is missing.
- **How a Linux host builds** (*Builds…* on its row): *Builds at once*, 1 to 64, default 1, kept
  on the host (`~/.onehand-build/.slots/max`) so every laptop reads one count, a failed write said
  in a toast; *Keep free*, GiB, default 10 (`reserve_gib`), and *Unprotected* (`unprotected`), in
  its `[[hosts]]` entry.
- **Removing** touches nothing on the host, and is refused while a project of an open window runs
  or builds on it: *<host> is used by <projects>*.
- **A build-only host is never offered where a session opens.** The host-project and offload forms
  leave it out of their menus (the SSH config's alias included), lead with the declared hosts that
  run sessions, and refuse one typed by hand: *<host> only builds; it runs no sessions*.
- **Nothing attaches to one, however asked** (an older project, a hand-written workspace file): the
  ask is refused as any refused attach is, in the same words, and nothing reaches the host. A
  connection made before the host was declared so is not handed out again.

### A host's row

In Settings ▸ Hosts. *Add a host* takes an SSH alias or `user@machine`, checked before it is kept.

- A declared one says its system, what its check found, *Builds only* on a host that runs no
  sessions, what is wrong, what puts it at risk, and *Used by <projects>*. *Builds…* on a Linux host
  that builds; *Check*; *Remove…*.
- One named and not declared: *Not declared*, and *Check* alone.

## Builds on a host

Code: `crates/core/src/host/build.rs`, `crates/core/src/host/build/`, `crates/core/src/project/drive.rs`, `crates/app/src/shell/build_hosts.rs`, `crates/app/src/settings/projects.rs`

A project whose sessions run here can run a command on a host and bring back what it built. It
needs no host service, only the person's ssh, `git` and `tar`, so a build-only host does it too.

- **A project's build hosts** live beside its check command in its project file: a `host`, its
  `artifacts` (a file or folder in the project) and an optional `into`, a folder they land under so
  two hosts do not write over each other. A path absolute, with `..`, a pattern, `.`, or in `.git` is
  refused, in the form and again at build time (the file can be hand-written). Changes go through
  the projects' drive, shown at once and put back if the write fails. One host is named once. A
  project whose sessions run on a host has none, though what it had is kept for when it runs here.
- **One build** (`crates/core/src/host/build.rs`'s header has the five steps): a snapshot of the
  folder as it stands, uncommitted and untracked work included, so branch, index and files here do
  not move; pushed to a repository of the host's for this folder and worktree; checked out forced,
  what git ignores staying so the next build is incremental; the command run in the same relative
  folder through the host's login shell, with a time limit; the artifacts back only on exit 0, all
  or none, only the paths named. A host lacking `git` or `tar` is refused before any code goes.
- **What comes back lands whole or not at all.** A disk here with less room than the host says it
  sends fails first, *No room here for what <host> built: it needs <size>, and <mount> has <free>
  free* (an unreadable `df` lets it through). It is unpacked into a staging folder on the disk it
  lands on, then each path moved over what is here, a folder set aside and put back if the move
  fails. A tar that cannot be written fails, *What <host> built could not be written here: <why>*,
  leaving every copy here as it was; a move failing part way says *<paths> came back, the rest are
  as they were*.
- **A full disk is named as one:** a host step failing with little room left there says *<host>'s
  disk is full: <free> free on <mount>* instead of git's or tar's words.
- **What comes back is a file here**, and goes up with the next snapshot unless git ignores it.
- **Every word onehand writes into a host's shell line is quoted for that shell**, or refused
  where it cannot be held; the command reaches the shell as the person wrote it. A POSIX host's
  line goes to `sh` whole, so a non-POSIX login shell builds too.
- **An artifact is written with `/`** on every system: *<path> is written with \; write it with /*.
- **The command's output waits for its reader** (a bounded buffer, then ssh's pipe backs up); a stop
  still ends the run at once.
- **One build per folder at a time, whatever host it builds on**, this machine included, by a
  lock file under `builds/` in the config directory: *A build of <project> is already running on
  <host>*. A lock that cannot be made fails the build, naming it, rather than reading as a build
  running.
- **A Linux build is supervised on the host** (`build/supervise.sh`), after the push: it waits out
  any other run of its folder there (one left by a lost connection included), takes one of `max` slots (admission under a lock, `max` read at each poll, so lowering it drains), saying
  *waiting for a build slot on <host>*, then *waited <m>m <s>s for a build slot on <host>*; checks
  the disk keeps its reserve (also checked before the push), else *<host> has <free> free, under
  the <reserve> it keeps free; nothing was built*; checks out; runs the command under `nice` and
  `ionice` in a group of its own, stopping it when the disk falls under the reserve (*the build on
  <host> was stopped: its disk fell to <free> free*); stops what it left running as it ends. With no
  `flock` it refuses, unless the host is unprotected, which builds with no slot.
- **A stopped build, or one out of time, ends its command on the host** (TERM, then KILL) before
  the lock goes, so the next checkout never runs under a writing command; one the host does not
  confirm is *<host> did not confirm the build stopped: <why>*. A host without `setsid` loses only
  the command, not what it started; a Windows host's command is left as ssh going leaves it.
- **A command the host could not find** (exit 127) is *<program> is not on <host>'s PATH for
  ssh*, the program read from what the shell said (else the first word). onehand installs nothing
  on a host.
- **Linux and Windows hosts build in their own shell's words** (`build/shell.rs`), picked by the
  declared system; undeclared is Linux, and an unknown system builds nothing: *<host> runs <os>;
  nothing builds on it yet*. On Windows:
  - the shell is `cmd.exe`; the push is received through PowerShell; the host's repository is set
    `core.autocrlf false` and `core.longpaths true`, so code builds there as it is here;
  - a folder, artifact or `into` holding `%`, `"` or a line break is refused: *<text> cannot be
    built on a Windows host: its name holds % or "*;
  - several words after `--` holding a quote are refused: *<word> holds a quote; give the whole
    command as one word after --*;
  - a missing program is recognised from `cmd.exe`'s English sentence, and kept whole when a step
    of onehand's own (`git`, `tar`) fails for it.
- **Three ways in, one set of refusals:**
  - **`onehand --build <host> -- <command…>`**, from a terminal or as a check command; answered
    before the instance lock, so it needs no window. It finds the folder's project (its own or a
    worktree), prints the lines as they come, and exits with the command's code, 1 for a refusal
    or a failed step. One word after `--` is a shell line as written; several are joined as that
    shell reads words.
  - **The tool `build_on_host`**, for a session's agent ([control.md](control.md#the-tools)).
  - **The check command**, which is the flag typed into its field.

## Routed builds

Code: `crates/core/src/host/route.rs`, `crates/core/src/host/route/drive.rs`, `crates/core/src/project/drive/routes.rs`, `crates/core/src/project/drive/pins.rs`, `crates/app/src/chat/pane/build_chip.rs`, `crates/app/src/shell/routes.rs`, `crates/app/src/settings/projects/routes.rs`

An agent onehand started runs a project's build command on the project's build host without being
told: its `cargo build` goes through a shim to the running onehand, which builds it on the host the
project picked and hands back its lines and exit code. The agent sees its command and one line
saying where it ran. A workflow's command step, the check command included, runs on the same
`PATH`, so its `cargo test` builds where the agent's would.

- **A routed command** is one a project names in its project file as `[[routes]]`: its `words`
  (`cargo build`) and its `artifacts`, refused as a build host's are. The program is a plain name:
  *<program> must be a program's name, not a path*. It matches when the program is the same and,
  after leading words starting `-` or `+` (`cargo +nightly build`), the next words are the same. At
  most 20 per project, each set of words once; the drive refuses *<project> already routes
  <words>*, *<project> routes at most 20 commands*, any for a project running on a host, and a
  change to one removed meanwhile, *<words> was removed meanwhile*.
- **The project's pick** is the build host its routes go to, or *This machine*, kept as
  `builds_on`; a host it does not build on is refused, *<project> does not build on <host>*.
- **A folder can be pinned** (`build_pin`, the project's own or a recorded worktree's): *Follow
  project* (none), *This machine*, or one of its build hosts. A routed command goes where its
  folder's pin says, else where the pick says; an unrecorded worktree follows the pick. Pinned
  from the *Builds* chip's *Project folder* and each worktree row's *Builds:* picker.
- **Removing a build host leaves the pick and pins naming it, marked removed** (`removed`,
  `builds_on_removed`), in the same write: their commands are refused, *<folder> is pinned to
  <host>, which <project> no longer builds on; nothing was built*, until another is picked. Adding
  the host back revives none. An explicit host (`--build`, `build_on_host`, the check command)
  keeps the host it names.
- **Builds on hosts is one switch for the machine**, on unless `builds/hosts-off` stands in the
  config directory. Off, everything builds here and each pick is kept. Switch and pick are read at
  every command, so no session needs reopening.
- **Only from a Linux machine to a Linux host** (other systems compile other `cfg` code). An
  undeclared host is taken for Linux. A project on a host, or offloaded, routes nothing.

### The shim

Code: `crates/core/src/host/route/shim.rs`, `crates/core/src/host/route/bypass.rs`, `crates/core/src/acp/client/bypass.rs`, `crates/io/src/acp.rs`

- **One script per routed program** under `route-shims/` in the config directory, naming this
  instance's own binary and socket, so a `make dev` build and the installed one never cross. A shim
  whose binary is gone runs nothing, exit 1: *onehand: <binary> is gone; restart onehand. Nothing
  was built* (it cannot tell whether its folder routes the program). Shims are rewritten at every
  agent start and every route change, so a running agent reaches a new route at once.
- **The shim folder goes first on the agent's `PATH`** and on every terminal it asks for over ACP,
  ahead of the agent's own configured `PATH`. Nothing else gets it: not the terminal dock, a check
  command or a host session. A shell profile that puts a toolchain first again defeats it for that
  agent.
- **A program named by its path never meets its shim** (`/usr/bin/cargo build`,
  `make CARGO=/usr/bin/cargo`), and onehand cannot stop it. Instead:
  - **It tells the agent:** one that offers a system-prompt addition is sent the routed programs,
    to be run by plain name; one that does not is told nothing.
  - **It says it in the transcript:** an `execute` call naming a routed program by path (as the
    program, a wrapper's, a `-c` line's, or a `NAME=` value) is followed, once, when it would have
    gone to a build host, by *`<program>` named by its path skips onehand's routing: this command
    runs on this machine, not on <host>*. A path as a mere argument is not one; a script or Makefile
    is not seen; a conversation loaded back says nothing of old commands.
  - **It tells the agent once it slipped**, whatever the agent: its next prompt ends with one
    note, after the person's words, however many commands slipped since the last: to run the
    program by its plain name, or ask the person to pin *This machine*. Within the turn running,
    it may still slip; onehand reaches the agent only between turns. The person's message, played
    back by the agent, is shown without it.
  - **Refusing it is the agent's sandbox's** (a Claude Code `Bash(/usr/bin/cargo:*)` deny, a Codex
    exec-policy rule); each holds one path, and onehand writes none.
- **`onehand --route`**, answered before the instance lock, sends the command to the socket
  ([control.md](control.md#a-routed-command)), prints the command's lines on stdout and onehand's
  own on stderr after `onehand: `, and exits with the host's code. Told to run here, it becomes the
  real program, or, for a routed command run here, runs it as a child under its folder's build
  lock; found nowhere, *onehand: <program>: command not found*, exit 127.

### When a command goes to the host

Code: `crates/core/src/host/route.rs`, `crates/core/src/host/route/call.rs`, `crates/io/src/socket.rs`

**A command runs here only when nothing routes it; one that routes and cannot reach its host is
refused, never run here** (order in `crates/core/src/host/route.rs`). It runs here for a folder in
no project onehand keeps (every project file read), builds on hosts off, a project whose sessions
run on a host or offloaded, a machine that is not Linux, a command matching none of the project's
routes, and a project picking *This machine*. It is refused, exit 1 and a line for the agent to
stop on, when the folder's project cannot be told (a project file unread: *onehand could not tell
where this builds: <why>; nothing was built*) and when the pick is not one of the project's
routable hosts (the page's chip reads *Builds: <host> (cannot reach)*). Then:

- **The host is asked whether it answers** before any snapshot. One that does not refuses the
  command, *<host> did not answer; nothing was built. Ask the person to bring it back or pick
  another build host*, is not asked again for 30 seconds, and the page's chip reads *Builds: <host>
  (not answering)* until a routed run reaches it. One that answers is silent until the code is
  checked out: *running on <host>*.
- **It waits its turn:** a build of the same folder already running, on any host or here, is
  waited for, *waiting for the build of <folder> already running*, up to two hours; a person's
  `--build` still refuses.
- **What this run wrote comes back**, each where the command would have written it here (never
  under `into`), and a file whose host copy is newer than the one here. One the run did not write is
  left alone, so `cargo build` may name both `target/debug/app` and `target/release/app`.
- **A route that names no artifacts brings nothing back, and says what it left:** when the
  project's entry for the host names artifacts, *<paths> built and left on the host: this routed
  command names no artifacts to bring back*.
- `--build`'s own lines follow (its hint, *brought back <paths>*, *the build did not finish*); any
  other step failure is the command's, exit 1.
- **A routed command run here holds its folder's build lock** until it and what it waits on end,
  so it never writes under artifacts a host build of it is still bringing back. A nested call for
  the folder (`make test` calling `cargo test`) runs under the lock it inherits
  (`ONEHAND_FOLDER_HELD`), never waiting on it. Builds on hosts off marks the command
  `ONEHAND_ROUTED_HERE=1`, so a nested call runs here without asking again.
- **onehand out of reach:** gone, or its socket blocked by the agent's sandbox, the shim decides
  from the project files as onehand would. A command that routes nothing runs here; one that would
  go to a host is refused: *onehand: onehand is not reachable, and this folder builds on <host>;
  nothing was built. Ask the person to restart onehand, or switch builds on hosts off* (blocked:
  *…the agent's sandbox blocks onehand's socket…allow network in the agent's sandbox*).
- **Cut off once started, it fails:** *onehand: onehand went away during the build on <host>* or
  *onehand: a reply line was too long*, exit 1, never run here a second time. Cut off before it
  started, it is decided from the project files as above.
- **The agent stopping the command** drops the connection, and the build on the host stops.
- **Sandboxes:** Codex's `workspace-write` forbids the socket; routing needs
  `sandbox_workspace_write.network_access = true`. Claude Code's sandbox, when on, needs the socket
  allowed.
- **What is accepted:** any process of the same user may ask, but only a project's declared routed
  command is ever built on a host. An agent sandboxed off the network still runs code on the build
  host through one (`build.rs`, tests).
- **A routed program's build that no route matches is kept, and shown**, when its folder builds
  on a host (`cargo check` where only `cargo build` routes; the build words are core's): it runs
  here, and the project keeps it as its last such, until onehand quits. The page's chip reads
  *Builds: <host> (<words> ran here)*, in the warning ink, while the pick is a host that answers
  and until one of the project's routes takes those words; a host's own trouble reads first. Not
  when the folder builds here anyway (*This machine*, builds on hosts off, not Linux), nor for a
  command that builds nothing (`cargo fmt`, `cargo --version`).

### The Builds chip

On a project's page, only for one here that builds on a Linux host, or keeps a pick or pin whose host
went, and only when this machine runs Linux.

- It reads the pick: *Builds: This machine*, *Builds: <host>*, and after the host *(hosts off)*,
  *(<host> not answering)*, *(cannot reach)*, *(removed)* or *(<words> ran here)*.
- Its menu: *This machine*, each Linux build host; *Project folder*, the folder's own pin; then *Build
  on hosts*, the machine's switch, also the palette's *Toggle builds on hosts*.

## The host service

Code: `crates/host/src/main.rs`, `crates/host/src/serve.rs`, `crates/host/src/attach.rs`, `crates/core/src/host/client/install.rs`

- **The binary is `onehand-host` beside onehand's own.** The release tarball ships both; `make
  dev` and `make showcase` build it first. Missing: *onehand-host is not beside onehand; build it
  with `cargo build -p onehand-host`*.
- **Installed per service build** to `~/.onehand-host/<build>/onehand-host`, `<build>` a hash of the
  binary, so a rebuilt binary is never taken for the old one.
- **One per user on a host**, behind a lock in `~/.onehand-host/data` (`ONEHAND_HOST_DIR` moves
  it), on a Unix socket only its user can open, logging to `host.log`. The laptop runs
  `onehand-host attach` over ssh, which starts the service when none runs.

## Attach and detach

Code: `crates/app/src/hosts.rs`, `crates/core/src/host/drive.rs`, `crates/core/src/host/client/attach.rs`, `crates/io/src/host.rs`, `crates/app/src/shell/host_end.rs`

- **One attach per host for the whole process**, shared by every window, project and session on
  it (`crates/core/src/host/drive.rs`). Made on first use (a host project's page, a host session or
  Workbench shown, the form's *Add*) and again only once its stream ended; asks meanwhile wait on
  it. A person's ask finding a self-made attach under way waits on it and, if it fails, attaches
  itself, taking the host.
- **What a host is to this run:** never tried, attaching, live, **lost** (an attach failed or a live
  connection closed without another machine taking it), **taken** (another machine attached), or
  **refused** (not Linux x86_64, or `onehand-host` missing or unreadable): never retried, since
  retrying cannot change it, and it carries no mark.
- **The newer attach wins.** A second laptop takes the host; this one's sessions end on *<host> was
  attached from another machine*. Nothing stops on the host; nothing here takes it back by itself:
  only a person's restart, show or *Try again*. A person's attach failing on a taken host leaves it
  lost.
- **An attach made by itself never takes the host.** A person's (the form, a show, *Try again*,
  Restart, the restart offer) does; a lost host's re-attach and the busy poll do not, and are held
  off while another laptop's attach is live, which makes the host taken. The hello names this
  laptop, so its own unseen earlier attach (a laptop that slept) never holds it off.
- **A lost host is attached again by itself**, after 2 s, doubling to 60 s, while something listens:
  a session reading its copy because the host was away, or a project page showing what it kept.
  A wait ends the moment nothing listens (session closed or restarted, page left, form put away).
  When an attach lands, each such session restarts from where its copy ends and the page lists
  again, nothing toasted; a busy host hands over to the busy wait; a taken or refused one ends each
  session as a lost agent with the reason (Restart tries by hand). A lost host with nothing
  listening is not tried until something on it is shown.
- **What the window says:** the rail's host project and session marks say *Not connected to
  <host>; trying again* while the back wait stands, else *Not connected to <host>*, and of a taken
  host *<host> was attached from another machine*. Elsewhere (a page naming the session, a folded
  project's badge) it is *Not connected to its host*, never that it retries.
- **Detaching never stops anything on the host.** Closing a host session, removing its project or
  quitting lets go of the watch; the session runs on, listed on the project page.
- **A new conversation ends the one it leaves.** *New conversation*, `/clear`, or the resume
  picker's *Start a new conversation* on a live host session (refused mid-turn) ends that host
  session without asking and opens a fresh one there in the same session here; else each fresh
  start would leave an agent nobody sends to. A failure is *End on <host>…*'s toast.
- **Ending one does.** *End on <host>…* (a host session's `⋯` on the rail, the conversation's dots
  menu, a running row of the page's *Sessions on <host>*) asks *End <session> on <host>?* (*Its
  agent stops there, and a running turn is lost. The conversation stays readable on the project
  page.*), then the host kills the agent and journals *the session was ended from the laptop*.
  Another laptop's mirror is refused. A failure toasts *Ending <session> on <host> failed: …* and
  the session stays to attach to; one the host has not named yet says it has nothing there to end.
  A turn ended halfway in a branch mirror is committed with the next update.

## Service builds and the restart offer

Code: `crates/core/src/host/client/attach.rs`, `crates/core/src/host/drive/waits.rs`, `crates/core/src/host/waits.rs`, `crates/app/src/shell/host_project.rs`, `crates/app/src/dialogs/host_project.rs`

A service build is which copy of the host service a host runs (not *Builds on a host*). Every
attach compares them:

- **The same:** attached.
- **Another, nothing mid-turn and no terminal open:** the old service is shut down and this
  laptop's started.
- **Another, with sessions mid-turn or terminals open:** left alone (a service that exits hangs up
  every terminal and its command), and **the laptop waits**, once per host: it attaches again every
  15 s, the first landing restarting the idle service. An attach that cannot reach the host ends the
  wait on that failure (from the poll, after two misses in a row): a waiting session ends as a lost
  one (*Disconnected: …*), the page shows the failure with *Try again*, the form its inline error.
  The wait lasts only while some session, page or form listens; when it ends each session restarts,
  the page lists again and the form's *Add* carries on (unless put away or added since).
- **The waiting line**, with *Restart now*: *Waiting for N sessions on <host> to finish before
  restarting its host service onto this build* (or *Waiting for N terminals on <host> to close…*,
  or *N sessions to finish and N terminals to close on <host>…*), in a session's transcript (a
  notice, gone with the wait), the page and the form. A waiting session is not lost: the rail draws
  it calm, *Waiting for <host>*; its stream's end raises no badge, desktop notice or bridge word; and
  Restart on it asks the restart question.
- **Restart now** asks *Restart the host service on <host>?*, saying the host runs another build,
  naming up to five mid-turn sessions by age (*a session started 3m ago*) and how many more, and the
  open terminals, which restarting stops and closes; *Restart* or keep. A yes restarts only if the
  host is still busy. Out of reach ends the wait, *Could not attach to <host>: …*, at each waiting
  place only; still busy keeps waiting, the failure inline on a waiting form, else a toast,
  *Restarting the host service failed: …*. A waiting session's rail menu reads *Restart the host
  service…*.
- A restarted service reads its sessions back from their journals as ended; one it had running ends
  on *The host service stopped while this session was running*.

## Adding a host project

Code: `crates/app/src/dialogs/host_project.rs`, `crates/app/src/shell/host_project.rs`, `crates/app/src/shell/host_project/browse.rs`, `crates/core/src/host/sshconf.rs`, `crates/app/src/hosts.rs`

- **From the rail:** *Add a project on a host…*, under *Add project…*: *Host* (*An alias from your
  SSH config, or user@machine*) and *Folder* (*The project's folder on that host, from /*). *Add*
  refuses with *Name the host*, *Name the folder* or *The folder starts at /*, and while attaching.
- **Picking the host:** a caret (*Pick a host*) lists the window's host projects' hosts in rail
  order, then the plain aliases of `~/.ssh/config` and its `Include`s (patterns and `Host *` left
  out), each once, at most 50, ending *<n> more hosts not shown*. A pick fills *Host* and drops any
  list or failure. Nothing to offer, no caret.
- **Picking the folder:** *Browse* (refused with *Name the host*, and while attaching or waiting)
  attaches as *Add* does, and starts at *Folder* when absolute and listable, else the host's home.
  It lists *Folders in <path> on <host>*: *..* unless at `/`, then folders only, at most 200 (*<n>
  more folders not shown*), *No folders here*, *Reading the folders on <host>…* until the first
  lands. A row pressed becomes *Folder* and lists in turn; a failed listing is a danger-ink line
  keeping the list before. Typing in *Host* drops the list; a newer listing drops one under way.
- **Two ways:** *Open a folder* / *Clone a repository*, switched while no attach runs, keeping
  *Host* and the folder and dropping a failure.
- **Clone a repository:** *Host*, *Repository* (*A git URL the host can clone with its own
  credentials*), *Into* (*The folder on that host to clone into, from /*). *Clone* refuses with *Name
  the host*, *Name the repository*, *Cannot tell the repository's name from this URL*, *Name the
  folder to clone into* or *The folder starts at /*, reads *Cloning…*, attaches as *Add* does, and
  checks the target first, so an existing one reads *There is already <path> on <host>* and is never
  touched. The host clones as its own user with its own credentials, never this machine's, with
  no terminal or stdin, so a password prompt fails instead of waiting; the laptop waits up to 15
  minutes. A failed clone leaves no partial folder: *Could not clone on <host>: <why>*, git's words
  without `fatal:`. Then the folder is added.
- **Add** trims both fields, attaches (installing the service if needed), checks the folder is a
  directory there, adds the project and selects it. Failures stand inline: the attach's words, *Could
  not ask <host> about the folder: …*, or *There is no folder <path> on <host>*. A busy host keeps
  the form waiting, *Add* refused, the waiting line and *Restart now* in place; the wait's end
  carries *Add* on.
- **Adding one already there selects it** (told apart by host and path; the path kept as typed).
- **Kept in `onehand-workspace.toml`** as a `[[projects]]` record with `host`; `active` names it
  `<host>:<path>`, an IPv6 host (`fe80::1`, `user@[fe80::1]`) keeping its colons. A window refuses
  a project whose folder another machine's project in it has, since what it keeps per project is
  filed by folder; a file holding both still reads as two. It attaches when shown, as a session connects lazily.

## Sessions

Code: `crates/core/src/host/session.rs`, `crates/core/src/host/client.rs`, `crates/app/src/chat/pane/project_page/host.rs`, `crates/host/src/hub.rs`

- **A new session on a host project opens on the host.** The agent's spec goes with its `env`
  cleared (a laptop variable names a laptop path or a secret); the host resolves the agent on its
  own PATH and account. Whatever an open runs into is prefixed *On <host>:*. No warm adapter.
- **The project's page lists the host's sessions on that folder**, newest first, at most 50, read
  each time it shows and on *Refresh*; a press attaches the session in the chat pane, or shows the
  one already watching it. The head names `<host>:<path>`; Settings' *Projects* does not list it. A
  host that cannot be attached shows the kept list, said as not connected, with why and *Try again*.
- **Shown through the same code as a local session**, the host's events standing in for an
  adapter's; prompts, cancels, card answers and picks go to the host and its journal.
- **Restart** re-watches a session the host still runs. One it ended opens a new host session
  resuming the agent's own conversation, or a fresh one with none, the old transcript on screen until
  the replay lands. After the service's own restart, a session with nothing on screen to carry is
  read from its journal, and its next Restart resumes it. A host that cannot say what it runs ends
  the restart on *Could not read the sessions on <host>: …* rather than risk two running.
- **No store of its own here:** what is kept is the journal's copy, and the header's past
  conversations, which are this machine's, are not offered.
- **A host that cannot be attached is read from the copy**, with no turn end, card notice or run
  input raised, ending on an Info line, *Not connected to <host>. This is the copy kept on this
  machine, up to <when>; it carries on once the host is back* (*up to* goes when no entry kept a
  time); the link is lost, so Restart tries again. Nothing kept ends on the failure's words; a busy
  host waits whatever is kept; a refused host reads the copy with no notice and ends on the reason.
- **A connection lost under a shown session** settles the cut (thought finalised, permission cards
  withdrawn) without a failure item, says the copy's line *up to just now*, and joins the back wait,
  restarting by itself. A connection taken by another machine ends on *<host> was attached from
  another machine*. Neither is lost to the person: no bridge *agent lost*, a calm rail.
- **A fork is refused:** *Not on a host yet*.
- **Attachments are not sent:** *Attachments are not sent to a host yet; the prompt went without
  them*.

## The permission bypass

Code: `crates/host/src/hub.rs`, `crates/core/src/host/wire.rs`, `crates/app/src/chat/pane/project_page/host.rs`

A session left alone on a host does not stand still on a card: while a folder's switch is on, the
host service answers every card its sessions park.

- **One switch per host project, on by default:** its page's *Permissions* chip at the end of the *Start
  in* strip, *Bypass* or *Manual*. A host session has no chip of its own. The host keeps it per
  folder in `bypass.json` (folders switched off; unknown is on), so it holds while the laptop is
  away, through a service restart and for any laptop. An unreadable `bypass.json` is not taken for
  none: the host answers no card and refuses to change the switch, saying why in `host.log`, until
  a person mends it. The page draws no chip until read; a press shows at once, and a refusal puts it
  back with *Changing the switch on <host> failed: …*.
- **A permission is allowed** with its narrowest grant, *allow once* before *allow always*; one
  with no grant waits for a person.
- **A question is answered, never picked for:** each free-text box gets *Nobody is watching this
  session to answer. Decide on your own judgement and carry on, and in your reply say what you
  chose and why.* A form with nowhere to write is declined. The transcript keeps both.
- **Answered as the card arrives, in one journal line with it**, so a laptop draws it already
  answered, and it raises no desktop notice or Telegram message.
- **Switching on answers the cards already waiting.** A card has one answer: a person's after the
  host's goes nowhere, and the host never answers one a person has. A card waiting past its turn's
  end can still be answered.

## The journal and replay

Code: `crates/core/src/host/journal.rs`, `crates/host/src/hub.rs`, `crates/core/src/host/client.rs`

- **One JSON line per entry**, `{"at":<unix seconds>,"entry":…}`, append-only: everything shaping
  the transcript, in the host's order. An old line without a time reads `at` 0.
- **A watch replays, then goes live**, with no gap or duplicate, from where the laptop's copy ends.
  The replay goes through `Chat::apply`, so a host transcript follows the local rule.
- **Times come with the replay**, and live; a prompt typed here is stamped with this clock.

## The laptop's copy

Code: `crates/core/src/host/copy.rs`

The laptop keeps each host session's journal, so a host away can be read and a watch fetches only
what the copy lacks (`crates/core/src/host/copy.rs`).

- **Where:** `hosts/<host>/<session>.jsonl` in the config directory, plus `hosts/<host>/sessions.json`,
  the last list read, written whole. Read through the same rule as a replay.
- **No entry is ever missing below the last;** a failed write drops the copy, refilled next watch.
  When copy and host disagree, the host's journal is the truth.
- **Read off the UI thread**, opened anew per watch.
- **The list** is what the project page shows while the host is away, saved after each read.
- **Never pruned;** see [known-gaps.md](known-gaps.md).

## Files and git status

Code: `crates/core/src/disk.rs`, `crates/core/src/host/client/files.rs`, `crates/host/src/files.rs`, `crates/app/src/shell/roots.rs`, `crates/app/src/shell/git_sweep.rs`

- **One seam, `Disk`:** the Files view, editor and git sweep read this machine's disk or a host's
  through it, unaware which. The host answers file calls off its stream loop, so a slow one holds
  up nothing.
- **Only the Editor, with Files, is offered on a host project**; another active mode gives way.
- **The Workbench attaches when a host root is shown**, saying *Attaching to <host>…*, the waiting
  line on a busy host, a failure with *Try again*; with an attach live, at once.
- **A dropped attach is made again only when needed:** on window activation and at a turn's end,
  only when the shown connection closed. One taken by another machine says *<host> was attached
  from another machine* with *Try again*, which takes the host back.
- **Git status is read for a host root only while attached**, so opening a window never attaches to
  every host; once read it shows where a local root's does. A host root on a path a local root also
  has gets none.
- **A folder that cannot be read** says *Could not read <folder> on <host>: …* under the rows. The
  host answers a missing folder with an error, never an empty listing, so no empty tree looks real.
- **A buffer saves only to the machine it was read from**, so a local and a host project on one
  path never cross. The mtime guard runs on the host's clock; a failure reads *On <host>: …*.
- **A file link in a host session opens in the editor.**
- **Refresh Git status** is offered in the rail's and page's menus; **Open terminal** in the
  rail's, opening the host's terminals.

## Terminals

Code: `crates/app/src/terminal/host.rs`, `crates/core/src/host/client/terms.rs`, `crates/host/src/terms.rs`, `crates/app/src/terminal.rs`

- **The host runs the shell:** `$SHELL -l` (or `/bin/sh -l`) in the project's folder, with
  `TERM=xterm-256color`, `COLORTERM=truecolor` and the service's login `PATH`; the dock draws it.
- **Each keeps its last 1 MiB of output**, replayed to a watch; a cut replay starts *[Earlier
  output was not kept]*.
- **A program outrunning the attach is slowed** (past 256 KiB in flight the host stops reading it);
  one nobody watches is never held up.
- **Terminals run on while the laptop is away.** Showing the dock lists the folder's terminals and
  opens a tab each; none with the dock open starts one. Meanwhile *Attaching to <host>…*, failures
  and a busy host as in the Workbench.
- **A newer watch takes a terminal over**: another window's tab ends, back when it shows the project
  or opens the dock.
- **Close against exit.** Closing a host tab always asks *Close this terminal?* (the dock cannot tell
  whether a command runs), then ends the shell (SIGHUP, grace, SIGKILL). A tab whose stream ended
  leaves the dock and closes nothing. Quitting, removing the project and a lost connection never
  close one.
- **No removal warning:** host tabs report no running processes.

## What a host project does not do

- **Changes, Markdown, Neovim, Issues and Plugins** are not in its Workbench.
- **Worktrees and the check command:** *New worktree…* and *Run check* absent; not in Settings'
  *Projects*.
- **The Tasks, Issues, Workflows and Schedules pages** leave it out; starting a workflow warns,
  *<project> runs its sessions on a host; workflows do not run there yet*.
- **onehand's tools** do not list or reach it ([control.md](control.md#the-tools)); a host
  session's agent gets no token.
- **The Telegram bridge** reaches only sessions whose project runs here.

## Offloaded projects

Code: `crates/core/src/host/offload.rs`, `crates/core/src/host/offload/`, `crates/app/src/offload.rs`, `crates/app/src/shell/offload.rs`, `crates/host/src/hub/`

A folder on this machine whose sessions run on a host, against a copy the host keeps, its
**mirror**. Its tree, editor, terminal and git stay this machine's.

- **This laptop has an id**, made once in `laptop-id` in the config directory and named in every
  hello. A mirror is its maker's: the host refuses another laptop anything in it, *<path> is
  offloaded from another laptop*; a path into the mirrors through a link or `..` is refused to all.
  A config directory synced between two machines makes them one laptop to the host.
- **The host keeps mirrors** at `mirrors/<laptop>/<name>` in its data directory, with
  `mirrors.json` naming each one's owner, key holder and generation. An unreadable `mirrors.json`
  refuses every mirror call and every prompt in a mirror, saying why in `host.log`.
- **The host says who holds the key.** It starts with the laptop; a prompt while the laptop holds it
  is refused in the session: *The laptop holds this project's code; send the prompt again to send it
  up first*. Each prompt moves the generation on. The key goes to the host whenever handed over,
  and back only while nothing works in the mirror (no turn, background work or subagent) and the
  generation is the one seen before copying back, so a prompt landing meanwhile keeps it there.
- **What travels:** what git does not ignore, then `.git`; an ignored file never travels alone. A
  non-UTF-8 name is refused, naming it; so is a folder that is not a repository's top with its own
  `.git` folder (a worktree's names a path here), or one holding another repository.
- **It goes with `rsync`**, by contents, not size and second. Up, what is gone here is deleted
  there and `.git` made exact; back, what the mirror lacks is deleted here and `.git` comes back
  deleting nothing, so a local-only commit keeps its objects. Missing: *rsync is not installed on
  this machine* / *on <host>*.
- **What went is remembered** (sizes, times, `HEAD`, refs, index, config, read *before* it goes up,
  so an edit meanwhile reads as a change). **The copy back checks first** and copies nothing when
  anything changed here, including a file never sent that the mirror carries. **An edit landing
  while it copies is put back** from `coming-back` in the project's storage over the host's
  version, and the copy stands stopped on those files, the box listing only them (nothing under
  `.git`). A `coming-back` a failed copy left files in stops the next copy, named, until the person
  has looked through and removed it. A backup copies the changed files, `refs.txt` when refs moved,
  and `.git/index` or `.git/config` when changed. The laptop keeps the key holder, last move and
  what stopped a copy in `offload.json` in `<config_dir>/projects/<stem>/`, beside `coming-back/`
  and `backups/`.

**Branch mirrors** run an offloaded project in branch mode: no key and no lock; the host's sessions
work on a branch of their own and code moves by git over the person's ssh.

- **Made empty, no key** (branch `onehand/<host>`): its prompts go through; handing a key over is
  refused, *<path> has no key; it works on a branch*.
- **Up, only a commit:** the laptop's `HEAD`, never the folder; uncommitted work and other branches
  stay. No commit is refused. The branch starts from it, or commits what was left and merges it in.
  A conflict is undone, naming up to ten files: *Merging this machine's commit into <branch> stopped
  on a conflict in: …; the host's branch is as it was*, or *…; the work left on the host's branch
  was committed first, and the branch is as it was after that*. A mirror off its branch or mid-merge,
  cherry-pick, revert or rebase is left and the update refused. Only a commit id is sent, never a
  name git could read as an option.
- **No agent works under a merge:** an update is refused while a session there works, and a prompt
  during one is refused, *The host's branch is being updated from the laptop; send the prompt again
  in a moment*.
- **A turn's end commits what it left** (*Work left at a turn's end*, as `onehand
  <onehand@onehand.invalid>`), so nothing waits uncommitted; the host's `.gitignore` keeps build
  output out. A mirror off its branch or mid-operation is not committed to, said in `host.log`.
  Git writes to branch mirrors go one at a time.
- **Back, only a remote-tracking ref** (`refs/remotes/onehand/<host>`, forced, no tags): never moves
  or refuses on the person's branch, adds no remote. The host needs git on its non-interactive
  `PATH`.

In the window:

- **Offloading converts the project in place.** *Offload to a host…* (a local project's rail and
  page menu) opens a form naming the host (menu as *Add a project on a host*'s). *Offload* checks
  `rsync` on both ends, attaches, asks for the mirror, sends the code, closes the sessions here
  (refused mid-turn; conversations stay among past ones) and keeps `offload` in the workspace file.
  The key stays here until the first prompt; a mirror the host already holds is not resent. New
  sessions open on the host.
- **The key on send.** A prompt while this machine holds the code waits for it to go up and the key
  to go over; a second press waits on the same send. A failure toasts, leaving the prompt in the
  composer and the key here; the manifest of code that went up is kept either way. With the key on the host the prompt goes at once.
- **The code comes back** at a turn's end here and every 30 s while the host holds it, the poll
  attaching by itself (never taking a held host; a refusal stands in the *On <host>* box until
  *Check again*). A stop keeps changes and key on the host; a refused hand-back keeps the key there
  and the next check copies again. Success says nothing.
- **The lock** holds while the host holds the key, while code goes up, and until what was kept is
  read: buffers read-only and *Save* writes nothing; shells and Neovim drop what is typed (paste and
  IME included); *New worktree…* and *Rename branch…* not offered nor taken; in every window holding
  the folder. An unreadable `offload.json` reads as the host holding the code, so a copy back stops
  rather than writes.
- **What it does not do** is what a host project does not, its Workbench aside: workflows, tasks,
  schedules, cutting a worktree, the check command, onehand's tools and the remote bridge reach only
  projects whose sessions run here.
- **Settling a copy back that stopped:** the page's box *Bringing the code back stopped* lists what
  changed. *Check again* checks as a turn end does: a file added and removed again, or deleted and
  restored, lets the code come; an edit undone still reads as changed. *Take the host's code…* asks
  first, naming the backup folder `backups/<date-time>`; yes checks once more, backs up what changed
  then (a list grown since is backed up whole), takes the host's code and hands the key back. A toast says where
  the backup is; a failure stands in the box. A file changed after the backup stays and stops the
  copy again: *Files changed here while the code came back; they stay as this machine has them*.
- **Send to <host>**, in a Files row's right-click menu, copies that file or folder (ignored files
  included) to the mirror, whoever holds the key. A toast says how it went; nothing is remembered.
- **Run here again**, only while this machine holds the code, lets host sessions go (they run on
  until they end) and clears `offloaded`; the mirror and `offload.json` stay, so a later offload
  sends only changes.

On a branch:

- **Picked in the offload form:** *Into this folder* (the default, with a key) or *On a branch*,
  kept as `offloaded_branches` (an older file reads as a mirror). It changes only by *Run here
  again* and offloading again; each way has its own mirror (`<stem>.branch`), so neither touches the
  other's code.
- **Offloading** attaches, asks for the branch mirror, pushes the last commit unless it started
  already, then fetches. No `rsync`; no commit is refused.
- **No key and no lock:** a prompt goes at once, nothing comes back by copy, `offload.json` untouched.
- **Fetched when it moved:** at a turn's end and every 30 s, an attached host is asked for the
  branch's commit and fetched only when it differs, then counted. A check never attaches; away, it
  counts what was fetched. The count is the page box's line and the rail's merge mark.
- **Update host from laptop**, in the *On <host>* box: refused while a session there works (*Wait
  for the sessions on <host> to finish*); pushes, has the host merge, fetches and counts. A failure
  stands in the box until an update lands; a check's own failure goes with the next check. Success
  says only the count.
- **Run here again** whenever not fetching or updating, leaving mirror, branch and ref as they are.
