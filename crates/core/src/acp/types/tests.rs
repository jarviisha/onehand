use super::*;
use serde::Serialize;

fn option(kind: &str) -> PermissionOption {
    PermissionOption {
        id: "id".into(),
        name: "name".into(),
        kind: kind.into(),
    }
}

fn sample_permission() -> PermissionRequest {
    PermissionRequest {
        rpc_id: serde_json::json!(7),
        tool_call_id: Some("t1".into()),
        kind: ToolKind::Execute,
        title: "ls".into(),
        options: vec![option("allow_once"), option("reject_once")],
        child: None,
        locations: Vec::new(),
    }
}

fn sample_elicitation() -> Elicitation {
    let choice = |v: &str| ElicitChoice {
        value: v.into(),
        label: v.into(),
        description: None,
    };
    Elicitation {
        rpc_id: serde_json::json!("e1"),
        tool_call_id: None,
        message: "pick".into(),
        fields: vec![ElicitField {
            key: "k".into(),
            title: Some("K".into()),
            description: None,
            kind: ElicitKind::Select(vec![choice("a"), choice("b")]),
            custom_key: Some("k_custom".into()),
        }],
        child: Some("c".into()),
    }
}

fn sample_tool_call() -> ToolCall {
    ToolCall {
        id: "t1".into(),
        title: "ls".into(),
        description: None,
        kind: ToolKind::Execute,
        status: ToolStatus::Pending,
        content: vec![ToolContent::Text("out".into())],
    }
}

fn round_trip<T: Serialize + serde::de::DeserializeOwned + std::fmt::Debug>(v: T) {
    let line = serde_json::to_string(&v).unwrap();
    let back: T = serde_json::from_str(&line).unwrap();
    assert_eq!(format!("{v:?}"), format!("{back:?}"));
}

#[test]
fn events_round_trip() {
    for ev in [
        AcpEvent::AgentChunk {
            text: "hi".into(),
            message: Some("m1".into()),
        },
        AcpEvent::Permission(sample_permission()),
        AcpEvent::Elicitation(sample_elicitation()),
        AcpEvent::ToolCall(sample_tool_call()),
        AcpEvent::ToolUpdate(ToolCallUpdate {
            id: "t1".into(),
            content: Some(vec![ToolContent::Image(std::sync::Arc::new(vec![1, 2]))]),
            ..Default::default()
        }),
        AcpEvent::InChild {
            child: "c".into(),
            event: Box::new(AcpEvent::Interrupted),
        },
        AcpEvent::TurnEnded {
            stop_reason: "end_turn".into(),
        },
    ] {
        round_trip(ev);
    }
}

#[test]
fn connected_is_never_written() {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let ev = AcpEvent::Connected {
        tx,
        resumed: false,
        forkable: false,
    };
    assert!(serde_json::to_string(&ev).is_err());
}

#[test]
fn requests_round_trip() {
    for req in [
        AcpRequest::Prompt {
            text: "go".into(),
            attachments: vec![Attachment {
                path: "/a/b".into(),
            }],
        },
        AcpRequest::PermissionResponse {
            rpc_id: serde_json::json!(7),
            option_id: Some("allow_once".into()),
        },
        AcpRequest::ElicitationResponse {
            rpc_id: serde_json::json!("e1"),
            outcome: ElicitOutcome::Decline,
        },
        AcpRequest::SetMode("plan".into()),
    ] {
        round_trip(req);
    }
}

#[test]
fn an_opening_round_trips() {
    use crate::acp::client::Opening;
    round_trip(Opening::Fork {
        from: "s".into(),
        message: "m".into(),
    });
}

/// The two grants are *not* the same answer, and the classification is the
/// only thing that keeps them apart: they share a prefix, so any test of
/// the raw string that is cheap enough to write inline is a test that reads
/// "allow for ever" as "allow".
#[test]
fn the_two_grants_are_told_apart() {
    assert_eq!(option("allow_once").weight(), PermissionWeight::AllowOnce);
    assert_eq!(
        option("allow_always").weight(),
        PermissionWeight::AllowAlways
    );
}

