use super::*;
use crate::control::workers::Isolation;
use serde_json::json;

fn on(_: &Peer) -> Standing {
    Standing::On
}

fn line(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string()
}

/// A connection past `initialize`.
fn ready() -> Conn {
    let mut conn = Conn::default();
    assert!(matches!(
        handle(&mut conn, &line("initialize", json!({})), on),
        Handled::Reply(_)
    ));
    conn
}

fn reply(handled: Handled) -> Value {
    match handled {
        Handled::Reply(line) => serde_json::from_str(&line).unwrap(),
        other => panic!("{other:?}"),
    }
}

fn call(name: &str, arguments: Value) -> Handled {
    handle(
        &mut ready(),
        &line("tools/call", json!({"name": name, "arguments": arguments})),
        on,
    )
}

fn performs(name: &str, arguments: Value) -> Call {
    match call(name, arguments) {
        Handled::Perform { call, .. } => *call,
        other => panic!("{name}: {other:?}"),
    }
}

/// `call`, as a session's agent makes it.
fn session_call(name: &str, arguments: Value) -> Handled {
    handle(
        &mut session_ready(),
        &line("tools/call", json!({"name": name, "arguments": arguments})),
        on,
    )
}

fn session_performs(name: &str, arguments: Value) -> Call {
    match session_call(name, arguments) {
        Handled::Perform { call, .. } => *call,
        other => panic!("{name}: {other:?}"),
    }
}

/// The text of a tool's refusal, which must be a tool result marked an error.
fn refusal(handled: Handled) -> String {
    let reply = reply(handled);
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn every_tool_parses_its_input() {
    assert_eq!(performs("list_projects", json!({})), Call::ListProjects);
    assert_eq!(performs("list_agents", json!({})), Call::ListAgents);
    assert_eq!(performs("list_workflows", json!({})), Call::ListWorkflows);
    assert_eq!(
        performs("read_workflow", json!({"workflow": "mine"})),
        Call::ReadWorkflow {
            workflow: "mine".into()
        }
    );
    assert_eq!(
        performs("save_workflow", json!({"toml": "name = \"Mine\""})),
        Call::SaveWorkflow {
            text: "name = \"Mine\"".into()
        }
    );
    assert_eq!(
        performs("list_tasks", json!({})),
        Call::ListTasks { project: None }
    );
    assert_eq!(
        performs("list_tasks", json!({"project": "app"})),
        Call::ListTasks {
            project: Some("app".into())
        }
    );
    assert_eq!(
        performs("stop_task", json!({"task": "t1"})),
        Call::StopTask { task: "t1".into() }
    );
    assert_eq!(
        performs("open_file", json!({"path": "/a/b.rs"})),
        Call::OpenFile {
            path: "/a/b.rs".into()
        }
    );
    assert_eq!(
        performs("open_session", json!({"project": "app", "agent": "Claude"})),
        Call::OpenSession {
            project: "app".into(),
            agent: "Claude".into(),
            prompt: None,
        }
    );
    assert_eq!(
        session_performs(
            "open_session",
            json!({"project": "app", "agent": "Claude", "prompt": "hi"})
        ),
        Call::OpenSession {
            project: "app".into(),
            agent: "Claude".into(),
            prompt: Some("hi".into()),
        }
    );
    assert_eq!(
        session_performs(
            "open_worker",
            json!({"project": "/wt", "agent": "Claude", "request": "a-1",
                   "dirs": ["/run", "/other"]})
        ),
        Call::OpenWorker {
            project: "/wt".into(),
            agent: "Claude".into(),
            prompt: None,
            dirs: vec!["/run".into(), "/other".into()],
            request: "a-1".into(),
            turn: None,
            model: None,
            name: None,
            isolation: Isolation::Folder,
            permissions: None,
        }
    );
    assert_eq!(
        session_performs(
            "open_worker",
            json!({"project": "/wt", "agent": "Claude", "prompt": "go",
                   "request": "a-1", "turn": 3, "model": "strong"})
        ),
        Call::OpenWorker {
            project: "/wt".into(),
            agent: "Claude".into(),
            prompt: Some("go".into()),
            dirs: Vec::new(),
            request: "a-1".into(),
            turn: Some(3),
            model: Some("strong".into()),
            name: None,
            isolation: Isolation::Folder,
            permissions: None,
        }
    );
    assert_eq!(
        session_performs(
            "open_worker",
            json!({"project": "/wt", "agent": "Claude", "request": "a-1",
                   "name": "  a ·  review #265 "})
        ),
        Call::OpenWorker {
            project: "/wt".into(),
            agent: "Claude".into(),
            prompt: None,
            dirs: Vec::new(),
            request: "a-1".into(),
            turn: None,
            model: None,
            name: Some("a · review #265".into()),
            isolation: Isolation::Folder,
            permissions: None,
        }
    );
}

#[test]
fn open_worker_parses_its_isolation() {
    let Call::OpenWorker { isolation, .. } = session_performs(
        "open_worker",
        json!({"project": "app", "agent": "Claude", "request": "a-1", "isolation": "worktree"}),
    ) else {
        panic!("not open_worker");
    };
    assert_eq!(isolation, Isolation::Worktree);
}

#[test]
fn open_worker_parses_its_permissions() {
    let Call::OpenWorker { permissions, .. } = session_performs(
        "open_worker",
        json!({"project": "app", "agent": "Claude", "request": "a-1", "permissions": "manual"}),
    ) else {
        panic!("not open_worker");
    };
    assert_eq!(permissions, Some(crate::chat::Permissions::Manual));
}

#[test]
fn wait_worker_takes_up_to_45_seconds() {
    let Call::WaitWorker { seconds, .. } =
        session_performs("wait_worker", json!({"session": "w", "seconds": 45}))
    else {
        panic!("not wait_worker");
    };
    assert_eq!(seconds, 45);
    for seconds in [json!(0), json!(46), json!("10")] {
        let why = refusal(session_call(
            "wait_worker",
            json!({"session": "w", "seconds": seconds}),
        ));
        assert_eq!(
            why, "`seconds` must be a whole number from 1 to 45",
            "{seconds}"
        );
    }
}

#[test]
fn answer_question_parses_its_answers() {
    assert_eq!(
        session_performs(
            "answer_question",
            json!({"session": "w-1", "card": 12, "answers": ["SQLite", "because"]})
        ),
        Call::AnswerQuestion {
            session: "w-1".into(),
            card: 12,
            answers: vec!["SQLite".into(), "because".into()],
        }
    );
    let why = refusal(handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "answer_question",
                   "arguments": {"session": "w-1", "card": 12, "answers": "SQLite"}}),
        ),
        on,
    ));
    assert_eq!(why, "`answers` must be a list of answers, one per question");
}

