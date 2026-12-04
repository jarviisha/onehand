# Document routing: from a task to its section and its code

## Intent

PR #504 halved the documents. This pass makes them easy to route through: from a task such as
"change the composer", "add a setting" or "change what Retry does", an agent reaches the section
that owns the rule and the module that builds it without reading whole documents. Each rule has
one owner and every other place links to it. Long paragraphs that hold several conditions become
tables.

Measured on `main` at 45a35923, before this pass, the three sample tasks cost:

| Task | Read before reaching the content | Then read | Actually needed | What is missing |
|---|---|---|---|---|
| Change the composer | AGENTS, CONTEXT, `ui` skill, catalog: ~10k words | `screens.md#composer`, DESIGN *Layout* and *Transcript*, ui-patterns by id, known-gaps *Rail, transcript and composer*, one gotcha, `control.md`/`workflows.md` for the `+` menu: ~5-6k | ~1.5k | no section names `crates/app/src/chat/composer.rs` or the core rules it calls |
| Add a setting | same ~10k | `screens.md#settings`, ui-patterns *Forms* and S-04 to S-06, `drives.md`, three code headers, AGENTS' Telegram rule, feature docs' own settings: ~6-8k | ~1k | no owner for where a setting is stored, its default, how it saves, a secret |
| Change Retry | same base, plus a grep over 9 files | `tasks.md#retry-and-resume`, ~18 mentions in `workflows.md`, board, control, schedules, known-gaps: ~4-5k | ~1k | the snapshot rule is stated in three documents; no document names `crates/app/src/shell/retry.rs` or its drive |

The whole set holds 18 links with an anchor; most cross-references are a file name in backticks.

## Goals

- A task reaches its owning section in at most two hops from AGENTS.md, and its code from that
  section's first line.
- Every rule has one owning section; any other place that needs it links there.
- Every `Not built` list lives in `docs/known-gaps.md`.
- The question "where does a new setting go" has one owner: `docs/screens.md#settings`.
- Paragraphs with three or more conditions leading to different outcomes are tables.
- Routes cannot rot silently: a guard fails on a dead code path or a dead anchor.

## Non-goals

- No split of `docs/ui-patterns.md`: the 800-line limit is for code, and the id index plus routing
  by situation reach a rule without reading the file.
- No change to the `ui` skill's review policy (a lighter path for small changes, host-neutral
  wording): a separate PR, its own decision.
- No `look` rule moved to a test, and no known gap closed: code work, separate PRs.

- No further cut in word count for its own sake; the count may rise slightly.
- No product behaviour change, and no contract changed to fit the code. A conflict found on the
  way is reported to the owner, not settled.
- `workflows.md`'s *Checking it by hand* stays as it is.
- ui-patterns and CONTEXT get no `Code:` lines (see below).

## Anti-goals (a failure even if every check passes)

