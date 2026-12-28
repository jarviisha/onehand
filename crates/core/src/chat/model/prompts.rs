//! The prompts of a conversation, as places to go back to.

use super::{turn, Chat, ChatItem, TranscriptItemId, TurnEnding};

/// One prompt, and how its turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PromptPlace {
    pub at: TranscriptItemId,
    pub ending: TurnEnding,
}

impl Chat {
    /// Every prompt loaded, oldest first. onehand's own notes to the agent
    /// are none, though each ends the turn before it as a prompt does.
    pub fn prompts(&self) -> Vec<PromptPlace> {
        type At = fn(usize) -> TranscriptItemId;
        let mut out = Vec::new();
        for (items, at, first) in [
            (&self.history, TranscriptItemId::History as At, self.first()),
            (&self.items, TranscriptItemId::Live as At, 0),
        ] {
            let mut end = items.len();
            let from = out.len();
            for (ix, item) in items.iter().enumerate().rev() {
                let ChatItem::User(user) = item else {
                    continue;
                };
                if !user.note {
                    out.push(PromptPlace {
                        at: at(first + ix),
                        ending: turn::ending(&items[ix..end]),
                    });
                }
                end = ix;
            }
            out[from..].reverse();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{NoticeLevel, UserMsg};

    #[test]
    fn prompts_are_told_oldest_first_with_their_endings_and_without_notes() {
        let mut chat = Chat::new(1, "/r".into(), "Codex".into(), None, None);
        let failed = || ChatItem::Notice {
            text: "lost".into(),
            level: NoticeLevel::Failed,
            detail: None,
        };
        let note = UserMsg {
            note: true,
            ..UserMsg::text("a worker's news")
        };
        chat.history = vec![ChatItem::User(UserMsg::text("one")), failed()];
        chat.items = vec![
            ChatItem::User(UserMsg::text("two")),
            ChatItem::User(note),
            failed(),
            ChatItem::User(UserMsg::text("three")),
        ];
        let told: Vec<_> = chat.prompts().iter().map(|p| (p.at, p.ending)).collect();
        assert_eq!(
            told,
            [
                (TranscriptItemId::History(0), TurnEnding::Failed),
                (TranscriptItemId::Live(0), TurnEnding::Finished),
                (TranscriptItemId::Live(3), TurnEnding::Finished),
            ]
        );
    }
}