#[test]
fn send_prompt_parses_when() {
    let Call::SendPrompt { when, .. } = session_performs(
        "send_prompt",
        json!({"session": "w-1", "text": "next", "turn": 2, "when": "steer"}),
    ) else {
        panic!("not send_prompt");
    };
    assert_eq!(when, crate::control::turns::When::Steer);
    let why = refusal(handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "send_prompt",
                   "arguments": {"session": "w-1", "text": "x", "turn": 2, "when": "soon"}}),
        ),
        on,
    ));
    assert_eq!(why, "`when` is \"now\", \"queue\" or \"steer\"");
}

#[test]
fn every_tool_refuses_malformed_input() {
    let cases = [
        ("list_tasks", json!({"project": 3}), "project"),
        ("stop_task", json!({}), "task"),
        ("stop_task", json!({"task": ""}), "task"),
        ("open_file", json!({"path": true}), "path"),
        ("open_session", json!({"agent": "Claude"}), "project"),
        ("open_session", json!({"project": "app"}), "agent"),
        (
            "open_session",
            json!({"project": "app", "agent": "Claude", "prompt": 3}),
            "prompt",
        ),
        (
            "open_session",
            json!({"project": "app", "agent": "Claude", "request": "a-1"}),
            "`open_session` takes no argument `request`",
        ),
        ("list_agents", json!({"extra": 1}), "extra"),
    ];
    for (name, arguments, named) in cases {
        let why = refusal(call(name, arguments.clone()));
        assert!(why.contains(named), "{name} {arguments}: {why}");
    }
    let worker = |extra: Value| {
        let mut args = json!({"project": "app", "agent": "Claude", "request": "a-1"});
        args.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        args
    };
    let worker_cases = [
        (json!({"request": null}), "`request` is required"),
        (
            json!({"dirs": "/run"}),
            "`dirs` must be a list of folder paths",
        ),
        (
            json!({"dirs": [1]}),
            "`dirs` must be a list of folder paths",
        ),
        (
            json!({"dirs": [""]}),
            "`dirs` must be a list of folder paths",
        ),
        (
            json!({"turn": 0}),
            "`turn` must be a turn number, a whole number from 1",
        ),
        (
            json!({"turn": "1"}),
            "`turn` must be a turn number, a whole number from 1",
        ),
        (json!({"model": 3}), "model"),
        (json!({"name": "   "}), "name"),
        (json!({"name": 3}), "name"),
        (
            json!({"name": "x".repeat(41)}),
            "`name` must be at most 40 characters",
        ),
        (
            json!({"permissions": "full"}),
            "`permissions` is \"manual\", \"allow-edits\", \"auto\" or \"bypass\"",
        ),
        (
            json!({"isolation": "branch"}),
            "`isolation` is \"folder\" or \"worktree\"",
        ),
    ];
    for (extra, named) in worker_cases {
        let arguments = worker(extra);
        let why = refusal(session_call("open_worker", arguments.clone()));
        assert!(why.contains(named), "open_worker {arguments}: {why}");
    }
    // Arguments that are not an object at all.
    assert!(refusal(call("list_agents", json!([1]))).contains("object"));
}

#[test]
fn the_catalogue_lists_every_tool_with_a_schema() {
    let reply = reply(handle(
        &mut session_ready(),
        &line("tools/list", json!({})),
        on,
    ));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "list_projects",
            "list_agents",
            "open_session",
            "open_worker",
            "list_workflows",
            "read_workflow",
            "save_workflow",
            "start_workflow",
            "start_issue",
            "list_tasks",
            "stop_task",
            "open_file",
            "list_issues",
            "create_issue",
            "build_on_host",
            "session_state",
            "read_worker",
            "wait_worker",
            "send_prompt",
            "cancel_turn",
            "close_worker",
            "answer_question",
            "review_verdict"
        ]
    );
    for tool in tools {
        assert!(!tool["description"].as_str().unwrap().is_empty());
        assert_eq!(tool["inputSchema"]["type"], "object");
    }
}

