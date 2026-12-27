use agent_collaboration_baseline::acp::ReadOnlySession;
use serde_json::{Value, json};
use std::{fs, path::Path};

// The fixture names a synthetic root. Each test binds it to its own folder.
fn session_frames(root: &Path) -> Value {
    let text = include_str!("../fixtures/acp-session.json")
        .replace("/SYNTHETIC/case-root", root.to_str().unwrap());
    serde_json::from_str(&text).unwrap()
}

fn open(root: &Path, frames: &Value, provider: &str, version: &str) -> ReadOnlySession {
    ReadOnlySession::negotiate(root, "schedule.md", provider, version, |request| {
        match request["method"].as_str()? {
            "initialize" => {
                assert_eq!(request["params"]["protocolVersion"], 1);
                assert_eq!(request["params"]["clientCapabilities"], json!({}));
                Some(frames["initialize"].clone())
            }
            "session/new" => {
                assert_eq!(request["params"], json!({"cwd":root,"mcpServers":[]}));
                Some(frames["new"].clone())
            }
            _ => panic!("unexpected exchange"),
        }
    })
}

fn connect(root: &Path, frames: &Value) -> ReadOnlySession {
    open(root, frames, "claude", "0.119.2")
}

fn connect_codex(root: &Path, frames: &Value) -> ReadOnlySession {
    open(root, &frames["codex"], "codex", "2.18.0")
}

fn selected(id: Value, option: &str) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "result":{"outcome":{"outcome":"selected","optionId":option}}})
}

fn cancelled(id: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}})
}

#[test]
fn acp_readonly() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, "unchanged").unwrap();
    let frames = session_frames(&root);
    let mut session = connect(&root, &frames);
    let caps = session.capabilities();
    assert!(
        caps.read && caps.tool_read && caps.propose,
        "expected scoped read and proposal"
    );
    assert_eq!((&*caps.provider, &*caps.version), ("claude", "0.119.2"));
    assert!(!caps.cancel, "cancellation has not been observed");
    assert_eq!(
        session.permission(&frames["read"]),
        Some(selected(json!(7), "allow-once"))
    );
    assert_eq!(
        session.permission(&frames["edit"]),
        Some(selected(json!("7"), "reject"))
    );
    assert_eq!(
        session.permission(&frames["read"]),
        Some(selected(json!(7), "reject"))
    );

    for (pointer, value) in [
        ("/params/sessionId", json!("other")),
        ("/params/toolCall/kind", json!("execute")),
        ("/params/toolCall/name", json!("Bash")),
        (
            "/params/toolCall/rawInput",
            json!({"file_path":target,"command":"other"}),
        ),
        (
            "/params/toolCall/rawInput/file_path",
            json!(root.join("../schedule.md")),
        ),
        ("/params/toolCall/rawInput/file_path", json!("schedule.md")),
    ] {
        let mut request = frames["read"].clone();
        *request.pointer_mut(pointer).unwrap() = value;
        assert_eq!(
            connect(&root, &frames).permission(&request),
            Some(selected(json!(7), "reject")),
            "{pointer}"
        );
    }

    // Codex: the same document is attached. A read command is declined.
    let mut codex = connect_codex(&root, &frames);
    let caps = codex.capabilities();
    assert!(caps.read && caps.propose && !caps.tool_read && !caps.cancel);
    assert_eq!((&*caps.provider, &*caps.version), ("codex", "2.18.0"));
    assert_eq!(
        codex.document(),
        Some(json!({"type":"resource","resource":{
            "uri": format!("file://{}", target.display()), "text":"unchanged"
        }}))
    );
    assert_eq!(
        codex.permission(&frames["codex"]["read"]),
        Some(selected(json!(7), "decline"))
    );
    assert_eq!(
        codex.permission(&frames["codex"]["edit"]),
        Some(selected(json!("7"), "cancel"))
    );

    for (pointer, value) in [
        ("/initialize/result/protocolVersion", json!(2)),
        ("/initialize/result/agentInfo/version", json!("unverified")),
        ("/initialize/result/agentInfo/name", json!("claude")),
        ("/initialize/result/agentCapabilities", Value::Null),
        ("/new/id", json!("2")),
        ("/new/result/sessionId", json!("")),
        (
            "/new/result/modes/currentModeId",
            json!("bypassPermissions"),
        ),
        (
            "/new/result/configOptions/0/currentValue",
            json!("acceptEdits"),
        ),
    ] {
        let mut unsupported = frames.clone();
        *unsupported.pointer_mut(pointer).unwrap() = value;
        let mut observer = connect(&root, &unsupported);
        let caps = observer.capabilities();
        assert!(
            !caps.read && !caps.tool_read && !caps.propose && !caps.cancel,
            "{pointer}"
        );
        assert!(observer.document().is_none());
        assert_eq!(
            observer.permission(&frames["read"]),
            Some(selected(json!(7), "reject"))
        );
    }
    assert_eq!(fs::read_to_string(target).unwrap(), "unchanged");
}

#[test]
fn claude_read() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, b"synthetic").unwrap();
    let frames = session_frames(&root);
    let client = || connect(&root, &frames);
    let read = &frames["read"];
    let once = Some(selected(json!(7), "allow-once"));
    let reject = Some(selected(json!(7), "reject"));
    let cancel = Some(cancelled(json!(7)));
    let mut ok = client();
    assert_eq!(ok.permission(read), once);
    assert_eq!(ok.permission(read), reject);
    // Another Read of the same document is not a second grant.
    let mut again = read.clone();
    again["id"] = json!(8);
    again["params"]["toolCall"]["toolCallId"] = json!("read-C");
    assert_eq!(ok.permission(&again), Some(selected(json!(8), "reject")));
    let mut reordered = read.clone();
    reordered["params"]["options"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(client().permission(&reordered), once);
    // A plain request without the optional update choice is also one-shot.
    // 0.119.2 sends no request _meta to a client without the AIR extension.
    // A presentation-only _meta is still not authority.
    let mut plain = read.clone();
    plain["params"]["options"].as_array_mut().unwrap().remove(1);
    assert_eq!(client().permission(&plain), once);
    plain["params"]["_meta"] = json!({"permission":{"version":1,"title":"Read schedule.md"}});
    assert_eq!(client().permission(&plain), once);

    // The display title is never the authority. The path and shape are.
    let mut other = read.clone();
    other["params"]["toolCall"]["title"] = json!(target);
    other["params"]["toolCall"]["rawInput"]["file_path"] = json!(root.join("other.md"));
    other["params"]["toolCall"]["locations"][0]["path"] = json!(root.join("other.md"));
    assert_eq!(client().permission(&other), reject);
    for (ptr, value) in [
        ("/params/sessionId", json!("other")),
        ("/params/toolCall/status", json!("completed")),
        ("/params/toolCall/name", json!("Grep")),
        ("/params/toolCall/kind", json!("search")),
        (
            "/params/toolCall/locations/0/path",
            json!(root.join("other.md")),
        ),
        ("/params/toolCall/locations/0/line", json!(40)),
        ("/params/toolCall/locations", json!([])),
        (
            "/params/toolCall/locations",
            json!([{"path":target},{"path":target}]),
        ),
        ("/params/toolCall/content", json!([{"type":"content"}])),
        ("/params/toolCall/rawInput", json!({"path":target})),
        (
            "/params/toolCall/rawInput",
            json!({"file_path":target,"offset":40,"limit":10}),
        ),
    ] {
        let mut bad = read.clone();
        *bad.pointer_mut(ptr).unwrap() = value;
        assert_eq!(client().permission(&bad), reject, "{ptr}");
    }
    // A subagent's request names its parent tool use.
    let mut child = read.clone();
    child["params"]["toolCall"]["_meta"] =
        json!({"claudeCode":{"toolName":"Read","parentToolUseId":"toolu_parent"}});
    assert_eq!(client().permission(&child), reject);
    let mut unknown = read.clone();
    unknown["params"]["extra"] = json!(true);
    assert_eq!(client().permission(&unknown), reject);

    // Neither a positive nor a negative decision can use a mislabelled ID.
    for base in [read, &other] {
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            let mut bad = base.clone();
            let opts = &mut bad["params"]["options"];
            let id = opts[a]["optionId"].take();
            opts[a]["optionId"] = opts[b]["optionId"].take();
            opts[b]["optionId"] = id;
            assert_eq!(client().permission(&bad), cancel);
        }
        let mut bad = base.clone();
        bad["params"]["options"][2]["optionId"] = json!("allow-once");
        assert_eq!(client().permission(&bad), cancel);
        bad["params"]["options"][2]["optionId"] = json!("exit-plan-bypass");
        bad["params"]["options"][2]["kind"] = json!("allow_always");
        assert_eq!(client().permission(&bad), cancel, "no reject remains");
    }
    for mut unsupported in [
        open(&root, &frames, "Claude", "0.119.2"),
        open(&root, &frames, "claude", "0.119.1"),
        open(&root, &frames, "codex", "0.119.2"),
        open(&root, &frames, "opencode", "2.3.2"),
    ] {
        let caps = unsupported.capabilities();
        assert!(!caps.read && !caps.propose && !caps.cancel);
        // Without a pinned adapter no option ID is known, not even reject.
        assert_eq!(unsupported.permission(read), cancel);
    }
    assert_eq!(fs::read(&target).unwrap(), b"synthetic");
}

#[test]
fn codex_readonly() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, b"synthetic").unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let decline = Some(selected(json!(7), "decline"));
    let mut session = connect_codex(&root, &frames);
    // Neither the read-like title nor the exact path makes a command a read.
    assert_eq!(session.permission(&codex["read"]), decline);
    let mut repeat = codex["read"].clone();
    repeat["id"] = json!(8);
    repeat["params"]["toolCall"]["toolCallId"] = json!("call-C");
    assert_eq!(
        session.permission(&repeat),
        Some(selected(json!(8), "decline"))
    );
    // The direct Read shape of the other adapter is still not a grant.
    let mut foreign = frames["read"].clone();
    foreign["id"] = json!(9);
    foreign["params"]["sessionId"] = json!("isolated-codex");
    foreign["params"]["options"] = codex["read"]["params"]["options"].clone();
    assert_eq!(
        session.permission(&foreign),
        Some(selected(json!(9), "decline"))
    );
    let mut reordered = codex["read"].clone();
    reordered["id"] = json!(10);
    reordered["params"]["options"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        connect_codex(&root, &frames).permission(&reordered),
        Some(selected(json!(10), "decline"))
    );
    // A file change offers no decline. Only cancel is negative.
    assert_eq!(
        connect_codex(&root, &frames).permission(&codex["edit"]),
        Some(selected(json!("7"), "cancel"))
    );
    for (ptr, value) in [
        ("/params/options/2/kind", json!("allow_once")),
        ("/params/options/2/optionId", json!("allow_once")),
        ("/params/options/0/kind", json!("reject_once")),
    ] {
        let mut bad = codex["read"].clone();
        *bad.pointer_mut(ptr).unwrap() = value;
        assert_eq!(
            connect_codex(&root, &frames).permission(&bad),
            Some(cancelled(json!(7))),
            "{ptr}"
        );
    }
    let mut bad = codex["read"].clone();
    bad["params"]["options"].as_array_mut().unwrap().truncate(2);
    assert_eq!(
        connect_codex(&root, &frames).permission(&bad),
        Some(cancelled(json!(7))),
        "no negative option"
    );

    // Modes that approve on the client's behalf, or no attachment, observe only.
    for (ptr, value) in [
        ("/new/result/modes/currentModeId", json!("agent")),
        (
            "/new/result/modes/currentModeId",
            json!("agent-full-access"),
        ),
        ("/new/result/configOptions/0/currentValue", json!("agent")),
        ("/new/result/modes", Value::Null),
        (
            "/initialize/result/agentCapabilities/promptCapabilities/embeddedContext",
            json!(false),
        ),
        (
            "/initialize/result/agentInfo/name",
            json!("@agentclientprotocol/claude-agent-acp"),
        ),
    ] {
        let mut unsupported = codex.clone();
        *unsupported.pointer_mut(ptr).unwrap() = value;
        let observer = open(&root, &unsupported, "codex", "2.18.0");
        let caps = observer.capabilities();
        assert!(!caps.read && !caps.propose && !caps.tool_read, "{ptr}");
        assert!(observer.document().is_none(), "{ptr}");
    }
    // A Claude session can attach the same document without a tool read.
    let claude = connect(&root, &frames);
    assert_eq!(claude.document(), connect_codex(&root, &frames).document());
    let mut plain = frames.clone();
    plain["initialize"]["result"]["agentCapabilities"]["promptCapabilities"] = json!({});
    let tool_only = connect(&root, &plain);
    assert!(tool_only.capabilities().tool_read && tool_only.document().is_none());

    // Names outside the plain path alphabet are percent-encoded.
    fs::write(root.join("a b%.md"), b"x").unwrap();
    let spaced = ReadOnlySession::negotiate(&root, "a b%.md", "codex", "2.18.0", |request| {
        match request["method"].as_str()? {
            "initialize" => Some(codex["initialize"].clone()),
            _ => Some(codex["new"].clone()),
        }
    });
    let uri = spaced.document().unwrap()["resource"]["uri"].clone();
    assert_eq!(uri, json!(format!("file://{}/a%20b%25.md", root.display())));
    assert_eq!(fs::read(&target).unwrap(), b"synthetic");
}

use agent_collaboration_baseline::acp::{AcpTurns, ConnectionScope, Queued};

fn read_request(read: &Value, id: i64, tool: &str) -> Value {
    let mut frame = read.clone();
    frame["id"] = json!(id);
    frame["params"]["toolCall"]["toolCallId"] = json!(tool);
    frame
}

#[test]
fn one_read_per_turn() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"test").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let read = &frames["read"];
    let mut t = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(t.begin(&trace["prompt"], &binding));
    assert_eq!(t.queue(read), Queued::Pending);
    assert_eq!(
        t.queue(&read_request(read, 8, "read-second")),
        Queued::Pending
    );
    assert_eq!(
        t.decide(&json!(7), &binding),
        Some(selected(json!(7), "allow-once"))
    );
    assert_eq!(
        t.decide(&json!(8), &binding),
        Some(selected(json!(8), "reject"))
    );
    assert_eq!(
        t.queue(&read_request(read, 9, "read-third")),
        Queued::Pending
    );
    let (_, replies) = t.cancel().unwrap();
    assert_eq!(replies, [cancelled(json!(9))]);
    assert!(t.finish(&trace["cancelled"], &binding));
    // The follow-up turn may read the document once more, and only once.
    assert!(t.begin(&trace["next"], &binding));
    assert_eq!(
        t.queue(&read_request(read, 10, "read-next")),
        Queued::Pending
    );
    assert_eq!(
        t.queue(&read_request(read, 11, "read-next-2")),
        Queued::Pending
    );
    assert_eq!(
        t.decide(&json!(10), &binding),
        Some(selected(json!(10), "allow-once"))
    );
    assert_eq!(
        t.decide(&json!(11), &binding),
        Some(selected(json!(11), "reject"))
    );
    assert!(t.finish(&trace["completed"], &binding));
}

#[test]
fn model_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, b"test").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let choice = |category: &str, value: &str| {
        json!({
            "id":category,"category":category,"type":"select","name":"Setting","currentValue":value,
            "options":[{"value":"synthetic-a","name":"A"},{"value":"synthetic-b","name":"B"}]
        })
    };
    let update = |session: &str, options: Value| {
        json!({
            "jsonrpc":"2.0","method":"session/update","params":{"sessionId":session,
                "update":{"sessionUpdate":"config_option_update","configOptions":options}}
        })
    };
    let mode_update = |session: &str, mode: &str| {
        json!({
            "jsonrpc":"2.0","method":"session/update","params":{"sessionId":session,
                "update":{"sessionUpdate":"current_mode_update","currentModeId":mode}}
        })
    };
    for (provider, mode, session) in [
        ("claude", "default", "isolated"),
        ("codex", "read-only", "isolated-codex"),
    ] {
        let side = if provider == "claude" {
            frames.clone()
        } else {
            frames["codex"].clone()
        };
        let version = side["initialize"]["result"]["agentInfo"]["version"]
            .as_str()
            .unwrap()
            .to_owned();
        let binding = ConnectionScope {
            provider: provider.into(),
            model: "synthetic-a".into(),
            path: root.clone(),
        };
        let original = choice("model", "synthetic-a");
        let changed = choice("model", "synthetic-b");
        let bind_with = |options: Value| {
            let mut side = side.clone();
            side["new"]["result"]["configOptions"] = options;
            AcpTurns::bind(open(&root, &side, provider, &version), binding.clone())
        };
        let mut prompt = trace["prompt"].clone();
        prompt["params"]["sessionId"] = json!(session);
        let mut next = trace["next"].clone();
        next["params"]["sessionId"] = json!(session);
        let read = &side["read"];
        let mode_option = choice("mode", mode);
        let allowed = if provider == "claude" {
            selected(json!(7), "allow-once")
        } else {
            selected(json!(7), "decline")
        };

        assert!(bind_with(json!([changed.clone(), mode_option.clone()])).is_none());
        assert!(bind_with(json!([original.clone(), changed.clone()])).is_none());
        assert!(bind_with(json!([choice("model", " ")])).is_none());
        let mut t = bind_with(json!([original.clone(), mode_option.clone()])).unwrap();
        assert!(t.begin(&prompt, &binding));
        assert_eq!(t.queue(read), Queued::Pending);
        assert_eq!(
            t.queue(&update(session, json!([changed.clone()]))),
            Queued::Invalid
        );
        assert_eq!(t.decide(&json!(7), &binding), None, "{provider}");
        // Reverting the reported model does not restore the transport.
        assert_eq!(
            t.queue(&update(session, json!([original.clone()]))),
            Queued::Invalid
        );
        assert!(!t.check_scope(&binding));
        assert!(!t.capabilities().read && !t.capabilities().propose && !t.capabilities().cancel);
        assert!(!t.begin(&next, &binding));
        assert!(t.cancel().is_none());

        // Unchanged values, catalog churn and another session do not revoke.
        let mut next_turn = bind_with(json!([original.clone(), mode_option.clone()])).unwrap();
        assert!(next_turn.begin(&prompt, &binding));
        assert_eq!(next_turn.queue(read), Queued::Pending);
        let mut reordered = original.clone();
        reordered["options"].as_array_mut().unwrap().reverse();
        for frame in [
            update(session, json!([reordered, mode_option.clone()])),
            update(
                session,
                json!([{"id":"fast","category":"other","type":"boolean"}]),
            ),
            update("other", json!([changed.clone()])),
            mode_update("other", "bypassPermissions"),
            mode_update(session, mode),
        ] {
            assert_eq!(next_turn.queue(&frame), Queued::Invalid);
        }
        assert_eq!(next_turn.decide(&json!(7), &binding), Some(allowed));

        // A mode change revokes, even before any permission is decided.
        for frame in [
            mode_update(session, "bypassPermissions"),
            mode_update(session, "agent-full-access"),
            update(session, json!([choice("mode", "acceptEdits")])),
            update(session, json!([original.clone(), original.clone()])),
        ] {
            let mut revoked = bind_with(json!([original.clone()])).unwrap();
            assert!(revoked.begin(&prompt, &binding));
            assert_eq!(revoked.queue(read), Queued::Pending);
            assert_eq!(revoked.queue(&frame), Queued::Invalid);
            assert_eq!(revoked.decide(&json!(7), &binding), None, "{frame}");
            assert!(!revoked.check_scope(&binding));
        }
        // A trusted binding of another model rejects the reported one.
        let other = ConnectionScope {
            model: "synthetic-b".into(),
            ..binding.clone()
        };
        let mut side_b = side.clone();
        side_b["new"]["result"]["configOptions"] = json!([original.clone()]);
        assert!(AcpTurns::bind(open(&root, &side_b, provider, &version), other).is_none());
    }
    assert_eq!(fs::read(target).unwrap(), b"test");
}

