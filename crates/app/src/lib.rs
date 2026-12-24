//! onehand — a desktop GUI host for AI coding agents, on GPUI.
//!
//! Split lib + thin binary so the logic stays reachable from tests without
//! opening a window.
//!
//! **Only what `main.rs` needs is `pub`.** Everything else is private, and that
//! is load-bearing rather than tidiness: rustc's `dead_code` analysis stops at
//! a `pub` item in a library, because something outside the crate might use it.
//! Nothing outside this crate ever will — there is one binary and it needs two
//! names. While these modules were all `pub`, a field written and never read
//! looked exactly like a working feature to the compiler, which is how a rail
//! badge, a persisted layout and a session state machine each shipped as dead
//! code across four phases. Tests live inside the crate, so
//! they are unaffected. Keep new modules private.

mod accounts;
mod agent_check;
pub mod assets;
mod base_picker;
mod board;
mod board_page;
mod chat;
mod checkouts;
mod control;
mod controls;
mod dialogs;
mod drag;
mod features;
#[cfg(test)]
mod guards;
mod holds;
mod hosts;
mod instance;
mod keymap;
mod live_sessions;
mod offload;
mod page_parts;
mod palette;
mod projects;
mod pulls;
mod rail;
mod remote;
mod saves;
mod schedules;
mod schedules_page;
mod settings;
pub mod shell;
mod state;
mod task;
mod tasks_page;
mod terminal;
mod text_drag;
mod theme;
mod windows;
mod workbench;
mod workflow;
mod workflows_page;
mod zoom;

/// The sizes and the lift the app shares with its feature crates.
pub(crate) use onehand_ui::{toast, tokens};
