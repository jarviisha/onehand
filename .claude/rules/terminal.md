---
paths:
  - "vendor/gpui-terminal/**"
  - "crates/terminal-ui/**"
  - "crates/app/src/terminal.rs"
  - "crates/neovim/**"
---

# Terminal grid pitfalls

What goes wrong in the terminal grid and the code around it. Full reasons: the
`onehand patch` comments in `vendor/gpui-terminal/src/view.rs`, `render.rs` and `box_drawing.rs`.

- `vendor/gpui-terminal` is upstream `zortax/gpui-terminal@51f0292` plus our patches, each marked
  `onehand patch`; `make fmt` / `make lint` leave it alone, bare cargo fmt/clippy --fix do not.
- "recursion limit reached while expanding `#[test]`" in a test module there means gpui's glob
  import reached it through `use super::*`: import the items by name (`view.rs`'s tests do).
- Per-cell paint cost is multiplied by the screen on every redraw: paint per run
  (`render::split_row_runs`, forced cell width, ligatures off, double-width cells alone) and keep
  `render::RowCache`. Measure before assuming shaping is the cost.
- A terminal repaint redraws the whole window. The reader drains with `view::take_batch`, asks
  once through `view::RepaintGate`, yields (`view::YieldOnce`) and never sleeps; parse batches are
  bounded by `view::PARSE_BATCH_CHUNKS`.
- A keystroke is not a repaint: only ask when `view::typing_changes_the_view`; pasting asks none.
- `TerminalRenderer::measure_cell` runs on a clone inside paint — write the result back to the
  view, or every click lands on the wrong cell (mostly vertically).
- Box-drawing strokes stay in the quad pass; no `PathBuilder` for rounded corners.
- The grid is told its surface (`terminal_palette` takes it) and is handed the resolved mono
  family by `spawn_pty`; the vendored default `monospace` resolves to nothing.
- A tab whose child exits is reaped via `Window::defer` inside `spawn_pty`, as a sweep, moving
  focus only if focus was inside the panel.
