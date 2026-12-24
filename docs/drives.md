# Drives and carriers

How onehand keeps what it does apart from how it is drawn. The model says what is true; a
**drive** decides what happens next; a **carrier** carries that out in one front end; the UI
draws. A new front end rewrites its UI and its carriers, and keeps every drive, the model and
their tests.

This is the standard all code follows: rules and what happens next both live in core, with no
exceptions. What a front end still keeps, and why, is in [known-gaps.md](known-gaps.md).

## The layers

| Layer | Where | Knows | Must not know |
|---|---|---|---|
| Model | `crates/core` | itself | anything above it, the clock, I/O |
| Drive | `crates/core`, beside its model | the model | I/O, threads, timers, a runtime, GPUI |
| Carrier | each front end (GPUI's are in `crates/app`) | drives, the front end | what happens next |
| UI | `crates/app`, `crates/ui`, the Workbench modes' views | everything below, to read | the order of anything |

The drives are the `*Drive` types in `crates/core/src` (`grep -rn "pub struct .*Drive" crates/core/src`);
each module's header says what it decides and names its carrier.

## Rules

### 1. Every change to application state goes through a drive

No exceptions, not even a change that only forwards to the model: an exception list is a judgement
every contributor makes differently, and a feature that gains I/O later changes inside its drive
while its callers stay. Telling is a session's too: which signal is news, its row's badge and
where it is said are `SessionDrive`'s, which asks where the person is (`Effect::Look`, answered at
once by `Input::Seen`). `SessionDrive` hands out no mutable `Chat`. No drive changes another
drive's model (rule 10).

### 2. Reads go to the model

A drive derefs to its model (`SessionDrive` to `Chat`) and re-exports no getters: a forwarding
getter buys nothing, and hundreds would bury the drive.

### 3. Application state and view state are told apart by what they mean

**Application state** is a fact about the work; **view state** is how one viewer looks at it. Ask,
in order:

1. Does changing it change what onehand does (a prompt sent, a step woken, a file written, an
   outcome, something told to a person)? Application state.
2. Must two front ends showing the same session agree on it? Application state. A scroll position
   may differ per window, so it is view state.
3. Is it set by a rule (application state) or by the viewer's looking: focus, what is on screen or
   open (view state)?

**Persistence is a separate axis**: view state may be kept across restarts in the front end's own
store, which no drive reads; application state may live in memory only (a turn running, a card
waiting).

**A view fact that behaviour depends on enters as an input**; the UI keeps owning it (whether the
composer still holds a sent prompt's words comes back as `Input::CodeSent { still }`). A drive
keeps no view state.

| Application state | View state |
|---|---|
| a queued prompt, a card and its answer, a setting, a session's name, a run's step, the agent's picks | which sections, turns, blocks, tools and thoughts are open; scroll positions; focus; parsed markdown and decoded images |

### 4. The shape of a drive

```rust
// Commands, from the UI, the remote bridge, onehand's tools or another drive's link: methods.
fn prompt(&mut self, text: &str, staged: &[StagedAttachment], origin: Origin, code: Code, now: Now)
    -> (Intake, Vec<Effect>);
// What the world reports back: one `Input` enum.
fn handle(&mut self, input: Input, now: Now) -> Vec<Effect>;
// A stream, one event at a time, and the end of the batch it came in.
fn apply(&mut self, event: AcpEvent, now: Now) -> (Vec<Effect>, Next);
fn end_batch(&mut self) -> Vec<Effect>;
```

- **Commands are methods**, returning what the caller needs at once and effects for the rest. The
  sender is an argument (`Origin`); what differs by sender is one table inside the drive.
- **Reports are an `Input`**: effects' answers, timers, a stream's end. Replaying inputs gives the
  same effects.
- **A stream is folded one event at a time.** Where a batch may end is behaviour (`Next`); how many
  events a batch takes is the carrier's cap.
- **Effects are ordered.** "A, then B once A answers" is A now, B on A's input.
- **A drive never reads the clock** (`a_drive_reads_no_clock_and_touches_no_disk` holds a
  `drive.rs`). A wait is an `Arm` effect answered by `Elapsed`; the time is
  handed in as `onehand_core::Now` (wall seconds and an instant), read by the carrier with
  `Now::read`. A new thing's name is handed in too, never minted inside (an Editor tab's id with
  the read's answer, a task's with its command).
- **Our own enums are matched whole.** A drive, a link and their tests name every variant of a
  workspace enum, with no `_`, `other` or binding arm, `matches!`, `if let` or `let … else` letting
  the rest through, so a new variant is a compile error wherever it must be decided. A router lists
  what it hands on. A read many places share is matched once, beside its enum
  (`AcpEvent::ends_stream`).
- `Effect` and `Input` need not be `Clone` or `PartialEq`.

### 5. A late answer is handled as its effect declares

An answer can come after the drive moved on, while the act it answers still happened. Each
answered effect's doc declares which its late answer gets:

| Late answer | When | Example |
|---|---|---|
| **Drop** | the act left nothing behind | the quiet wait, superseded (`Arm`/`Elapsed`) |
| **Record** | the act happened and must be known | a failed save handed to the next; code that went up is up |
| **Clean up** | the act left a resource nobody holds | a temporary file, a started process |
| **Await** | something stays held until the act ends | a command called off frees its place only when it exits |

