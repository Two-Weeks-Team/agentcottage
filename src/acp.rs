//! Narrow ACP v1 client policy for an isolated, adapter-pinned read-only session.
//! The launcher must enforce process isolation and disable unmediated tools.
//! A protocol response is neither a sandbox nor a team appointment.

use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// Local limits for this connection. A proposal is text only. Do not infer
/// cancellation support from agentInfo or an optional capability extension.
/// read: the bound document may reach the agent, either attached to a prompt
/// or, when tool_read is also true, through one direct read request.
#[derive(Debug)]
pub struct CapabilitySet {
    pub provider: String,
    pub version: String,
    pub read: bool,
    pub tool_read: bool,
    pub propose: bool,
    pub cancel: bool,
}

/// The two pinned adapters. Claude asks for a direct Read of one file. Codex
/// has no document-only read request: a read reaches the client only as a
/// command approval, so its document is attached to the prompt instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Adapter {
    Claude,
    Codex,
}

impl Adapter {
    // The launcher's local key and pinned version, never the wire response.
    fn pinned(provider: &str, version: &str) -> Option<Self> {
        match (provider, version) {
            ("claude", "0.74.0") => Some(Self::Claude),
            ("codex", "1.10.0") => Some(Self::Codex),
            _ => None,
        }
    }

    // Both adapters report their npm package name in agentInfo.
    fn wire_name(self) -> &'static str {
        match self {
            Self::Claude => "@agentclientprotocol/claude-agent-acp",
            Self::Codex => "@agentclientprotocol/codex-acp",
        }
    }

    // A mode in which tool requests are still asked of this client. Neither
    // mode is a sandbox. Codex agent mode delegates approvals to a reviewer.
    fn mode_allowed(self, mode: &str) -> bool {
        match self {
            Self::Claude => mode == "default",
            Self::Codex => mode == "read-only",
        }
    }
}

pub struct ReadOnlySession {
    capabilities: CapabilitySet,
    adapter: Option<Adapter>,
    session_id: Option<String>,
    reported_model: Option<String>,
    mode: Option<String>,
    attach: bool,
    target: PathBuf,
    retired: bool,
    // A direct Read was granted in the current prompt turn.
    granted: bool,
    requests: HashSet<Value>,
    calls: HashSet<String>,
}

fn result(frame: Value, id: u64) -> Option<Value> {
    if frame["jsonrpc"] != "2.0"
        || frame["id"] != id
        || frame.get("error").is_some()
        || frame.get("method").is_some()
    {
        return None;
    }
    frame.get("result").filter(|r| r.is_object()).cloned()
}

fn regular_target(path: &Path) -> bool {
    path.is_file() && path.canonicalize().is_ok_and(|p| p == path)
}

// Both adapters report session settings as select options. A reported value
// can contradict a trusted binding, never establish one.
fn reported_option<'a>(options: &'a Value, category: &str) -> Result<Option<&'a str>, ()> {
    let mut selected = None;
    for option in options.as_array().ok_or(())? {
        if option["id"] != category && option["category"] != category {
            continue;
        }
        if selected.is_some()
            || option["id"] != category
            || option["category"] != category
            || option["type"] != "select"
        {
            return Err(());
        }
        let value = option["currentValue"].as_str().ok_or(())?;
        if value.trim().is_empty() {
            return Err(());
        }
        selected = Some(value);
    }
    Ok(selected)
}

fn file_uri(path: &Path) -> Option<String> {
    let mut uri = String::from("file://");
    for byte in path.to_str()?.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(byte.into());
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(uri)
}