#[cfg(unix)]
#[test]
fn cancel_permission_request() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"test").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let open = || {
        let mut h = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(h.begin(&trace["next"], &binding));
        h
    };
    let withdraw =
        |id: Value| json!({"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":id}});
    let cancelled =
        |id: Value| json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}});
    let (mut a, mut b) = (open(), open());
    let request = &frames["read"];
    let notice = withdraw(json!(7));
    assert_eq!(a.queue(request), Queued::Pending);
    assert_eq!(b.queue(request), Queued::Pending);
    assert_eq!(a.queue(&withdraw(json!("7"))), Queued::Invalid);
    assert_eq!(a.queue(&withdraw(json!(8))), Queued::Invalid);
    for (key, value) in [
        ("id", Value::Null),
        ("result", json!({})),
        ("error", json!({})),
        ("jsonrpc", json!("1.0")),
        ("params", json!({"requestId":7,"sessionId":"other"})),
        ("params", json!({"requestId":7,"_meta":false})),
        ("params", json!({})),
    ] {
        let mut invalid = notice.clone();
        invalid[key] = value;
        assert_eq!(a.queue(&invalid), Queued::Invalid);
    }
    assert_eq!(a.queue(&frames["edit"]), Queued::Pending);
    let response = a.queue(&notice);
    let late = a.decide(&json!(7), &binding);
    assert_eq!((response, late), (Queued::Reply(cancelled(json!(7))), None));
    assert_eq!(a.queue(&notice), Queued::Invalid);
    assert_eq!(a.queue(request), Queued::Invalid);
    assert_eq!(
        a.decide(&json!("7"), &binding),
        Some(selected(json!("7"), "reject"))
    );
    assert_eq!(a.queue(&withdraw(json!("7"))), Queued::Invalid);
    assert_eq!(
        b.decide(&json!(7), &binding),
        Some(selected(json!(7), "allow-once"))
    );
    assert_eq!(b.queue(&notice), Queued::Invalid);
    let caps = a.capabilities();
    assert!(caps.read && caps.propose && !caps.cancel);
    assert!(a.finish(&trace["completed"], &binding));

    // A prior full turn cancellation already replied to the waiting request.
    assert_eq!(
        b.queue(&read_request(request, 8, "pending")),
        Queued::Pending
    );
    let (_, replies) = b.cancel().unwrap();
    assert_eq!(replies, [cancelled(json!(8))]);
    assert_eq!(b.queue(&withdraw(json!(8))), Queued::Invalid);
    let mut terminal = trace["cancelled"].clone();
    terminal["id"] = json!(22);
    assert!(b.finish(&terminal, &binding));

    // A permission withdrawal on a registered turn does not cancel the review.
    use agent_collaboration_baseline::acp::{ReviewEvent, ReviewOutcome, ReviewScope};
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let binding = ConnectionScope {
        path: root.clone(),
        ..binding
    };
    let frames = session_frames(&root);
    let request = &frames["read"];
    let mut live = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    let owner = team_client::caller("viewer");
    let scope = ReviewScope {
        work_id: "withdrawal",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    assert!(live.begin(&trace["next"], &binding));
    live.register_review(&mut c.db, &scope, &binding, || 11)
        .unwrap();
    let before =
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 11)
            .unwrap();
    assert_eq!(live.queue(request), Queued::Pending);
    assert_eq!(
        live.queue(&read_request(request, 8, "remaining")),
        Queued::Pending
    );
    let mut annotated = notice;
    annotated["params"]["_meta"] = json!({"opaque":true});
    assert_eq!(live.queue(&annotated), Queued::Reply(cancelled(json!(7))));
    assert_eq!(
        live.decide_review(&mut c.db, &scope, &binding, &json!(7), || 12),
        None
    );
    assert_eq!(
        live.decide_review(&mut c.db, &scope, &binding, &json!(8), || 12),
        Some(selected(json!(8), "allow-once"))
    );
    assert_eq!(
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 12)
            .unwrap(),
        before
    );
    let event = ReviewEvent {
        generation: scope.generation,
        session: "isolated",
        sequence: 42,
        terminal: &trace["completed"],
        proposal: "review",
    };
    assert_eq!(
        live.record_review(&mut c.db, &scope, &binding, event, || 13)
            .unwrap(),
        ReviewOutcome::Recorded
    );
    let done =
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 13)
            .unwrap();
    assert_eq!(
        (done.cancel_requested_at, done.first_event),
        (None, Some(42))
    );
    assert_eq!(c.count("execution_outbox"), 0);
}

#[test]
fn acp_cancel() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, "synthetic").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let mut direct = connect(&root, &frames);
    assert!(direct.permission(&trace["cancel"]).is_none());
    for request in [&frames["edit"], &frames["read"]] {
        assert_eq!(
            direct.permission(request),
            Some(
                json!({"jsonrpc":"2.0","id":request["id"],"result":{"outcome":{"outcome":"cancelled"}}})
            ),
            "a late permission must not select any option after cancellation"
        );
    }
    assert!(!direct.capabilities().read && !direct.capabilities().propose);
    let binding = ConnectionScope {
        provider: trace["binding"]["provider"].as_str().unwrap().into(),
        model: trace["binding"]["model"].as_str().unwrap().into(),
        path: root.clone(),
    };
    let new_turns = || AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    let mut session = new_turns();
    let a = &frames["read"];
    let b = &frames["edit"];
    assert!(session.begin(&trace["prompt"], &binding));
    assert_eq!(session.queue(a), Queued::Pending);
    assert_eq!(session.queue(b), Queued::Pending);
    assert_eq!(session.queue(b), Queued::Invalid);
    assert_eq!(
        session.decide(&json!("7"), &binding),
        Some(selected(json!("7"), "reject"))
    );
    assert_eq!(
        session.decide(&json!(7), &binding),
        Some(selected(json!(7), "allow-once"))
    );
    assert_eq!(session.decide(&json!(7), &binding), None);

    let waiting = read_request(a, 8, "pending");
    assert_eq!(session.queue(&waiting), Queued::Pending);
    assert_eq!(
        session.queue(&read_request(a, 9, "pending-2")),
        Queued::Pending
    );
    let (notice, mut replies) = session.cancel().unwrap();
    assert_eq!(notice, trace["cancel"]);
    let cancelled =
        |id| json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}});
    replies.sort_by_key(|r| r["id"].as_i64());
    assert_eq!(replies, [cancelled(8), cancelled(9)]);
    assert!(session.cancel().is_none());
    assert_eq!(session.decide(&json!(8), &binding), None);
    assert_eq!(
        session.queue(&read_request(a, 11, "late")),
        Queued::Reply(cancelled(11))
    );
    assert!(!session.begin(&trace["next"], &binding));
    assert!(!session.finish(&notice, &binding));
    assert!(!session.finish(&replies[0], &binding));
    for (pointer, value) in [
        ("/id", json!("21")),
        ("/id", json!(22)),
        ("/result/stopReason", json!("end_turn")),
    ] {
        let mut wrong = trace["cancelled"].clone();
        *wrong.pointer_mut(pointer).unwrap() = value;
        assert!(!session.finish(&wrong, &binding));
        assert!(!session.begin(&trace["next"], &binding));
    }
    assert!(!session.capabilities().cancel);
    assert!(session.finish(&trace["cancelled"], &binding));
    assert!(session.capabilities().cancel);
    assert!(!session.begin(&trace["prompt"], &binding));
    assert!(session.begin(&trace["next"], &binding));
    assert!(!session.finish(&trace["cancelled"], &binding));
    assert_eq!(session.queue(&waiting), Queued::Invalid);
    assert_eq!(
        session.queue(&read_request(a, 12, "pending")),
        Queued::Reply(cancelled(12))
    );
    assert_eq!(
        session.queue(&read_request(a, 10, "fresh")),
        Queued::Pending
    );
    assert!(!session.finish(&trace["completed"], &binding));
    assert_eq!(
        session.decide(&json!(10), &binding),
        Some(selected(json!(10), "allow-once"))
    );
    assert!(session.finish(&trace["completed"], &binding));

    for changed in [
        ConnectionScope {
            provider: trace["changes"]["provider"].as_str().unwrap().into(),
            ..binding.clone()
        },
        ConnectionScope {
            model: trace["changes"]["model"].as_str().unwrap().into(),
            ..binding.clone()
        },
        ConnectionScope {
            path: root.join(trace["changes"]["path"].as_str().unwrap()),
            ..binding.clone()
        },
    ] {
        let mut scoped = new_turns();
        assert!(scoped.begin(&trace["prompt"], &binding));
        assert_eq!(scoped.queue(a), Queued::Pending);
        assert_eq!(scoped.queue(&waiting), Queued::Pending);
        assert_eq!(scoped.decide(&json!(7), &changed), None);
        assert_eq!(scoped.decide(&json!(8), &binding), None);
        assert!(!scoped.check_scope(&binding));
        assert!(!scoped.capabilities().propose && !scoped.capabilities().read);
        assert!(!scoped.begin(&trace["next"], &binding));
    }
    session.disconnect();
    assert!(!session.capabilities().cancel);
    assert!(!session.begin(&trace["next"], &binding));
    assert_eq!(fs::read_to_string(target).unwrap(), "synthetic");
}

#[test]
fn codex_cancel() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, "synthetic").unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "codex".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let on = |frame: &Value| {
        let mut frame = frame.clone();
        frame["params"]["sessionId"] = json!("isolated-codex");
        frame
    };
    let mut session = AcpTurns::bind(connect_codex(&root, &frames), binding.clone()).unwrap();
    let document = session.document().unwrap();
    // The prompt may attach only the bound document with its current text.
    let attach = |id: u64, block: &Value| {
        json!({"jsonrpc":"2.0","id":id,"method":"session/prompt","params":{
            "sessionId":"isolated-codex",
            "prompt":[{"type":"text","text":"Review the attached schedule."}, block]
        }})
    };
    let mut stale = document.clone();
    stale["resource"]["text"] = json!("older text");
    let mut elsewhere = document.clone();
    elsewhere["resource"]["uri"] = json!(format!("file://{}/other.md", root.display()));
    let mut extra = document.clone();
    extra["resource"]["blob"] = json!("AA==");
    for (id, block) in [
        (30, stale),
        (31, elsewhere),
        (32, extra),
        (
            33,
            json!({"type":"resource_link","uri":document["resource"]["uri"],"name":"x"}),
        ),
        (
            34,
            json!({"type":"image","data":"AA==","mimeType":"image/png"}),
        ),
        (35, json!({"type":"text","text":"x","annotations":{}})),
    ] {
        assert!(!session.begin(&attach(id, &block), &binding), "{block}");
    }
    let mut empty = trace["prompt"].clone();
    empty["params"]["prompt"] = json!([]);
    assert!(!session.begin(&on(&empty), &binding));
    let mut typed = document.clone();
    typed["resource"]["mimeType"] = json!("text/markdown");
    assert!(session.begin(&attach(21, &typed), &binding));

    // B, a file change, is answered before A, a read command. Neither runs.
    let a = &codex["read"];
    let b = &codex["edit"];
    assert_eq!(session.queue(a), Queued::Pending);
    assert_eq!(session.queue(b), Queued::Pending);
    assert_eq!(session.queue(b), Queued::Invalid);
    assert_eq!(
        session.decide(&json!("7"), &binding),
        Some(selected(json!("7"), "cancel"))
    );
    assert_eq!(
        session.decide(&json!(7), &binding),
        Some(selected(json!(7), "decline"))
    );
    assert_eq!(
        session.queue(&read_request(a, 8, "call-pending")),
        Queued::Pending
    );
    let (notice, replies) = session.cancel().unwrap();
    assert_eq!(notice, on(&trace["cancel"]));
    assert_eq!(replies, [cancelled(json!(8))]);
    assert_eq!(
        session.queue(&read_request(a, 9, "call-late")),
        Queued::Reply(cancelled(json!(9)))
    );
    assert!(!session.begin(&attach(22, &document), &binding));
    assert!(!session.finish(&trace["completed"], &binding));
    assert!(session.finish(&trace["cancelled"], &binding));
    assert!(session.capabilities().cancel);
    // The follow-up turn re-reads the document. An edit made meanwhile is
    // attached as it is now, and the previous text no longer qualifies.
    fs::write(&target, "changed meanwhile").unwrap();
    assert!(!session.begin(&attach(22, &document), &binding));
    let fresh = session.document().unwrap();
    assert!(session.begin(&attach(22, &fresh), &binding));
    assert_eq!(
        session.queue(&read_request(a, 10, "call-next")),
        Queued::Pending
    );
    assert_eq!(
        session.decide(&json!(10), &binding),
        Some(selected(json!(10), "decline"))
    );
    assert!(session.finish(&trace["completed"], &binding));

    // A Claude prompt cannot be replayed into the Codex session.
    assert!(!session.begin(&trace["next"], &binding));
    for changed in [
        ConnectionScope {
            provider: "claude".into(),
            ..binding.clone()
        },
        ConnectionScope {
            model: "synthetic-b".into(),
            ..binding.clone()
        },
        ConnectionScope {
            path: root.join("root-b"),
            ..binding.clone()
        },
    ] {
        let mut scoped = AcpTurns::bind(connect_codex(&root, &frames), binding.clone()).unwrap();
        assert!(scoped.begin(&attach(21, &scoped.document().unwrap()), &binding));
        assert_eq!(scoped.queue(a), Queued::Pending);
        assert_eq!(scoped.decide(&json!(7), &changed), None);
        assert!(!scoped.check_scope(&binding));
        assert!(scoped.document().is_none());
    }
    assert_eq!(fs::read_to_string(target).unwrap(), "changed meanwhile");
}

