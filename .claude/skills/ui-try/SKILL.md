---
name: ui-try
description: Use when the owner asks, in any language, to try, preview or look at a UI change before it is kept ("try it", "let me see it in the storybook first", "preview it"), or answers a trial with another size, colour or layout to try.
---

# UI try

A trial is a draft the owner judges by eye. It ends at the owner's look. The `ui` skill's
*Building* still decides what to write; its *Finishing* (full checks, the code review,
documents) waits until the owner approves, and then the `ui-ship` skill runs it.

## Before the first edit

- Name the rules the change touches, as the `ui` skill's *Building* says.
- Read every caller of the builder or token you are about to change, and how the app calls it.
  A size measured on a case no caller draws proves nothing; a change no caller sees is no trial.
- Read the comment beside a token before picking its value: tokens carry constraints a test
  holds (a tree row's fill is an odd number of pixels, a pitch is a sum).

## A round

1. Make the edit.
2. Run the fast checks, and only these:
   - `make fmt`
   - `cargo test -p <crate> --locked --lib` for each crate touched (`crates/ui` is `onehand-ui`)
   - `cargo test -p onehand --locked --lib guards` when a size, colour, word or document moved;
     a new or changed size goes into `crates/app/src/guards/sizes.txt` by hand
   - `cargo test -p onehand-storybook --locked` and
     `cargo build -p onehand-storybook --example storybook` when `crates/ui` changed: the
     storybook measures the builders, and its window is that example

   A failure here is fixed in the round.
3. Hand over, and stop.

Clippy, the whole `cargo test -p onehand`, putting a fault back, the code review, documents and
any commit belong to `ui-ship`.

## The handover

- **Trying**: what changed, each size in px at the 16px rem, the rule ids.
- **Checked**: the fast checks and their results, then: *Full checks and review wait for your
  approval.*
- **To look at**: the command that opens the storybook there, e.g. `make storybook VIEW=matrix
  PART=named_row WIDTH=narrow ZOOM=150 CASE=nospaces`, then the row or cell and what to see
  in it; where `make dev` shows it in the app. `make storybook-watch` keeps the window on that
  place across the next rounds.
- **Cases**: of those the `ui` skill's *To look at* lists, the ones the change touches (both
  palettes, another zoom, the narrowest container, the keyboard on a row).
- **Choices**, when the look is a matter of taste: two or three alternatives, each with its
  numbers.
- End on: *Approve with `/ui-ship`, or say what to change.*

## The next round

The owner asks for something else: take out what the new choice replaces, keeping nothing it
made pointless, and run a round. The owner approves: run `ui-ship`.
