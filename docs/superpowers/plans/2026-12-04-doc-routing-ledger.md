# Ledger: every sentence removed or moved

| Old place | Sentence (abridged) | Now |
|---|---|---|
| workflows.md, opening | "The code is under `crates/core/src/workflow/` … the page `crates/app/src/workflows_page.rs`. Each module's header says how it is built." | paths on its sections' `Code:` lines; the header sentence is AGENTS.md's index lead |
| tasks.md, opening | "The code is `crates/core/src/task/` and `crates/app/src/task/`; each module's header says how it is built." | same |
| board.md, opening | "Its rules are core's (`board::model`, `board::flow`, `board::line`, `board::offers`), decided by `BoardDrive`." | kept as "Its rules are core's, decided by `BoardDrive`."; modules on `Code:` lines |
| AGENTS.md, known-gaps bullet | "what this build deliberately does not do yet" | "what this build does not do, by choice or not yet" |
| AGENTS.md, Telegram token | "which settings write into and people paste into reports" | screens.md#a-new-setting, the credential row; AGENTS links |
| known-gaps.md, opening | "What this build does not do yet … What workflows, tasks and boards do not do is at the end of workflows.md, tasks.md and board.md." | "by choice or not yet"; the pointer goes with the sections |
| tasks.md, Not built | three items | known-gaps *Runs*; "No cap…", "No arbitrary commands…", "No plain sessions on the Tasks page" (the heading's "not built" now in the words) |
| workflows.md, Not built | "A run takes its steps in a straight line …" | known-gaps *Runs*, unchanged |
| board.md, Not built | ten items | known-gaps *Boards and issues*; "No Agent or Command columns", "Never several runs at once on one issue", the rest unchanged |
| hosts.md, Not built | "Every step of the design is built; what each leaves out is in known-gaps.md." | removed: known-gaps is routed from AGENTS.md |
| screens.md, Settings ▸ Hosts | the bullet of each host's facts and actions | a table, every clause in a cell; *Add a host* sentence above it |
| CONTEXT.md, Retry | "It starts at the first step it cannot carry over … counts its misses from zero. A finished or dismissed task can be retried from its detail, and is live again." | every clause is in tasks.md#retry-and-resume's table and prose; CONTEXT links there |
| ui-patterns.md, L-06 | checker `a_rows_facts_stand_whole_or_not_at_all` | `a_rows_facts_stand_whole_beside_its_cut_name`, the test's name now |
| ui skill, *Read* table | rows by id range | rows by situation; every id of the old ranges is in a row |
| ui skill, check step | "guards, which reads the documents" | what the guards hold, named |

## Conflicts for the owner (not settled)

Copies that say something other than their owner; left as they are.

1. A next run's refusals: tasks.md#retry-and-resume adds "work with another branch checked out"; workflows.md (owner) does not.
2. Giving up a place: tasks.md says also "or thirty seconds pass"; workflows.md does not.
3. *Needs attention* and finished: CONTEXT leaves out *out of time* and *taken over*, which tasks.md lists.
4. Step limit: workflows.md counts per project in one place and per repository and workflow id in another; CONTEXT follows the first.
5. A service restart: CONTEXT waits for no session mid-turn; hosts.md also for no terminal open.
6. The key's lock: CONTEXT says while the host holds the key; hosts.md also while code goes up and until what was kept is read.
7. Missed schedule times: CONTEXT says once for the times missed; schedules.md says once, or skipped, as the schedule says.
8. Built-in agents: CONTEXT names Claude Code and Codex; agents.md also Copilot.
9. Removing a host: screens.md says refused while a project uses it; hosts.md and known-gaps say while a project of an open window runs or builds on it.
10. Removing a worktree: screens.md (the project page) lists other refusals than tasks.md; may be another removal path.

## Duplicates kept

Short restatements of a rule in another feature's context (a board's task runs unwatched "like a
schedule's", "Nothing resumes by itself"), glossary definitions that repeat their owner's words,
and DESIGN rules that ui-patterns applies are kept: a link would save a line and cost the reader
the sentence where they need it.