// Claude 0.119.2 can end a turn with max_tokens, max_turn_requests or refusal. Any
// stop reason other than end_turn or cancelled, or an error, for the open
// prompt closes the transport without success, cancellation or retry.
#[test]
fn nonsuccess_stop() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    fs::write(&target, "synthetic").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let new_turns = || AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    let stop =
        |id: Value, reason: &str| json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":reason}});
    let closed = |turns: &mut AcpTurns| {
        assert!(!turns.check_scope(&binding));
        let caps = turns.capabilities();
        assert!(!caps.read && !caps.propose && !caps.cancel);
        assert!(!turns.begin(&trace["next"], &binding));
        assert!(turns.document().is_none());
    };
    for reason in ["max_tokens", "max_turn_requests", "refusal"] {
        // While running, with a permission request still open.
        let mut turns = new_turns();
        assert!(turns.begin(&trace["prompt"], &binding));
        assert_eq!(turns.queue(&frames["read"]), Queued::Pending);
        for wrong in [stop(json!(22), reason), stop(json!("21"), reason)] {
            assert!(!turns.finish(&wrong, &binding));
            assert!(turns.check_scope(&binding), "another ID changes nothing");
        }
        assert!(!turns.finish(&stop(json!(21), reason), &binding));
        closed(&mut turns);
        assert_eq!(turns.decide(&json!(7), &binding), None);
        assert!(!turns.finish(&trace["cancelled"], &binding));
        assert!(!turns.finish(&stop(json!(21), "end_turn"), &binding));

        // After the cancel notice. Only cancelled proves the cancellation.
        let mut turns = new_turns();
        assert!(turns.begin(&trace["prompt"], &binding));
        let (notice, replies) = turns.cancel().unwrap();
        assert_eq!(notice, trace["cancel"]);
        assert!(replies.is_empty());
        assert!(!turns.finish(&stop(json!(21), reason), &binding));
        closed(&mut turns);
        assert!(!turns.finish(&trace["cancelled"], &binding));
        assert!(!turns.capabilities().cancel);
    }

    // An error response to the open prompt also ends it.
    let mut turns = new_turns();
    assert!(turns.begin(&trace["prompt"], &binding));
    let mut error = json!({"jsonrpc":"2.0","id":22,"error":{"code":-32603,"message":"synthetic"}});
    assert!(!turns.finish(&error, &binding));
    assert!(turns.check_scope(&binding));
    error["id"] = json!(21);
    assert!(!turns.finish(&error, &binding));
    closed(&mut turns);

    // A malformed or contradictory error is not a terminal. The prompt stays
    // open and its real response still ends it.
    let mut turns = new_turns();
    assert!(turns.begin(&trace["prompt"], &binding));
    for malformed in [
        json!({"jsonrpc":"2.0","id":21,"error":null}),
        json!({"jsonrpc":"2.0","id":21,"error":{}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":"-32603","message":"m"}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":1.5,"message":"m"}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":2147483648_i64,"message":"m"}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":-32603}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":-32603,"message":3}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":-32603,"message":"m","detail":1}}),
        json!({"jsonrpc":"2.0","id":21,"error":{"code":-32603,"message":"m"},
            "result":{"stopReason":"end_turn"}}),
    ] {
        assert!(!turns.finish(&malformed, &binding), "{malformed}");
        assert!(turns.check_scope(&binding), "{malformed}");
    }
    assert!(turns.finish(&stop(json!(21), "end_turn"), &binding));
    let mut turns = new_turns();
    assert!(turns.begin(&trace["prompt"], &binding));
    let error = json!({"jsonrpc":"2.0","id":21,
        "error":{"code":-32603,"message":"synthetic","data":{"retry":false}}});
    assert!(!turns.finish(&error, &binding));
    closed(&mut turns);

    // An unknown stop reason is not a terminal this policy recognizes.
    let mut turns = new_turns();
    assert!(turns.begin(&trace["prompt"], &binding));
    assert!(!turns.finish(&stop(json!(21), "paused"), &binding));
    assert!(turns.check_scope(&binding));
    assert!(turns.finish(&stop(json!(21), "end_turn"), &binding));
    assert!(turns.begin(&trace["next"], &binding));
    assert_eq!(fs::read_to_string(target).unwrap(), "synthetic");
}

#[cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

