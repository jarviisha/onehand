---
name: drive
description: Launch onehand in a headless sway session of its own and drive it (click, type, resize, switch palette, screenshot). Use only when the owner explicitly asks to run, drive or screenshot the app; never as a step of building, fixing or reviewing a change.
---

# Drive

Run the real app on a headless Wayland compositor of its own, with a pointer and keyboard the
agent controls; the person's own onehand and desktop are never touched. Use it only when the
owner asks in so many words to run, drive or picture the app. A request to build, fix or review a
change does not ask for it, and a visible change is not finished by it: the owner looks at that in
the running app (the `ui` skill, *Who checks what*).

The scripts are in `scripts/` beside this file; their headers say every command and what `up`,
`restart` and `down` do (`session.sh`, `drive.sh`), and what the mock agent plays
(`mock_work_agent.js`).

## Steps

1. **Build** the branch's app: `cargo build`. Where `cargo build` is routed to a build host, it
   brings no binary back: build with `<onehand> --build <host> -- cargo build -p onehand -p
   onehand-host` (the running onehand's binary, named on the `exec` line of the `cargo` shim in
   `route-shims/` under the config directory) and pass `target/from-<host>/target/debug/onehand`
   to `up`.
2. **Start**: `scripts/session.sh up [BIN]`. Done when it returns 0.
3. **Drive**, one action at a time. **Read the screenshot** (`drive.sh shot NAME`) before the
   next action and take every coordinate from it. Run `drive.sh alive` after anything that could
   crash.

   Done when every behaviour the owner asked to see has been seen working on a screenshot, or a
   failure has been captured with its log.
4. **Start over** with `session.sh restart`; **stop** with `session.sh down`.
5. **Report** what was driven, each result with the screenshot that shows it, and anything
   found. A crash found while driving is a finding whether or not the change under test caused
   it; say which.

Pick **Mock Work** in a launcher for workflow runs; **Mock UI** parks cards and fails every other
turn, so a run on it parks or fails by design.

## Gotchas

- **Stop the app by its pid file and nothing else**: the person's own onehand runs under the same
  process name, so `pkill onehand` would end it.
- **Seconds pass between tool calls.** Reading a screenshot takes time the app keeps running in,
  so an action that has to land within a window (Stop on a short command, a press mid-turn) goes
  in the same shell command as the one that started it, with `sleep` between.
- **Layouts move.** A dialog grows a line (a warning, a hint) and its buttons shift down, so
  take coordinates from the latest screenshot, not from an earlier run.
- **A palette switch loses the view.** The app starts again on it, so a view is reached anew by
  the steps file, never assumed to survive; `matrix` does this for you.