- Only a *drop* answer needs a token; a *record* answer carries what it is about.
- Calling an act off is its own effect, never standing in for the answer that says it is over.
- Closing honours answers on their way: a session closed or restarted with a save in flight writes
  the whole transcript instead, and the store drops lines of any save built before that write.

### 6. A failure is an input

Every effect that can fail is answered with a `Result`. What a person is told is a signal the drive
gives (`Signal::SaveFailed`), said once at the edge of a run of failures; the words and where they
appear are the front end's.

### 7. A carrier carries out, and decides nothing

A carrier holds its drive, pumps a stream into it, carries out its effects in order, reports each
result back, and defers what would update another entity or one already being updated. Nothing
else: an `if` about what happens next in a carrier is a rule in the wrong place.

When effects need more than one part of a front end, the carrier keeps its drive private and
changes it only through its own commands (`ChatSession::drive`); a command whose answer is partly
another part's (the pane's share of `prompt`, `code_sent`, `seen`) hands that share back as a
must-use type, and a caller carrying effects after an update of its own borrows the drive with
`lend`. Every effect is carried exactly once.

### 8. The compiler holds the rule

A model's mutators are `pub(crate)`, so only core's drives call them; core exports drives and the
model's read side. `Chat::submit` from the app does not compile, and `dead_code` finds a mutator no
drive uses. A model's fields are `pub(crate)` behind read accessors (`Task`, `LocalIssue`), set up
in tests through the `test-support` feature; a drive keeps its state in private fields or derefs
to its model without `DerefMut`. A schedule is the file's data: what the clock or a switch writes
onto it is decided by core's functions the carrier runs in its writer (`schedule::merge_looked`,
`schedule::switch`). A model a drive takes over makes its mutators `pub(crate)` in the same change.

### 9. A drive sits beside its model

A drive is `drive.rs` beside its model in core (`core/src/chat/drive.rs`), or in the model's own
file where the two are one (`task/tasks.rs`, `config/recents.rs`, `workbench.rs`). The repository is
cut by feature; there is no `application/` folder.

### 10. Drives meet in a link

A drive never holds another. Where one's effects become another's commands, and its signals
another's inputs, is behaviour: a GUI-free core module, tested with the real drives on both sides.
The links are core modules named `link` (`grep -rn "mod link" crates/core/src`). A GPUI subscriber routing between drives is a rule in the wrong place.

Two drives with different owners (a window's and the process's) that cannot meet in one call are
joined by the carrier holding one lending it (`Shell::with_workspace`), or one carrier carrying the
other's command. No hub holds every drive; one is considered again only on a concrete need.

Whole flows are tested across links in `task::flows`, every drive real and a harness playing the
front end with core's blocking bodies on a scratch repository. An effect a flow is not built to
reach (a command, the forge) fails the harness; one with nothing to do there (a write of no
consequence, a clock, a redraw) is passed over.

**A drive reads another drive's model, and never changes it.** The run's drive reads its session's
`Chat` and decides the picks to put in force; the link makes them through `SessionDrive::pick`
before anything else reaches the run. A run's commands are `pub(crate)`, so a front end needs the
link; joining it with the right session is still the carrier's to get right.

### 11. Every carrier is tested against its contract

A few tests per carrier, beside it (`<carrier>/tests.rs`), with a fake source of events and GPUI's
test context where the carrier is GPUI's. They check that:
- effects run in the order given, each exactly once;
- every failure reaches the drive, none swallowed;
- each late answer gets the handling its effect declares;
- after a session closes, nothing of it stays running and no effect runs for it;
- deferred work runs after the update that asked for it, never inside it.

Not built for every carrier or check; what is still untested is in [known-gaps.md](known-gaps.md).

### 12. A model does no I/O and reads no clock

A model changes itself and answers; it sends and writes nothing and is told the time. `Chat`
queues what goes to its agent, handed on by its drive as `Effect::Request`. One exception: the
save `Chat`'s drop writes synchronously when a session closes.

## A new feature

Before any GPUI code is written:

1. Name the application state the feature adds, and check it against rule 3.
2. Pick the drive it belongs to, or add one beside its model.
3. Write its commands, inputs and effects in core, and their tests. Declare each answered
   effect's late answer (rule 5).
4. Carry out its effects in a carrier, add no rule there, and give the carrier its contract
   tests (rule 11).
5. Draw it.

A feature whose drive method only forwards to the model still does steps 2 and 3. A view that only
shows what is on disk, or runs a program, holds no application state and gets no drive: the Files
tree and the Markdown reader, what is open being the viewer's, and Neovim, one program per project.

## Moving behaviour into a drive

Behaviour found outside a drive is moved, not left beside it:

1. Write characterisation tests of what it does today first: in core where the logic already is,
   in the app's `#[cfg(test)]` modules, or on a real shell (`shell::rig`) where it needs one.
2. Move it. A move changes nothing a person sees unless it says so, and what it changes on
   purpose goes into the changelog.
3. A bug the move finds is fixed in a commit of its own, its test red first.

**Who holds a drive**: what draws it (`ChatSession` holds a `SessionDrive`), or, when it is one
for the process, the front end's process-wide state (`Shared`, a global).