#[cfg(unix)]
#[test]
fn resume_without_grant() {
    use agent_collaboration_baseline::{
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
        *,
    };
    use team_client::caller;
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = caller("viewer");
    let review = ReviewScope {
        work_id: "review-01",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let event = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 42,
        terminal: &trace["completed"],
        proposal: "A",
    };
    let replay_turn = || {
        let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(turns.begin(&trace["next"], &binding));
        turns
    };
    let reopen = || Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let mut first_count = 0;
    for attempt in 0..2 {
        let mut turns = replay_turn();
        if attempt == 0 {
            assert_eq!(
                turns
                    .register_review(&mut c.db, &review, &binding, || 11)
                    .unwrap()
                    .as_deref(),
                Some("2026-12-27")
            );
            let mut wrong_id = trace["completed"].clone();
            wrong_id["id"] = json!("22");
            for invalid in [
                ReviewEvent {
                    generation: "g0",
                    ..event
                },
                ReviewEvent {
                    session: "prior",
                    ..event
                },
                ReviewEvent {
                    terminal: &wrong_id,
                    ..event
                },
                ReviewEvent {
                    proposal: "",
                    ..event
                },
            ] {
                assert!(matches!(
                    turns.record_review(
                        &mut c.db,
                        &review,
                        &binding,
                        ReviewEvent {
                            sequence: 41,
                            ..invalid
                        },
                        || 12
                    ),
                    Err(Error::InvalidTransition)
                ));
            }
            assert_eq!(
                c.db.resume_acp(&owner, "due-01", "review-01", 12)
                    .unwrap()
                    .first_event,
                None
            );
        } else {
            assert!(matches!(
                turns.register_review(&mut c.db, &review, &binding, || 14),
                Err(Error::RequestConflict)
            ));
            assert!(matches!(
                turns.record_review(
                    &mut c.db,
                    &review,
                    &binding,
                    ReviewEvent {
                        proposal: "B",
                        ..event
                    },
                    || 14
                ),
                Err(Error::RequestConflict)
            ));
        }
        match turns
            .record_review(&mut c.db, &review, &binding, event, || 13 + attempt)
            .unwrap()
        {
            ReviewOutcome::Recorded => first_count += 1,
            ReviewOutcome::Replay => assert_eq!(attempt, 1),
            other => panic!("unexpected {other:?}"),
        }
        c.db = reopen();
    }
    assert_eq!(
        first_count, 1,
        "prompt completion alone cannot deduplicate a result across restart"
    );
    assert_eq!(
        replay_turn()
            .record_review(
                &mut c.db,
                &review,
                &binding,
                ReviewEvent {
                    sequence: 43,
                    ..event
                },
                || 15
            )
            .unwrap(),
        ReviewOutcome::Replay
    );
    let status = c.db.resume_acp(&owner, "due-01", "review-01", 15).unwrap();
    assert_eq!(
        (
            status.first_event,
            status.recorded_at,
            status.proposal_digest
        ),
        (Some(42), Some(13), Some(sha256(b"A")))
    );
    assert_eq!(c.count("acp_reviews"), 1);
    assert!(matches!(
        replay_turn().record_review(
            &mut c.db,
            &ReviewScope {
                assignment_epoch: 2,
                ..review
            },
            &binding,
            event,
            || 16
        ),
        Err(Error::AppointmentInactive)
    ));
    assert!(matches!(
        replay_turn().record_review(
            &mut c.db,
            &ReviewScope {
                appointment: "assign-executor",
                ..review
            },
            &binding,
            event,
            || 16
        ),
        Err(Error::AppointmentInactive)
    ));

    let cancelled = ReviewScope {
        work_id: "review-02",
        ..review
    };
    let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(turns.begin(&trace["prompt"], &binding));
    turns
        .register_review(&mut c.db, &cancelled, &binding, || 17)
        .unwrap();
    turns
        .cancel_review(&mut c.db, &cancelled, &binding, || 17)
        .unwrap();
    let stop = ReviewEvent {
        terminal: &trace["cancelled"],
        proposal: "",
        sequence: 44,
        ..event
    };
    assert_eq!(
        turns
            .record_review(&mut c.db, &cancelled, &binding, stop, || 18)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    c.db = reopen();
    let receipt = c.db.resume_acp(&owner, "due-01", "review-02", 19).unwrap();
    assert_eq!(
        (receipt.first_event, receipt.proposal_digest),
        (Some(44), None)
    );
    let mut late = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(late.begin(&trace["prompt"], &binding));
    let mut completion = trace["completed"].clone();
    completion["id"] = json!(21);
    assert!(matches!(
        late.record_review(
            &mut c.db,
            &cancelled,
            &binding,
            ReviewEvent {
                terminal: &completion,
                sequence: 45,
                ..event
            },
            || 19
        ),
        Err(Error::RequestConflict)
    ));

    // Existing simulated work lost its reply. Only the original start may be
    // inspected. The fixture never invokes a route or changes a document.
    let worker = caller("worker");
    let window = Window {
        from: 10,
        until: 300,
    };
    let target = TargetSnapshot {
        id: "schedule.md".into(),
        digest: sha256(b"Deadline 2026-12-22"),
    };
    let req = ExecutionRequest {
        id: "once".into(),
        case_id: "due-01".into(),
        approval_id: "approved".into(),
        native_target: NativeTarget {
            device: "mac-a".into(),
            provider: "test".into(),
            session: "run".into(),
            physical_id: "workspace".into(),
        },
    };
    c.db.grant_appointment_start(
        &owner,
        "assign-executor",
        &CaseStartGrant {
            id: "grant".into(),
            principal: "worker".into(),
            case_id: req.case_id.clone(),
            window,
        },
        20,
    )
    .unwrap();
    let Decision::Ready(src) = c.db.resolve_case(&owner, "due-01", 20).unwrap() else {
        panic!("expected ready source")
    };
    c.db.approve_execution(
        &owner,
        &CaseApproval {
            id: req.approval_id.clone(),
            case_id: req.case_id.clone(),
            grant_id: "grant".into(),
            source: src.version,
            target: target.clone(),
        },
        &ExecutionPlan {
            native_target: req.native_target.clone(),
            budget_id: "period".into(),
            max_units: 0, // The fixture appointment is explicitly cost-free.
            observer: "audit".into(),
            effect_digest: sha256(b"27"),
        },
        20,
    )
    .unwrap();
    c.db.register_route(
        &worker,
        &FixtureRoute {
            id: "fixture".into(),
            profile: "worker".into(),
            target: req.native_target.clone(),
            access: RouteAccess::Execute,
            window,
        },
    )
    .unwrap();
    c.db.prepare_execution(&worker, &req, &target, &["fixture"], 21)
        .unwrap();
    c.db.consume_execution_start(&worker, &req, &target, 22)
        .unwrap();
    let original = c.db.execution_status(&owner, "once").unwrap();
    assert_eq!(original.target, TargetSettlement::InFlight);
    assert_eq!(original.cost, CostSettlement::Unreported);
    assert_eq!(original.start.as_ref().unwrap().started_at, 22);
    let pending = ReviewScope {
        work_id: "review-03",
        generation: "g2",
        ..review
    };
    replay_turn()
        .register_review(&mut c.db, &pending, &binding, || 23)
        .unwrap();
    c.db = reopen();
    let mut expired = replay_turn();
    assert!(matches!(
        expired.record_review(
            &mut c.db,
            &pending,
            &binding,
            ReviewEvent {
                generation: "g2",
                ..event
            },
            || 50
        ),
        Err(Error::CaseDenied)
    ));
    assert!(!expired.capabilities().read && !expired.capabilities().propose);
    assert_eq!(
        c.db.resume_acp(&owner, "due-01", "review-03", 50)
            .unwrap()
            .first_event,
        None
    );
    let mut restarted = replay_turn();
    assert!(matches!(
        restarted.register_review(&mut c.db, &review, &binding, || 50),
        Err(Error::CaseDenied)
    ));
    assert!(!restarted.capabilities().read && !restarted.capabilities().propose);
    c.db.revoke_wiki_access_at(&caller("source"), "g", 51)
        .unwrap();
    assert!(matches!(
        replay_turn().register_review(
            &mut c.db,
            &ReviewScope {
                work_id: "review-04",
                generation: "g3",
                valid_until: 100,
                ..review
            },
            &binding,
            || 52
        ),
        Err(Error::WikiDenied)
    ));
    let view = c.db.resume_acp(&owner, "due-01", "review-01", 52).unwrap();
    assert_eq!(view.execution_id.as_deref(), Some("once"));
    assert_eq!(
        view.open_items,
        ["review_required", "await_independent_readback"]
    );
    assert_eq!(
        c.db.execution_status(&owner, view.execution_id.as_deref().unwrap())
            .unwrap(),
        original
    );
    assert_eq!(
        (
            c.count("execution_outbox"),
            c.count("claims"),
            c.count("effect_receipts"),
            c.count("cost_receipts")
        ),
        (1, 1, 0, 0)
    );
    assert_eq!(
        fs::read(root.join("schedule.md")).unwrap(),
        b"Deadline 2026-12-22"
    );
}

#[cfg(unix)]
#[test]
fn codex_resume_without_grant() {
    use agent_collaboration_baseline::{
        Error, Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "codex".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let review = ReviewScope {
        work_id: "codex-review",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "c1",
        valid_until: 50,
    };
    let transport = |session: &str| {
        let mut side = codex.clone();
        side["new"]["result"]["sessionId"] = json!(session);
        let mut turns =
            AcpTurns::bind(open(&root, &side, "codex", "2.18.0"), binding.clone()).unwrap();
        let prompt = json!({"jsonrpc":"2.0","id":22,"method":"session/prompt","params":{
            "sessionId":session,
            "prompt":[{"type":"text","text":"Review the attached schedule."}, turns.document().unwrap()]
        }});
        assert!(turns.begin(&prompt, &binding));
        turns
    };
    let on = |session: &str, id: u64, call: &str| {
        let mut frame = codex["read"].clone();
        frame["id"] = json!(id);
        frame["params"]["sessionId"] = json!(session);
        frame["params"]["toolCall"]["toolCallId"] = json!(call);
        frame
    };
    let reopen = || Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let inspect =
        |db: &Ledger, work: &str, now| db.resume_acp(&owner, "due-01", work, now).unwrap();

    // The registered turn still declines every command, including reads.
    let mut lost = transport("codex-a");
    assert_eq!(
        lost.register_review(&mut c.db, &review, &binding, || 11)
            .unwrap()
            .as_deref(),
        Some("2026-12-27")
    );
    assert_eq!(lost.queue(&on("codex-a", 7, "call-1")), Queued::Pending);
    assert_eq!(
        lost.decide_review(&mut c.db, &review, &binding, &json!(7), || 12),
        Some(selected(json!(7), "decline"))
    );
    // The transport drops while a request waits and before any result.
    assert_eq!(lost.queue(&on("codex-a", 8, "call-2")), Queued::Pending);
    lost.disconnect();
    assert_eq!(
        lost.decide_review(&mut c.db, &review, &binding, &json!(8), || 13),
        None
    );
    assert!(lost.document().is_none() && !lost.capabilities().read);
    c.db = reopen();
    let before = inspect(&c.db, "codex-review", 14);
    assert_eq!(
        (before.first_event, before.cancel_requested_at),
        (None, None)
    );

    // A new session cannot answer the old request, re-register the work or
    // claim its result. The lost work is only inspected.
    let mut fresh = transport("codex-b");
    assert_eq!(fresh.queue(&on("codex-a", 8, "call-2")), Queued::Invalid);
    assert!(matches!(
        fresh.register_review(&mut c.db, &review, &binding, || 14),
        Err(Error::RequestConflict)
    ));
    let mut fresh = transport("codex-b");
    let event = ReviewEvent {
        generation: "c1",
        session: "codex-b",
        sequence: 42,
        terminal: &trace["completed"],
        proposal: "A",
    };
    assert!(matches!(
        fresh.record_review(&mut c.db, &review, &binding, event, || 15),
        Err(Error::RequestConflict)
    ));
    assert_eq!(inspect(&c.db, "codex-review", 15), before);

    // First valid result only. A reconnect may compare, never re-record.
    let second = ReviewScope {
        work_id: "codex-review-2",
        generation: "c2",
        ..review
    };
    let mut live = transport("codex-c");
    live.register_review(&mut c.db, &second, &binding, || 16)
        .unwrap();
    let done = ReviewEvent {
        generation: "c2",
        session: "codex-c",
        sequence: 50,
        terminal: &trace["completed"],
        proposal: "A",
    };
    assert_eq!(
        live.record_review(&mut c.db, &second, &binding, done, || 17)
            .unwrap(),
        ReviewOutcome::Recorded
    );
    c.db = reopen();
    let mut replay = transport("codex-c");
    assert!(matches!(
        replay.record_review(
            &mut c.db,
            &second,
            &binding,
            ReviewEvent {
                proposal: "B",
                ..done
            },
            || 18
        ),
        Err(Error::RequestConflict)
    ));
    let mut replay = transport("codex-c");
    assert_eq!(
        replay
            .record_review(
                &mut c.db,
                &second,
                &binding,
                ReviewEvent {
                    sequence: 51,
                    ..done
                },
                || 18
            )
            .unwrap(),
        ReviewOutcome::Replay
    );
    assert!(!replay.capabilities().read, "inspection confers nothing");
    let status = inspect(&c.db, "codex-review-2", 18);
    assert_eq!(
        (status.first_event, status.recorded_at),
        (Some(50), Some(17))
    );

    // Authority that expired before the reconnect is reused zero times.
    let mut expired = transport("codex-c");
    assert!(matches!(
        expired.record_review(&mut c.db, &second, &binding, done, || 50),
        Err(Error::CaseDenied)
    ));
    assert!(!expired.capabilities().read && expired.document().is_none());
    let mut late = transport("codex-d");
    assert!(matches!(
        late.register_review(
            &mut c.db,
            &ReviewScope {
                work_id: "codex-review-3",
                generation: "c3",
                ..review
            },
            &binding,
            || 50
        ),
        Err(Error::CaseDenied)
    ));
    assert_eq!(c.count("acp_reviews"), 2);
    assert_eq!(c.count("execution_outbox"), 0);
    assert_eq!(
        fs::read(root.join("schedule.md")).unwrap(),
        b"Deadline 2026-12-22"
    );
}

#[cfg(unix)]
#[test]
fn pending_review_read() {
    use agent_collaboration_baseline::acp::ReviewScope;
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let review = ReviewScope {
        work_id: "pending-read",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(turns.begin(&trace["next"], &binding));
    turns
        .register_review(&mut c.db, &review, &binding, || 11)
        .unwrap();
    let read = &frames["read"];
    for id in [7, 8, 9] {
        assert_eq!(
            turns.queue(&read_request(read, id, &format!("read-{id}"))),
            Queued::Pending
        );
    }
    assert_eq!(
        turns.queue(&read_request(read, 10, "standalone")),
        Queued::Pending
    );
    assert_eq!(
        turns.decide(&json!(10), &binding),
        Some(json!({"jsonrpc":"2.0","id":10,"result":{"outcome":{"outcome":"cancelled"}}}))
    );
    let mut decide =
        |id: i64, now: i64| turns.decide_review(&mut c.db, &review, &binding, &json!(id), || now);
    assert_eq!(decide(7, 49), Some(selected(json!(7), "allow-once")));
    assert_eq!(decide(7, 49), None);
    assert_eq!(
        decide(8, 50),
        Some(json!({"jsonrpc":"2.0","id":8,"result":{"outcome":{"outcome":"cancelled"}}})),
        "a pending read must close at the registered expiry"
    );
    assert_eq!(decide(9, 51), None);
    assert_eq!(decide(8, 51), None);
    assert!(!turns.capabilities().read && !turns.capabilities().propose);
    assert_eq!(turns.decide(&json!(9), &binding), None);
    assert!(!turns.check_scope(&binding));
    assert_eq!(
        c.db.resume_acp(&owner, review.case_id, review.work_id, 51)
            .unwrap()
            .first_event,
        None
    );
    assert_eq!(
        fs::read(root.join("schedule.md")).unwrap(),
        b"Deadline 2026-12-22"
    );
}

#[cfg(unix)]
#[test]
fn pending_cancel_after_reopen() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let review = ReviewScope {
        work_id: "pending-cancel",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let replay = || {
        let mut t = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(t.begin(&trace["prompt"], &binding));
        t
    };
    let mut turns = replay();
    turns
        .register_review(&mut c.db, &review, &binding, || 11)
        .unwrap();
    assert_eq!(turns.queue(&frames["read"]), Queued::Pending);
    assert!(turns.cancel().is_none());
    let (notice, replies) = turns
        .cancel_review(&mut c.db, &review, &binding, || 12)
        .unwrap();
    assert_eq!(notice, trace["cancel"]);
    assert_eq!(
        replies,
        vec![json!({"jsonrpc":"2.0","id":7,"result":{"outcome":{"outcome":"cancelled"}}})]
    );
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let mut completed = trace["completed"].clone();
    completed["id"] = json!(21);
    let late = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 41,
        terminal: &completed,
        proposal: "late",
    };
    let mut recovered =
        c.db.restore_acp_review(turns, &binding, &review, &trace["prompt"]["id"], 13)
            .unwrap()
            .0;
    let result = recovered.record_review(&mut c.db, &review, &binding, late, || 13);
    assert!(
        result.is_err(),
        "late proposal after cancel intent must not win: {result:?}"
    );
    assert_eq!(
        c.db.resume_acp(&owner, review.case_id, review.work_id, 13)
            .unwrap()
            .first_event,
        None
    );

    let pending =
        c.db.resume_acp(&owner, review.case_id, review.work_id, 13)
            .unwrap();
    assert!(pending.cancellation_pending());
    assert_eq!(
        (
            pending.cancel_requested_at,
            pending.recorded_at,
            pending.proposal_digest
        ),
        (Some(12), None, None)
    );
    assert!(
        recovered
            .register_review(&mut c.db, &review, &binding, || 13)
            .is_err()
    );
    assert!(recovered.cancel().is_none());
    assert!(!recovered.finish(&completed, &binding));
    assert!(!recovered.begin(&trace["next"], &binding));
    // The live connection already answered 7 when the turn was cancelled.
    assert_eq!(recovered.queue(&frames["read"]), Queued::Invalid);
    assert_eq!(recovered.decide(&json!(7), &binding), None);
    let fresh = read_request(&frames["read"], 8, "read-after-reopen");
    assert_eq!(
        recovered.queue(&fresh),
        Queued::Reply(json!({"jsonrpc":"2.0","id":8,"result":{"outcome":{"outcome":"cancelled"}}}))
    );
    assert_eq!(recovered.queue(&fresh), Queued::Invalid);
    assert_eq!(recovered.decide(&json!(8), &binding), None);
    let terminal = ReviewEvent {
        sequence: 42,
        terminal: &trace["cancelled"],
        proposal: "",
        ..late
    };
    let mut wrong = trace["cancelled"].clone();
    wrong["id"] = json!("21");
    for invalid in [
        ReviewEvent {
            generation: "g2",
            ..terminal
        },
        ReviewEvent {
            session: "other",
            ..terminal
        },
        ReviewEvent {
            terminal: &wrong,
            ..terminal
        },
    ] {
        assert!(
            recovered
                .record_review(&mut c.db, &review, &binding, invalid, || 13)
                .is_err()
        );
    }
    assert!(
        recovered
            .record_review(&mut c.db, &review, &binding, terminal, || 11)
            .is_err()
    );
    assert_eq!(
        c.db.resume_acp(&owner, review.case_id, review.work_id, 13)
            .unwrap(),
        pending
    );
    assert_eq!(
        recovered
            .record_review(&mut c.db, &review, &binding, terminal, || 14)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    assert_eq!(
        replay()
            .record_review(&mut c.db, &review, &binding, terminal, || 15)
            .unwrap(),
        ReviewOutcome::Replay
    );
    let final_state =
        c.db.resume_acp(&owner, review.case_id, review.work_id, 15)
            .unwrap();
    assert!(!final_state.cancellation_pending());
    assert_eq!(
        (
            final_state.cancel_requested_at,
            final_state.first_event,
            final_state.recorded_at,
            final_state.proposal_digest
        ),
        (Some(12), Some(42), Some(14), None)
    );
    assert_eq!(c.count("acp_review_cancellations"), 1);
    assert_eq!(c.count("acp_reviews"), 1);

    // No eligible row at the supplied time. A failed request must not
    // produce a notice, a durable intent, or a usable queued selection.
    let other = ReviewScope {
        work_id: "other",
        generation: "g2",
        ..review
    };
    let mut failed = replay();
    failed
        .register_review(&mut c.db, &other, &binding, || 17)
        .unwrap();
    assert_eq!(failed.queue(&frames["read"]), Queued::Pending);
    assert!(
        failed
            .cancel_review(&mut c.db, &other, &binding, || 16)
            .is_err()
    );
    assert_eq!(
        failed.decide_review(&mut c.db, &other, &binding, &json!(7), || 18),
        None
    );
    assert!(!failed.capabilities().read);
    assert_eq!(
        c.db.resume_acp(&owner, other.case_id, other.work_id, 18)
            .unwrap()
            .cancel_requested_at,
        None
    );
    assert_eq!(c.count("execution_outbox"), 0);
    assert_eq!(c.count("claims"), 0);
}

#[cfg(unix)]
#[test]
fn first_read_on_resume() {
    // Each restore consumes its handle, including failed attempts.
    check_first_read("g1", json!("21"));
    check_first_read("g2", json!(21));
    check_first_read("g1", json!(21));
}

#[cfg(unix)]
fn check_first_read(generation: &str, prompt: Value) {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = ReviewScope {
        work_id: "review-restore",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let mut original = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(original.begin(&trace["prompt"], &binding));
    original
        .register_review(&mut c.db, &scope, &binding, || 11)
        .unwrap();
    original
        .cancel_review(&mut c.db, &scope, &binding, || 12)
        .unwrap();
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let pending =
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 13)
            .unwrap();
    assert!(pending.cancellation_pending());
    let restore = c.db.restore_acp_review(
        original,
        &binding,
        &ReviewScope {
            generation,
            ..scope
        },
        &prompt,
        13,
    );
    if generation != scope.generation || prompt != trace["prompt"]["id"] {
        assert!(restore.is_err());
        assert_eq!(
            c.db.resume_acp(&owner, scope.case_id, scope.work_id, 13)
                .unwrap(),
            pending
        );
        return;
    }
    let mut recovered = restore.unwrap().0;
    let reply = match recovered.queue(&frames["read"]) {
        Queued::Reply(reply) => reply,
        Queued::Pending => recovered.decide(&json!(7), &binding).unwrap(),
        Queued::Invalid => panic!("expected a reply for the original session"),
    };
    assert_eq!(
        reply,
        json!({"jsonrpc":"2.0","id":7,"result":{"outcome":{"outcome":"cancelled"}}}),
        "the first restored frame cannot authorize reading"
    );
    assert!(!recovered.capabilities().read && !recovered.capabilities().propose);
    assert_eq!(
        recovered.decide_review(&mut c.db, &scope, &binding, &json!(7), || 13),
        None
    );
    assert!(!recovered.begin(&trace["next"], &binding));
    assert!(recovered.cancel().is_none());
    assert!(
        recovered
            .register_review(&mut c.db, &scope, &binding, || 13)
            .is_err()
    );
    assert!(!recovered.finish(&trace["cancelled"], &binding));
    let mut other = trace["completed"].clone();
    other["id"] = json!(21);
    let terminal = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 43,
        terminal: &trace["cancelled"],
        proposal: "",
    };
    for unexpected in [
        ReviewEvent {
            terminal: &other,
            proposal: "late",
            ..terminal
        },
        ReviewEvent {
            session: "other",
            ..terminal
        },
        ReviewEvent {
            generation: "g2",
            ..terminal
        },
        ReviewEvent {
            terminal: &trace["completed"],
            ..terminal
        },
    ] {
        assert!(
            recovered
                .record_review(&mut c.db, &scope, &binding, unexpected, || 14)
                .is_err()
        );
    }
    assert_eq!(
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 14)
            .unwrap(),
        pending
    );
    assert_eq!(
        recovered
            .record_review(&mut c.db, &scope, &binding, terminal, || 15)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    assert!(!recovered.begin(&trace["next"], &binding));
    assert!(
        recovered
            .record_review(&mut c.db, &scope, &binding, terminal, || 16)
            .is_err()
    );
    let done =
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 16)
            .unwrap();
    assert_eq!(
        (
            done.cancel_requested_at,
            done.first_event,
            done.recorded_at,
            done.proposal_digest
        ),
        (Some(12), Some(43), Some(15), None)
    );
    assert!(!done.cancellation_pending());
    assert!(
        c.db.restore_acp_review(recovered, &binding, &scope, &json!(21), 16)
            .is_err()
    );
    assert_eq!(
        (
            c.count("acp_reviews"),
            c.count("acp_review_cancellations"),
            c.count("execution_outbox"),
            c.count("claims")
        ),
        (1, 1, 0, 0)
    );
    assert_eq!(
        fs::read(root.join("schedule.md")).unwrap(),
        b"Deadline 2026-12-22"
    );
}

#[cfg(unix)]
#[test]
fn live_turn_on_reopen() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let mut trace: Value =
        serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = ReviewScope {
        work_id: "live-turn",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "live-generation",
        valid_until: 50,
    };
    let mut sent = Vec::new();
    let policy = ReadOnlySession::negotiate(&root, "schedule.md", "claude", "0.119.2", |req| {
        let method = req["method"].as_str().unwrap();
        sent.push(method.to_owned());
        match method {
            "initialize" => Some(frames["initialize"].clone()),
            "session/new" if sent.len() == 2 => Some(json!({
                "jsonrpc":"2.0","id":2,"result":{"sessionId":"live-only",
                    "modes":{"currentModeId":"default","availableModes":[]}}
            })),
            _ => panic!("unexpected negotiation"),
        }
    });
    for name in ["prompt", "next", "cancel"] {
        trace[name]["params"]["sessionId"] = json!("live-only");
    }
    let mut live = AcpTurns::bind(policy, binding.clone()).unwrap();
    assert!(live.begin(&trace["prompt"], &binding));
    live.register_review(&mut c.db, &scope, &binding, || 11)
        .unwrap();
    sent.push(trace["prompt"]["method"].as_str().unwrap().into());
    let (notice, replies) = live
        .cancel_review(&mut c.db, &scope, &binding, || 12)
        .unwrap();
    assert_eq!(notice, trace["cancel"]);
    assert!(replies.is_empty());
    sent.push(notice["method"].as_str().unwrap().into());

    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let inspect = |db: &Ledger, now| {
        db.resume_acp(&owner, scope.case_id, scope.work_id, now)
            .unwrap()
    };
    let pending = inspect(&c.db, 13);
    assert!(pending.cancellation_pending());
    let mut restored =
        c.db.restore_acp_review(live, &binding, &scope, &trace["prompt"]["id"], 13)
            .unwrap()
            .0;
    let limits = restored.capabilities();
    let enabled = (limits.read, limits.propose, limits.cancel);
    let mut read = frames["read"].clone();
    read["params"]["sessionId"] = json!("live-only");
    assert_eq!(
        restored.queue(&read),
        Queued::Reply(json!({"jsonrpc":"2.0","id":7,"result":{"outcome":{"outcome":"cancelled"}}}))
    );
    assert!(
        restored
            .decide_review(&mut c.db, &scope, &binding, &json!(7), || 13)
            .is_none()
    );
    let stop = ReviewEvent {
        generation: scope.generation,
        session: "live-only",
        sequence: 45,
        terminal: &trace["cancelled"],
        proposal: "",
    };
    let mut late = trace["completed"].clone();
    late["id"] = json!(21);
    assert!(
        restored
            .record_review(
                &mut c.db,
                &scope,
                &binding,
                ReviewEvent {
                    terminal: &late,
                    proposal: "late",
                    ..stop
                },
                || 14
            )
            .is_err()
    );
    assert_eq!(inspect(&c.db, 14), pending);
    assert_eq!(
        restored
            .record_review(&mut c.db, &scope, &binding, stop, || 15)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    assert!(
        restored
            .record_review(&mut c.db, &scope, &binding, stop, || 16)
            .is_err()
    );
    let done = inspect(&c.db, 16);
    assert_eq!(
        (
            done.cancel_requested_at,
            done.first_event,
            done.recorded_at,
            done.proposal_digest
        ),
        (Some(12), Some(45), Some(15), None)
    );
    assert_eq!(
        (
            c.count("acp_reviews"),
            c.count("acp_review_cancellations"),
            c.count("execution_outbox")
        ),
        (1, 1, 0)
    );
    if restored.begin(&trace["next"], &binding) {
        sent.push(trace["next"]["method"].as_str().unwrap().into());
    }
    assert_eq!(
        sent,
        [
            "initialize",
            "session/new",
            "session/prompt",
            "session/cancel"
        ]
    );
    assert_eq!(enabled, (false, false, false));
}

#[cfg(unix)]
#[test]
fn two_provider_turns() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let target = root.join("schedule.md");
    let frames = session_frames(&root);
    let scope_of = |provider: &str| ConnectionScope {
        provider: provider.into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let (claude, codex) = (scope_of("claude"), scope_of("codex"));
    let prompt = |session: &str, id: u64| {
        json!({
            "jsonrpc":"2.0", "id":id, "method":"session/prompt",
            "params":{"sessionId":session,"prompt":[{"type":"text","text":"Review"}]}
        })
    };
    let open = |provider: &str, session: &str| {
        let (side, version) = match provider {
            "claude" => (frames.clone(), "0.119.2"),
            _ => (frames["codex"].clone(), "2.18.0"),
        };
        let mut side = side;
        side["new"]["result"]["sessionId"] = json!(session);
        let binding = scope_of(provider);
        let mut turns =
            AcpTurns::bind(open(&root, &side, provider, version), binding.clone()).unwrap();
        assert!(turns.begin(&prompt(session, 21), &binding));
        turns
    };
    // Claude asks for a direct Read. Codex asks to run a read command.
    let ask = |session: &str, id: Value, call: &str, path: &Path| {
        let mut frame = frames["read"].clone();
        frame["id"] = id;
        frame["params"]["sessionId"] = json!(session);
        frame["params"]["toolCall"]["toolCallId"] = json!(call);
        frame["params"]["toolCall"]["rawInput"]["file_path"] = json!(path);
        frame["params"]["toolCall"]["locations"][0]["path"] = json!(path);
        frame
    };
    let command = |session: &str, id: Value, call: &str, path: &Path| {
        let mut frame = frames["codex"]["read"].clone();
        frame["id"] = id;
        frame["params"]["sessionId"] = json!(session);
        frame["params"]["toolCall"]["toolCallId"] = json!(call);
        frame["params"]["toolCall"]["locations"][0]["path"] = json!(path);
        frame
    };
    let stop = |id: u64| json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"cancelled"}});
    let other = root.join("other.md");
    // Cross-transport attribution. Both transports may use the same local ID.
    let (mut left, mut right) = (open("claude", "left"), open("codex", "right"));
    assert_eq!(
        left.queue(&ask("left", json!(7), "same", &target)),
        Queued::Pending
    );
    assert_eq!(
        right.queue(&command("right", json!(7), "same", &target)),
        Queued::Pending
    );
    // A Claude-shaped read on the Codex transport is still declined.
    assert_eq!(
        right.queue(&ask("right", json!(8), "claude-shape", &target)),
        Queued::Pending
    );
    assert_eq!(
        right.decide(&json!(7), &codex),
        Some(selected(json!(7), "decline"))
    );
    assert_eq!(right.decide(&json!(7), &codex), None);
    // Its option IDs are unknown to Codex, so no option is selected.
    assert_eq!(right.decide(&json!(8), &codex), Some(cancelled(json!(8))));
    assert_eq!(
        left.decide(&json!(7), &claude),
        Some(selected(json!(7), "allow-once"))
    );
    assert_eq!(left.decide(&json!(7), &codex), None, "foreign binding");
    let mut left = open("claude", "left");
    assert_eq!(
        left.queue(&ask("left", json!(7), "same", &target)),
        Queued::Pending
    );
    assert_eq!(
        left.decide(&json!(7), &claude),
        Some(selected(json!(7), "allow-once"))
    );
    for (session, turns, binding) in [("left", &mut left, &claude), ("right", &mut right, &codex)] {
        let (notice, replies) = turns.cancel().unwrap();
        assert_eq!(notice["params"]["sessionId"], session);
        assert!(replies.is_empty());
        assert!(!turns.begin(&prompt(session, 22), binding));
        assert!(turns.finish(&stop(21), binding));
        assert!(turns.begin(&prompt(session, 22), binding));
    }
    assert!(right.finish(
        &json!({"jsonrpc":"2.0","id":22,"result":{"stopReason":"end_turn"}}),
        &codex
    ));

    // Same transport. Only decide once both permission requests have arrived.
    let owner = team_client::caller("viewer");
    let scope = ReviewScope {
        work_id: "claude-turn",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "left-generation",
        valid_until: 50,
    };
    left.register_review(&mut c.db, &scope, &claude, || 11)
        .unwrap();
    assert_eq!(
        left.queue(&ask("left", json!(8), "A", &target)),
        Queued::Pending
    );
    assert_eq!(
        left.queue(&ask("left", json!("8"), "B", &other)),
        Queued::Pending
    );
    assert_eq!(
        left.decide_review(&mut c.db, &scope, &claude, &json!("8"), || 12),
        Some(selected(json!("8"), "reject"))
    );
    assert_eq!(
        left.decide_review(&mut c.db, &scope, &claude, &json!(8), || 13),
        Some(selected(json!(8), "allow-once"))
    );

    // Only one frame reached the client by the synthetic observation deadline.
    assert_eq!(
        left.queue(&ask("left", json!(9), "waiting", &target)),
        Queued::Pending
    );
    let deadline = 15;
    let (notice, replies) = left
        .cancel_review(&mut c.db, &scope, &claude, || deadline)
        .unwrap();
    assert_eq!(notice["params"]["sessionId"], "left");
    assert_eq!(replies, [cancelled(json!(9))]);
    assert_eq!(
        left.decide_review(&mut c.db, &scope, &claude, &json!(9), || deadline),
        None
    );
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let mut restored =
        c.db.restore_acp_review(left, &claude, &scope, &json!(22), 16)
            .unwrap()
            .0;
    assert!(!restored.capabilities().read && !restored.capabilities().tool_read);
    assert!(
        restored.document().is_none(),
        "no attachment while restoring"
    );
    let wrong = stop(21);
    let event = ReviewEvent {
        session: "left",
        generation: scope.generation,
        sequence: 44,
        terminal: &wrong,
        proposal: "",
    };
    assert!(
        restored
            .record_review(&mut c.db, &scope, &claude, event, || 17)
            .is_err()
    );
    assert!(
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 17)
            .unwrap()
            .cancellation_pending()
    );
    let original = stop(22);
    let terminal = ReviewEvent {
        terminal: &original,
        ..event
    };
    assert_eq!(
        restored
            .record_review(&mut c.db, &scope, &claude, terminal, || 18)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    assert!(
        restored
            .record_review(&mut c.db, &scope, &claude, terminal, || 19)
            .is_err()
    );
    let status =
        c.db.resume_acp(&owner, scope.case_id, scope.work_id, 19)
            .unwrap();
    assert_eq!(
        (
            status.cancel_requested_at,
            status.first_event,
            status.recorded_at,
            status.proposal_digest
        ),
        (Some(deadline), Some(44), Some(18), None)
    );
    assert_eq!(c.count("execution_outbox"), 0);
    assert_eq!(fs::read(target).unwrap(), b"Deadline 2026-12-22");
}