/// The bytes of `tools/list` as a session's agent gets it: the most it is
/// offered, the review's tool and the workers' included.
///
/// **Every byte is in each session's context, on every turn.** The list rides
/// in with the agent's instructions whenever onehand's tools are on, so one
/// more sentence in a description is a cost paid by every session, and nothing
/// else shows it: each addition reads as small on its own.
///
/// **Pinned exactly, not capped.** A cap passes silently until the change that
/// crosses it, which then carries the blame for everything before it. Pinned,
/// every change to a name, a description or a schema moves this number in the
/// same diff, where a review sees what it costs, shrinking included.
const TOOLS_LIST_BYTES: usize = 13_438;

#[test]
fn the_tools_list_costs_what_it_is_pinned_to() {
    let reply = reply(handle(
        &mut session_ready(),
        &line("tools/list", json!({})),
        on,
    ));
    let bytes = reply["result"]["tools"].to_string().len();
    assert_eq!(
        bytes, TOOLS_LIST_BYTES,
        "tools/list is {bytes} bytes; set TOOLS_LIST_BYTES to it if the change is meant"
    );
}

#[test]
fn tools_list_is_empty_for_a_session_switched_off() {
    let reply = reply(handle(&mut ready(), &line("tools/list", json!({})), |_| {
        Standing::Off
    }));
    assert_eq!(reply["result"]["tools"], json!([]));
}

#[test]
fn a_call_is_refused_while_switched_off() {
    let handled = handle(
        &mut ready(),
        &line(
            "tools/call",
            json!({"name": "list_agents", "arguments": {}}),
        ),
        |_| Standing::Off,
    );
    assert!(refusal(handled).contains("switched off"));
}

#[test]
fn initialize_without_a_token_is_refused_while_outside_control_is_off() {
    let mut conn = Conn::default();
    let reply = reply(handle(&mut conn, &line("initialize", json!({})), |_| {
        Standing::Refused("outside control is off".into())
    }));
    assert_eq!(reply["error"]["code"], -32001);
    assert_eq!(reply["error"]["message"], "outside control is off");
    // Still nobody: what follows is refused as before an initialize.
    let reply = self::reply(handle(&mut conn, &line("tools/list", json!({})), on));
    assert_eq!(reply["error"]["code"], -32002);
}

#[test]
fn initialize_says_what_it_serves() {
    let mut conn = Conn::default();
    let asked = json!({"protocolVersion": "2025-03-26"});
    let reply = reply(handle(&mut conn, &line("initialize", asked), on));
    let result = &reply["result"];
    assert_eq!(result["protocolVersion"], "2025-03-26");
    assert_eq!(result["capabilities"]["tools"]["listChanged"], true);
    assert_eq!(result["serverInfo"]["name"], "onehand");
}

#[test]
fn initialize_with_a_token_speaks_for_that_session() {
    let token = json!({"_meta": {"onehand": {"session": "abc"}}});
    let mut conn = Conn::default();
    let standing = |peer: &Peer| match peer {
        Peer::Session(token) if token == "abc" => Standing::Off,
        Peer::Session(_) => Standing::Refused("no such session".into()),
        Peer::Outside => Standing::Refused("outside control is off".into()),
    };
    assert!(reply(handle(&mut conn, &line("initialize", token), standing))["result"].is_object());
    assert_eq!(conn.peer(), Some(&Peer::Session("abc".into())));
    // Switched off: connected, and offered nothing.
    let reply = self::reply(handle(&mut conn, &line("tools/list", json!({})), standing));
    assert_eq!(reply["result"]["tools"], json!([]));
    let other = json!({"_meta": {"onehand": {"session": "zzz"}}});
    let reply = self::reply(handle(
        &mut Conn::default(),
        &line("initialize", other),
        standing,
    ));
    assert_eq!(reply["error"]["code"], -32001);
}

#[test]
fn the_proxy_puts_the_token_on_initialize_only() {
    let init = line("initialize", json!({"protocolVersion": "2025-06-18"}));
    let sent: Value = serde_json::from_str(&with_token(&init, "abc")).unwrap();
    assert_eq!(sent["params"]["_meta"]["onehand"]["session"], "abc");
    assert_eq!(sent["params"]["protocolVersion"], "2025-06-18");
    let list = line("tools/list", json!({}));
    assert_eq!(with_token(&list, "abc"), list);
    // A token the client tried to bring is replaced, not trusted.
    let forged = line(
        "initialize",
        json!({"_meta": {"onehand": {"session": "zzz"}}}),
    );
    let sent: Value = serde_json::from_str(&with_token(&forged, "abc")).unwrap();
    assert_eq!(sent["params"]["_meta"]["onehand"]["session"], "abc");
    assert_eq!(with_token("not json", "abc"), "not json");
    // A `_meta` that is not an object is replaced, not indexed into.
    for meta in [json!("x"), json!([1])] {
        let odd = line("initialize", json!({"_meta": meta}));
        let sent: Value = serde_json::from_str(&with_token(&odd, "abc")).unwrap();
        assert_eq!(sent["params"]["_meta"]["onehand"]["session"], "abc");
    }
}

#[test]
fn the_tools_changed_notification_is_a_notification() {
    let note: Value = serde_json::from_str(&tools_changed()).unwrap();
    assert_eq!(note["method"], "notifications/tools/list_changed");
    assert!(note.get("id").is_none());
}

