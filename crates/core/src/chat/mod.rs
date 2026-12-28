//! The chat: the conversation model, its event reducer, and its on-disk archive.
//!
//! Folding an `AcpEvent` stream into a transcript is not drawing, and it is the
//! half worth testing — so it lives here rather than in the front end.
//!
//! The rule that keeps it honest: **nothing in here may know how the chat is
//! drawn.** A composer buffer, a scroll offset, a parsed-markdown cache or a
//! texture handle is front-end state and lives with the front end.

pub mod activity;
pub mod attention;
pub mod drive;
mod export;
pub mod handoff;
pub mod model;
pub mod steps;
pub mod store;

pub use activity::{
    first_line_trunc, group, presentation, ActivityGroup, ActivityKind, Presentation,
};
pub use attention::{Attention, Presence, SessionSignal, Telling};
pub use drive::SessionDrive;
pub use export::export_markdown;
pub use model::{
    draft_blocker, fork_seed, ApplyOutcome, AskItem, AskPlace, AskRow, Away, BackgroundItem,
    CardAbout, Chat, ChatItem, CutShort, CycleParts, CycleState, CycleSummary, Earlier, ForkPoint,
    ForkSeed, KeptSettings, LastSaid, LastTest, Level, Link, Md, MdId, Meter, NoticeLevel,
    PermItem, Permissions, PlanItem, PromptPlace, QueuedPrompt, Reply, Selector, SelectorChoice,
    Standing, SubagentItem, SubagentState, SubmitBlock, SwitchKind, SwitchNote, TermView, Thought,
    ToolItem, TranscriptItemId, TurnActivity, TurnAnswer, TurnEnding, UserAsk, UserMsg,
    MAX_TERM_BYTES, MODE_SELECTOR, PERMISSIONS_SELECTOR, PLAN_SELECTOR,
};
pub use steps::cluster::{clusters, section_summary, Cluster};
pub use steps::{
    cluster_summary, redact, run_outcome, turn_changes, turn_file_diff, ClusterSummary, FileChange,
    FileVerdict, Outcome, RunOutcome, SummaryPart, TurnChanges,
};
pub use store::{
    commit, commit_switch, conv_dir, conversations_dir, delete, find_conversation, list_across,
    list_conversations, load, load_before, now_secs, ConfigPick, ConvMeta, ConversationSnapshot,
    PendingWrite, Prefs, Scope,
};