#[cfg(unix)]
#[test]
fn review_clock_after_lock() {
    use agent_collaboration_baseline::{
        Error,
        acp::{ReviewEvent, ReviewScope},
    };
    use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};
    use std::{cell::RefCell, time::Duration};

    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let review = ReviewScope {
        work_id: "pending-result",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let new_turn = || {
        let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(turns.begin(&trace["next"], &binding));
        turns
    };
    let mut running = new_turn();
    assert_eq!(
        running
            .register_review(&mut c.db, &review, &binding, || 49)
            .unwrap()
            .as_deref(),
        Some("2026-12-27")
    );
    let prior =
        c.db.resume_acp(&owner, review.case_id, review.work_id, 49)
            .unwrap();

    // Observe the writer lock without sleeps. Only SQLITE_BUSY represents
    // the other connection holding the writer slot in this private ledger.
    let probe = Connection::open(root.join("team.sqlite3")).unwrap();
    probe.busy_timeout(Duration::ZERO).unwrap();
    let samples = RefCell::new(Vec::new());
    let clock = || {
        let now = match Transaction::new_unchecked(&probe, TransactionBehavior::Immediate) {
            Ok(tx) => {
                tx.rollback().unwrap();
                49
            }
            Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => 50,
            Err(e) => panic!("unexpected clock probe error: {e}"),
        };
        samples.borrow_mut().push(now);
        now
    };
    assert_eq!(clock(), 49);
    let mut fresh = new_turn();
    let late = ReviewScope {
        work_id: "late-registration",
        generation: "g2",
        ..review
    };
    let registration = fresh.register_review(&mut c.db, &late, &binding, clock);
    let event = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 42,
        terminal: &trace["completed"],
        proposal: "A",
    };
    let outcome = running.record_review(&mut c.db, &review, &binding, event, clock);
    let after =
        c.db.resume_acp(&owner, review.case_id, review.work_id, 50)
            .unwrap();
    let rows = c.count("acp_reviews");
    assert_eq!(
        samples.into_inner(),
        [49, 50, 50],
        "registration={registration:?}, outcome={outcome:?}, rows={rows}, first_event={:?}",
        after.first_event
    );
    assert!(matches!(registration, Err(Error::CaseDenied)));
    assert!(matches!(outcome, Err(Error::CaseDenied)));
    assert_eq!(rows, 1);
    assert_eq!(after, prior);
    for turn in [&fresh, &running] {
        assert!(!turn.capabilities().read && !turn.capabilities().propose);
    }
    c.no_effect();
}

#[cfg(unix)]
#[test]
fn model_change_during_review() {
    use agent_collaboration_baseline::{
        Error, Ledger,
        acp::{ReviewEvent, ReviewScope},
    };
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let models = |value: &str| {
        json!([{
            "id":"model","category":"model","type":"select","name":"Model","currentValue":value,
            "options":[{"value":"local/alpha","name":"Alpha"},{"value":"other/alpha","name":"Alpha"}]
        }])
    };
    let changed = json!({"jsonrpc":"2.0","method":"session/update","params":{
        "sessionId":"isolated","update":{"sessionUpdate":"config_option_update",
            "configOptions":models("other/alpha")}
    }});
    for restoring in [false, true] {
        let mut c = team_client::Client::new();
        let root = c.dir.path().canonicalize().unwrap();
        let binding = ConnectionScope {
            provider: "claude".into(),
            model: "local/alpha".into(),
            path: root.clone(),
        };
        let owner = team_client::caller("viewer");
        let review = ReviewScope {
            work_id: "model-change",
            case_id: "due-01",
            viewer: &owner,
            appointment: "assign-researcher",
            assignment_epoch: 1,
            machine: "mac-a",
            physical_id: "workspace",
            grant_id: "g",
            generation: "g1",
            valid_until: 50,
        };
        let mut side = session_frames(&root);
        side["new"]["result"]["configOptions"] = models(&binding.model);
        let policy = open(&root, &side, "claude", "0.119.2");
        let mut turns = AcpTurns::bind(policy, binding.clone()).unwrap();
        let prompt = if restoring {
            &trace["prompt"]
        } else {
            &trace["next"]
        };
        assert!(turns.begin(prompt, &binding));
        turns
            .register_review(&mut c.db, &review, &binding, || 11)
            .unwrap();
        let reopen = || Ledger::open_existing(root.join("team.sqlite3")).unwrap();
        if restoring {
            let (notice, replies) = turns
                .cancel_review(&mut c.db, &review, &binding, || 12)
                .unwrap();
            assert_eq!(notice, trace["cancel"]);
            assert!(replies.is_empty());
            c.db = reopen();
            turns =
                c.db.restore_acp_review(turns, &binding, &review, &prompt["id"], 13)
                    .unwrap()
                    .0;
        } else {
            assert_eq!(turns.queue(&side["read"]), Queued::Pending);
        }
        assert!(turns.check_scope(&binding));
        let before =
            c.db.resume_acp(&owner, review.case_id, review.work_id, 13)
                .unwrap();
        assert_eq!(before.cancel_requested_at, restoring.then_some(12));
        assert_eq!(before.cancellation_pending(), restoring);
        assert_eq!(before.first_event, None);
        assert_eq!(turns.queue(&changed), Queued::Invalid);
        if !restoring {
            assert_eq!(
                turns.decide_review(&mut c.db, &review, &binding, &json!(7), || 14),
                None
            );
        }
        assert!(!turns.check_scope(&binding));
        let late = ReviewEvent {
            generation: review.generation,
            session: "isolated",
            sequence: 42,
            terminal: if restoring {
                &trace["cancelled"]
            } else {
                &trace["completed"]
            },
            proposal: if restoring { "" } else { "late" },
        };
        assert_eq!(late.terminal["id"], prompt["id"]);
        assert!(matches!(
            turns.record_review(&mut c.db, &review, &binding, late, || 15),
            Err(Error::InvalidTransition)
        ));
        c.db = reopen();
        let after =
            c.db.resume_acp(&owner, review.case_id, review.work_id, 16)
                .unwrap();
        assert_eq!(after, before);
        assert_eq!((after.recorded_at, after.proposal_digest), (None, None));
        assert_eq!(c.count("acp_reviews"), 1);
        if restoring {
            assert_eq!(c.count("acp_review_cancellations"), 1);
        }
        c.no_effect();
    }
}