#[test]
fn the_proxy_carries_lines_both_ways() {
    use std::io::{BufRead as _, Write as _};
    let dir = std::env::temp_dir().join(format!("onehand-proxy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let socket = dir.join("onehand.sock");
    let listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    // The socket's end: echoes each line it reads.
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut out = stream.try_clone().unwrap();
        for line in std::io::BufReader::new(stream).lines() {
            writeln!(out, "{}", line.unwrap()).unwrap();
        }
    });
    let input = format!("{}\n", line("initialize", json!({})));
    let mut output = Vec::new();
    proxy(
        &socket,
        "abc",
        std::io::Cursor::new(input.into_bytes()),
        &mut output,
    )
    .unwrap();
    let echoed: Value =
        serde_json::from_slice(output.split(|b| *b == b'\n').next().unwrap()).unwrap();
    assert_eq!(echoed["params"]["_meta"]["onehand"]["session"], "abc");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_malformed_line_is_answered_and_the_connection_goes_on() {
    let mut conn = ready();
    let reply = reply(handle(&mut conn, "{not json", on));
    assert_eq!(reply["error"]["code"], -32700);
    let reply = self::reply(handle(&mut conn, &line("tools/list", json!({})), on));
    assert!(reply["result"]["tools"].is_array());
}

#[test]
fn a_call_before_initialize_is_refused() {
    let handled = handle(
        &mut Conn::default(),
        &line(
            "tools/call",
            json!({"name": "list_agents", "arguments": {}}),
        ),
        on,
    );
    assert_eq!(reply(handled)["error"]["code"], -32002);
}

#[test]
fn a_call_after_outside_control_is_switched_off_is_refused() {
    let mut conn = ready();
    let handled = handle(
        &mut conn,
        &line(
            "tools/call",
            json!({"name": "list_agents", "arguments": {}}),
        ),
        |_| Standing::Refused("outside control is off".into()),
    );
    assert_eq!(reply(handled)["error"]["code"], -32001);
}

#[test]
fn a_notification_is_not_answered() {
    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string();
    assert!(matches!(handle(&mut ready(), &note, on), Handled::Quiet));
}

#[test]
fn ping_and_unknown_methods_are_answered() {
    let reply = reply(handle(&mut Conn::default(), &line("ping", json!({})), on));
    assert_eq!(reply["result"], json!({}));
    let reply = self::reply(handle(&mut ready(), &line("resources/list", json!({})), on));
    assert_eq!(reply["error"]["code"], -32601);
}

#[test]
fn an_unknown_tool_is_a_protocol_error() {
    let reply = reply(call("answer_permission", json!({})));
    assert_eq!(reply["error"]["code"], -32602);
}

#[test]
fn a_name_two_projects_share_is_refused_naming_both() {
    let projects = vec![Named::new("app", "/one/app"), Named::new("app", "/two/app")];
    let why = pick_project(&projects, "app").unwrap_err();
    assert!(
        why.contains("/one/app") && why.contains("/two/app"),
        "{why}"
    );
    assert_eq!(
        pick_project(&projects, "/two/app/").unwrap(),
        Path::new("/two/app")
    );
}

#[test]
fn a_project_is_found_by_path_or_name() {
    let projects = vec![
        Named::new("app", "/one/app"),
        Named::new("site", "/one/site"),
    ];
    assert_eq!(
        pick_project(&projects, "site").unwrap(),
        Path::new("/one/site")
    );
    assert_eq!(
        pick_project(&projects, "/one/app").unwrap(),
        Path::new("/one/app")
    );
    assert!(pick_project(&projects, "nope")
        .unwrap_err()
        .contains("nope"));
}

#[test]
fn a_worktree_folder_names_its_project() {
    let projects = vec![Named {
        name: "app".into(),
        path: PathBuf::from("/one/app"),
        worktrees: vec![("feat".into(), PathBuf::from("/one/app-feat"))],
    }];
    assert_eq!(
        pick_project(&projects, "/one/app-feat/").unwrap(),
        Path::new("/one/app-feat"),
        "the folder named"
    );
    assert_eq!(
        pick_project(&projects, "app").unwrap(),
        Path::new("/one/app"),
        "by name, the project's own"
    );
}

#[test]
fn a_long_list_says_how_many_it_left_out() {
    let lines: Vec<String> = (0..LISTED + 3).map(|i| i.to_string()).collect();
    let said = listed(lines, "none");
    assert_eq!(said.lines().count(), LISTED + 1);
    assert!(said.ends_with("… and 3 more not listed"), "{said}");
    assert_eq!(listed(Vec::new(), "none"), "none");
}

#[test]
fn answered_marks_a_refusal_as_an_error() {
    let ok: Value = serde_json::from_str(&answered(&json!(4), Ok("done".into()))).unwrap();
    assert_eq!(ok["id"], 4);
    assert_eq!(ok["result"]["isError"], false);
    assert_eq!(ok["result"]["content"][0]["text"], "done");
    let no: Value = serde_json::from_str(&answered(&json!(4), Err("no".into()))).unwrap();
    assert_eq!(no["result"]["isError"], true);
}

#[test]
fn a_batch_or_a_bare_value_is_answered_as_an_invalid_request() {
    for line in [
        "[{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}]",
        "5",
        "\"x\"",
    ] {
        let reply = reply(handle(&mut ready(), line, on));
        assert_eq!(reply["error"]["code"], -32600, "{line}");
        assert_eq!(reply["id"], Value::Null);
    }
    let no_method = json!({"jsonrpc": "2.0", "id": 9}).to_string();
    let reply = reply(handle(&mut ready(), &no_method, on));
    assert_eq!(reply["error"]["code"], -32600);
    assert_eq!(reply["id"], 9);
}

#[test]
fn the_starts_parse_their_input() {
    assert_eq!(
        performs(
            "start_workflow",
            json!({"project": "app", "workflow": "fix", "title": "Fix it"})
        ),
        Call::StartWorkflow {
            project: "app".into(),
            workflow: "fix".into(),
            title: "Fix it".into(),
            brief: None
        }
    );
    assert_eq!(
        performs(
            "start_workflow",
            json!({"project": "app", "workflow": "fix", "title": "Fix it", "brief": "how"})
        ),
        Call::StartWorkflow {
            project: "app".into(),
            workflow: "fix".into(),
            title: "Fix it".into(),
            brief: Some("how".into())
        }
    );
    assert_eq!(
        performs("start_issue", json!({"project": "app", "issue": 12})),
        Call::StartIssue {
            project: "app".into(),
            issue: 12,
            workflow: None
        }
    );
    assert_eq!(
        performs(
            "start_issue",
            json!({"project": "app", "issue": 12, "workflow": "fix"})
        ),
        Call::StartIssue {
            project: "app".into(),
            issue: 12,
            workflow: Some("fix".into())
        }
    );
}

#[test]
fn the_starts_refuse_malformed_input() {
    let cases = [
        (
            "start_workflow",
            json!({"project": "app", "workflow": "fix"}),
            "title",
        ),
        (
            "start_workflow",
            json!({"project": "app", "title": "t"}),
            "workflow",
        ),
        ("start_issue", json!({"project": "app"}), "issue"),
        (
            "start_issue",
            json!({"project": "app", "issue": "12"}),
            "issue",
        ),
        (
            "start_issue",
            json!({"project": "app", "issue": 0}),
            "issue",
        ),
        (
            "start_issue",
            json!({"project": "app", "issue": -1}),
            "issue",
        ),
        (
            "start_issue",
            json!({"project": "app", "issue": 1.5}),
            "issue",
        ),
    ];
    for (name, arguments, named) in cases {
        let why = refusal(call(name, arguments.clone()));
        assert!(why.contains(named), "{name} {arguments}: {why}");
    }
}

#[test]
fn the_proxy_entry_starts_onehand_as_its_own_proxy() {
    let entry = proxy_entry(
        Path::new("/bin/onehand"),
        Path::new("/c/onehand.sock"),
        "abc",
    );
    assert_eq!(entry["name"], "onehand");
    assert_eq!(entry["command"], "/bin/onehand");
    assert_eq!(
        entry["args"],
        json!(["--mcp-proxy", "/c/onehand.sock", "abc"])
    );
    assert_eq!(entry["env"], json!([]));
}

#[test]
fn every_token_is_its_own() {
    let (a, b) = (new_token(), new_token());
    assert_ne!(a, b);
    assert_eq!(a.len(), 32);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
}

#[test]
fn a_session_given_some_tools_lists_and_calls_only_those() {
    let some = |_: &Peer| Standing::Only(vec!["list_issues".into(), "create_issue".into()]);
    let reply = reply(handle(&mut ready(), &line("tools/list", json!({})), some));
    let names: Vec<_> = reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["list_issues", "create_issue"]);
    let handled = handle(
        &mut ready(),
        &line(
            "tools/call",
            json!({"name": "list_issues", "arguments": {}}),
        ),
        some,
    );
    assert!(matches!(handled, Handled::Perform { .. }));
    // Asked for by name, whatever the prompt said, another is refused.
    let handled = handle(
        &mut ready(),
        &line(
            "tools/call",
            json!({"name": "open_session",
            "arguments": {"project": "app", "agent": "Claude"}}),
        ),
        some,
    );
    assert!(refusal(handled).contains("open_session"));
}