- A product decision disappears (as nearly happened in #504).
- A rule is narrowed or widened when it moves or becomes a table (T-26 lost "just to make a group
  visible" in #504). Every condition and exception of the prose survives in the table.
- A pattern is blurred by regrouping (Board filed as a column page in #504).
- Two copies of a rule that **differ** are merged by picking one: that is a conflict for the owner.

## Approaches

| Approach | Trade-off |
|---|---|
| A. An index table in AGENTS.md | always in context, no search; every session pays for it and it drifts |
| B. A `Code:` line heading each section | the route sits beside the rule and greps both ways; many edits, rots on a rename |
| C. Routes inside the `ui` skill or a new skill | loaded on demand; misses non-UI work (Retry, settings storage) and hosts that load no skills |
| D. A guard over routes | holds A and B against rot; one more guard |

**Chosen by the owner (2026-12-04): B + D with a small A, in one PR.** C is dropped.

## Design

### 1. The `Code:` line (B)

The first line under a heading, before the prose:

```markdown
## Composer

Code: `crates/app/src/chat/composer.rs`, `crates/core/src/completion.rs`, `crates/core/src/chat/drive.rs`
```

- Workspace-relative paths in backticks, comma-separated; a directory ends in `/`. Paths only,
  no item names, so the guard can check them.
- Names the view or carrier in the app or a feature crate and the model and drive in core: what
  someone changing this section's behaviour must open. At most about five paths; a section that
  needs more is split or points to a directory.
- Placed on every `##`/`###` section that owns built behaviour in `docs/screens.md`, the feature
  documents (`tasks`, `workflows`, `board`, `hosts`, `control`, `schedules`, `agents`) and DESIGN's
  *Layout*, *Transcript* and *Components*. A sub-section inherits its parent's line unless it
  needs other code.
- Not on `docs/ui-patterns.md` (its rules apply everywhere; catalog.md maps builders), CONTEXT,
  `drives.md`, `known-gaps.md`, `rules-and-gotchas.md`. DESIGN's *Components* gets one line,
  `crates/ui/`, since its rules apply everywhere as ui-patterns' do.
- A feature document's existing opening code paragraph (as in `workflows.md`) becomes its
  sections' `Code:` lines and is removed.
- Documents pointing at code is already allowed; code still never cites a document.

### 2. The index in AGENTS.md (A)

*Where the rest lives* keeps its sentences on the binding documents (CONTEXT, DESIGN, screens,
ui-patterns, the `ui` skill, drives, rules-and-gotchas, known-gaps, the terminal rule) and its
feature-document bullet becomes a table of about twenty rows by **area**, not by task:

| Area | Owning section | Code |
|---|---|---|
| Composer, pinned cards | [screens.md#composer](docs/screens.md#composer) | `crates/app/src/chat/composer.rs` |
| A setting, new or changed | [screens.md#settings](docs/screens.md#settings) | `crates/app/src/settings.rs`, `crates/core/src/config.rs` |
| Retry and Resume | [tasks.md#retry-and-resume](docs/tasks.md#retry-and-resume) | `crates/app/src/shell/retry.rs` |
| … | | |

Rows to cover at least: title bar, rail, agent pane header, transcript, composer, docks and the
Workbench, terminal, each page without a session (workspace, project, tasks, workflows, board,
schedules, issues), Settings and a new setting, the keymap, palette and tokens, tasks and
Retry/Resume, the workflow engine, hosts and builds, control and the socket, the remote bridge,
agents' config. Budget: AGENTS.md grows by at most ~300 words net.

### 3. The guard (D)

A new module beside the existing guards (`crates/app/src/guards/`), with the guards' own bar in
its doc comment: links and paths moved by #504 and by every later split go stale with no signal.
It scans the `.md` files at the workspace root, under `docs/` and under `.claude/`, naming no
document in code. It skips history and archives, so renaming a heading never forces an edit to
them: `CHANGELOG.md`, `.superpowers/`, `assets/`, `vendor/`, `target/`, `localDocs/`.

- every backticked workspace path (`crates/…`, `docs/…`, `vendor/…`) anywhere in the scanned
  documents exists, the `Code:` lines and the index's `Code` column included; catalog.md's short
  names (`image_view.rs`, `rows.rs`, `metrics.rs`) are written in full first;
- every test or guard named after `Checked by:` is a `fn` under `crates/` (today L-06 names
  `a_rows_facts_stand_whole_or_not_at_all`, renamed `a_rows_facts_stand_whole_beside_its_cut_name`);
- every rule id (`T-`, `C-`, `K-`, `L-`, `S-`, `W-` and two digits) heads exactly one rule, and every
  id cited anywhere heads one;
- every relative Markdown link resolves to an existing file, and its `#anchor`, if any, to a
  heading of that file under GitHub's slug rules (lower case, punctuation other than `-` and
  space dropped, spaces to `-`, duplicates suffixed `-1`, `-2`).

The section anchor is the heading, so a heading named in the index or linked is renamed only
with its links, which the guard enforces.

### 3a. Rule ids: a key, not a route

The ids stay as they are, never renumbered: they survive a reworded title, PRs and reviews cite
them, and the guard can check them. They stop being how a reader finds a rule:

- **Cited with a short name.** Every citation of a rule in the documents and the `ui` skill reads
  the id and a few words of its title: "`S-14` (waiting that ends at once never shows)".
- **The `ui` skill routes by situation.** Its *Read* table's id ranges ("`K-09` to `K-32`")
  become rows of situations, each naming the two to five rules it touches, e.g. adding a waiting
  state: `S-02`, `S-03`, `S-14`; adding a removal: `S-13`, `W-08`, `W-09`.
- **An id index, grouped by topic, with titles**, heads DESIGN's rules and ui-patterns, so an id
  out of number order (`S-14` beside `S-03`, `W-11` before `W-07`) is found without a scan.
- The skill's sentence that the guards "read the documents" says what they check.

Scope: CONTEXT, DESIGN, the docs under `docs/`. AGENTS.md's one-line Invariants, Rules and
Gotchas, and the `ui` skill, keep their summaries on purpose: AGENTS.md is always in context and
already says its lines are one each with the reasons elsewhere, and the skill applies rules by id.
They are checked only for a summary that disagrees with its owner, which is reported.

The builder takes an inventory of rules stated in more than one place, and for each picks the
owner by AGENTS' authority (CONTEXT for words, DESIGN and screens for the UI, the feature document
for its behaviour), keeps the rule there and replaces the other copies with a link to its
section. Known cases to start from:

- Retry keeps the run's snapshot; *Retry with current settings* runs the newest version: owner
  `tasks.md#retry-and-resume`; copies in `workflows.md` (around lines 140, 188, 385, 471, 520,
  578) and CONTEXT (the term stays, the behaviour links).
- The composer: DESIGN *Layout* defines the region; `screens.md#composer` owns what it holds.
- Saving behaviour: ui-patterns S-04 to S-06; other documents link.

A copy that says something its owner does not is either a decision to move into the owner,
word for word, or a conflict for the owner. Never silently dropped.

### 5. `Not built` into known-gaps

The `## Not built` sections of `tasks.md`, `workflows.md`, `board.md` and `hosts.md` move into the
matching sections of `docs/known-gaps.md` (*Runs*, *Boards and issues*, *Hosts and builds*), each
item's wording kept, then the sections are deleted. An item that already exists in known-gaps is
merged keeping every clause of both. Several board items are permanent decisions ("No agent runs
the board"), not gaps: their "never" wording is kept as written, and known-gaps' opening sentence
is widened to say it holds what this build does not do, by choice or not yet, and AGENTS.md's
one-line description of known-gaps with it.

### 6. A new setting: `screens.md#settings`

`## Settings` gains a part, a table where it helps, that owns the decisions for adding a setting,
each verified against the code before it is written:

- which page of the nav it belongs on;
- where it is stored: `onehand.toml` (global), the project's file, the workspace, or state, and
  which drive changes it;
- its default when the file omits it (the tolerance in `crates/core/src/config.rs`'s header);
- how it saves: link S-04 to S-06;
- a secret is never in `onehand.toml`: the general rule moves here, and AGENTS' Telegram item keeps
  the Telegram specifics and links to it.

Feature documents keep their own settings' meaning and link here for the rest.

### 7. Tables

A paragraph or bullet holding three or more conditions that lead to different outcomes becomes a
table whose rows are situations and whose columns are the condition, what the person gets, and
the exception. Every clause of the prose appears in a cell. Known cases:

- `screens.md#composer`, `/clear`: mid-turn, a run working, leading workers, the agent's own `clear`.
- `tasks.md#retry-and-resume`, the Retry dialog: blocked, warned, what it keeps, per source.
- `screens.md#settings`, Hosts: each host state and the actions it offers.
- `workflows.md`, the launch-failure table: overlong cells split.

Others found while editing follow the same test.

## Safeguards in the PR

- One PR, branch `docs/doc-routing`, one commit per part: convention and guard; index; `Code:`
  lines; rule ids (index, citations, skill routing); known-gaps; settings; one owner; tables; removal of this spec and the ledger.
- A ledger of every sentence removed or moved and where it lives now is kept at
  `docs/superpowers/plans/2026-12-04-doc-routing-ledger.md` and removed with this spec in the
  last commit. The PR body stays plain text (house style) and summarizes it in bullets.
- An independent review agent gets the diff and the ledger, and checks each row for a lost
  decision, a narrowed or widened rule and a blurred pattern.
- Before opening the PR, the three sample tasks are traced again and their hops recorded in the
  PR body.
- `cargo test -p onehand guards` and `make lint` pass.

## Left to the builder

- The exact rows of the index and the exact paths of each `Code:` line, read from the code.
- Whether a sub-section needs its own `Code:` line.
- Further duplicate rules and further tables found while editing, by the tests above.