impl ReadOnlySession {
    /// The trusted launcher supplies a canonical test directory, one filename
    /// and the expected adapter identity, independently of the wire responses.
    /// The exchange is scoped to a new transport. No terminal, filesystem
    /// service or MCP server is advertised to the agent.
    pub fn negotiate(
        root: &Path,
        file: &str,
        provider: &str,
        version: &str,
        mut exchange: impl FnMut(Value) -> Option<Value>,
    ) -> Self {
        let target = root.join(file);
        let adapter = Adapter::pinned(provider, version);
        let mut attach = false;
        let mut reported_model = None;
        let mut reported_mode = None;
        let session_id = (|| {
            let adapter = adapter?;
            if Path::new(file).file_name()?.to_str()? != file || !regular_target(&target) {
                return None;
            }
            let init = exchange(json!({
                "jsonrpc":"2.0", "id":1, "method":"initialize",
                "params":{"protocolVersion":1, "clientCapabilities":{}}
            }))?;
            let info = result(init, 1)?;
            if info["protocolVersion"] != 1
                || !info["agentCapabilities"].is_object()
                || info["agentInfo"]["name"] != adapter.wire_name()
                || info["agentInfo"]["version"] != version
            {
                return None;
            }
            attach = info["agentCapabilities"]["promptCapabilities"]["embeddedContext"] == true;
            if adapter == Adapter::Codex && !attach {
                return None;
            }
            let opened = exchange(json!({
                "jsonrpc":"2.0", "id":2, "method":"session/new",
                "params":{"cwd": root.to_str()?, "mcpServers":[]}
            }))?;
            let opened = result(opened, 2)?;
            let mode = opened["modes"]["currentModeId"].as_str()?;
            if !adapter.mode_allowed(mode) {
                return None;
            }
            if let Some(options) = opened.get("configOptions") {
                if reported_option(options, "mode")
                    .ok()?
                    .is_some_and(|m| m != mode)
                {
                    return None;
                }
                reported_model = reported_option(options, "model").ok()?.map(str::to_owned);
            }
            reported_mode = Some(mode.to_owned());
            let id = opened["sessionId"].as_str()?;
            (!id.trim().is_empty()).then(|| id.to_owned())
        })();
        let open = session_id.is_some();
        Self {
            capabilities: CapabilitySet {
                provider: provider.into(),
                version: version.into(),
                read: open,
                tool_read: open && adapter == Some(Adapter::Claude),
                propose: open,
                cancel: false,
            },
            adapter,
            session_id,
            reported_model,
            mode: reported_mode,
            attach: open && attach,
            target,
            retired: false,
            granted: false,
            requests: HashSet::new(),
            calls: HashSet::new(),
        }
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        &self.capabilities
    }

    /// The embedded resource for the bound document, read at call time. This
    /// is the only document path for Codex. The agent receives the text, not
    /// a file handle, and no tool request is approved on its behalf.
    pub fn document(&self) -> Option<Value> {
        if !self.capabilities.read || !self.attach || !regular_target(&self.target) {
            return None;
        }
        Some(json!({"type":"resource","resource":{
            "uri": file_uri(&self.target)?,
            "text": fs::read_to_string(&self.target).ok()?
        }}))
    }

    fn retire(&mut self) {
        self.capabilities.read = false;
        self.capabilities.tool_read = false;
        self.capabilities.propose = false;
        self.capabilities.cancel = false;
        self.session_id = None;
        self.retired = true;
    }

    /// Return a response only for an identifiable permission request. Unknown
    /// or ambiguous choices can never yield a persistent or one-shot grant.
    /// The unbound, single-prompt policy cannot establish a new turn after
    /// cancellation. Use AcpTurns for multi-turn transport.
    pub fn permission(&mut self, request: &Value) -> Option<Value> {
        if request["method"] == "session/cancel"
            && request["jsonrpc"] == "2.0"
            && request["params"]["sessionId"].as_str() == self.session_id.as_deref()
        {
            self.retire();
            return None;
        }
        let id = permission_id(request)?;
        if self.retired {
            return Some(cancelled(id));
        }
        let fresh = self.requests.insert(id.clone());
        let params = &request["params"];
        let call_id = params["toolCall"]["toolCallId"]
            .as_str()
            .unwrap_or_default();
        let new_call = self.calls.insert(call_id.to_owned());
        let reply = self.response(request, fresh && new_call && !call_id.trim().is_empty());
        self.note_grant(&reply);
        Some(reply)
    }