#[test]
fn a_refusal_and_an_unknown_kind_both_land_on_deny() {
    assert_eq!(option("reject_once").weight(), PermissionWeight::Deny);
    assert_eq!(option("reject_always").weight(), PermissionWeight::Deny);
    // An adapter this build has never met offers something it cannot
    // classify; the safe reading of an unreadable option is "no".
    assert_eq!(option("allow_on_tuesdays").weight(), PermissionWeight::Deny);
    assert_eq!(option("").weight(), PermissionWeight::Deny);
}

#[test]
fn the_refusal_key_refuses_once_whatever_order_the_agent_lists_them_in() {
    let request = |kinds: &[&str]| PermissionRequest {
        rpc_id: Value::Null,
        tool_call_id: None,
        kind: ToolKind::Other,
        title: String::new(),
        child: None,
        locations: Vec::new(),
        options: kinds
            .iter()
            .map(|kind| PermissionOption {
                id: kind.to_string(),
                name: kind.to_string(),
                kind: kind.to_string(),
            })
            .collect(),
    };
    let keyed =
        |kinds: &[&str], weight| request(kinds).keyed(weight).map(|option| option.id.clone());
    let deny = PermissionWeight::Deny;
    assert_eq!(
        keyed(&["reject_always", "reject_once"], deny).as_deref(),
        Some("reject_once")
    );
    assert_eq!(
        keyed(&["reject_always"], deny).as_deref(),
        Some("reject_always")
    );
    assert_eq!(
        keyed(&["allow_always", "allow_once"], PermissionWeight::AllowOnce).as_deref(),
        Some("allow_once")
    );
    assert_eq!(keyed(&["allow_once"], PermissionWeight::AllowAlways), None);
}

#[test]
fn an_answer_says_its_kind_and_the_agent_s_words_only_where_that_is_not_enough() {
    let req = PermissionRequest {
        options: [
            ("No, keep planning", "reject_once"),
            ("Yes, and manually approve edits", "allow_once"),
            ("Yes, and auto-accept edits", "allow_always"),
            ("Never for this tool", "reject_always"),
        ]
        .iter()
        .map(|(name, kind)| PermissionOption {
            id: (*kind).into(),
            name: (*name).into(),
            kind: (*kind).into(),
        })
        .collect(),
        ..sample_permission()
    };
    let labels: Vec<&str> = req.options.iter().map(|o| req.label(o)).collect();
    assert_eq!(
        labels,
        ["Deny", "Allow once", "Always allow", "Always deny"]
    );

    // Two of one kind keep the agent's words, or both would say "Allow once".
    let twice = permission_with(&[
        ("Allow this read", "allow_once"),
        ("Allow this write", "allow_once"),
    ]);
    let labels: Vec<&str> = twice.options.iter().map(|o| twice.label(o)).collect();
    assert_eq!(labels, ["Allow this read", "Allow this write"]);

    // A kind this build does not know is said in the agent's words.
    let odd = permission_with(&[("Ask the admin", "escalate")]);
    assert_eq!(odd.label(&odd.options[0]), "Ask the admin");
}

#[test]
fn a_choice_that_throws_work_away_is_read_off_its_label() {
    let choice = |label: &str| ElicitChoice {
        value: "v".into(),
        label: label.into(),
        description: None,
    };
    assert!(choice("Drop them").is_destructive());
    assert!(choice("Delete the migrations").is_destructive());
    assert!(choice("Overwrite").is_destructive());
    assert!(!choice("Backfill them").is_destructive());
    assert!(!choice("Leave them").is_destructive());
    // Whole words only, or half the vocabulary of a safe option reads as a
    // warning.
    assert!(!choice("Undroppable columns").is_destructive());
    assert!(!choice("Removable media").is_destructive());
}