#[test]
fn the_issue_tools_parse_their_input() {
    assert_eq!(
        performs("list_issues", json!({})),
        Call::ListIssues { project: None }
    );
    assert_eq!(
        performs("create_issue", json!({"title": "Crash", "body": "on open"})),
        Call::CreateIssue {
            project: None,
            title: "Crash".into(),
            body: "on open".into()
        }
    );
    assert_eq!(
        performs("create_issue", json!({"project": "app", "title": "Crash"})),
        Call::CreateIssue {
            project: Some("app".into()),
            title: "Crash".into(),
            body: String::new()
        }
    );
    assert!(refusal(call("create_issue", json!({"body": "x"}))).contains("title"));
    // No labels: an agent never labels its own issue.
    assert!(refusal(call(
        "create_issue",
        json!({"title": "t", "labels": ["auto"]})
    ))
    .contains("labels"));
}

/// A connection past `initialize`, as a session's agent says it is one.
fn session_ready() -> Conn {
    let mut conn = Conn::default();
    let hello = line(
        "initialize",
        json!({"_meta": {"onehand": {"session": "t"}}}),
    );
    assert!(matches!(handle(&mut conn, &hello, on), Handled::Reply(_)));
    conn
}

fn names_listed(conn: &mut Conn, standing: impl Fn(&Peer) -> Standing) -> Vec<String> {
    let reply = reply(handle(conn, &line("tools/list", json!({})), standing));
    reply["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn session_state_parses_its_handle() {
    let mut conn = session_ready();
    let call = match handle(
        &mut conn,
        &line(
            "tools/call",
            json!({"name": "session_state", "arguments": {"session": "3f2a9c01-7"}}),
        ),
        on,
    ) {
        Handled::Perform { call, .. } => *call,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        call,
        Call::SessionState {
            session: "3f2a9c01-7".into()
        }
    );
}

#[test]
fn read_worker_parses_its_handle() {
    let mut conn = session_ready();
    let call = match handle(
        &mut conn,
        &line(
            "tools/call",
            json!({"name": "read_worker", "arguments": {"session": "w-1"}}),
        ),
        on,
    ) {
        Handled::Perform { call, .. } => *call,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        call,
        Call::ReadWorker {
            session: "w-1".into()
        }
    );
}

#[test]
fn an_outside_program_calling_read_worker_is_refused() {
    let why = refusal(call("read_worker", json!({"session": "w-1"})));
    assert!(why.contains("session's agent"), "{why}");
}

/// An outside program owns no worker, so it is never offered one's tools.
#[test]
fn an_outside_program_is_not_listed_session_state() {
    assert!(!names_listed(&mut ready(), on).contains(&"session_state".to_string()));
}

#[test]
fn an_outside_program_is_not_listed_open_worker_but_a_session_is() {
    assert!(!names_listed(&mut ready(), on).contains(&"open_worker".to_string()));
    assert!(names_listed(&mut session_ready(), on).contains(&"open_worker".to_string()));
    let why = refusal(call(
        "open_worker",
        json!({"project": "app", "agent": "Claude", "request": "a-1"}),
    ));
    assert!(why.contains("session's agent"), "{why}");
}

#[test]
fn an_outside_program_calling_session_state_is_refused() {
    let why = refusal(call("session_state", json!({"session": "3f2a9c01-7"})));
    assert!(why.contains("session's agent"), "{why}");
}

#[test]
fn a_session_on_lists_session_state() {
    assert!(names_listed(&mut session_ready(), on).contains(&"session_state".to_string()));
}

#[test]
fn a_set_without_it_does_not_list_it() {
    let some = |_: &Peer| Standing::Only(vec!["list_issues".into()]);
    assert!(!names_listed(&mut session_ready(), some).contains(&"session_state".to_string()));
}

#[test]
fn send_prompt_and_cancel_turn_parse() {
    let mut conn = session_ready();
    let perform = |conn: &mut Conn, name: &str, arguments: Value| match handle(
        conn,
        &line("tools/call", json!({"name": name, "arguments": arguments})),
        on,
    ) {
        Handled::Perform { call, .. } => *call,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        perform(
            &mut conn,
            "send_prompt",
            json!({"session": "3f2a9c01-7", "text": "next", "turn": 2})
        ),
        Call::SendPrompt {
            session: "3f2a9c01-7".into(),
            text: "next".into(),
            turn: 2,
            model: None,
            when: crate::control::turns::When::Now,
        }
    );
    assert_eq!(
        perform(&mut conn, "cancel_turn", json!({"session": "3f2a9c01-7"})),
        Call::CancelTurn {
            session: "3f2a9c01-7".into()
        }
    );
}

#[test]
fn send_prompt_takes_an_optional_model() {
    let handled = handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "send_prompt", "arguments":
                {"session": "w-1", "text": "next", "turn": 2, "model": "strong"}}),
        ),
        on,
    );
    let call = match handled {
        Handled::Perform { call, .. } => call,
        Handled::Reply(reply) => panic!("{reply}"),
        Handled::Quiet => panic!("quiet"),
    };
    assert_eq!(
        *call,
        Call::SendPrompt {
            session: "w-1".into(),
            text: "next".into(),
            turn: 2,
            model: Some("strong".into()),
            when: crate::control::turns::When::Now,
        }
    );
    let why = refusal(handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "send_prompt", "arguments":
                {"session": "w-1", "text": "next", "turn": 2, "model": 3}}),
        ),
        on,
    ));
    assert!(why.contains("model"), "{why}");
}

