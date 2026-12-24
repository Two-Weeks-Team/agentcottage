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
    open(root, frames, "claude", "0.74.0")
}

fn connect_codex(root: &Path, frames: &Value) -> ReadOnlySession {
    open(root, &frames["codex"], "codex", "1.10.0")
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
    assert_eq!((&*caps.provider, &*caps.version), ("claude", "0.74.0"));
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
    assert_eq!((&*caps.provider, &*caps.version), ("codex", "1.10.0"));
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
    let mut plain = read.clone();
    plain["params"]["options"].as_array_mut().unwrap().remove(1);
    plain["params"].as_object_mut().unwrap().remove("_meta");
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
        open(&root, &frames, "Claude", "0.74.0"),
        open(&root, &frames, "claude", "0.74.1"),
        open(&root, &frames, "codex", "0.74.0"),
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
        let observer = open(&root, &unsupported, "codex", "1.10.0");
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
    let spaced = ReadOnlySession::negotiate(&root, "a b%.md", "codex", "1.10.0", |request| {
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

// Claude 0.74.0 can end a turn with max_tokens or max_turn_requests. Any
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
