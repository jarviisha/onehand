# Schedules

Work onehand starts by the clock, while it runs. A schedule names a project, what it starts there,
the agent and how it runs, what its agent may use of onehand's tools, and when, as a cron
expression. Every start is a task like any other: on the Tasks page, through the queue, driven off
screen.

- **Only while onehand is open.** No background process, no system cron: a time that came while
  onehand was closed runs once when it next opens, or is skipped, as the schedule says. A schedule
  whose project no window holds waits until one does.
- **Onehand answers a card only at a level a person set.** A schedule runs at its *Permissions*
  (*Manual* when it names none), as a person's session does; an approval always waits for a person.

## The file

Code: `crates/core/src/schedule.rs`, `crates/core/src/schedule/cron.rs`, `crates/app/src/schedules_page.rs`, `crates/app/src/schedules_page/`

`<config dir>/schedules.toml`, one `[[schedule]]` each, read again at every look, so a hand edit
holds from the next one. The *Schedules* page on the rail lists them (filtered by project) and
switches each on or off; switched on, nothing due before then is caught up. *New schedule* and a
row open the form that makes, edits and deletes one; its save patches the file by id, through the
clock's writer. Deleting one keeps the tasks it started.

```toml
[[schedule]]
id = "1792731416478576221"
name = "Nightly code review"
project = "/home/me/code/app"
on = true
when = "0 9 * * *"
agent = "Claude Code"       # left out: the first agent
permissions = "allow-edits" # left out: manual; or auto, bypass
plan = true                 # left out: off
tools = ["list_issues", "create_issue"]
labels = []                 # given to every issue it writes
missed = "run_once"         # or "skip"
overlap = "skip"            # or "queue"

[schedule.options]
model = "opus"

[schedule.starts]
kind = "prompt"             # or kind = "workflow", workflow = "<id>", title = "...", body = "..."
prompt = "/review the codebase; call list_issues first, then create_issue for each new problem"
```

The clock keeps beside them `on_since` (when it was switched on; one switched on by hand without it
counts from when onehand opened), `last_fired`, and `said` (a skip or a failed start, from the last
look).

**When:** a five-field cron line, as `crates/core/src/schedule/cron.rs` reads it. The machine's
time zone; across a daylight-saving change a time can come twice or not at all.

## The page

A project picker, then a row per schedule with its switch, read every minute. A row's text opens the
form; *+ New schedule* refuses with no project. The form's back, and Esc, ask first over changes;
problems stand along its foot, none on an untouched new form.

## The clock

Code: `crates/app/src/schedules.rs`, `crates/core/src/schedule/drive.rs`

One look five seconds after start, then every minute, over every schedule switched on whose project
a window holds (the first such window). A look waits while the last is under way, and starts what
is due one at a time, in file order.

| It comes to | What happens |
|---|---|
| nothing due since it last fired or was switched on | nothing |
| due, its last task not queued, running or waiting | it starts |
| due while onehand was closed | it starts once, however many times missed, or is skipped (`missed = "skip"`) |
| due while its last task is still queued, running or waiting | skipped (`overlap = "skip"`), or starts once that task is done (`overlap = "queue"`) |

Anything but nothing moves `last_fired`, so a due time fires once; a skip is said in `said`. The
clock writes only those two, onto the file as it then is, so a hand edit during a look stands. A
time held for a schedule then switched off is let go.

## A start

Code: `crates/app/src/schedules.rs`, `crates/app/src/control/start.rs`, `crates/core/src/schedule/drive.rs`, `crates/core/src/task/tasks/off_screen.rs`

- **A prompt** runs as a task of a one-agent-step workflow, *Prompt*, the schedule's prompt its
  brief (a skill is used by naming it there), on the project's checkout. It is said as a prompt:
  its row and strip name *Prompt* once, never its step, its transcript tells no step, and it ends
  *Done*, or *Stopped* with why.
- **A workflow** runs the library's workflow of that id on the schedule's title and body, on the
  checkout or a worktree as the workflow says. A worktree it cuts is recorded in the project's
  worktree folder, as the launcher's is, and its session runs on the project's row without moving
  the rail's selection (which *Run on* offers first).
- **The agent** is the schedule's for every step naming none; **its level, plan and settings** fill
  every agent or review step's unset ones, setting by setting. A step naming its own agent takes
  none of them; a review naming no agent takes them. What
  blocks the launcher's *Run* blocks it, in the preflight's words.
- **Its tools and labels** are copied onto the task and given to every session of it, a Resume or
  Retry included ([control.md](control.md)); editing or deleting the schedule never widens what an
  earlier task may do.
- **A start that cannot go** says why in `said`, and on the desktop once per reason, and tries again
  at its next time; the schedule is never switched off by itself. A task that waited for its place
  and cannot start when its turn comes ends failed, saying why on its row and the desktop.
- **Its task** reads *<schedule> · <workflow>* on the Tasks page; a desktop notification names the
  schedule and how it ended.
- **A run that ends done closes its session**: it leaves the rail, its conversation, named for the
  task, under past conversations. One that needs attention, failed or was stopped stays. A session
  whose conversation is on screen stays open; one behind a page (Tasks, Settings, any other) is not
  on screen and closes, and leaving the page shows the project's next session, or its page when
  none is left. Nothing else is shown and the caret stays where it was.