#[test]
fn close_worker_parses() {
    let handled = handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "close_worker", "arguments": {"session": "w-1"}}),
        ),
        on,
    );
    let call = match handled {
        Handled::Perform { call, .. } => call,
        Handled::Reply(reply) => panic!("{reply}"),
        Handled::Quiet => panic!("quiet"),
    };
    assert_eq!(
        *call,
        Call::CloseWorker {
            session: "w-1".into(),
            remove_worktree: false,
        }
    );
    assert_eq!(
        session_performs(
            "close_worker",
            json!({"session": "w-1", "remove_worktree": true})
        ),
        Call::CloseWorker {
            session: "w-1".into(),
            remove_worktree: true,
        }
    );
    let why = refusal(handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "close_worker",
                   "arguments": {"session": "w-1", "remove_worktree": "yes"}}),
        ),
        on,
    ));
    assert_eq!(why, "`remove_worktree` must be true or false");
    let why = refusal(handle(
        &mut session_ready(),
        &line(
            "tools/call",
            json!({"name": "close_worker", "arguments": {}}),
        ),
        on,
    ));
    assert!(why.contains("session"), "{why}");
}

#[test]
fn close_worker_is_never_listed_to_an_outside_program() {
    let listed = names_listed(&mut ready(), on);
    assert!(!listed.contains(&"close_worker".to_string()));
    let why = refusal(call("close_worker", json!({"session": "w-1"})));
    assert!(why.contains("session's agent"), "{why}");
}

#[test]
fn send_prompt_needs_a_turn_number() {
    for turn in [json!(null), json!(0), json!("2")] {
        let mut conn = session_ready();
        let mut arguments = json!({"session": "3f2a9c01-7", "text": "next"});
        if !turn.is_null() {
            arguments["turn"] = turn.clone();
        }
        let why = refusal(handle(
            &mut conn,
            &line(
                "tools/call",
                json!({"name": "send_prompt", "arguments": arguments}),
            ),
            on,
        ));
        assert!(why.contains("turn"), "{turn}: {why}");
    }
}