    // At most one direct Read is approved per prompt turn.
    fn note_grant(&mut self, reply: &Value) {
        if reply["result"]["outcome"]["optionId"] == "allow-once" {
            self.granted = true;
        }
    }

    fn response(&self, request: &Value, fresh: bool) -> Value {
        let id = &request["id"];
        let params = &request["params"];
        let allow = fresh
            && request.get("error").is_none()
            && request.get("result").is_none()
            && !self.granted
            && self.matches_read(params);
        let outcome = match choice(&params["options"], allow, self.adapter) {
            Some(option) => json!({"outcome":"selected", "optionId":option}),
            None => json!({"outcome":"cancelled"}),
        };
        json!({"jsonrpc":"2.0", "id":id, "result":{"outcome":outcome}})
    }

    // A prompt carries text and, when attachments are supported, only the
    // bound document with its current text. Links and other resources fail.
    fn prompt_allowed(&self, prompt: &Value) -> bool {
        let Some(blocks) = prompt.as_array().filter(|b| !b.is_empty()) else {
            return false;
        };
        blocks.iter().all(|block| {
            let Some(fields) = block.as_object() else {
                return false;
            };
            match block["type"].as_str() {
                Some("text") => fields.len() == 2 && block["text"].is_string(),
                Some("resource") => {
                    fields.len() == 2
                        && self.document().is_some_and(|document| {
                            let resource = &block["resource"];
                            resource["uri"] == document["resource"]["uri"]
                                && resource["text"] == document["resource"]["text"]
                                && resource.as_object().is_some_and(|r| {
                                    r.keys().all(|key| match key.as_str() {
                                        "uri" | "text" => true,
                                        "mimeType" => r[key].is_string(),
                                        _ => false,
                                    })
                                })
                        })
                }
                _ => false,
            }
        })
    }

    // Only Claude's direct Read of the bound absolute path, asked in this
    // session, in its standard single-location shape. Codex never matches.
    fn matches_read(&self, params: &Value) -> bool {
        if self.adapter != Some(Adapter::Claude) || !self.capabilities.tool_read {
            return false;
        }
        let Ok(read) = ReadRequest::deserialize(params) else {
            return false;
        };
        let tool = read.tool_call;
        let [location] = &tool.locations;
        self.session_id.as_deref() == Some(read.session_id)
            && tool.name == "Read"
            && tool.kind == "read"
            && tool.status == "pending"
            && tool.content.is_empty()
            && Path::new(tool.raw_input.file_path).as_os_str() == self.target.as_os_str()
            && location.path == tool.raw_input.file_path
            && location.line.is_none_or(|line| line == 1)
            && self.target.is_absolute()
            && regular_target(&self.target)
    }
}

// Fail closed on unrecognised tool arguments or delegation metadata. A
// subagent's request carries toolCall._meta and is never a direct read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReadRequest<'a> {
    session_id: &'a str,
    #[serde(borrow)]
    tool_call: ClaudeRead<'a>,
    #[serde(rename = "options")]
    _options: serde::de::IgnoredAny,
    #[serde(rename = "_meta", default)]
    _meta: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ClaudeRead<'a> {
    #[serde(rename = "toolCallId")]
    _tool_call_id: &'a str,
    name: &'a str,
    kind: &'a str,
    status: &'a str,
    #[serde(rename = "title")]
    _title: serde::de::IgnoredAny,
    #[serde(borrow)]
    raw_input: ClaudeFile<'a>,
    #[serde(borrow)]
    locations: [ClaudeLocation<'a>; 1],
    content: Vec<serde::de::IgnoredAny>,
}

// offset and limit are unknown fields, so a partial read is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaudeFile<'a> {
    file_path: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaudeLocation<'a> {
    path: &'a str,
    #[serde(default)]
    line: Option<u64>,
}