#[test]
fn an_image_is_written_as_a_base64_string() {
    let c = ToolContent::Image(std::sync::Arc::new(vec![0, 1, 254, 255]));
    let v = serde_json::to_value(&c).unwrap();
    assert!(v["Image"].is_string());
    round_trip(c);
}

fn permission_with(options: &[(&str, &str)]) -> PermissionRequest {
    PermissionRequest {
        options: options
            .iter()
            .map(|(id, kind)| PermissionOption {
                id: (*id).into(),
                name: (*id).into(),
                kind: (*kind).into(),
            })
            .collect(),
        ..sample_permission()
    }
}

#[test]
fn a_permission_is_allowed_once_before_always() {
    let req = permission_with(&[
        ("r", "reject_once"),
        ("a", "allow_always"),
        ("o", "allow_once"),
    ]);
    assert!(matches!(req.bypass_answer(),
        Some(AcpRequest::PermissionResponse { option_id: Some(id), .. }) if id == "o"));
    let req = permission_with(&[("r", "reject_once"), ("a", "allow_always")]);
    assert!(matches!(req.bypass_answer(),
        Some(AcpRequest::PermissionResponse { option_id: Some(id), .. }) if id == "a"));
}

#[test]
fn a_permission_with_no_allow_is_left_alone() {
    assert!(permission_with(&[("r", "reject_once")])
        .bypass_answer()
        .is_none());
}

#[test]
fn a_question_is_answered_in_its_other_box_and_text_fields() {
    let mut form = sample_elicitation();
    form.fields.push(ElicitField {
        key: "q1".into(),
        title: None,
        description: None,
        kind: ElicitKind::Text,
        custom_key: None,
    });
    let AcpRequest::ElicitationResponse {
        rpc_id,
        outcome: ElicitOutcome::Accept(pairs),
    } = form.bypass_answer()
    else {
        panic!("not an accept");
    };
    assert_eq!(rpc_id, serde_json::json!("e1"));
    assert_eq!(
        pairs,
        vec![
            ("k_custom".into(), ElicitValue::Text(BYPASS_ANSWER.into())),
            ("q1".into(), ElicitValue::Text(BYPASS_ANSWER.into())),
        ]
    );
}

#[test]
fn a_form_with_nowhere_to_write_is_declined() {
    let mut form = sample_elicitation();
    form.fields[0].custom_key = None;
    assert!(matches!(
        form.bypass_answer(),
        AcpRequest::ElicitationResponse {
            outcome: ElicitOutcome::Decline,
            ..
        }
    ));
}

/// The host and this machine may run different builds: what an older one wrote
/// is read, and what this one writes keeps the shape an older one reads.
#[test]
fn a_chunks_message_is_flat_on_the_wire() {
    let read = |json: &str| match serde_json::from_str::<AcpEvent>(json).unwrap() {
        AcpEvent::AgentChunk { message, .. } => message,
        _ => panic!("not a chunk"),
    };
    let chunk = |message| {
        serde_json::to_value(AcpEvent::AgentChunk {
            text: "hi".into(),
            message,
        })
        .unwrap()
        .to_string()
    };
    for plain in [None, Some(Message::from("m1"))] {
        assert_eq!(read(&chunk(plain.clone())), plain);
    }
    let marked = Some(Message {
        id: "m1".into(),
        phase: Some(Phase::FinalAnswer),
    });
    let said = chunk(marked.clone());
    assert!(said.contains(r#""message":"m1""#), "{said}");
    assert_eq!(read(&said), marked);
    let older = said
        .replace(r#","phase":"final_answer""#, "")
        .replace(r#""m1""#, "null");
    assert_eq!(read(&older), None, "{older}");
    let newer = said.replace("final_answer", "a_word_of_tomorrow");
    assert_eq!(read(&newer), Some(Message::from("m1")), "{newer}");
}
