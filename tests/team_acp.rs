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