// Option IDs each adapter dispatches on, with the kind it builds them with.
const CLAUDE_OPTIONS: &[(&str, &str)] = &[
    ("allow-once", "allow_once"),
    ("allow-with-updates", "allow_always"),
    ("reject", "reject_once"),
];
const CODEX_OPTIONS: &[(&str, &str)] = &[
    ("allow_once", "allow_once"),
    ("allow_for_session", "allow_always"),
    ("decline", "reject_once"),
    ("cancel", "reject_once"),
];

// Both adapters dispatch by optionId. A known ID under another kind is
// mislabelled, and then no option is selected, even a negative one. A
// request without a negative option is malformed and is never approved.
fn choice(options: &Value, allow: bool, adapter: Option<Adapter>) -> Option<&str> {
    let (known, allow_id, rejects): (_, &str, &[&str]) = match adapter? {
        Adapter::Claude => (CLAUDE_OPTIONS, "allow-once", &["reject"]),
        // Codex is never approved. decline lets the turn continue, and a
        // file change offers only cancel.
        Adapter::Codex => (CODEX_OPTIONS, "", &["decline", "cancel"]),
    };
    let mut seen = HashSet::new();
    let (mut once, mut reject) = (None, None);
    for option in options.as_array()? {
        let id = option["optionId"].as_str()?;
        let kind = option["kind"].as_str()?;
        if id.trim().is_empty()
            || !seen.insert(id)
            || !option["name"].is_string()
            || !matches!(
                kind,
                "allow_once" | "allow_always" | "reject_once" | "reject_always"
            )
            || known
                .iter()
                .any(|(k, expected)| *k == id && *expected != kind)
        {
            return None;
        }
        if id == allow_id {
            once = Some(id);
        } else if let Some(rank) = rejects.iter().position(|r| *r == id)
            && reject.is_none_or(|(best, _)| rank < best)
        {
            reject = Some((rank, id));
        }
    }
    let (_, reject) = reject?;
    if allow && once.is_some() {
        once
    } else {
        Some(reject)
    }
}

fn permission_id(request: &Value) -> Option<&Value> {
    let id = request.get("id")?;
    (request["jsonrpc"] == "2.0" && request["method"] == "session/request_permission" && rpc_id(id))
        .then_some(id)
}

fn rpc_id(id: &Value) -> bool {
    id.is_i64() || id.is_u64() || id.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn cancelled(id: &Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":{"outcome":{"outcome":"cancelled"}}})
}

// A JSON-RPC error response carries an object with an int32 code, a string
// message and optional data, and no result. None marks a malformed or
// contradictory frame, which ends nothing and leaves the prompt open.
fn rpc_error(frame: &Value) -> Option<bool> {
    let Some(error) = frame.get("error") else {
        return Some(false);
    };
    let fields = error.as_object()?;
    (frame.get("result").is_none()
        && fields
            .keys()
            .all(|key| matches!(key.as_str(), "code" | "message" | "data"))
        && fields
            .get("code")
            .and_then(Value::as_i64)
            .is_some_and(|code| i32::try_from(code).is_ok())
        && fields.get("message").is_some_and(Value::is_string))
    .then_some(true)
}

/// Trusted adapter observations, independent of the agent's permission request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectionScope {
    pub provider: String,
    pub model: String,
    pub path: PathBuf,
}

enum Turn {
    Idle,
    Running(Value),
    Cancelling(Value),
    Disconnected,
}

#[derive(Debug, PartialEq)]
pub enum Queued {
    Pending,
    Reply(Value),
    Invalid,
}

/// Stop reasons other than end_turn and cancelled defined by ACP v1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    MaxTokens,
    MaxTurnRequests,
    Refusal,
}

impl StopReason {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "max_tokens" => Some(Self::MaxTokens),
            "max_turn_requests" => Some(Self::MaxTurnRequests),
            "refusal" => Some(Self::Refusal),
            _ => None,
        }
    }
}