#[test]
fn an_outside_program_is_offered_neither() {
    let listed = names_listed(&mut ready(), on);
    for name in ["send_prompt", "cancel_turn"] {
        assert!(!listed.contains(&name.to_string()), "{name}");
        let why = refusal(call(
            name,
            json!({"session": "3f2a9c01-7", "text": "x", "turn": 1}),
        ));
        assert!(why.contains("session's agent"), "{name}: {why}");
    }
}

#[test]
fn a_call_names_its_project_or_none() {
    let issues = Call::ListIssues {
        project: Some("app".into()),
    };
    assert_eq!(issues.project(), Some("app"));
    assert_eq!(Call::ListProjects.project(), None);
}

/// An `open_session` from a session counts under its cap; one from an
/// outside program never does.
#[test]
fn a_plain_open_counts_only_a_sessions() {
    let mut d = drive::ControlDrive::default();
    let open: Vec<(u64, PathBuf)> = (1..=4).map(|uid| (uid, PathBuf::from("/p"))).collect();
    assert!(d.admit_plain(None, &open).is_ok());
    assert!(d.admit_plain(Some(9), &open).is_err());
    d.opened_plain(None, 5);
    assert!(d.opened_by(9).is_empty());
    d.opened_plain(Some(9), 5);
    assert_eq!(d.opened_by(9), vec![5]);
}

/// Every tool in the table is read by `parse`; one called without an argument
/// its schema requires is refused naming it; an argument its schema does not
/// list is refused.
#[test]
fn every_listed_tool_parses_and_holds_to_its_schema() {
    for tool in tools() {
        let required: Vec<&str> = tool.input["required"]
            .as_array()
            .map(|keys| keys.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let empty = parse(tool.name, &json!({}));
        match required.first() {
            None => assert!(empty.is_ok(), "{}: {empty:?}", tool.name),
            Some(key) => {
                let why = empty.expect_err(tool.name);
                assert!(why.contains(key), "{}: {why}", tool.name);
            }
        }
        let why = parse(tool.name, &json!({"nonsense": 1})).expect_err(tool.name);
        assert!(why.contains("nonsense"), "{}: {why}", tool.name);
    }
    assert!(parse("no_such_tool", &json!({})).is_err());
}

#[test]
fn build_on_host_reads_its_host_and_command_and_an_optional_project() {
    assert_eq!(
        performs("build_on_host", json!({"host": "h", "command": "make"})),
        Call::BuildOnHost {
            project: None,
            host: "h".into(),
            command: "make".into(),
        }
    );
    let named = performs(
        "build_on_host",
        json!({"project": "api", "host": "h", "command": "make"}),
    );
    assert_eq!(named.project(), Some("api"));
}

#[test]
fn review_verdict_parses_both_verdicts() {
    use crate::workflow::Verdict;
    assert_eq!(
        session_performs("review_verdict", json!({"verdict": "approve"})),
        Call::ReviewVerdict {
            verdict: Verdict::Approve
        }
    );
    assert_eq!(
        session_performs(
            "review_verdict",
            json!({"verdict": "send_back", "note": "Test the empty case."})
        ),
        Call::ReviewVerdict {
            verdict: Verdict::SendBack("Test the empty case.".into())
        }
    );
    assert!(
        refusal(session_call("review_verdict", json!({"verdict": "maybe"}))).contains("verdict")
    );
}

#[test]
fn a_send_back_needs_a_note() {
    for args in [
        json!({"verdict": "send_back"}),
        json!({"verdict": "send_back", "note": "  "}),
    ] {
        assert_eq!(
            refusal(session_call("review_verdict", args)),
            "A send back needs a note saying what to change."
        );
    }
}

#[test]
fn review_verdict_is_for_sessions_only() {
    assert!(!names_listed(&mut ready(), on).contains(&"review_verdict".to_string()));
    assert!(
        refusal(call("review_verdict", json!({"verdict": "approve"}))).contains("review_verdict")
    );
    // Not a schedule's to give: only a review's run grants it.
    assert!(!tool_names().contains(&"review_verdict"));
}

/// `list_issues` says each open issue with what its work reads as, if
/// anything; the closed are left out, and none open says so.
#[test]
fn list_issues_says_each_open_issue_with_what_its_work_reads_as() {
    let kept: crate::issues::Issues = serde_json::from_str(
        r#"{"next": 5, "issues": [
            {"number": 1, "title": "Add search"},
            {"number": 2, "title": "Old draft", "open": false},
            {"number": 3, "title": "Fix the build",
             "held": {"by": {"kind": "session", "conversation": null}, "since": 1}},
            {"number": 4, "title": "Speed it up",
             "finished": {"by": {"kind": "session", "conversation": "c1"},
                          "pull": {"number": 7, "url": "https://forge/pull/7"}}}
        ]}"#,
    )
    .unwrap();
    let said = |kept: &crate::issues::Issues| {
        open_issues(kept, &Default::default(), &Default::default(), 5)
    };
    let listed = said(&kept);
    let lines: Vec<&str> = listed.lines().collect();
    assert!(
        lines.iter().any(|l| l.ends_with("#1 — Add search")),
        "{listed}"
    );
    assert!(
        listed.contains("#3 — Fix the build — A session holds it"),
        "{listed}"
    );
    assert!(
        listed.contains("#4 — Speed it up — Pull request #7 opened"),
        "{listed}"
    );
    assert!(!listed.contains("Old draft"), "{listed}");
    assert_eq!(
        said(&crate::issues::Issues::default()),
        "No open issue in this project"
    );
}

