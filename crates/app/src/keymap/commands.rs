//! Every command the keymap knows: its id, the label Settings shows, its
//! default keys, what it does, and where it acts.

use super::{CLOSE_SESSION, Command, NEW_SESSION, RESTART};
use crate::shell::*;

pub const COMMANDS: &[Command] = &[
    command!(
        "settings",
        "Open or close Settings",
        ["ctrl-,"],
        OpenSettings
    ),
    command!(
        "toggle_rail",
        "Show or hide the rail",
        ["ctrl-shift-b"],
        ToggleRail
    ),
    command!(
        "toggle_workbench",
        "Show or hide the Workbench, on its last mode",
        ["ctrl-shift-j"],
        ToggleWorkbenchVisibility
    ),
    command!("editor", "Open Editor", ["ctrl-shift-e"], ToggleWorkbench),
    command!(
        "markdown",
        "Open Markdown",
        ["ctrl-shift-m"],
        ToggleMarkdown
    ),
    command!("neovim", "Open Neovim", ["ctrl-shift-n"], OpenNeovim),
    // Unshifted on purpose: gpui names a key by the keysym the layout produces
    // with the modifiers applied, so shift over the backtick arrives as
    // `ctrl-~` and a `ctrl-shift-`` binding never matches anything.
    command!(
        "terminal",
        "Show or hide the terminal",
        ["ctrl-`"],
        ToggleTerminal
    ),
    command!(
        "composer",
        "Go to the composer",
        ["ctrl-shift-a"],
        FocusComposer
    ),
    command!(
        NEW_SESSION,
        "New session with the default agent, in this project",
        ["ctrl-shift-o"],
        NewSession
    ),
    command!(
        RESTART,
        "Restart the agent; mid-turn, press again to confirm",
        ["ctrl-shift-r"],
        RestartSession
    ),
    command!(
        CLOSE_SESSION,
        "Close the session; mid-turn, press again to confirm",
        ["ctrl-shift-w"],
        CloseSession
    ),
    command!(
        "run_workflow",
        "Run a workflow on this project",
        [],
        RunWorkflow
    ),
    command!("show_tasks", "Show the Tasks page", [], ShowTasks),
    command!("show_board", "Show the project's board", [], ShowBoard),
    command!(
        "toggle_host_builds",
        "Toggle builds on hosts",
        [],
        ToggleHostBuilds
    ),
    command!(
        "show_schedules",
        "Show the Schedules page",
        [],
        ShowSchedules
    ),
    command!(
        "maximize",
        "Maximize or restore the focused panel",
        ["ctrl-shift-k"],
        ToggleMaximize
    ),
    command!(
        "save",
        "Save the open file",
        ["ctrl-s"],
        SaveFile,
        "Shell && !Terminal && !Dialog && !Settings",
        "Outside terminal"
    ),
    command!(
        "transcript_view",
        "Switch between the Compact and Detailed views",
        ["ctrl-t"],
        SwitchTranscript,
        "Shell && !Terminal && !Dialog && !Settings",
        "Outside terminal"
    ),
    command!(
        "previous_prompt",
        "Go to the previous prompt",
        ["ctrl-shift-up"],
        PreviousPrompt,
        "Shell && !Terminal && !Dialog && !Settings",
        "Outside terminal"
    ),
    command!(
        "next_prompt",
        "Go to the next prompt, or the latest activity",
        ["ctrl-shift-down"],
        NextPrompt,
        "Shell && !Terminal && !Dialog && !Settings",
        "Outside terminal"
    ),
    command!(
        "prompts",
        "List the conversation's prompts, to go to one",
        ["ctrl-p"],
        ShowPrompts,
        "Shell && !Terminal && !Dialog && !Settings",
        "Outside terminal"
    ),
    command!(
        "zoom_in",
        "Zoom the focused panel in",
        ["ctrl-=", "ctrl-+"],
        ZoomIn
    ),
    command!(
        "zoom_out",
        "Zoom the focused panel out",
        ["ctrl--"],
        ZoomOut
    ),
    command!(
        "zoom_reset",
        "Reset the focused panel's zoom",
        ["ctrl-0"],
        ZoomReset
    ),
    command!(
        "next_session",
        "Next session, most recent first",
        ["ctrl-tab"],
        NextSession
    ),
    command!(
        "previous_session",
        "Previous session",
        ["ctrl-shift-tab"],
        PrevSession
    ),
    command!(
        "session_1",
        "Session 1",
        ["ctrl-1"],
        SelectSession { index: 0 }
    ),
    command!(
        "session_2",
        "Session 2",
        ["ctrl-2"],
        SelectSession { index: 1 }
    ),
    command!(
        "session_3",
        "Session 3",
        ["ctrl-3"],
        SelectSession { index: 2 }
    ),
    command!(
        "session_4",
        "Session 4",
        ["ctrl-4"],
        SelectSession { index: 3 }
    ),
    command!(
        "session_5",
        "Session 5",
        ["ctrl-5"],
        SelectSession { index: 4 }
    ),
    command!(
        "session_6",
        "Session 6",
        ["ctrl-6"],
        SelectSession { index: 5 }
    ),
    command!(
        "session_7",
        "Session 7",
        ["ctrl-7"],
        SelectSession { index: 6 }
    ),
    command!(
        "session_8",
        "Session 8",
        ["ctrl-8"],
        SelectSession { index: 7 }
    ),
    command!(
        "session_9",
        "Session 9",
        ["ctrl-9"],
        SelectSession { index: 8 }
    ),
    command!(
        "focus_rail_search",
        "Search sessions, projects and commands",
        ["ctrl-k"],
        crate::rail::FocusRailSearch,
        "Shell && !Terminal && !Dialog",
        "Outside terminal"
    ),
    command!(
        "rail_next_session",
        "Next session in the rail",
        ["alt-down"],
        crate::rail::RailNext,
        "Shell && !Terminal && !Dialog",
        "Outside terminal"
    ),
    command!(
        "rail_previous_session",
        "Previous session in the rail",
        ["alt-up"],
        crate::rail::RailPrev,
        "Shell && !Terminal && !Dialog",
        "Outside terminal"
    ),
    command!(
        "palette_up",
        "Move to the hit above",
        ["up"],
        crate::palette::PaletteUp,
        "Palette > Input",
        "Search palette"
    ),
    command!(
        "palette_down",
        "Move to the hit below",
        ["down"],
        crate::palette::PaletteDown,
        "Palette > Input",
        "Search palette"
    ),
    command!(
        "rail_open",
        "Open the session, or fold the project",
        ["enter"],
        crate::rail::RailOpen,
        "Rail && !Input",
        super::RAIL_SCOPE
    ),
    command!(
        "rail_up",
        "Move to the row above",
        ["up"],
        crate::rail::RailUp,
        "Rail && !Input",
        super::RAIL_SCOPE
    ),
    command!(
        "rail_down",
        "Move to the row below",
        ["down"],
        crate::rail::RailDown,
        "Rail && !Input",
        super::RAIL_SCOPE
    ),
    command!(
        "rail_fold",
        "Fold the project",
        ["left"],
        crate::rail::RailFold,
        "Rail && !Input",
        super::RAIL_SCOPE
    ),
    command!(
        "rail_unfold",
        "Unfold the project",
        ["right"],
        crate::rail::RailUnfold,
        "Rail && !Input",
        super::RAIL_SCOPE
    ),
    command!(
        "shell_row_up",
        "Move to the shell above",
        ["up"],
        crate::terminal::ShellRowUp,
        "ShellRow && !Input",
        "Terminal shell list"
    ),
    command!(
        "shell_row_down",
        "Move to the shell below",
        ["down"],
        crate::terminal::ShellRowDown,
        "ShellRow && !Input",
        "Terminal shell list"
    ),
    command!(
        "shell_row_close",
        "Close the shell",
        ["delete"],
        crate::terminal::CloseShellRow,
        "ShellRow && !Input",
        "Terminal shell list"
    ),
    command!(
        "issues_up",
        "Pick the issue above",
        ["up"],
        onehand_issues::IssuesUp,
        "Issues && !Input",
        "Issues"
    ),
    command!(
        "issues_down",
        "Pick the issue below",
        ["down"],
        onehand_issues::IssuesDown,
        "Issues && !Input",
        "Issues"
    ),
    command!(
        "issues_choose",
        "Choose the issue picked to queue, or let it go, while choosing",
        ["x"],
        onehand_issues::IssuesChoose,
        "Issues && !Input",
        "Issues"
    ),
    command!(
        "issues_close",
        "Close the form, the review or the issue, stop choosing, or go back to the list",
        ["escape"],
        onehand_issues::IssuesClose,
        "Issues && !Dialog && !Input",
        "Issues"
    ),
    command!(
        "changes_up",
        "Move to the file above",
        ["up"],
        onehand_changes::FileUp,
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "changes_down",
        "Move to the file below",
        ["down"],
        onehand_changes::FileDown,
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "changes_page_up",
        "Scroll up a page",
        ["pageup"],
        onehand_changes::Scroll {
            to: onehand_ui::Travel::PageUp
        },
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "changes_page_down",
        "Scroll down a page",
        ["pagedown"],
        onehand_changes::Scroll {
            to: onehand_ui::Travel::PageDown
        },
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "changes_start",
        "Go to the start",
        ["home"],
        onehand_changes::Scroll {
            to: onehand_ui::Travel::Start
        },
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "changes_end",
        "Go to the end",
        ["end"],
        onehand_changes::Scroll {
            to: onehand_ui::Travel::End
        },
        "Changes && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Changes list"
    ),
    command!(
        "plugin_open",
        "Open the plugin's details",
        ["enter"],
        onehand_claude_plugins::PluginOpen,
        "PluginList && !Input",
        "Plugins list"
    ),
    command!(
        "plugin_flip",
        "Turn the plugin on or off here",
        ["space"],
        onehand_claude_plugins::PluginFlip,
        "PluginList && !Input",
        "Plugins list"
    ),
    command!(
        "question_up",
        "Move to the choice above",
        ["up"],
        crate::chat::transcript::QuestionUp,
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_down",
        "Move to the choice below",
        ["down"],
        crate::chat::transcript::QuestionDown,
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_take",
        "Take the choice",
        ["enter"],
        crate::chat::transcript::QuestionTake,
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_skip",
        "Skip the question",
        ["escape"],
        crate::chat::transcript::QuestionSkip,
        "QuestionCard && !Dialog && !Input",
        "Question card"
    ),
    command!(
        "question_1",
        "Choice 1",
        ["1"],
        crate::chat::transcript::QuestionPick { index: 0 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_2",
        "Choice 2",
        ["2"],
        crate::chat::transcript::QuestionPick { index: 1 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_3",
        "Choice 3",
        ["3"],
        crate::chat::transcript::QuestionPick { index: 2 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_4",
        "Choice 4",
        ["4"],
        crate::chat::transcript::QuestionPick { index: 3 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_5",
        "Choice 5",
        ["5"],
        crate::chat::transcript::QuestionPick { index: 4 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_6",
        "Choice 6",
        ["6"],
        crate::chat::transcript::QuestionPick { index: 5 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_7",
        "Choice 7",
        ["7"],
        crate::chat::transcript::QuestionPick { index: 6 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_8",
        "Choice 8",
        ["8"],
        crate::chat::transcript::QuestionPick { index: 7 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "question_9",
        "Choice 9",
        ["9"],
        crate::chat::transcript::QuestionPick { index: 8 },
        "QuestionCard && !Input",
        "Question card"
    ),
    command!(
        "scroll_up",
        "Scroll up",
        ["up"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::Up
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "scroll_down",
        "Scroll down",
        ["down"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::Down
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "scroll_page_up",
        "Scroll up a page",
        ["pageup"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::PageUp
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "scroll_page_down",
        "Scroll down a page",
        ["pagedown"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::PageDown
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "scroll_start",
        "Go to the start",
        ["home"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::Start
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "scroll_end",
        "Go to the end",
        ["end"],
        crate::chat::transcript::Scroll {
            to: onehand_ui::Travel::End
        },
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "to_composer",
        "Go back to the composer",
        ["escape"],
        crate::chat::transcript::ToComposer,
        "Chat && !Dialog && !PopupMenu && !PopoverContent && !Input",
        "Conversation, the caret outside the composer"
    ),
    command!(
        "question_alt_1",
        "Choice 1, from anywhere in the conversation",
        ["alt-1"],
        crate::chat::transcript::QuestionPick { index: 0 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_2",
        "Choice 2, from anywhere in the conversation",
        ["alt-2"],
        crate::chat::transcript::QuestionPick { index: 1 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_3",
        "Choice 3, from anywhere in the conversation",
        ["alt-3"],
        crate::chat::transcript::QuestionPick { index: 2 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_4",
        "Choice 4, from anywhere in the conversation",
        ["alt-4"],
        crate::chat::transcript::QuestionPick { index: 3 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_5",
        "Choice 5, from anywhere in the conversation",
        ["alt-5"],
        crate::chat::transcript::QuestionPick { index: 4 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_6",
        "Choice 6, from anywhere in the conversation",
        ["alt-6"],
        crate::chat::transcript::QuestionPick { index: 5 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_7",
        "Choice 7, from anywhere in the conversation",
        ["alt-7"],
        crate::chat::transcript::QuestionPick { index: 6 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_8",
        "Choice 8, from anywhere in the conversation",
        ["alt-8"],
        crate::chat::transcript::QuestionPick { index: 7 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "question_alt_9",
        "Choice 9, from anywhere in the conversation",
        ["alt-9"],
        crate::chat::transcript::QuestionPick { index: 8 },
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "pinned_allow",
        "Allow the permission once, from anywhere in the conversation",
        ["alt-y"],
        crate::chat::transcript::PinnedAllow,
        "Chat && !Dialog",
        "Permission card"
    ),
    command!(
        "pinned_always",
        "Always allow the permission, from anywhere in the conversation",
        ["alt-a"],
        crate::chat::transcript::PinnedAlways,
        "Chat && !Dialog",
        "Permission card"
    ),
    command!(
        "pinned_deny",
        "Deny the permission, from anywhere in the conversation",
        ["alt-n"],
        crate::chat::transcript::PinnedDeny,
        "Chat && !Dialog",
        "Permission card"
    ),
    command!(
        "pinned_next",
        "Next question, or submit the answers, from anywhere in the conversation",
        ["alt-enter"],
        crate::chat::transcript::PinnedNext,
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "pinned_skip",
        "Skip the question, from anywhere in the conversation",
        ["alt-s"],
        crate::chat::transcript::PinnedSkip,
        "Chat && !Dialog",
        "Question card"
    ),
    command!(
        "permission_allow",
        "Allow once",
        ["enter"],
        crate::chat::transcript::PermissionAllow,
        "PermissionCard && !Input",
        "Permission card"
    ),
    command!(
        "permission_deny",
        "Deny",
        ["escape"],
        crate::chat::transcript::PermissionDeny,
        "PermissionCard && !Dialog && !Input",
        "Permission card"
    ),
    command!(
        "subagent_close",
        "Close the subagent's float",
        ["escape"],
        crate::chat::pane::CloseSubagent,
        "SubagentFloat && !Dialog && !Input",
        "Subagent float"
    ),
    command!(
        "tasks_close",
        "Close the task, back to the cards",
        ["escape"],
        crate::tasks_page::CloseTaskDetail,
        "TasksPage && !Dialog && !Input",
        "Tasks page"
    ),
    command!(
        "workflows_close",
        "Close the workflow form",
        ["escape"],
        crate::workflows_page::CloseWorkflowForm,
        "WorkflowsPage && !Dialog && !Input",
        "Workflows page"
    ),
    command!(
        "schedules_close",
        "Close the schedule form",
        ["escape"],
        crate::schedules_page::CloseScheduleForm,
        "SchedulesPage && !Dialog && !Input",
        "Schedules page"
    ),
    command!(
        "workflow_step_up",
        "Open the step before",
        ["up"],
        crate::workflows_page::WorkflowStepUp,
        "WorkflowsPage && !Dialog && !Input",
        "Workflows page"
    ),
    command!(
        "workflow_step_down",
        "Open the step after",
        ["down"],
        crate::workflows_page::WorkflowStepDown,
        "WorkflowsPage && !Dialog && !Input",
        "Workflows page"
    ),
    // `A > B` scores at `B`'s depth, so these tie with the input's own arrow
    // and Tab bindings and win by being registered later. The composer adds
    // `ChatComposer` only while a list is open, so otherwise the keys still
    // move the caret.
    command!(
        "completion_previous",
        "Previous suggestion",
        ["up"],
        CompletionPrev,
        "ChatComposer > Input",
        "Composer suggestions"
    ),
    command!(
        "completion_next",
        "Next suggestion",
        ["down"],
        CompletionNext,
        "ChatComposer > Input",
        "Composer suggestions"
    ),
    command!(
        "completion_accept",
        "Accept the suggestion; Enter does too",
        ["tab"],
        CompletionAccept,
        "ChatComposer > Input",
        "Composer suggestions"
    ),
    command!(
        "cycle_permissions",
        "Next permission level",
        ["shift-tab"],
        CyclePermissions,
        "ChatComposerCard > Input",
        "Composer"
    ),
];