/// Owns the negotiated policy. Each instance belongs to one transport.
/// The adapter must report binding changes and disconnects as they occur.
pub struct AcpTurns {
    scope: ConnectionScope,
    policy: ReadOnlySession,
    turn: Turn,
    prompts: HashSet<Value>,
    pending: HashMap<Value, Value>,
}

impl AcpTurns {
    pub fn bind(policy: ReadOnlySession, scope: ConnectionScope) -> Option<Self> {
        if !policy.capabilities.read
            || !policy.requests.is_empty()
            || policy.capabilities.provider != scope.provider
            || policy
                .reported_model
                .as_ref()
                .is_some_and(|m| m != &scope.model)
            || scope.model.trim().is_empty()
            || policy.target.parent()? != scope.path
            || !regular_target(&policy.target)
        {
            return None;
        }
        Some(Self {
            scope,
            policy,
            turn: Turn::Idle,
            prompts: HashSet::new(),
            pending: HashMap::new(),
        })
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        self.policy.capabilities()
    }

    /// The bound document as a prompt block, for the adapters that accept it.
    pub fn document(&self) -> Option<Value> {
        if !self.capabilities().read {
            return None;
        }
        self.policy.document()
    }

    pub fn disconnect(&mut self) {
        self.pending.clear();
        self.turn = Turn::Disconnected;
        self.policy.retire();
    }

    pub fn check_scope(&mut self, current: &ConnectionScope) -> bool {
        if current != &self.scope || !regular_target(&self.policy.target) {
            self.disconnect();
        }
        !matches!(self.turn, Turn::Disconnected)
    }

    pub fn begin(&mut self, frame: &Value, current: &ConnectionScope) -> bool {
        let id = &frame["id"];
        if !self.check_scope(current)
            || !matches!(self.turn, Turn::Idle)
            || frame["jsonrpc"] != "2.0"
            || frame["method"] != "session/prompt"
            || frame.get("error").is_some()
            || frame.get("result").is_some()
            || frame["params"]["sessionId"].as_str() != self.policy.session_id.as_deref()
            || !self.policy.prompt_allowed(&frame["params"]["prompt"])
            || !rpc_id(id)
            || !self.prompts.insert(id.clone())
        {
            return false;
        }
        self.policy.granted = false;
        self.turn = Turn::Running(id.clone());
        true
    }

