# Document routing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** From a task, reach the owning section in two hops from AGENTS.md and the code from the section's first line, with a guard holding every route.

**Architecture:** One guard module scans the repository's own Markdown; every other task is a document edit the guard then holds. Each document edit records what moved in a ledger the final review reads.

**Tech Stack:** Rust tests in `crates/app` (std only, no new dependency); Markdown.

**Spec:** `docs/superpowers/specs/2026-12-04-doc-routing-design.md`

## Global Constraints

- One PR, branch `docs/doc-routing`, squash; title `docs: route from a task to its section and its code`.
- No product decision lost, no rule narrowed or widened, no pattern blurred; two differing copies of a rule are a conflict reported to the owner, never settled.
- Rule ids are never renumbered.
- Code never names a document in a comment (`code_never_cites_a_document`).
- AGENTS.md grows by at most ~300 words net.
- Every `.md` in English. `make fmt`, never bare `cargo fmt`.
- Ledger: `docs/superpowers/plans/2026-12-04-doc-routing-ledger.md`, one row per sentence removed or moved: old place, the sentence (abridged), new place or "conflict".

## Review Focus

- A heading renamed by a later task leaves a link pointing at the old slug: the anchor guard (Task 1) runs after every task.
- A `Code:` path that is a directory, or a glob in catalog.md (`parts*`): the path guard accepts a trailing `/` directory and skips tokens with `*`, `<`, `{`, `…`.
- A rule cited by id inside a fenced code block or a table cell: the id guard reads every line, fences included.
- A Not built item already in known-gaps with different wording: merged keeping both sets of clauses, ledger row "merged".
- A table conversion dropping an *Unless*: the ledger row for each converted paragraph lists its clauses and the reviewer ticks each against a cell.

---

### Task 1: The documents guard

