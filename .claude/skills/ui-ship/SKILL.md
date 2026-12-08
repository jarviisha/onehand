---
name: ui-ship
description: Use when the owner, in any language, approves a UI trial after its handover ("/ui-ship", "approved", "keep it", "ship it"), or asks to finish, commit or open a pull request for a UI trial.
---

# UI ship

A trial (`ui-try`) ran the fast checks only. Approval by eye settles the look; it proves nothing
the checks hold. Finish the change as the `ui` skill's *Finishing*, *Implementation changes*
says, whole. Its exemptions still hold: a small or a storybook-only change takes no review.

1. Read the diff against main and take out what a later round replaced.
2. Put each new test's fault back and watch it fail, then restore it.
3. Run the full checks: `cargo test -p onehand --locked`, `cargo test -p <crate> --locked` for
   every other crate touched, `cargo test -p onehand-storybook --locked` when `crates/ui`
   changed, `make clippy CLIPPY_EXTRA="-- -D warnings"`, `make fmt`. A test
   that fails outside the diff is run alone again before it is called flaky, and named.
4. Have the code reviewed as the `ui` skill's *The code review* says; fix its findings. A trial
   is uncommitted, so the reviewer gets the working tree: `git add -N` each new file, then
   `git diff main -- crates .claude docs DESIGN.md AGENTS.md GLOSSARY.md`.
5. Carry the documents, as *Finishing* step 3 says.
6. Report and hand over as the `ui` skill says, naming what the owner already approved by eye.
7. Branch, commit and open a pull request only when the owner asks; the `house-style` skill
   names them.