    // A withdrawal addresses one inbound permission on this transport.
    // Reply to the original request, never to the notification itself.
    fn withdraw_permission(&mut self, frame: &Value) -> Queued {
        let Some(params) = frame["params"].as_object() else {
            return Queued::Invalid;
        };
        if frame["jsonrpc"] != "2.0"
            || frame.as_object().is_none_or(|obj| obj.len() != 3)
            || params
                .keys()
                .any(|key| !matches!(key.as_str(), "requestId" | "_meta"))
            || params
                .get("_meta")
                .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return Queued::Invalid;
        }
        let Some(id) = params.get("requestId").filter(|id| rpc_id(id)) else {
            return Queued::Invalid;
        };
        // Retain the seen IDs so retransmission cannot reopen the request.
        match self.pending.remove(id) {
            Some(_) => Queued::Reply(cancelled(id)),
            None => Queued::Invalid,
        }
    }

    /// Keep the original envelope, never a later frame supplied at decision time.
    pub fn queue(&mut self, frame: &Value) -> Queued {
        if frame["method"] == "session/update" {
            let params = &frame["params"];
            let update = &params["update"];
            if frame["jsonrpc"] == "2.0"
                && frame.get("id").is_none()
                && frame.get("result").is_none()
                && frame.get("error").is_none()
                && params["sessionId"].as_str() == self.policy.session_id.as_deref()
                && !self.settings_unchanged(update)
            {
                self.disconnect();
            }
            return Queued::Invalid;
        }
        if frame["method"] == "$/cancel_request" {
            return self.withdraw_permission(frame);
        }
        let Some(id) = permission_id(frame) else {
            return Queued::Invalid;
        };
        if frame["params"]["sessionId"].as_str() != self.policy.session_id.as_deref()
            || !self.policy.requests.insert(id.clone())
        {
            return Queued::Invalid;
        }
        let call = frame["params"]["toolCall"]["toolCallId"]
            .as_str()
            .unwrap_or_default();
        if call.trim().is_empty()
            || !self.policy.calls.insert(call.to_owned())
            || !matches!(self.turn, Turn::Running(_))
        {
            return Queued::Reply(cancelled(id));
        }
        self.pending.insert(id.clone(), frame.clone());
        Queued::Pending
    }

    // A reported model or mode can only leave the binding unchanged. Any
    // other value, or an unreadable report, revokes this transport.
    fn settings_unchanged(&self, update: &Value) -> bool {
        let same = |reported: Result<Option<&str>, ()>, bound: Option<&str>| match reported {
            Ok(None) => true,
            Ok(Some(value)) => Some(value) == bound,
            Err(()) => false,
        };
        match update["sessionUpdate"].as_str() {
            Some("config_option_update") => {
                let options = &update["configOptions"];
                same(
                    reported_option(options, "model"),
                    Some(self.scope.model.as_str()),
                ) && same(
                    reported_option(options, "mode"),
                    self.policy.mode.as_deref(),
                )
            }
            Some("current_mode_update") => {
                same(
                    Ok(update["currentModeId"].as_str()),
                    self.policy.mode.as_deref(),
                ) && update["currentModeId"].is_string()
            }
            _ => true,
        }
    }

    pub fn decide(&mut self, id: &Value, current: &ConnectionScope) -> Option<Value> {
        if !self.check_scope(current) || !matches!(self.turn, Turn::Running(_)) {
            return None;
        }
        let request = self.pending.remove(id)?;
        let reply = self.policy.response(&request, true);
        self.policy.note_grant(&reply);
        Some(reply)
    }

    /// Send the notification and reply to every pending permission. The
    /// original prompt remains outstanding until its own terminal response.
    pub fn cancel(&mut self) -> Option<(Value, Vec<Value>)> {
        let Turn::Running(id) = &self.turn else {
            return None;
        };
        self.turn = Turn::Cancelling(id.clone());
        let notice = json!({"jsonrpc":"2.0","method":"session/cancel",
            "params":{"sessionId":self.policy.session_id.as_deref()?}});
        let replies = self.pending.drain().map(|(id, _)| cancelled(&id)).collect();
        Some((notice, replies))
    }

    /// Only end_turn while running completes the prompt and only cancelled
    /// after the notice proves cancellation. end_turn after the notice is
    /// neither, and changes nothing. A stop reason such as max_tokens, or a
    /// well-formed error, for the same ID ends the prompt without success:
    /// this closes the transport with no capability, and check_scope then
    /// returns false. A malformed error changes nothing.
    pub fn finish(&mut self, frame: &Value, current: &ConnectionScope) -> bool {
        if !self.check_scope(current) || frame["jsonrpc"] != "2.0" || frame.get("method").is_some()
        {
            return false;
        }
        let (Turn::Running(id) | Turn::Cancelling(id)) = &self.turn else {
            return false;
        };
        if id != &frame["id"] {
            return false;
        }
        let Some(error) = rpc_error(frame) else {
            return false;
        };
        let stop = frame["result"]["stopReason"].as_str().filter(|_| !error);
        match (&self.turn, stop) {
            (Turn::Running(_), Some("end_turn")) | (Turn::Cancelling(_), Some("cancelled"))
                if !self.pending.is_empty() =>
            {
                return false;
            }
            (Turn::Running(_), Some("end_turn")) => (),
            (Turn::Cancelling(_), Some("cancelled")) => {
                self.policy.capabilities.cancel = true;
            }
            (_, Some(reason)) if StopReason::parse(reason).is_some() => {
                self.disconnect();
                return false;
            }
            _ if error => {
                self.disconnect();
                return false;
            }
            _ => return false,
        }
        self.turn = Turn::Idle;
        true
    }
}