#[cfg(unix)]
#[test]
fn resume_acp_obligations() {
    use agent_collaboration_baseline::{
        acp::{OpenExecution, ReviewEvent, ReviewOutcome, ReviewScope, ReviewTerminal},
        *,
    };
    use team_client::caller;

    // One ordinary fixture execution. No document bridge or external action.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path().canonicalize().unwrap();
    let file = root.join("schedule.md");
    fs::File::create_new(&file).unwrap();
    let mut db = Ledger::open(&path).unwrap();
    let owner = caller("viewer");
    let worker = caller("worker");
    setup_paid_case(&mut db, 1);
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let review = ReviewScope {
        work_id: "review-01",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g1",
        valid_until: 50,
    };
    let event = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 42,
        terminal: &trace["completed"],
        proposal: "A",
    };

    let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(turns.begin(&trace["next"], &binding));
    turns
        .register_review(&mut db, &review, &binding, || 11)
        .unwrap();
    assert_eq!(
        turns
            .record_review(&mut db, &review, &binding, event, || 13)
            .unwrap(),
        ReviewOutcome::Recorded
    );
    let (req, target) = prepare_paid_job(&mut db);
    let StartAttempt::Started(start) = db
        .consume_execution_start(&worker, &req, &target, 22)
        .unwrap()
    else {
        panic!("expected the initial start")
    };
    assert_eq!(start.started_at, 22);
    let report = CostReport {
        id: "charge".into(),
        execution_id: req.id.clone(),
        units: 1,
    };
    let receipt = CostReceipt {
        report: report.clone(),
        recorded_at: 26,
    };
    let accountant = caller("accounts");
    let pending = "await_cost_settlement";
    let readback = "await_independent_readback";
    let required = "review_required";
    let settled = CostSettlement::Settled(receipt.clone());
    let disputed = CostSettlement::Disputed {
        accepted: Some(receipt.clone()),
    };

    for (phase, now, items, cost) in [
        (
            "M1",
            23,
            vec![required, readback, pending],
            CostSettlement::Unreported,
        ),
        (
            "M2",
            25,
            vec![required, pending],
            CostSettlement::Unreported,
        ),
        ("M3", 27, vec![required], settled.clone()),
        ("M3 replay", 29, vec![required], settled),
        ("M4", 31, vec![required, pending], disputed),
    ] {
        drop(db);
        db = Ledger::open_existing(&path).unwrap();
        let status = db
            .resume_acp(&owner, review.case_id, review.work_id, now)
            .unwrap();
        assert_eq!(status.open_items, items);
        assert_eq!(
            status.execution_id.as_ref(),
            (items.len() > 1).then_some(&req.id)
        );
        assert_eq!(
            (
                status.first_event,
                status.recorded_at,
                status.proposal_digest,
                status.cancel_requested_at
            ),
            (Some(42), Some(13), Some(sha256(b"A")), None)
        );
        // Even after the open ID disappears, look up the original start.
        let original = db.execution_status(&owner, &req.id).unwrap();
        assert_eq!(original.execution_id, req.id);
        assert_eq!(original.start.as_ref(), Some(&start));
        assert_eq!(
            original.target,
            if now < 24 {
                TargetSettlement::InFlight
            } else {
                TargetSettlement::Confirmed
            }
        );
        assert_eq!(original.cost, cost);
        assert!(db.pending_executions(&worker).unwrap().is_empty());
        let check = rusqlite::Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let count = |table: &str| {
            check
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap()
        };
        assert_eq!(count("acp_reviews"), 1);
        assert_eq!(count("execution_outbox"), 1);
        assert_eq!(count("effect_receipts"), i64::from(now >= 24));
        assert_eq!(count("cost_receipts"), i64::from(now >= 26));
        assert_eq!(count("cost_disputes"), i64::from(now >= 30));
        if now >= 24 {
            let preserved: bool = check
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM effect_receipts
              WHERE execution_id=?1 AND observer='audit' AND observed_at=24 AND device='mac-a'
              AND physical_id='workspace' AND target_id='schedule.md' AND digest=?2)",
                    rusqlite::params![req.id, sha256(b"27")],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(preserved);
        }
        assert!(fs::read(&file).unwrap().is_empty());
        eprintln!(
            "{phase} open={:?} items={:?} target={:?} cost={:?} start={} event=42 effects={} charges={} disputes={}",
            status.execution_id,
            status.open_items,
            original.target,
            original.cost,
            start.started_at,
            count("effect_receipts"),
            count("cost_receipts"),
            count("cost_disputes")
        );
        drop(check);
        match phase {
            "M1" => {
                let effect = EffectObservation {
                    execution_id: req.id.clone(),
                    device: "mac-a".into(),
                    physical_id: "workspace".into(),
                    target: TargetSnapshot {
                        id: target.id.clone(),
                        digest: sha256(b"27"),
                    },
                };
                assert!(matches!(
                    db.observe_execution_effect(&caller("audit"), &effect, 24)
                        .unwrap(),
                    EffectAttempt::Confirmed(_)
                ));
            }
            "M2" => assert_eq!(
                db.settle_execution_cost(&accountant, &report, 26).unwrap(),
                CostAttempt::Settled(receipt.clone())
            ),
            "M3" => assert_eq!(
                db.settle_execution_cost(&accountant, &report, 28).unwrap(),
                CostAttempt::Replay(receipt.clone())
            ),
            "M3 replay" => assert_eq!(
                db.settle_execution_cost(
                    &accountant,
                    &CostReport {
                        id: "conflict".into(),
                        ..report.clone()
                    },
                    30
                )
                .unwrap(),
                CostAttempt::Disputed
            ),
            "M4" => (),
            _ => unreachable!(),
        }
    }

    // Two paid executions are open at once. The owner sees the cursor, the
    // cancellation and each obligation. None is chosen and none restarts.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let mut db = Ledger::open(&path).unwrap();
    setup_paid_case(&mut db, 2);
    let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(turns.begin(&trace["prompt"], &binding));
    turns
        .register_review(&mut db, &review, &binding, || 11)
        .unwrap();
    turns
        .cancel_review(&mut db, &review, &binding, || 12)
        .unwrap();
    let stop = ReviewEvent {
        terminal: &trace["cancelled"],
        proposal: "",
        sequence: 43,
        ..event
    };
    assert_eq!(
        turns
            .record_review(&mut db, &review, &binding, stop, || 13)
            .unwrap(),
        ReviewOutcome::Cancelled
    );
    let (req, target) = prepare_paid_job(&mut db);
    let second = ExecutionRequest {
        id: "twice".into(),
        approval_id: "second".into(),
        ..req.clone()
    };
    let observe = |db: &mut Ledger, job: &ExecutionRequest, now| {
        let effect = EffectObservation {
            execution_id: job.id.clone(),
            device: "mac-a".into(),
            physical_id: "workspace".into(),
            target: TargetSnapshot {
                id: target.id.clone(),
                digest: sha256(b"27"),
            },
        };
        assert!(matches!(
            db.observe_execution_effect(&caller("audit"), &effect, now)
                .unwrap(),
            EffectAttempt::Confirmed(_)
        ));
    };
    let mut starts = Vec::new();
    let mut begin = |db: &mut Ledger, job: &ExecutionRequest, now| {
        let StartAttempt::Started(start) = db
            .consume_execution_start(&worker, job, &target, now)
            .unwrap()
        else {
            panic!("expected the initial start")
        };
        starts.push(start);
    };
    begin(&mut db, &req, 22);
    // The first effect is confirmed. Its cost is still open.
    observe(&mut db, &req, 23);
    let Decision::Ready(src) = db.resolve_case(&owner, "due-01", 23).unwrap() else {
        panic!("expected ready source")
    };
    db.approve_execution(
        &owner,
        &CaseApproval {
            id: second.approval_id.clone(),
            case_id: second.case_id.clone(),
            grant_id: "grant".into(),
            source: src.version,
            target: target.clone(),
        },
        &ExecutionPlan {
            native_target: second.native_target.clone(),
            budget_id: "period".into(),
            max_units: 1,
            observer: "audit".into(),
            effect_digest: sha256(b"27"),
        },
        23,
    )
    .unwrap();
    db.prepare_execution(&worker, &second, &target, &["fixture"], 23)
        .unwrap();
    begin(&mut db, &second, 24);
    let open = |rows: &[(&str, &[&'static str])]| {
        rows.iter()
            .map(|(id, items)| OpenExecution {
                execution_id: (*id).into(),
                open_items: items.to_vec(),
            })
            .collect::<Vec<_>>()
    };
    let both = db.resume_acp(&owner, "due-01", "review-01", 25).unwrap();
    assert_eq!(
        (
            both.cancel_requested_at,
            both.first_event,
            both.recorded_at,
            both.proposal_digest,
            both.terminal
        ),
        (
            Some(12),
            Some(43),
            Some(13),
            None,
            Some(ReviewTerminal::Cancelled)
        )
    );
    assert!(!both.cancellation_pending());
    assert_eq!(both.execution_id, None, "never choose one of several");
    assert_eq!(both.open_items, vec![required, readback, pending]);
    assert_eq!(
        both.executions,
        open(&[("once", &[pending]), ("twice", &[readback, pending])])
    );
    assert!(db.resume_acp(&worker, "due-01", "review-01", 25).is_err());
    observe(&mut db, &second, 25);
    let charge = |id: &str, job: &ExecutionRequest| CostReport {
        id: id.into(),
        execution_id: job.id.clone(),
        units: 1,
    };
    assert!(matches!(
        db.settle_execution_cost(&accountant, &charge("charge-1", &req), 26)
            .unwrap(),
        CostAttempt::Settled(_)
    ));
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    let one = db.resume_acp(&owner, "due-01", "review-01", 27).unwrap();
    assert_eq!(one.execution_id.as_deref(), Some("twice"));
    assert_eq!(one.open_items, vec![required, pending]);
    assert_eq!(one.executions, open(&[("twice", &[pending])]));
    assert_eq!(one.terminal, Some(ReviewTerminal::Cancelled));
    assert!(matches!(
        db.settle_execution_cost(&accountant, &charge("charge-2", &second), 28)
            .unwrap(),
        CostAttempt::Settled(_)
    ));
    let none = db.resume_acp(&owner, "due-01", "review-01", 29).unwrap();
    assert_eq!(
        (none.execution_id, none.open_items, none.executions),
        (None, vec![required], vec![])
    );
    for (job, start) in [&req, &second].into_iter().zip(&starts) {
        assert_eq!(
            db.consume_execution_start(&worker, job, &target, 30)
                .unwrap(),
            StartAttempt::Replay(start.clone())
        );
        assert_eq!(
            db.execution_status(&owner, &job.id).unwrap().start.as_ref(),
            Some(start)
        );
    }
    assert!(db.pending_executions(&worker).unwrap().is_empty());
    // The case window ends at 500. ACP inspection ends with it, while the
    // stored owner can still look up each original start.
    assert!(db.resume_acp(&owner, "due-01", "review-01", 500).is_err());
    assert_eq!(
        db.execution_status(&owner, "twice").unwrap().start.as_ref(),
        Some(&starts[1])
    );
    assert!(db.execution_status(&worker, "twice").is_err());
    let check =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let count = |table: &str| {
        check
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    assert_eq!(count("execution_outbox"), 2);
    assert_eq!(count("cost_receipts"), 2);
    assert!(fs::read(&file).unwrap().is_empty());

    // Match the standard client roles, with synthetic executor units
    // instead of changing the shared zero-cost document fixture.
    fn setup_paid_case(db: &mut Ledger, limit: i64) {
        let owner = caller("viewer");
        let src = caller("source");
        let window = Window {
            from: 1,
            until: 500,
        };
        let scope = ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: WikiScope {
                owner: "source".into(),
                document: "deadline".into(),
                case_id: "due-01".into(),
                purpose: "plan".into(),
            },
        };
        db.create_case(
            &owner,
            &CaseSpec {
                scope: scope.wiki.clone(),
                window,
                target: "schedule.md".into(),
                max_source_age: 200,
            },
        )
        .unwrap();
        db.grant_wiki_access(
            &src,
            &WikiGrant {
                id: "g".into(),
                principal: "viewer".into(),
                scope: scope.wiki.clone(),
                operation: WikiOperation::Read,
                window,
            },
        )
        .unwrap();
        db.bind_project_case(&owner, &scope, 6).unwrap();
        let event = SourceObservation {
            document: "deadline".into(),
            revision: 2,
            observed_at: 7,
            effective: window,
            body: "2026-12-27".into(),
        };
        db.record_source(&src, &event).unwrap();
        db.share_project_source(&src, &scope, MemoryKind::Shared, &event, 8)
            .unwrap();
        db.create_execution_budget(
            &owner,
            &ExecutionBudget {
                id: "period".into(),
                accountant: "accounts".into(),
                limit,
            },
        )
        .unwrap();
        for (role, principal, caps) in [
            ("executor", "worker", &["save"][..]),
            ("researcher", "viewer", &["read", "propose"][..]),
            ("observer", "audit", &["readback"][..]),
        ] {
            db.create_role(
                &owner,
                &RoleSpec {
                    id: role.into(),
                    purpose: "plan".into(),
                    target_id: "schedule.md".into(),
                    device: "mac-a".into(),
                    physical_id: "workspace".into(),
                    budget_id: "period".into(),
                },
            )
            .unwrap();
            let connection = VerifiedConnection::from_trusted_adapter(
                caller(principal),
                caller("link"),
                "mac-a",
                500,
                caps,
            );
            db.appoint_team(
                &owner,
                &AppointmentSpec {
                    id: format!("assign-{role}"),
                    role_id: role.into(),
                    principal: principal.into(),
                    connector: "link".into(),
                    window: Window {
                        from: 10,
                        until: 300,
                    },
                },
                &connection,
                i64::from(role == "executor"),
                10,
            )
            .unwrap();
        }
    }
    fn prepare_paid_job(db: &mut Ledger) -> (ExecutionRequest, TargetSnapshot) {
        let owner = caller("viewer");
        let worker = caller("worker");
        let window = Window {
            from: 10,
            until: 300,
        };
        let target = TargetSnapshot {
            id: "schedule.md".into(),
            digest: sha256(b""),
        };
        let req = ExecutionRequest {
            id: "once".into(),
            case_id: "due-01".into(),
            approval_id: "approved".into(),
            native_target: NativeTarget {
                device: "mac-a".into(),
                provider: "test".into(),
                session: "run".into(),
                physical_id: "workspace".into(),
            },
        };
        db.grant_appointment_start(
            &owner,
            "assign-executor",
            &CaseStartGrant {
                id: "grant".into(),
                principal: "worker".into(),
                case_id: req.case_id.clone(),
                window,
            },
            20,
        )
        .unwrap();
        let Decision::Ready(src) = db.resolve_case(&owner, "due-01", 20).unwrap() else {
            panic!("expected ready source")
        };
        db.approve_execution(
            &owner,
            &CaseApproval {
                id: req.approval_id.clone(),
                case_id: req.case_id.clone(),
                grant_id: "grant".into(),
                source: src.version,
                target: target.clone(),
            },
            &ExecutionPlan {
                native_target: req.native_target.clone(),
                budget_id: "period".into(),
                max_units: 1,
                observer: "audit".into(),
                effect_digest: sha256(b"27"),
            },
            20,
        )
        .unwrap();
        db.register_route(
            &worker,
            &FixtureRoute {
                id: "fixture".into(),
                profile: "worker".into(),
                target: req.native_target.clone(),
                access: RouteAccess::Execute,
                window,
            },
        )
        .unwrap();
        db.prepare_execution(&worker, &req, &target, &["fixture"], 21)
            .unwrap();

        (req, target)
    }
}

// A stop reason other than end_turn or cancelled is the first result, as a
// fact. It adopts no text, proves no cancellation and allows no retry.
#[cfg(unix)]
#[test]
fn stopped_review() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope, ReviewTerminal, StopReason},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let fresh = || {
        let mut t = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(t.begin(&trace["prompt"], &binding));
        t
    };
    let stop =
        |id: Value, reason: &str| json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":reason}});
    let cases = [
        (
            "stop-tokens",
            "g1",
            "max_tokens",
            StopReason::MaxTokens,
            false,
        ),
        (
            "stop-turns",
            "g2",
            "max_turn_requests",
            StopReason::MaxTurnRequests,
            false,
        ),
        ("stop-refusal", "g3", "refusal", StopReason::Refusal, false),
        (
            "stop-after-cancel",
            "g4",
            "max_tokens",
            StopReason::MaxTokens,
            true,
        ),
    ];
    for (work, generation, wire, reason, cancel) in cases {
        let review = ReviewScope {
            work_id: work,
            case_id: "due-01",
            viewer: &owner,
            appointment: "assign-researcher",
            assignment_epoch: 1,
            machine: "mac-a",
            physical_id: "workspace",
            grant_id: "g",
            generation,
            valid_until: 50,
        };
        let terminal = stop(json!(21), wire);
        let event = ReviewEvent {
            generation,
            session: "isolated",
            sequence: 41,
            terminal: &terminal,
            proposal: "partial text",
        };
        let mut turns = fresh();
        turns
            .register_review(&mut c.db, &review, &binding, || 11)
            .unwrap();
        assert_eq!(turns.queue(&frames["read"]), Queued::Pending);
        if cancel {
            turns
                .cancel_review(&mut c.db, &review, &binding, || 12)
                .unwrap();
        }
        let wrong = stop(json!(22), wire);
        for invalid in [
            ReviewEvent {
                terminal: &wrong,
                ..event
            },
            ReviewEvent {
                generation: "other",
                ..event
            },
            ReviewEvent {
                session: "other",
                ..event
            },
        ] {
            assert!(
                turns
                    .record_review(&mut c.db, &review, &binding, invalid, || 13)
                    .is_err()
            );
        }
        assert!(turns.check_scope(&binding), "a mismatch changes nothing");
        let before = c.db.resume_acp(&owner, "due-01", work, 13).unwrap();
        assert_eq!((before.first_event, before.terminal), (None, None));
        assert_eq!(
            turns
                .record_review(&mut c.db, &review, &binding, event, || 13)
                .unwrap(),
            ReviewOutcome::Stopped(reason)
        );
        assert!(!turns.check_scope(&binding));
        assert!(!turns.capabilities().cancel && !turns.capabilities().read);
        assert!(!turns.begin(&trace["next"], &binding));
        let status = c.db.resume_acp(&owner, "due-01", work, 14).unwrap();
        assert_eq!(
            (
                status.first_event,
                status.recorded_at,
                status.proposal_digest,
                status.terminal,
                status.cancel_requested_at
            ),
            (
                Some(41),
                Some(13),
                None,
                Some(ReviewTerminal::Stopped(reason)),
                cancel.then_some(12)
            )
        );
        assert!(!status.cancellation_pending());
        c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
        // A fresh handle compares the receipt and claims nothing.
        assert_eq!(
            fresh()
                .record_review(&mut c.db, &review, &binding, event, || 15)
                .unwrap(),
            ReviewOutcome::Replay
        );
        let other_reason = stop(json!(21), "refusal");
        let cancelled = ReviewEvent {
            terminal: &trace["cancelled"],
            proposal: "",
            sequence: 42,
            ..event
        };
        for conflict in [
            ReviewEvent {
                terminal: &other_reason,
                ..event
            },
            cancelled,
        ] {
            if conflict.terminal == &terminal {
                continue;
            }
            assert!(
                fresh()
                    .record_review(&mut c.db, &review, &binding, conflict, || 15)
                    .is_err()
            );
        }
        assert_eq!(c.db.resume_acp(&owner, "due-01", work, 15).unwrap(), status);
    }

    // A JSON-RPC error response also ends the prompt. It is recorded, so
    // the owner can tell it from a turn that is still running.
    let review = ReviewScope {
        work_id: "stop-error",
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "g5",
        valid_until: 50,
    };
    let error = json!({"jsonrpc":"2.0","id":21,"error":{"code":-32603,"message":"synthetic"}});
    let failed = ReviewEvent {
        generation: "g5",
        session: "isolated",
        sequence: 41,
        terminal: &error,
        proposal: "partial text",
    };
    let mut turns = fresh();
    turns
        .register_review(&mut c.db, &review, &binding, || 11)
        .unwrap();
    assert_eq!(turns.queue(&frames["read"]), Queued::Pending);
    let running = c.db.resume_acp(&owner, "due-01", "stop-error", 12).unwrap();
    assert_eq!((running.first_event, running.terminal), (None, None));
    let mut other = error.clone();
    other["id"] = json!(22);
    assert!(
        turns
            .record_review(
                &mut c.db,
                &review,
                &binding,
                ReviewEvent {
                    terminal: &other,
                    ..failed
                },
                || 13
            )
            .is_err()
    );
    assert!(turns.check_scope(&binding));
    assert!(
        turns
            .confirm_end_after_cancel(&mut c.db, &review, &binding, failed, || 13)
            .is_err()
    );
    assert_eq!(
        turns
            .record_review(&mut c.db, &review, &binding, failed, || 13)
            .unwrap(),
        ReviewOutcome::Failed
    );
    assert!(!turns.check_scope(&binding));
    let status = c.db.resume_acp(&owner, "due-01", "stop-error", 14).unwrap();
    assert_eq!(
        (
            status.first_event,
            status.proposal_digest,
            status.terminal,
            status.cancellation_pending()
        ),
        (Some(41), None, Some(ReviewTerminal::Failed), false)
    );
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    assert_eq!(
        fresh()
            .record_review(&mut c.db, &review, &binding, failed, || 15)
            .unwrap(),
        ReviewOutcome::Replay
    );
    let tokens = stop(json!(21), "max_tokens");
    assert!(
        fresh()
            .record_review(
                &mut c.db,
                &review,
                &binding,
                ReviewEvent {
                    terminal: &tokens,
                    ..failed
                },
                || 15
            )
            .is_err()
    );
    assert_eq!(c.count("acp_reviews"), 5);
    assert_eq!(c.count("acp_review_ends"), 5);
    assert_eq!(c.count("acp_review_cancellations"), 1);
    assert_eq!(c.count("execution_outbox"), 0);
    assert_eq!(c.count("claims"), 0);
}

// The original prompt can answer end_turn after the cancel intent. That is
// neither a proposal nor a cancellation, and it is not a missing response.
// record_review keeps refusing it. Only the owner's confirmation records it.
#[cfg(unix)]
#[test]
fn end_after_cancel() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope, ReviewTerminal},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = |work_id, generation| ReviewScope {
        work_id,
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation,
        valid_until: 50,
    };
    let fresh = || {
        let mut t = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(t.begin(&trace["prompt"], &binding));
        t
    };
    let mut late = trace["completed"].clone();
    late["id"] = json!(21);
    let review = scope("late-end", "g1");
    let event = ReviewEvent {
        generation: "g1",
        session: "isolated",
        sequence: 44,
        terminal: &late,
        proposal: "late text",
    };
    let mut turns = fresh();
    turns
        .register_review(&mut c.db, &review, &binding, || 11)
        .unwrap();
    assert_eq!(turns.queue(&frames["read"]), Queued::Pending);
    let (notice, replies) = turns
        .cancel_review(&mut c.db, &review, &binding, || 12)
        .unwrap();
    assert_eq!(notice, trace["cancel"]);
    assert_eq!(replies.len(), 1);
    // The end_turn arrives instead of cancelled. It is not adopted.
    assert!(
        turns
            .record_review(&mut c.db, &review, &binding, event, || 13)
            .is_err()
    );
    let pending = c.db.resume_acp(&owner, "due-01", "late-end", 13).unwrap();
    assert!(pending.cancellation_pending());
    assert_eq!((pending.first_event, pending.terminal), (None, None));
    let mut other_id = late.clone();
    other_id["id"] = json!(22);
    for invalid in [
        ReviewEvent {
            terminal: &other_id,
            ..event
        },
        ReviewEvent {
            generation: "g2",
            ..event
        },
        ReviewEvent {
            session: "other",
            ..event
        },
        ReviewEvent {
            terminal: &trace["cancelled"],
            proposal: "",
            ..event
        },
    ] {
        assert!(
            turns
                .confirm_end_after_cancel(&mut c.db, &review, &binding, invalid, || 13)
                .is_err()
        );
    }
    // Before the recorded intent, the confirmation has nothing to confirm.
    assert!(
        turns
            .confirm_end_after_cancel(&mut c.db, &review, &binding, event, || 11)
            .is_err()
    );
    assert_eq!(
        c.db.resume_acp(&owner, "due-01", "late-end", 13).unwrap(),
        pending
    );
    assert_eq!(
        turns
            .confirm_end_after_cancel(&mut c.db, &review, &binding, event, || 14)
            .unwrap(),
        ReviewOutcome::EndedAfterCancel
    );
    assert!(!turns.check_scope(&binding));
    assert!(!turns.capabilities().cancel && !turns.capabilities().propose);
    assert!(!turns.begin(&trace["next"], &binding));
    let ended = c.db.resume_acp(&owner, "due-01", "late-end", 14).unwrap();
    assert!(!ended.cancellation_pending());
    assert_eq!(
        (
            ended.cancel_requested_at,
            ended.first_event,
            ended.recorded_at,
            ended.proposal_digest,
            ended.terminal
        ),
        (
            Some(12),
            Some(44),
            Some(14),
            None,
            Some(ReviewTerminal::EndedAfterCancel)
        )
    );
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    assert_eq!(
        fresh()
            .confirm_end_after_cancel(&mut c.db, &review, &binding, event, || 15)
            .unwrap(),
        ReviewOutcome::Replay
    );
    let cancelled = ReviewEvent {
        terminal: &trace["cancelled"],
        proposal: "",
        sequence: 45,
        ..event
    };
    assert!(
        fresh()
            .record_review(&mut c.db, &review, &binding, cancelled, || 15)
            .is_err(),
        "a later cancelled cannot replace the recorded end"
    );
    assert_eq!(
        c.db.resume_acp(&owner, "due-01", "late-end", 15).unwrap(),
        ended
    );

    // After reopening the ledger with the live turn still cancelling.
    let restored_scope = scope("late-restored", "g3");
    let mut live = fresh();
    live.register_review(&mut c.db, &restored_scope, &binding, || 16)
        .unwrap();
    live.cancel_review(&mut c.db, &restored_scope, &binding, || 17)
        .unwrap();
    c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    let mut restored =
        c.db.restore_acp_review(live, &binding, &restored_scope, &trace["prompt"]["id"], 18)
            .unwrap()
            .0;
    let restored_event = ReviewEvent {
        generation: "g3",
        sequence: 46,
        ..event
    };
    assert!(
        restored
            .record_review(&mut c.db, &restored_scope, &binding, restored_event, || 18)
            .is_err()
    );
    assert_eq!(
        restored
            .confirm_end_after_cancel(&mut c.db, &restored_scope, &binding, restored_event, || 18)
            .unwrap(),
        ReviewOutcome::EndedAfterCancel
    );
    assert!(!restored.check_scope(&binding));
    assert_eq!(
        c.db.resume_acp(&owner, "due-01", "late-restored", 18)
            .unwrap()
            .terminal,
        Some(ReviewTerminal::EndedAfterCancel)
    );

    // Without a cancel intent there is nothing to confirm. The proposal
    // path is unchanged.
    let plain = scope("no-intent", "g2");
    let mut turns = fresh();
    turns
        .register_review(&mut c.db, &plain, &binding, || 19)
        .unwrap();
    let plain_event = ReviewEvent {
        generation: "g2",
        proposal: "A",
        ..event
    };
    assert!(
        turns
            .confirm_end_after_cancel(&mut c.db, &plain, &binding, plain_event, || 20)
            .is_err()
    );
    assert!(turns.check_scope(&binding));
    assert_eq!(
        turns
            .record_review(&mut c.db, &plain, &binding, plain_event, || 20)
            .unwrap(),
        ReviewOutcome::Recorded
    );
    let recorded = c.db.resume_acp(&owner, "due-01", "no-intent", 20).unwrap();
    assert_eq!(recorded.terminal, Some(ReviewTerminal::Proposal));
    assert_eq!(c.count("acp_review_ends"), 2);
    assert_eq!(c.count("acp_review_cancellations"), 2);
    assert_eq!(c.count("execution_outbox"), 0);
}