/// One line per situation, the same wherever it is read: what the issue
/// says of itself, which the list, the page and the detail draw, is what
/// `list_issues` prints, and what its board row says where work has it.
#[test]
fn an_issue_reads_the_same_on_every_surface() {
    use crate::board::line::Line;
    use crate::issues::standing::{Live, Standing};
    use crate::issues::work::{ByNumber, OnIssue};
    use crate::task::work::PrSeen;
    let kept: crate::issues::Issues = serde_json::from_str(
        r#"{"next": 9, "issues": [
            {"number": 1, "title": "quiet"},
            {"number": 2, "title": "waits", "open_as": "ready"},
            {"number": 3, "title": "refused"},
            {"number": 4, "title": "not accepted"},
            {"number": 5, "title": "held by a session at rest",
             "held": {"by": {"kind": "session", "conversation": "c1"}, "since": 1}},
            {"number": 6, "title": "finished",
             "finished": {"by": {"kind": "session", "conversation": "c1"}}},
            {"number": 7, "title": "pull request",
             "finished": {"by": {"kind": "session", "conversation": "c1"},
                          "pull": {"number": 7, "url": "https://forge/pull/7"}}},
            {"number": 8, "title": "started again, refused",
             "finished": {"by": {"kind": "session", "conversation": "c1"},
                          "pull": {"number": 7, "url": "https://forge/pull/7"}}}
        ]}"#,
    )
    .unwrap();
    let on = |line| OnIssue {
        board: Some(line),
        ..OnIssue::default()
    };
    let work: ByNumber = [
        (2, on(Line::WaitingForTeam)),
        (3, on(Line::DidNotStart)),
        (4, on(Line::NotAccepted("Queue to run".into()))),
        (8, on(Line::DidNotStart)),
    ]
    .into();
    let live = Live::default();
    let listed = open_issues(&kept, &work, &live, 5);
    for (number, said) in [
        (1, None),
        (2, Some("Waiting for a team place")),
        (3, Some("Did not start")),
        (4, Some("Not accepted: Queue to run")),
        (5, Some(Standing::Closed.said())),
        (6, Some("Finished, no pull request")),
        (7, Some("Pull request #7 opened")),
        (8, Some("Did not start")),
    ] {
        let issue = kept.get(number).unwrap();
        let next = issue.next(work.get(&number), &live, PrSeen::Unread, 5);
        assert_eq!(next.said.as_deref(), said, "#{number}");
        let mut line = format!("#{number} — {}", issue.title());
        if let Some(said) = said {
            line.push_str(&format!(" — {said}"));
        }
        assert!(listed.lines().any(|l| l.ends_with(&line)), "{listed}");
        // On the board, its place says the place, its work the rest.
        let place = work.get(&number).and_then(|on| on.board.as_ref());
        let row = match place {
            Some(place) => place.or_its_works(Some(place.words()), next.said),
            None => Line::Task.or_its_works(None, next.said),
        };
        assert_eq!(row.as_deref(), said, "#{number} on the board");
    }
}

/// The tool table people and agents read lists every tool, in the order the
/// catalogue offers them, and marks exactly the ones kept from outside
/// programs.
#[test]
fn the_documented_tool_table_is_the_catalogue() {
    let doc = include_str!("../../../../docs/control.md");
    let rows: Vec<(&str, bool)> = doc
        .lines()
        .filter_map(|l| {
            let name = l.strip_prefix("| `")?.split('`').next()?;
            Some((name, l.contains("a session's agent only")))
        })
        .collect();
    let want: Vec<(&str, bool)> = tools()
        .iter()
        .map(|t| (t.name, t.for_sessions_only))
        .collect();
    assert_eq!(
        rows, want,
        "docs/control.md's tool table and the catalogue differ"
    );
}

#[test]
fn list_agents_names_models() {
    use crate::acp::{ConfigChoice, ConfigOption};
    use crate::config::AgentFacts;
    let choice = |value: &str| ConfigChoice {
        value: value.into(),
        name: value.into(),
        description: None,
    };
    let facts = AgentFacts {
        options: vec![ConfigOption {
            id: "model".into(),
            name: "Model".into(),
            category: Some("model".into()),
            current: Some("sonnet".into()),
            choices: vec![choice("opus"), choice("sonnet")],
        }],
        ..AgentFacts::default()
    };
    assert_eq!(
        agents_said(&[("Claude".to_string(), Some(&facts))]),
        "name: Claude\nmodels: opus, sonnet"
    );
}

#[test]
fn an_agent_never_run_says_not_seen_yet() {
    let none = crate::config::AgentFacts::default();
    assert_eq!(
        agents_said(&[("A".to_string(), None), ("B".to_string(), Some(&none))]),
        "name: A\nmodels: not seen yet\n\nname: B\nmodels: it offers none"
    );
    assert_eq!(
        agents_said(&[]),
        "No agent is set up; add one in Settings ▸ Agents"
    );
    let many: Vec<_> = (0..LISTED + 2).map(|n| (n.to_string(), None)).collect();
    assert!(agents_said(&many).ends_with("\n\n… and 2 more not listed"));
}
