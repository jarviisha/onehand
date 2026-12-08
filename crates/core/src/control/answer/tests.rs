use super::*;
use crate::acp::{
    AcpEvent, ElicitChoice, ElicitField, ElicitKind, Elicitation, PermissionOption,
    PermissionRequest, ReqTx, ToolKind,
};

type Rx = tokio::sync::mpsc::UnboundedReceiver<crate::acp::AcpRequest>;

fn choice(value: &str) -> ElicitChoice {
    ElicitChoice {
        value: value.to_lowercase(),
        label: value.into(),
        description: None,
    }
}

fn field(kind: ElicitKind, custom: bool) -> ElicitField {
    ElicitField {
        key: "q".into(),
        title: Some("Database".into()),
        description: None,
        kind,
        custom_key: custom.then(|| "q_custom".to_string()),
    }
}

/// A worker whose lead's turn 1 runs, a question with `fields` waiting:
/// the chat, the card's index and the lead's last turn.
fn asking(fields: Vec<ElicitField>) -> (Chat, Rx, usize, Last) {
    let (tx, rx): (ReqTx, _) = tokio::sync::mpsc::unbounded_channel();
    let mut chat = Chat::default();
    chat.apply(AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    });
    assert!(chat.submit("go", &[]));
    chat.apply(AcpEvent::Elicitation(Elicitation {
        rpc_id: serde_json::Value::from(9),
        tool_call_id: None,
        message: "Which database?".into(),
        fields,
        child: None,
    }));
    let card = chat.items.len() - 1;
    let last = Last {
        turn: Some(1),
        text: Some("go".into()),
        sent: chat.prompts_sent,
        person: false,
    };
    (chat, rx, card, last)
}

fn select() -> ElicitField {
    field(
        ElicitKind::Select(vec![choice("Postgres"), choice("SQLite")]),
        false,
    )
}

#[test]
fn an_answer_picks_the_options_by_label() {
    let (chat, _rx, card, last) = asking(vec![select()]);
    assert_eq!(
        answer_plan(&chat, &last, card, &["sqlite".into()]),
        Ok(vec![AskAnswer::Pick {
            field: 0,
            option: 1
        }])
    );
}

#[test]
fn an_answer_types_where_the_field_takes_text() {
    let other = field(ElicitKind::Select(vec![choice("Postgres")]), true);
    let (chat, _rx, card, last) = asking(vec![other, field(ElicitKind::Text, false)]);
    assert_eq!(
        answer_plan(&chat, &last, card, &["MySQL".into(), "why not".into()]),
        Ok(vec![
            AskAnswer::Type {
                field: 0,
                text: "MySQL".into()
            },
            AskAnswer::Type {
                field: 1,
                text: "why not".into()
            },
        ])
    );
}

#[test]
fn an_answer_not_among_the_options_names_them() {
    let (chat, _rx, card, last) = asking(vec![select()]);
    assert_eq!(
        answer_plan(&chat, &last, card, &["MySQL".into()]),
        Err("`MySQL` is not one of: Postgres | SQLite".into())
    );
}

#[test]
fn an_answer_per_question() {
    let (chat, _rx, card, last) = asking(vec![select()]);
    assert_eq!(
        answer_plan(&chat, &last, card, &[]),
        Err(format!("card {card} asks 1 question: give 1 answer"))
    );
}

#[test]
fn an_answer_to_a_permission_is_refused() {
    let (mut chat, _rx, _, last) = asking(vec![select()]);
    chat.apply(AcpEvent::Permission(PermissionRequest {
        rpc_id: serde_json::Value::from(7),
        tool_call_id: None,
        kind: ToolKind::Execute,
        child: None,
        locations: Vec::new(),
        title: "cargo test".into(),
        options: vec![PermissionOption {
            id: "allow".into(),
            name: "Allow once".into(),
            kind: "allow_once".into(),
        }],
    }));
    let permission = chat.items.len() - 1;
    assert_eq!(
        answer_plan(&chat, &last, permission, &["allow".into()]),
        Err(format!(
            "card {permission} is a permission: the person's to answer"
        ))
    );
}

#[test]
fn an_answer_to_a_card_already_answered_is_refused() {
    let (mut chat, _rx, card, last) = asking(vec![select()]);
    chat.answer_ask(card, true);
    assert_eq!(
        answer_plan(&chat, &last, card, &["SQLite".into()]),
        Err(format!("no question waits as card {card}"))
    );
}

#[test]
fn answer_question_refused_while_the_person_holds_it() {
    let (chat, _rx, card, mut last) = asking(vec![select()]);
    last.sent -= 1;
    assert!(answer_plan(&chat, &last, card, &["SQLite".into()]).is_err());
}

#[test]
fn a_question_note_names_its_card_and_options() {
    let (chat, _rx, card, _) = asking(vec![select()]);
    assert_eq!(
        question_note(&chat),
        Some(format!(
            "asks, card {card}: Which database? Database: Postgres | SQLite. \
             Answer it with answer_question, or leave it to the person."
        ))
    );
}