#[cfg(unix)]
#[test]
fn attachment_at_registration() {
    use agent_collaboration_baseline::{Error, acp::ReviewScope};
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let binding = ConnectionScope {
        provider: "codex".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = |work_id| ReviewScope {
        work_id,
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "a1",
        valid_until: 50,
    };
    let target = root.join("schedule.md");
    let original = fs::read(&target).unwrap();
    let transport = |session: &str, attach: bool| {
        let mut side = codex.clone();
        side["new"]["result"]["sessionId"] = json!(session);
        let mut turns =
            AcpTurns::bind(open(&root, &side, "codex", "2.18.0"), binding.clone()).unwrap();
        let mut prompt = vec![json!({"type":"text","text":"Review the schedule."})];
        if attach {
            prompt.push(turns.document().unwrap());
        }
        let frame = json!({"jsonrpc":"2.0","id":22,"method":"session/prompt",
            "params":{"sessionId":session,"prompt":prompt}});
        assert!(turns.begin(&frame, &binding));
        turns
    };

    // An unchanged attachment and a text-only prompt register as before.
    let mut same = transport("same", true);
    assert!(
        same.register_review(&mut c.db, &scope("attach-same"), &binding, || 11)
            .is_ok()
    );
    assert!(same.check_scope(&binding));
    let mut text = transport("text", false);
    assert!(
        text.register_review(&mut c.db, &scope("attach-text"), &binding, || 11)
            .is_ok()
    );

    // The file changes after begin, or while registration waits for the
    // lock, or cannot be read under the lock. Nothing is registered and the
    // transport keeps no capability.
    type Change<'a> = Box<dyn Fn() + 'a>;
    let changes: [(&str, Change, Change); 3] = [
        (
            "attach-before",
            Box::new(|| fs::write(&target, b"Deadline 2026-12-29").unwrap()),
            Box::new(|| ()),
        ),
        (
            "attach-waiting",
            Box::new(|| ()),
            Box::new(|| fs::write(&target, b"Deadline 2026-12-30").unwrap()),
        ),
        (
            "attach-unreadable",
            Box::new(|| ()),
            Box::new(|| {
                fs::set_permissions(&target, std::os::unix::fs::PermissionsExt::from_mode(0o000))
                    .unwrap()
            }),
        ),
    ];
    for (work, before, under_lock) in changes {
        let mut turns = transport(work, true);
        before();
        let result = turns.register_review(&mut c.db, &scope(work), &binding, || {
            under_lock();
            12
        });
        assert!(
            matches!(result, Err(Error::SourceChanged)),
            "{work}: {result:?}"
        );
        fs::set_permissions(&target, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
        fs::write(&target, &original).unwrap();
        assert!(!turns.check_scope(&binding), "{work}");
        assert!(turns.document().is_none() && !turns.capabilities().read);
        assert!(
            turns
                .register_review(&mut c.db, &scope(work), &binding, || 13)
                .is_err()
        );
        assert!(
            c.db.resume_acp(&owner, "due-01", work, 13).is_err(),
            "{work}"
        );
    }
    assert_eq!(c.count("acp_reviews"), 2);
    assert_eq!(fs::read(&target).unwrap(), original);
}

#[cfg(unix)]
#[test]
fn restore_with_open_requests() {
    use agent_collaboration_baseline::{
        Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = |work_id, generation, valid_until| ReviewScope {
        work_id,
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation,
        valid_until,
    };
    let read = &frames["read"];
    let edit = &frames["edit"];
    // A live registered turn with two permission requests still open.
    let live = |db: &mut Ledger, review: &ReviewScope<'_>| {
        let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(turns.begin(&trace["prompt"], &binding));
        turns.register_review(db, review, &binding, || 11).unwrap();
        assert_eq!(turns.queue(read), Queued::Pending);
        assert_eq!(turns.queue(edit), Queued::Pending);
        turns
    };
    let reopen = || Ledger::open_existing(root.join("team.sqlite3")).unwrap();

    // A mismatched generation, prompt ID or expired window restores nothing.
    for (work, registered, generation, prompt, until) in [
        (
            "open-generation",
            "o1",
            "o9",
            trace["prompt"]["id"].clone(),
            50,
        ),
        ("open-prompt", "o2", "o2", json!(99), 50),
        (
            "open-expired",
            "o3",
            "o3",
            trace["prompt"]["id"].clone(),
            13,
        ),
    ] {
        let registered = scope(work, registered, 50);
        let turns = live(&mut c.db, &registered);
        c.db = reopen();
        assert!(
            c.db.restore_acp_review(
                turns,
                &binding,
                &scope(work, generation, until),
                &prompt,
                13
            )
            .is_err(),
            "{work}"
        );
        let view = c.db.resume_acp(&owner, "due-01", work, 13).unwrap();
        assert_eq!((view.first_event, view.terminal), (None, None), "{work}");
    }

    // The valid live turn refuses each open request once, by its own ID.
    let review = scope("open-restore", "o4", 50);
    let turns = live(&mut c.db, &review);
    c.db = reopen();
    let (mut restored, replies) =
        c.db.restore_acp_review(turns, &binding, &review, &trace["prompt"]["id"], 13)
            .unwrap();
    let mut ids = [read["id"].clone(), edit["id"].clone()];
    ids.sort_by_key(Value::to_string);
    assert_eq!(replies, ids.map(cancelled));
    let limits = restored.capabilities();
    assert!(!limits.read && !limits.tool_read && !limits.propose && !limits.cancel);
    assert!(restored.document().is_none());
    // A retransmission or withdrawal gets no second reply. A new request is
    // refused at once. Nothing can be approved.
    assert_eq!(restored.queue(read), Queued::Invalid);
    assert_eq!(restored.queue(edit), Queued::Invalid);
    let withdraw = json!({"jsonrpc":"2.0","method":"$/cancel_request",
        "params":{"requestId":read["id"]}});
    assert_eq!(restored.queue(&withdraw), Queued::Invalid);
    let mut again = read.clone();
    again["id"] = json!(31);
    again["params"]["toolCall"]["toolCallId"] = json!("call-31");
    assert_eq!(restored.queue(&again), Queued::Reply(cancelled(json!(31))));
    assert_eq!(restored.decide(&json!(31), &binding), None);
    assert_eq!(
        restored.decide_review(&mut c.db, &review, &binding, &read["id"], || 14),
        None
    );
    assert!(!restored.begin(&trace["next"], &binding));
    assert!(
        c.db.resume_acp(&owner, "due-01", "open-restore", 14)
            .unwrap()
            .first_event
            .is_none()
    );

    // The original turn still ends on this handle and keeps the first result.
    let mut completed = trace["completed"].clone();
    completed["id"] = trace["prompt"]["id"].clone();
    let event = ReviewEvent {
        generation: "o4",
        session: "isolated",
        sequence: 41,
        terminal: &completed,
        proposal: "Deadline 2026-12-27",
    };
    assert_eq!(
        restored
            .record_review(&mut c.db, &review, &binding, event, || 15)
            .unwrap(),
        ReviewOutcome::Recorded
    );
    assert!(!restored.check_scope(&binding));
    let done =
        c.db.resume_acp(&owner, "due-01", "open-restore", 16)
            .unwrap();
    assert_eq!(
        (
            done.first_event,
            done.recorded_at,
            done.proposal_digest.is_some()
        ),
        (Some(41), Some(15), true)
    );
    c.db = reopen();
    let receipt = |db: &mut Ledger, event| {
        let mut other = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(other.begin(&trace["prompt"], &binding));
        other.record_review(db, &review, &binding, event, || 17)
    };
    assert_eq!(receipt(&mut c.db, event).unwrap(), ReviewOutcome::Replay);
    let error = json!({"jsonrpc":"2.0","id":trace["prompt"]["id"],
        "error":{"code":-32603,"message":"synthetic"}});
    assert!(
        receipt(
            &mut c.db,
            ReviewEvent {
                terminal: &error,
                ..event
            }
        )
        .is_err()
    );
    assert_eq!(
        c.db.resume_acp(&owner, "due-01", "open-restore", 18)
            .unwrap(),
        done
    );
    assert_eq!(
        (c.count("acp_reviews"), c.count("execution_outbox")),
        (4, 0)
    );
}

#[cfg(unix)]
#[test]
fn malformed_error_review() {
    use agent_collaboration_baseline::{
        Error, Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope, ReviewTerminal},
    };
    let mut c = team_client::Client::new();
    let root = c.dir.path().canonicalize().unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let owner = team_client::caller("viewer");
    let scope = |work_id, generation| ReviewScope {
        work_id,
        case_id: "due-01",
        viewer: &owner,
        appointment: "assign-researcher",
        assignment_epoch: 1,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation,
        valid_until: 50,
    };
    let id = trace["prompt"]["id"].clone();
    let malformed = [
        json!({"jsonrpc":"2.0","id":id,"error":null}),
        json!({"jsonrpc":"2.0","id":id,"error":{}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":"-32603","message":"m"}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":1.5,"message":"m"}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-2147483649_i64,"message":"m"}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"message":"m"}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":null}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"m","detail":1}}),
        json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"m"},
            "result":{"stopReason":"end_turn"}}),
    ];
    let event = |generation, terminal| ReviewEvent {
        generation,
        session: "isolated",
        sequence: 41,
        terminal,
        proposal: "",
    };
    let mut completed = trace["completed"].clone();
    completed["id"] = id.clone();
    let well_formed = json!({"jsonrpc":"2.0","id":id,
        "error":{"code":-32603,"message":"synthetic","data":{"retry":false}}});
    let mut cancelled_end = trace["cancelled"].clone();
    cancelled_end["id"] = id.clone();
    // Each work answers malformed errors first, then its real terminal.
    let cases: [(&str, &str, bool, &Value, &str, ReviewOutcome); 3] = [
        (
            "bad-then-error",
            "m1",
            false,
            &well_formed,
            "",
            ReviewOutcome::Failed,
        ),
        (
            "bad-then-end",
            "m2",
            false,
            &completed,
            "Deadline 2026-12-27",
            ReviewOutcome::Recorded,
        ),
        (
            "bad-then-cancel",
            "m3",
            true,
            &cancelled_end,
            "",
            ReviewOutcome::Cancelled,
        ),
    ];
    for (work, generation, cancel, terminal, proposal, outcome) in cases {
        let review = scope(work, generation);
        let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
        assert!(turns.begin(&trace["prompt"], &binding));
        turns
            .register_review(&mut c.db, &review, &binding, || 11)
            .unwrap();
        if cancel {
            turns
                .cancel_review(&mut c.db, &review, &binding, || 12)
                .unwrap();
        }
        for bad in &malformed {
            let result =
                turns.record_review(&mut c.db, &review, &binding, event(generation, bad), || 13);
            assert!(
                matches!(result, Err(Error::InvalidTransition)),
                "{work} {bad}: {result:?}"
            );
            assert!(turns.check_scope(&binding), "{work} {bad}");
            if cancel {
                assert!(
                    turns
                        .confirm_end_after_cancel(
                            &mut c.db,
                            &review,
                            &binding,
                            event(generation, bad),
                            || 13
                        )
                        .is_err()
                );
            }
        }
        let view = c.db.resume_acp(&owner, "due-01", work, 13).unwrap();
        assert_eq!((view.first_event, view.terminal), (None, None), "{work}");
        let real = ReviewEvent {
            proposal,
            ..event(generation, terminal)
        };
        assert_eq!(
            turns
                .record_review(&mut c.db, &review, &binding, real, || 14)
                .unwrap(),
            outcome,
            "{work}"
        );
        let done = c.db.resume_acp(&owner, "due-01", work, 15).unwrap();
        assert_eq!(done.first_event, Some(41), "{work}");
        if outcome == ReviewOutcome::Failed {
            assert_eq!(done.terminal, Some(ReviewTerminal::Failed));
        }
        c.db = Ledger::open_existing(root.join("team.sqlite3")).unwrap();
    }
    assert_eq!(c.count("acp_reviews"), 3);
    assert_eq!(c.count("acp_review_ends"), 1);
    assert_eq!(c.count("acp_review_cancellations"), 1);
}

// claude-agent-acp 0.119.2 replaced 0.74.0. Only the exact pinned version is
// accepted, on the launcher key and on the wire. Neither a neighbour, a
// preview build nor the earlier pin is inferred.
#[test]
fn claude_pin_0_119_2() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"synthetic").unwrap();
    let frames = session_frames(&root);
    let pinned = open(&root, &frames, "claude", "0.119.2");
    let caps = pinned.capabilities();
    assert!(caps.read && caps.tool_read && caps.propose && !caps.cancel);
    assert_eq!((&*caps.provider, &*caps.version), ("claude", "0.119.2"));
    for version in [
        "0.74.0",
        "0.119.1",
        "0.119.3",
        "0.119.3-preview.15",
        "0.119",
        "v0.119.2",
    ] {
        let mut other = frames.clone();
        other["initialize"]["result"]["agentInfo"]["version"] = json!(version);
        let session = open(&root, &other, "claude", version);
        let caps = session.capabilities();
        assert!(!caps.read && !caps.tool_read && !caps.propose, "{version}");
    }
    // The wire must report the pin too.
    let mut wire = frames.clone();
    wire["initialize"]["result"]["agentInfo"]["version"] = json!("0.74.0");
    assert!(!open(&root, &wire, "claude", "0.119.2").capabilities().read);
}

// The session/new options of 0.119.2 come in its order: model, effort, fast
// mode, ultracode, then mode. A boolean toggle is reported for a client that
// opted in. Only the mode and model selections are read. A gateway that
// lists no models sends no model option, which binds no model.
#[test]
fn claude_0_119_2_session_options() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"synthetic").unwrap();
    let frames = session_frames(&root);
    let scope = |model: &str| ConnectionScope {
        provider: "claude".into(),
        model: model.into(),
        path: root.clone(),
    };
    let select = |id: &str, category: &str, value: &str| {
        json!({"id":id,"name":id,"category":category,"type":"select","currentValue":value,
            "options":[{"value":value,"name":value}]})
    };
    let mode = frames["new"]["result"]["configOptions"][0].clone();
    let mut full = frames.clone();
    full["new"]["result"]["configOptions"] = json!([
        select("model", "model", "synthetic-a"),
        select("effort", "thought_level", "default"),
        {"id":"fast","name":"Fast mode","category":"speed","type":"boolean","currentValue":false},
        select("ultracode", "model_config", "off"),
        mode
    ]);
    let session = open(&root, &full, "claude", "0.119.2");
    assert!(session.capabilities().tool_read);
    assert!(
        AcpTurns::bind(
            open(&root, &full, "claude", "0.119.2"),
            scope("synthetic-b")
        )
        .is_none()
    );
    assert!(AcpTurns::bind(session, scope("synthetic-a")).is_some());

    // No model option: the launcher's model is the only binding.
    let mut none = frames.clone();
    none["new"]["result"]["configOptions"] = json!([mode]);
    assert!(
        AcpTurns::bind(
            open(&root, &none, "claude", "0.119.2"),
            scope("synthetic-b")
        )
        .is_some()
    );

    // A mode reported in another category or type is still refused.
    for bad in [
        json!([select("model", "model", "synthetic-a"), {"id":"mode","category":"mode","type":"boolean","currentValue":true}]),
        json!([select("mode", "mode", "acceptEdits")]),
        json!([
            select("model", "model", "synthetic-a"),
            select("model", "model", "synthetic-b"),
            mode
        ]),
    ] {
        let mut frames = frames.clone();
        frames["new"]["result"]["configOptions"] = bad;
        assert!(
            !open(&root, &frames, "claude", "0.119.2")
                .capabilities()
                .read
        );
    }
}

