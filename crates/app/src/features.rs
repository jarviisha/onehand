//! Composition root for every feature crate compiled into the Onehand binary:
//! the Workbench modes, the connectors and the remote channels.
//!
//! Three explicit, ordered lists and nothing else. The order is the user-visible
//! Workbench order, declared here rather than inherited from filesystem or
//! linker order — which is the one thing a registry was buying, and the only
//! one worth keeping. Everything a registry checked is checked by the compiler
//! instead: `impl WorkbenchMode` *is* the declaration, this is one binary so
//! cargo is the version check, and a list built and returned in one call has no
//! window in which something could register late.

use gpui::{App, Pixels};
use onehand_core::connector::Connector;
use onehand_workbench::{Asker, WorkbenchMode};

/// How a remote channel is opened, once its credential has been read.
pub type RemoteChannelFactory = fn(String) -> Box<dyn onehand_core::remote::types::RemoteChannel>;

/// The Workbench modes this window draws, in the order they sit on the strip.
///
/// One list per window rather than one for the process, because a mode holds
/// entities: a view is bound to the window that renders it, and a second window
/// showing the same one would be the same entity mounted twice.
pub fn workbench_modes(
    ask: Asker,
    tell: onehand_issues::Tell,
    font_size: Pixels,
    cx: &mut App,
) -> Vec<Box<dyn WorkbenchMode>> {
    // Plugins manages Claude Code's, so it is offered where Claude Code is set
    // up and nowhere else. Read when the window is made: a Claude Code agent
    // added later brings it to the next window.
    let claude = crate::state::Shared::global(cx)
        .settings
        .agents
        .iter()
        .any(|spec| spec.preset() == Some(onehand_core::config::Preset::ClaudeCode));
    let mut modes: Vec<Box<dyn WorkbenchMode>> = vec![
        // The Editor is the file tree and the buffers together -- Files is
        // still its own crate and still its own mode, composed inside this one
        // rather than listed beside it.
        Box::new(onehand_editor::Mode::new(ask.clone(), cx)),
        // Beside the files it lists: what somebody reads after a turn, and
        // opens in the Editor from.
        Box::new(onehand_changes::Mode::new(
            ask.clone(),
            base_of(),
            session_of(),
            cx,
        )),
        Box::new(onehand_markdown::Mode::new(ask.clone(), cx)),
        Box::new(onehand_issues::Mode::new(
            connectors(),
            ask.clone(),
            tell,
            work_of(),
            board_of(),
            cx,
        )),
    ];
    if claude {
        modes.push(Box::new(onehand_claude_plugins::Mode::new(ask.clone(), cx)));
    }
    // Last: a terminal running an editor is the one mode that is a program of
    // its own rather than a view of the project.
    modes.push(Box::new(onehand_neovim::Mode::new(ask, font_size, cx)));
    modes
}

/// How an Issues view finds the tasks working an issue: asked of the tasks
/// this process holds.
pub fn work_of() -> onehand_issues::WorkOf {
    std::rc::Rc::new(crate::task::work_of_file)
}

/// How the Changes mode finds where a project's new work starts: asked of
/// the projects this process holds.
pub fn base_of() -> onehand_changes::BaseOf {
    std::rc::Rc::new(crate::projects::start_from)
}

/// How the Changes mode finds when the session on screen began: asked of
/// the window it is drawn in.
pub fn session_of() -> onehand_changes::SessionOf {
    std::rc::Rc::new(crate::windows::shown_began)
}

/// How an Issues view finds the board of the project keeping an issues
/// file: asked of the boards this process holds.
pub fn board_of() -> onehand_issues::BoardOf {
    std::rc::Rc::new(crate::board::on_board_of_file)
}

/// The outside systems a project can be connected to, in the order a project
/// is offered to them: the first that serves it is the one it gets.
pub fn connectors() -> &'static [&'static dyn Connector] {
    static CONNECTORS: [&dyn Connector; 1] = [&onehand_github::GitHub];
    &CONNECTORS
}

/// How a remote channel named in the config is opened.
///
/// A function rather than a list because the caller arrives holding an ID and
/// wants a way to connect: there is nothing else about a channel this binary
/// has to say, and a menu of them would be a list nobody reads.
pub fn remote_channel(id: &str) -> Option<RemoteChannelFactory> {
    (id == onehand_telegram::CHANNEL_ID).then_some(onehand_telegram::create_channel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use onehand_workbench::{TERMINAL_KEY_CONTEXT, WORKBENCH_KEY_CONTEXT, WorkbenchModeSpec};

    /// The two facts the panel reads off a mode rather than working out from
    /// its ID, asserted against the modes that declare them.
    ///
    /// Neovim is the one that hosts a live PTY, so it is the one that takes the
    /// terminal's key context and refuses the rem scale. Asserted here rather
    /// than left to the panel, which no longer knows.
    ///
    /// The strip's *order* has no test any more, and needs none: it was worth
    /// asserting while registration went through a registry that could reorder
    /// it, and it is now the literal order of the list above.
    #[test]
    fn only_a_live_grid_takes_the_terminal_context_and_refuses_the_rem_scale() {
        let declared: Vec<WorkbenchModeSpec> = vec![
            onehand_editor::SPEC,
            onehand_changes::SPEC,
            onehand_markdown::SPEC,
            onehand_neovim::SPEC,
            onehand_issues::SPEC,
            onehand_claude_plugins::SPEC,
        ];
        for spec in &declared {
            let grid = spec.id == onehand_neovim::SPEC.id;
            assert_eq!(
                (spec.key_context, spec.rem_zoom),
                if grid {
                    (TERMINAL_KEY_CONTEXT, false)
                } else {
                    (WORKBENCH_KEY_CONTEXT, true)
                },
                "{} declares the wrong pair",
                spec.label
            );
        }
    }

    #[test]
    fn only_the_registered_remote_channel_has_a_factory() {
        assert!(remote_channel(onehand_telegram::CHANNEL_ID).is_some());
        assert!(remote_channel("remote.discord").is_none());
    }
}