**Files:**
- Create: `crates/app/src/guards/docs.rs`
- Modify: `crates/app/src/guards.rs` (add `#[cfg(test)] mod docs;` beside `words`)
- Modify: `docs/ui-patterns.md` (L-06's test name), `.claude/skills/ui/catalog.md` (short names in full), whatever else the guard finds

**Interfaces:**
- Consumes: `super::documents()`, `super::workspace_root()`.
- Produces: tests only.

Scope of the scan: `documents()` minus paths containing `/CHANGELOG.md`, `/.superpowers/`, `/assets/`, `/vendor/`, `/docs/superpowers/`.

- [ ] **Step 1: Write the helpers' unit tests and the four guards** in `docs.rs`:
  - `slug("Retry and Resume") == "retry-and-resume"`, `slug("`S-04` A change") == "s-04-a-change"`, `slug("A, b: c") == "a-b-c"`; duplicates in one file get `-1`, `-2` (`anchors(text)`).
  - `links("see [x](tasks.md#retry-and-resume) and [y](https://a)")` yields only the relative one.
  - `every_workspace_path_in_a_document_exists`: each backticked token starting `crates/`, `docs/`, `vendor/`, `.claude/`, `scripts/` without `*<{…` exists (a trailing `/` is a directory).
  - `every_relative_link_and_anchor_resolves`.
  - `every_test_named_as_a_checker_exists`: backticked snake_case words on a `Checked by` line and its continuation lines are `fn <word>` somewhere under `crates/` or `vendor/`.
  - `every_rule_id_is_defined_once_and_cited_ids_exist`: headings `#### X-NN` across all scanned docs are unique; every `\b[TCKLSW]-\d\d\b` cited is one of them.
- [ ] **Step 2: Run** `cargo test -p onehand --locked --lib guards::docs` — expect failures, at least L-06's `a_rows_facts_stand_whole_or_not_at_all` and catalog's short names.
- [ ] **Step 3: Fix each document the guard names** (L-06 to `a_rows_facts_stand_whole_beside_its_cut_name`; catalog paths in full). A failure that is a false positive narrows the guard's matching, with a comment saying why.
- [ ] **Step 4: Run** `cargo test -p onehand --locked --lib guards` — PASS; `make clippy CLIPPY_EXTRA="-- -D warnings"` clean.
- [ ] **Step 5: Commit** `test(guards): every route a document gives resolves`.

### Task 2: The index in AGENTS.md and `Code:` lines

**Files:** `AGENTS.md`, `docs/screens.md`, `DESIGN.md`, `docs/{tasks,workflows,board,hosts,control,schedules,agents}.md`

- [ ] **Step 1:** For each section that owns built behaviour, find its code (grep the section's labels and the app/core modules; read module headers), add `Code: \`path\`, …` as the first line under the heading (≤ ~5 paths). DESIGN *Components*: `Code: \`crates/ui/\``. Remove opening code paragraphs (as in workflows.md) once their paths are on sections; ledger rows.
- [ ] **Step 2:** In AGENTS.md *Where the rest lives*, replace the feature-documents bullet with the area table (Area | Owning section | Code), rows per the spec §2; keep the other bullets' sentences.
- [ ] **Step 3: Run** guards — PASS. `wc -w AGENTS.md` ≤ 2905.
- [ ] **Step 4: Commit** `docs: each section names its code, and an index by area`.

### Task 3: Rule ids as keys

**Files:** `DESIGN.md`, `docs/ui-patterns.md`, `.claude/skills/ui/SKILL.md`, `.claude/skills/ui/catalog.md`, any doc citing ids

- [ ] **Step 1:** Id index under DESIGN *How a rule reads* (T, C) and at ui-patterns' top (C-16…, K, L, S, W): grouped by the file's own sections, `id — title`, in the file's order.
- [ ] **Step 2:** Every bare id citation becomes `` `X-NN` (short title words) ``, except inside the indexes, rule headings, and runs of ids listed as a set where each already carries its words nearby.
- [ ] **Step 3:** SKILL.md's *Read* table: id ranges become situation rows naming 2–5 ids each (waiting state, removal, a row of parts, a dialog, a list page, a form, a key, a word, a colour or size, a control's variant); the sentence on guards says what they check (English, citations, and now routes, checkers and ids).
- [ ] **Step 4: Run** guards — PASS. **Commit** `docs(ui): rule ids are keys; the skill routes by situation`.

### Task 4: Not built into known-gaps

**Files:** `docs/{tasks,workflows,board,hosts}.md`, `docs/known-gaps.md`, `AGENTS.md`

- [ ] **Step 1:** Move each item, wording kept, into *Runs* (tasks, workflows), *Boards and issues* (board), *Hosts and builds* (hosts' pointer sentence just goes); merge with an existing item keeping both clause sets. Delete the sections. Widen known-gaps' opening and AGENTS.md's one-line description to "by choice or not yet". Ledger rows.
- [ ] **Step 2: Run** guards — PASS. **Commit** `docs: every not-built item is a known gap`.

### Task 5: A new setting, owned by Settings

**Files:** `docs/screens.md`, `AGENTS.md` (Telegram item links), feature docs where they restate the general rule

- [ ] **Step 1:** Read `crates/core/src/config.rs`, `config/drive.rs`, `config/state.rs`, `config/workspace.rs`, `crates/app/src/settings.rs` and its pages; write *A new setting* under `## Settings`: a table Kind of setting | Stored in | Changed by (drive) | Default when absent, then lines for the nav page, saving (S-04 to S-06 with names) and secrets (never in `onehand.toml`; Telegram's specifics stay in AGENTS.md, which links here). Every cell verified in code; ledger.
- [ ] **Step 2: Run** guards — PASS. **Commit** `docs: where a new setting goes`.

### Task 6: One owner per rule

**Files:** `CONTEXT.md`, `DESIGN.md`, `docs/*.md`

- [ ] **Step 1:** Inventory duplicates (start: Retry snapshot / *Retry with current settings*; composer in DESIGN *Layout* vs screens; saving). Grep each rule's key words across the scope; ledger every copy with owner and verdict (same → link; adds a clause → move clause to owner word for word; differs → conflict).
- [ ] **Step 2:** Replace same-meaning copies with links to the owning section. Collect conflicts for the owner; do not edit them.
- [ ] **Step 3: Run** guards — PASS. **Commit** `docs: each rule stated where it is owned`.

### Task 7: Tables

**Files:** `docs/screens.md`, `docs/tasks.md`, `docs/workflows.md`, others found

- [ ] **Step 1:** Convert `/clear` (screens#composer), the Retry dialog (tasks#retry-and-resume), Hosts in Settings, and overlong cells of workflows' launch-failure table; rows are situations, columns condition / what the person gets / exception. Ledger lists each source clause against its cell.
- [ ] **Step 2: Run** guards — PASS. **Commit** `docs: conditions read as tables`.

### Task 8: Measure, review, close

- [ ] **Step 1:** Retrace the three sample tasks from AGENTS.md; record hops and words read against the spec's table.
- [ ] **Step 2:** Fresh review agent: the diff `main...HEAD`, the ledger, the spec's anti-goals; it reports lost decisions, narrowed/widened rules, blurred patterns, dead routes. Fix or bring conflicts to the owner.
- [ ] **Step 3:** `cargo test -p onehand --locked --lib guards`, `make lint` — PASS.
- [ ] **Step 4:** Remove the spec, this plan and the ledger; commit `docs(superpowers): the routing pass is done`; push; open the PR (plain-text body summarizing the ledger, the measurements, the conflicts).