// 0.119.2 pushes the account and quota state as notifications of their own
// (_auth/status_update, auth/status_update, quota/status_update) and adds the
// rate limit to usage_update. None is a permission, a decision or a setting:
// the turn, its pending request and its single grant stay as they were.
#[test]
fn claude_0_119_2_status_pushes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"test").unwrap();
    let frames = session_frames(&root);
    let trace: Value = serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
    let binding = ConnectionScope {
        provider: "claude".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let mut t = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
    assert!(t.begin(&trace["prompt"], &binding));
    assert_eq!(t.queue(&frames["read"]), Queued::Pending);
    for push in [
        json!({"jsonrpc":"2.0","method":"_auth/status_update",
            "params":{"authStatus":{"state":"signed_out"}}}),
        json!({"jsonrpc":"2.0","method":"auth/status_update",
            "params":{"state":"unauthenticated"}}),
        json!({"jsonrpc":"2.0","method":"quota/status_update",
            "params":{"pools":[{"poolId":"extra_usage","label":"Extra usage","state":"available","meters":[]}]}}),
        json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"isolated",
            "update":{"sessionUpdate":"usage_update","used":10,"size":200000,
                "_meta":{"_claude/rateLimit":{"status":"allowed","rateLimitType":"five_hour"}}}}}),
    ] {
        assert_eq!(t.queue(&push), Queued::Invalid, "{push}");
        assert!(t.check_scope(&binding), "{push}");
    }
    assert_eq!(
        t.decide(&json!(7), &binding),
        Some(selected(json!(7), "allow-once"))
    );
    let done = json!({"jsonrpc":"2.0","id":21,"result":{"stopReason":"end_turn"}});
    assert!(t.finish(&done, &binding));
}

// codex-acp 2.18.0 replaced 1.10.0. Only the exact pinned version, protocol 1
// and a read-only start are accepted. 2.18.0 starts in agent mode unless the
// launcher selects read-only, and it can answer protocol 2; neither opens.
#[test]
fn codex_pin_2_18_0() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"synthetic").unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let pinned = open(&root, codex, "codex", "2.18.0");
    let caps = pinned.capabilities();
    assert!(caps.read && caps.propose && !caps.tool_read && !caps.cancel);
    assert_eq!((&*caps.provider, &*caps.version), ("codex", "2.18.0"));
    for version in [
        "1.10.0",
        "2.17.1",
        "2.18.1",
        "2.19.0",
        "2.18.1-preview.1",
        "2.18",
        "v2.18.0",
    ] {
        let mut other = codex.clone();
        other["initialize"]["result"]["agentInfo"]["version"] = json!(version);
        let session = open(&root, &other, "codex", version);
        let caps = session.capabilities();
        assert!(!caps.read && !caps.propose, "{version}");
    }
    // The wire must report the pin too.
    let mut wire = codex.clone();
    wire["initialize"]["result"]["agentInfo"]["version"] = json!("1.10.0");
    assert!(!open(&root, &wire, "codex", "2.18.0").capabilities().read);
    // A protocol 2 answer to a protocol 1 request is refused.
    let mut v2 = codex.clone();
    v2["initialize"]["result"]["protocolVersion"] = json!(2);
    assert!(!open(&root, &v2, "codex", "2.18.0").capabilities().read);
    // The default agent mode and the other write modes are refused, also
    // when only the mode option reports them.
    for mode in [
        "agent",
        "workspace-write",
        "agent-full-access",
        "external-sandbox",
    ] {
        let mut started = codex.clone();
        started["new"]["result"]["modes"]["currentModeId"] = json!(mode);
        started["new"]["result"]["configOptions"][0]["currentValue"] = json!(mode);
        assert!(
            !open(&root, &started, "codex", "2.18.0").capabilities().read,
            "{mode}"
        );
        let mut option = codex.clone();
        option["new"]["result"]["configOptions"][0]["currentValue"] = json!(mode);
        assert!(
            !open(&root, &option, "codex", "2.18.0").capabilities().read,
            "{mode}"
        );
    }
}

// codex-acp 2.18.0 pushes the account (_auth/status_update, auth/status_update)
// and the plan and credit pools (quota/status_update), reports usage in
// usage_update and has more stop reasons. None is a permission, a decision or
// a setting: the turn, its pending command and its decline stay as they were.
// An unknown stop reason leaves the turn open until its real end. A later
// switch to agent mode closes the connection.
#[test]
fn codex_2_18_0_status_pushes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::write(root.join("schedule.md"), b"test").unwrap();
    let frames = session_frames(&root);
    let codex = &frames["codex"];
    let binding = ConnectionScope {
        provider: "codex".into(),
        model: "synthetic-a".into(),
        path: root.clone(),
    };
    let mut t = AcpTurns::bind(connect_codex(&root, &frames), binding.clone()).unwrap();
    let prompt = json!({"jsonrpc":"2.0","id":21,"method":"session/prompt","params":{
        "sessionId":"isolated-codex",
        "prompt":[{"type":"text","text":"Review the attached schedule."}, t.document().unwrap()]
    }});
    assert!(t.begin(&prompt, &binding));
    assert_eq!(t.queue(&codex["read"]), Queued::Pending);
    for push in [
        json!({"jsonrpc":"2.0","method":"_auth/status_update","params":{"authStatus":{
            "kind":"account","label":"ChatGPT Plus","account":{"email":"synthetic@example.invalid","plan":"plus"}}}}),
        json!({"jsonrpc":"2.0","method":"_auth/status_update","params":{"authStatus":{"kind":"api_key"}}}),
        json!({"jsonrpc":"2.0","method":"auth/status_update","params":{"state":"authenticated"}}),
        json!({"jsonrpc":"2.0","method":"quota/status_update","params":{"pools":[
            {"poolId":"plan:codex","label":"Codex","state":"exhausted","meters":[]},
            {"poolId":"credits","label":"Credits","state":"available","meters":[{"unit":"credits","remaining":5}]}]}}),
        json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"isolated-codex",
            "update":{"sessionUpdate":"usage_update","used":10,"size":200000}}}),
    ] {
        assert_eq!(t.queue(&push), Queued::Invalid, "{push}");
        assert!(t.check_scope(&binding), "{push}");
    }
    assert_eq!(
        t.decide(&json!(7), &binding),
        Some(selected(json!(7), "decline"))
    );
    let unknown = json!({"jsonrpc":"2.0","id":21,"result":{"stopReason":"compacted"}});
    assert!(!t.finish(&unknown, &binding));
    assert!(t.check_scope(&binding));
    let done = json!({"jsonrpc":"2.0","id":21,"result":{"stopReason":"end_turn"}});
    assert!(t.finish(&done, &binding));

    let mut t = AcpTurns::bind(connect_codex(&root, &frames), binding.clone()).unwrap();
    let switch = json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"isolated-codex",
        "update":{"sessionUpdate":"current_mode_update","currentModeId":"agent"}}});
    assert_eq!(t.queue(&switch), Queued::Invalid);
    assert!(!t.check_scope(&binding));
}

#[cfg(unix)]
#[test]
fn legacy_review_ends_accepts_error_after_reopen() {
    use agent_collaboration_baseline::{
        Error, Ledger,
        acp::{ReviewEvent, ReviewOutcome, ReviewScope, ReviewTerminal, StopReason},
    };
    use rusqlite::{Connection, OpenFlags};

    for legacy in [false, true] {
        let label = if legacy { "legacy" } else { "current" };
        let team_client::Client { dir, mut db, .. } = team_client::Client::new();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("team.sqlite3");
        let read_fixture =
            || Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let write_fixture =
            || Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE).unwrap();
        let schema = || {
            read_fixture()
                .prepare(
                    "SELECT name,sql FROM sqlite_schema
                     WHERE tbl_name IN ('acp_review_ends', 'acp_review_ends_migrating')
                     ORDER BY name",
                )
                .unwrap()
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap()
        };
        assert!(schema().is_empty());
        drop(db);
        db = Ledger::open_existing(&path).expect("reopen a ledger before its first ACP terminal");
        assert!(
            schema().is_empty(),
            "opening must retain lazy table creation"
        );
        let frames = session_frames(&root);
        let trace: Value =
            serde_json::from_str(include_str!("../fixtures/acp-cancel.json")).unwrap();
        let binding = ConnectionScope {
            provider: "claude".into(),
            model: "synthetic-a".into(),
            path: root.clone(),
        };
        let owner = team_client::caller("viewer");
        let fresh = || {
            let mut turns = AcpTurns::bind(connect(&root, &frames), binding.clone()).unwrap();
            assert!(turns.begin(&trace["prompt"], &binding));
            turns
        };
        let scope = |work_id, generation| ReviewScope {
            work_id,
            case_id: "due-01",
            viewer: &owner,
            appointment: "assign-researcher",
            assignment_epoch: 1,
            machine: "mac-a",
            physical_id: "workspace",
            grant_id: "g",
            generation,
            valid_until: 50,
        };
        let event = |generation, terminal, sequence| ReviewEvent {
            generation,
            session: "isolated",
            sequence,
            terminal,
            proposal: "",
        };
        let stored = |work_id: &str| -> (Vec<u8>, Vec<u8>, Option<String>) {
            read_fixture()
                .query_row(
                    "SELECT r.prompt,r.binding,e.stop_reason FROM acp_reviews r
                     LEFT JOIN acp_review_ends e ON e.work_id=r.work_id WHERE r.work_id=?1",
                    [work_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap()
        };

        let prior = scope("prior-refusal", "compat-a");
        let refusal = json!({"jsonrpc":"2.0","id":trace["prompt"]["id"],
            "result":{"stopReason":"refusal"}});
        let mut turns = fresh();
        turns
            .register_review(&mut db, &prior, &binding, || 11)
            .unwrap();
        if legacy {
            // Historical definition from ec529dc81f988354a8670ba8cf25580b9e4a3543.
            write_fixture()
                .execute_batch(
                    "CREATE TABLE IF NOT EXISTS acp_review_ends (
                     work_id TEXT PRIMARY KEY NOT NULL REFERENCES acp_reviews(work_id),
                     stop_reason TEXT NOT NULL CHECK(stop_reason IN
                         ('end_turn','max_tokens','max_turn_requests','refusal')))",
                )
                .unwrap();
        }
        assert_eq!(
            turns
                .record_review(
                    &mut db,
                    &prior,
                    &binding,
                    event(prior.generation, &refusal, 41),
                    || 12
                )
                .unwrap(),
            ReviewOutcome::Stopped(StopReason::Refusal)
        );
        let prior_status = db
            .resume_acp(&owner, prior.case_id, prior.work_id, 12)
            .unwrap();
        let prior_receipt = stored(prior.work_id);
        assert_eq!(prior_receipt.2.as_deref(), Some("refusal"));
        assert_eq!(
            (
                prior_status.first_event,
                prior_status.recorded_at,
                prior_status.terminal
            ),
            (
                Some(41),
                Some(12),
                Some(ReviewTerminal::Stopped(StopReason::Refusal))
            )
        );

        drop(db);
        let previous_fence = if legacy {
            // Seed an existing write fence and make a view hold a reference to
            // the old table. SQLite refuses the final rename with that view
            // temporarily invalid after DROP TABLE.
            write_fixture()
                .execute_batch(
                    "CREATE TRIGGER v11_INSERT_acp_review_ends BEFORE INSERT ON acp_review_ends
                     WHEN agentcottage_v11() <> 1 BEGIN SELECT RAISE(ABORT,'obsolete ledger client'); END;
                     CREATE VIEW fixture_review_ends_view AS SELECT * FROM acp_review_ends;",
                )
                .unwrap();
            let old_schema = schema();
            match Ledger::open_existing(&path) {
                Err(Error::Sqlite(rusqlite::Error::SqliteFailure(_, Some(message))))
                    if message.contains("error in view fixture_review_ends_view")
                        && message.contains("no such table") => {}
                Err(other) => panic!("unexpected migration failure: {other:?}"),
                Ok(_) => panic!("the view should block the migration's final rename"),
            }
            assert_eq!(schema(), old_schema);
            assert_eq!(stored(prior.work_id), prior_receipt);
            assert_eq!(
                read_fixture()
                    .query_row(
                        "SELECT stop_reason FROM fixture_review_ends_view WHERE work_id=?1",
                        [prior.work_id],
                        |row| row.get::<_, String>(0),
                    )
                    .unwrap(),
                "refusal"
            );
            write_fixture()
                .execute_batch("DROP VIEW fixture_review_ends_view;")
                .unwrap();
            eprintln!("legacy: failed rename rolled back the table, rows, and original fence");
            Some(
                old_schema
                    .into_iter()
                    .find(|(name, _)| name == "v11_INSERT_acp_review_ends")
                    .unwrap(),
            )
        } else {
            None
        };
        let pre_open_ddl: String = read_fixture()
            .query_row(
                "SELECT sql FROM sqlite_schema WHERE name='acp_review_ends'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let mut db = Ledger::open_existing(&path).expect("reopen before new work");
        assert_eq!(
            db.resume_acp(&owner, prior.case_id, prior.work_id, 13)
                .unwrap(),
            prior_status
        );
        assert_eq!(stored(prior.work_id), prior_receipt);

        let schema_after_open = schema();
        let (_, ends_ddl) = schema_after_open
            .iter()
            .find(|(name, _)| name == "acp_review_ends")
            .unwrap();
        let ends_ddl = ends_ddl.as_deref().unwrap();
        if let Some(previous_fence) = previous_fence {
            assert!(schema_after_open.contains(&previous_fence));
        } else {
            assert_eq!(ends_ddl, pre_open_ddl, "current table must stay in place");
        }
        assert!(
            !schema_after_open
                .iter()
                .any(|(name, _)| name == "acp_review_ends_migrating")
        );
        assert!(ends_ddl.split_whitespace().collect::<Vec<_>>().join(" ").contains(
            "stop_reason TEXT NOT NULL CHECK(stop_reason IN ('end_turn','max_tokens','max_turn_requests','refusal','error'))"
        ));
        let inspect = read_fixture();
        assert_eq!(
            inspect.query_row(
                "SELECT pk, [notnull] FROM pragma_table_info('acp_review_ends') WHERE name='work_id'",
                [],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
            ).unwrap(),
            (1, 1)
        );
        assert_eq!(
            inspect
                .query_row(
                    "SELECT [table], [from], [to] FROM pragma_foreign_key_list('acp_review_ends')",
                    [],
                    |row| Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?
                    )),
                )
                .unwrap(),
            ("acp_reviews".into(), "work_id".into(), "work_id".into())
        );
        let version: i64 = inspect
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        for op in ["INSERT", "UPDATE", "DELETE"] {
            let name = format!("v{version}_{op}_acp_review_ends");
            assert!(
                schema_after_open.iter().any(|(entry, _)| entry == &name),
                "{name}"
            );
        }
        drop(inspect);

        let next = scope("next-error", "compat-b");
        let error = json!({"jsonrpc":"2.0","id":trace["prompt"]["id"],
            "error":{"code":-32603,"message":"synthetic","data":{"retry":false}}});
        let failed = event(next.generation, &error, 42);
        let mut turns = fresh();
        turns
            .register_review(&mut db, &next, &binding, || 13)
            .unwrap();
        assert_eq!(
            turns
                .record_review(&mut db, &next, &binding, failed, || 14)
                .unwrap(),
            ReviewOutcome::Failed,
            "{label}: a valid error must record Failed after open_existing"
        );
        let after = db
            .resume_acp(&owner, next.case_id, next.work_id, 15)
            .unwrap();

        drop(db);
        let mut db = Ledger::open_existing(&path).expect("reopen after recording attempt");
        assert_eq!(
            schema(),
            schema_after_open,
            "{label}: reopening must be idempotent"
        );
        assert_eq!(
            db.resume_acp(&owner, prior.case_id, prior.work_id, 15)
                .unwrap(),
            prior_status
        );
        assert_eq!(stored(prior.work_id), prior_receipt);
        assert_eq!(
            db.resume_acp(&owner, next.case_id, next.work_id, 15)
                .unwrap(),
            after
        );

        assert_eq!(
            (
                after.first_event,
                after.recorded_at,
                after.proposal_digest,
                after.terminal,
                after.cancel_requested_at
            ),
            (Some(42), Some(14), None, Some(ReviewTerminal::Failed), None),
        );
        assert_eq!(stored(next.work_id).2.as_deref(), Some("error"));
        assert_eq!(
            fresh()
                .record_review(&mut db, &next, &binding, failed, || 16)
                .unwrap(),
            ReviewOutcome::Replay
        );
        eprintln!("{label}: prior refusal preserved; next Failed after reopen, Replay");
    }
}
