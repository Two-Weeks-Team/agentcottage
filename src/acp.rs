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
            ("claude", "0.119.2") => Some(Self::Claude),
            ("codex", "2.18.0") => Some(Self::Codex),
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

    // A mode in which tool requests are still asked of this client. Claude's
    // default mode is not a sandbox. Codex 2.18.0 read-only runs commands in
    // its own read-only sandbox and asks on request; its default mode, agent,
    // delegates approvals to a reviewer, so the launcher must start read-only.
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
    // Only the original terminal can be reconciled. No prompt is dispatched.
    Restoring { id: Value, limits: CapabilitySet },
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

    fn wire(self) -> &'static str {
        match self {
            Self::MaxTokens => "max_tokens",
            Self::MaxTurnRequests => "max_turn_requests",
            Self::Refusal => "refusal",
        }
    }
}

// Once used for ledger work, a transport never falls back to standalone
// reads. Each following prompt needs its own successful registration.
#[derive(Clone, Copy)]
enum ReadMode {
    Standalone,
    NeedsRegistration,
    Registered([u8; 32]),
}

/// Owns the negotiated policy. Each instance belongs to one transport.
/// The adapter must report binding changes and disconnects as they occur.
pub struct AcpTurns {
    scope: ConnectionScope,
    policy: ReadOnlySession,
    turn: Turn,
    reads: ReadMode,
    prompts: HashSet<Value>,
    pending: HashMap<Value, Value>,
    // Digest of the attachment checked when the prompt began, if any.
    attached: Option<[u8; 32]>,
}

impl AcpTurns {
    /// New work only. When reopening a ledger, pass the live registered turn
    /// directly to Ledger::restore_acp_review before accepting any frames.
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
            reads: ReadMode::Standalone,
            prompts: HashSet::new(),
            pending: HashMap::new(),
            attached: None,
        })
    }

    pub fn capabilities(&self) -> &CapabilitySet {
        match &self.turn {
            Turn::Restoring { limits, .. } => limits,
            _ => self.policy.capabilities(),
        }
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
        self.attached = frame["params"]["prompt"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|block| block["resource"]["text"].as_str())
            .map(|text| sha256(text.as_bytes()));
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
        if !matches!(self.reads, ReadMode::Standalone) {
            return Some(cancelled(id));
        }
        let reply = self.policy.response(&request, true);
        self.policy.note_grant(&reply);
        Some(reply)
    }

    /// Send the notification and reply to every pending permission. The
    /// original prompt remains outstanding until its own terminal response.
    pub fn cancel(&mut self) -> Option<(Value, Vec<Value>)> {
        if !matches!(self.reads, ReadMode::Standalone) {
            return None;
        }
        self.cancel_messages()
    }

    fn cancel_messages(&mut self) -> Option<(Value, Vec<Value>)> {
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
        if !self.check_scope(current)
            || !matches!(self.reads, ReadMode::Standalone)
            || frame["jsonrpc"] != "2.0"
            || frame.get("method").is_some()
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

use crate::{Decision, Error, FixtureCaller, Ledger, decision, handoff, sha256};
use rusqlite::{OptionalExtension, Transaction, params};

/// Local metadata supplied by the authenticated adapter, never decoded from
/// the agent's output. Generation identifies one transport lifetime.
#[derive(Clone, Copy)]
pub struct ReviewScope<'a> {
    pub work_id: &'a str,
    pub case_id: &'a str,
    pub viewer: &'a FixtureCaller,
    pub appointment: &'a str,
    pub assignment_epoch: i64,
    pub machine: &'a str,
    pub physical_id: &'a str,
    pub grant_id: &'a str,
    pub generation: &'a str,
    pub valid_until: i64,
}

/// The adapter associates collected proposal text with its original stream.
#[derive(Clone, Copy)]
pub struct ReviewEvent<'a> {
    pub generation: &'a str,
    pub session: &'a str,
    pub sequence: i64,
    pub terminal: &'a Value,
    pub proposal: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReviewOutcome {
    Recorded,
    Cancelled,
    /// The original turn completed after the cancel intent. Neither a
    /// proposal nor a cancellation. Its text is discarded.
    EndedAfterCancel,
    /// A non-success stop reason. Nothing is adopted and nothing retries.
    Stopped(StopReason),
    /// A JSON-RPC error response. Recorded the same way as a stop reason.
    Failed,
    Replay,
}

/// How the first recorded terminal ended the work item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewTerminal {
    Proposal,
    /// The only terminal that proves cancellation.
    Cancelled,
    EndedAfterCancel,
    Stopped(StopReason),
    Failed,
}

/// One started execution of the case that still has an open obligation.
#[derive(Debug, PartialEq, Eq)]
pub struct OpenExecution {
    pub execution_id: String,
    pub open_items: Vec<&'static str>,
}

/// Owner-only local inspection. No bearer data, provider text or new start.
#[derive(Debug, PartialEq, Eq)]
pub struct ReviewStatus {
    /// Intent is durable before the notice leaves. Only first_event proves
    /// that the provider's terminal response has been recorded.
    pub cancel_requested_at: Option<i64>,
    pub first_event: Option<i64>,
    pub recorded_at: Option<i64>,
    pub proposal_digest: Option<[u8; 32]>,
    pub terminal: Option<ReviewTerminal>,
    /// Set only when exactly one execution is open. With several, none is
    /// chosen. Each one is listed in executions with its own obligations.
    pub execution_id: Option<String>,
    pub open_items: Vec<&'static str>,
    pub executions: Vec<OpenExecution>,
}

impl ReviewStatus {
    pub fn cancellation_pending(&self) -> bool {
        self.cancel_requested_at.is_some() && self.first_event.is_none()
    }
}

const REVIEW_ENDS_COLUMNS: &str = "(
    work_id TEXT PRIMARY KEY NOT NULL REFERENCES acp_reviews(work_id),
    stop_reason TEXT NOT NULL CHECK(stop_reason IN
        ('end_turn','max_tokens','max_turn_requests','refusal','error')))";

// SQLite stores the old CREATE statement without IF NOT EXISTS. Match the
// historical shape so current and absent tables keep their existing behavior.
pub(crate) fn migrate_review_ends(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    const LEGACY_SCHEMA: &str = "CREATE TABLE acp_review_ends (
        work_id TEXT PRIMARY KEY NOT NULL REFERENCES acp_reviews(work_id),
        stop_reason TEXT NOT NULL CHECK(stop_reason IN
            ('end_turn','max_tokens','max_turn_requests','refusal')))";

    let schema = tx
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type='table' AND name='acp_review_ends'",
            [],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    if !schema.is_some_and(|sql| {
        sql.split_ascii_whitespace()
            .eq(LEGACY_SCHEMA.split_ascii_whitespace())
    }) {
        return Ok(());
    }

    // Replacing the table drops its indexes and write fences. Keep their
    // definitions and restore them in the same open transaction.
    let related_schema = tx
        .prepare(
            "SELECT sql FROM sqlite_schema WHERE tbl_name='acp_review_ends'
             AND type IN ('index','trigger') AND sql IS NOT NULL ORDER BY type,name",
        )?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tx.execute_batch(&format!(
        "CREATE TABLE acp_review_ends_migrating {REVIEW_ENDS_COLUMNS};
         INSERT INTO acp_review_ends_migrating(work_id,stop_reason)
             SELECT work_id,stop_reason FROM acp_review_ends;
         DROP TABLE acp_review_ends;
         ALTER TABLE acp_review_ends_migrating RENAME TO acp_review_ends;"
    ))?;
    for sql in related_schema {
        tx.execute(&sql, [])?;
    }
    Ok(())
}

// A terminal other than a proposal or a cancellation. Created on first use.
fn end_reason(tx: &Transaction<'_>, work_id: &str) -> Result<Option<String>, Error> {
    if !tx.table_exists(None, "acp_review_ends")? {
        return Ok(None);
    }
    Ok(tx
        .query_row(
            "SELECT stop_reason FROM acp_review_ends WHERE work_id=?1",
            [work_id],
            |r| r.get(0),
        )
        .optional()?)
}

// Older fixture ledgers have no cancellation table until the first intent.
fn cancel_time(tx: &Transaction<'_>, work_id: &str) -> Result<Option<i64>, Error> {
    if !tx.table_exists(None, "acp_review_cancellations")? {
        return Ok(None);
    }
    Ok(tx
        .query_row(
            "SELECT requested_at FROM acp_review_cancellations WHERE work_id=?1",
            [work_id],
            |r| r.get(0),
        )
        .optional()?)
}

struct Binding {
    prompt: [u8; 32],
    scope: [u8; 32],
    deadline: Option<String>,
}

impl AcpTurns {
    fn review_binding(
        &self,
        tx: &Transaction<'_>,
        s: &ReviewScope<'_>,
        now: i64,
    ) -> Result<Binding, Error> {
        let (Turn::Running(id) | Turn::Cancelling(id) | Turn::Restoring { id, .. }) = &self.turn
        else {
            return Err(Error::InvalidTransition);
        };
        if !crate::team_wire::identifier(s.work_id)
            || !crate::team_wire::identifier(s.generation)
            || now >= s.valid_until
            || !crate::team_schema(tx)?
            || !self.policy.capabilities.propose
        {
            return Err(Error::CaseDenied);
        }
        let case = decision::active_case(tx, s.case_id, now)?;
        decision::require_owner(&case, s.viewer)?;
        handoff::require_accepted_case(tx, s.appointment, s.case_id)?;
        if self.policy.target != self.scope.path.join(&case.target)
            || !crate::attention::case_attention_ready(tx, &case, now)?
        {
            return Err(Error::CaseDenied);
        }
        let epoch = tx.query_row(
            "SELECT a.issued_epoch FROM appointments a JOIN roles r ON r.id=a.role_id
             JOIN team_admissions t ON t.appointment_id=a.id AND t.epoch=r.epoch
             WHERE a.id=?1 AND a.principal=?2 AND a.role_id IN ('researcher','reviewer')
               AND r.owner=?2 AND r.purpose=?3 AND r.target_id=?4 AND r.device=?5 AND r.physical_id=?6
               AND a.state='active' AND a.issued_epoch=r.epoch
               AND a.issued_at<=?7 AND a.valid_from<=?7 AND ?7<a.valid_until",
            params![s.appointment,s.viewer.0,case.scope.purpose,case.target,s.machine,s.physical_id,now],
            |r| r.get(0)).optional()?.ok_or(Error::AppointmentInactive)?;
        let authority = crate::AppointmentAuthority {
            appointment_id: s.appointment.into(),
            epoch,
        };
        if authority.assignment_epoch()? != s.assignment_epoch {
            return Err(Error::AppointmentInactive);
        }
        let Decision::Ready(src) = decision::resolve_source(tx, &case, now)? else {
            return Err(Error::SourceChanged);
        };
        // Pin the actual grant and publication. A later grant for the same
        // subject, or a different live grant, cannot extend an old stream.
        let publication: i64 = tx
            .query_row(
                "SELECT e.id FROM project_current e JOIN project_reads b ON b.evidence_id=e.id
             JOIN wiki_grants g ON g.id=b.grant_id WHERE e.case_id=?1 AND g.id=?2 AND g.principal=?3
             AND g.revoked=0 AND g.valid_from<=?4 AND ?4<g.valid_until AND ?4<e.expires_at",
                params![s.case_id, s.grant_id, s.viewer.0, now],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::WikiDenied)?;
        let prompt = sha256(
            json!([s.generation, self.policy.session_id, id])
                .to_string()
                .as_bytes(),
        );
        let scope = sha256(
            json!([
                prompt,
                s.work_id,
                s.case_id,
                s.viewer.0,
                s.appointment,
                s.assignment_epoch,
                s.machine,
                s.physical_id,
                s.grant_id,
                s.valid_until,
                publication,
                src.version.revision,
                src.version.digest,
                self.scope.provider,
                self.policy.capabilities.version,
                self.scope.model,
                self.policy.target.to_str().ok_or(Error::CaseDenied)?
            ])
            .to_string()
            .as_bytes(),
        );
        let deadline = crate::project_memory::calendar_date(&src.body).then_some(src.body);
        Ok(Binding {
            prompt,
            scope,
            deadline,
        })
    }

    /// Pin a newly authorized prompt before dispatch. Only a date can leave
    /// this boundary. Reopening an existing work item is inspection-only.
    /// Read the trusted clock after acquiring the writer lock. An attached
    /// document is compared with the file again under the lock. The adapter
    /// still sends it after this returns, so this is not atomic with the send.
    pub fn register_review(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        clock: impl FnOnce() -> i64,
    ) -> Result<Option<String>, Error> {
        self.register_review_with_document(ledger, s, current, clock, Self::document)
    }

    fn register_review_with_document(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        clock: impl FnOnce() -> i64,
        document: impl FnOnce(&Self) -> Option<Value>,
    ) -> Result<Option<String>, Error> {
        if matches!(self.turn, Turn::Restoring { .. }) {
            return Err(Error::InvalidTransition);
        }
        if matches!(self.reads, ReadMode::Registered(_)) {
            self.disconnect();
            return Err(Error::RequestConflict);
        }
        self.reads = ReadMode::NeedsRegistration;
        if !self.check_scope(current) || !matches!(self.turn, Turn::Running(_)) {
            return Err(Error::InvalidTransition);
        }
        let tx = ledger.write_transaction()?;
        let now = clock();
        // The document checked at begin must still be the bound file after
        // the lock is held. A change or a read failure stops the dispatch.
        if let Some(sent) = self.attached
            && document(self).is_none_or(|document| {
                document["resource"]["text"]
                    .as_str()
                    .map(|text| sha256(text.as_bytes()))
                    != Some(sent)
            })
        {
            self.disconnect();
            return Err(Error::SourceChanged);
        }
        let b = self
            .review_binding(&tx, s, now)
            .inspect_err(|_| self.disconnect())?;
        tx.execute_batch("CREATE TABLE IF NOT EXISTS acp_reviews (
            work_id TEXT PRIMARY KEY NOT NULL, case_id TEXT NOT NULL REFERENCES decision_cases(id),
            prompt BLOB UNIQUE NOT NULL, binding BLOB NOT NULL, created_at INTEGER NOT NULL,
            first_event INTEGER CHECK(first_event>0), recorded_at INTEGER CHECK(recorded_at>=created_at),
            digest BLOB CHECK(length(digest)=32),
            CHECK((first_event IS NULL)=(recorded_at IS NULL)),
            CHECK(first_event IS NOT NULL OR digest IS NULL))")?;
        if tx.execute(
            "INSERT INTO acp_reviews(work_id,case_id,prompt,binding,created_at)
            VALUES(?1,?2,?3,?4,?5) ON CONFLICT DO NOTHING",
            params![s.work_id, s.case_id, b.prompt, b.scope, now],
        )? != 1
        {
            return Err(Error::RequestConflict);
        }
        tx.commit()?;
        self.reads = ReadMode::Registered(b.scope);
        Ok(b.deadline)
    }

    /// Persist the intent before returning a notification or releasing
    /// queued permission replies. A failed write retires this connection.
    pub fn cancel_review(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        clock: impl FnOnce() -> i64,
    ) -> Result<(Value, Vec<Value>), Error> {
        if !self.check_scope(current) || !matches!(self.turn, Turn::Running(_)) {
            return Err(Error::InvalidTransition);
        }
        let persist = || -> Result<(), Error> {
            let ReadMode::Registered(original) = self.reads else {
                return Err(Error::CaseDenied);
            };
            let tx = ledger.write_transaction()?;
            let now = clock();
            let binding = self.review_binding(&tx, s, now)?;
            if binding.scope != original {
                return Err(Error::RequestConflict);
            }
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS acp_review_cancellations (
                work_id TEXT PRIMARY KEY NOT NULL REFERENCES acp_reviews(work_id),
                requested_at INTEGER NOT NULL)",
            )?;
            if tx.execute(
                "INSERT INTO acp_review_cancellations(work_id,requested_at)
                 SELECT work_id,?5 FROM acp_reviews
                 WHERE work_id=?1 AND case_id=?2 AND prompt=?3 AND binding=?4
                   AND created_at<=?5 AND first_event IS NULL AND recorded_at IS NULL
                 ON CONFLICT DO NOTHING",
                params![s.work_id, s.case_id, binding.prompt, original, now],
            )? != 1
            {
                return Err(Error::RequestConflict);
            }
            tx.commit()?;
            Ok(())
        };
        persist().inspect_err(|_| self.disconnect())?;
        self.cancel_messages().ok_or(Error::InvalidTransition)
    }

    /// The trusted adapter supplies the clock. Sample it after acquiring the
    /// ledger lock so waiting for another writer cannot extend the window.
    pub fn decide_review(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        id: &Value,
        clock: impl FnOnce() -> i64,
    ) -> Option<Value> {
        if !self.check_scope(current) || !matches!(self.turn, Turn::Running(_)) {
            return None;
        }
        let request = self.pending.remove(id)?;
        let decide = || -> Result<Value, Error> {
            let ReadMode::Registered(original) = self.reads else {
                return Err(Error::CaseDenied);
            };
            let tx = ledger.write_transaction()?;
            let now = clock();
            let binding = self.review_binding(&tx, s, now)?;
            if binding.scope != original
                || cancel_time(&tx, s.work_id)?.is_some()
                || !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM acp_reviews
                 WHERE work_id=?1 AND case_id=?2 AND prompt=?3 AND binding=?4
                   AND created_at<=?5 AND first_event IS NULL AND recorded_at IS NULL)",
                    params![s.work_id, s.case_id, binding.prompt, original, now],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Err(Error::CaseDenied);
            }
            let response = self.policy.response(&request, true);
            tx.commit()?;
            Ok(response)
        };
        let reply = decide().unwrap_or_else(|_| {
            self.disconnect();
            cancelled(id)
        });
        self.policy.note_grant(&reply);
        Some(reply)
    }

    /// Validate before consuming the first result slot. Never turn a review
    /// receipt into an execution receipt. NULL digest with a terminal event
    /// means cancellation unless an end reason is stored with it. A stop
    /// reason such as max_tokens, or an error response, is recorded as a
    /// fact, adopts no text and closes the transport. Only cancelled proves the cancellation, and
    /// end_turn after the cancel intent is refused here. Use the same
    /// post-lock timestamp for authorization and the receipt.
    pub fn record_review(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        event: ReviewEvent<'_>,
        clock: impl FnOnce() -> i64,
    ) -> Result<ReviewOutcome, Error> {
        self.terminal(ledger, s, current, event, clock, false)
    }

    /// The owner confirms that the original prompt answered end_turn after
    /// the cancel intent, a terminal record_review refuses. It is recorded as
    /// that fact, not as a proposal or a cancellation: no digest, no text, no
    /// capability, and the transport closes. The same checks apply to the
    /// prompt ID, generation, session, time and first result slot.
    pub fn confirm_end_after_cancel(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        event: ReviewEvent<'_>,
        clock: impl FnOnce() -> i64,
    ) -> Result<ReviewOutcome, Error> {
        self.terminal(ledger, s, current, event, clock, true)
    }

    fn terminal(
        &mut self,
        ledger: &mut Ledger,
        s: &ReviewScope<'_>,
        current: &ConnectionScope,
        event: ReviewEvent<'_>,
        clock: impl FnOnce() -> i64,
        late: bool,
    ) -> Result<ReviewOutcome, Error> {
        // A restored terminal is never a new permission-bearing prompt.
        if matches!(self.reads, ReadMode::Standalone) {
            self.reads = ReadMode::NeedsRegistration;
        }
        let tx = ledger.write_transaction()?;
        let now = clock();
        if now >= s.valid_until {
            self.disconnect();
            return Err(Error::CaseDenied);
        }
        let frame = event.terminal;
        if !self.check_scope(current)
            || event.generation != s.generation
            || Some(event.session) != self.policy.session_id.as_deref()
            || event.sequence <= 0
            || frame["jsonrpc"] != "2.0"
            || frame.get("method").is_some()
        {
            return Err(Error::InvalidTransition);
        }
        let (Turn::Running(id) | Turn::Cancelling(id) | Turn::Restoring { id, .. }) = &self.turn
        else {
            return Err(Error::InvalidTransition);
        };
        if id != &frame["id"] {
            return Err(Error::InvalidTransition);
        }
        let cancelling = matches!(self.turn, Turn::Cancelling(_));
        // A well-formed error response ends the prompt and is recorded like a
        // stop reason. A malformed one cannot take the first result.
        let Some(failed) = rpc_error(frame) else {
            return Err(Error::InvalidTransition);
        };
        let stop = frame["result"]["stopReason"].as_str().filter(|_| !failed);
        let stopped = stop.and_then(StopReason::parse);
        // Permission replies precede a completion or a cancellation. A stop
        // reason may arrive with requests still open and still ends the turn.
        if stopped.is_none() && !failed && !self.pending.is_empty() {
            return Err(Error::InvalidTransition);
        }
        match stop {
            _ if failed && !late => {}
            Some("end_turn") if late => {}
            Some("end_turn") if !cancelling && !event.proposal.trim().is_empty() => {}
            Some("cancelled") if !late && event.proposal.is_empty() => {}
            _ if !late && stopped.is_some() => {}
            _ => return Err(Error::InvalidTransition),
        }
        let b = self
            .review_binding(&tx, s, now)
            .inspect_err(|_| self.disconnect())?;
        if matches!(self.reads, ReadMode::Registered(original) if b.scope != original) {
            self.disconnect();
            return Err(Error::RequestConflict);
        }
        // Reconstruct the terminal expected by the original work, even
        // when the in-memory Cancelling state was lost on restart.
        let requested = cancel_time(&tx, s.work_id)?;
        if requested.is_some_and(|at| at > now) {
            return Err(Error::RequestConflict);
        }
        let (digest, end) = match (stop, requested, stopped) {
            _ if failed => (None, Some("error")),
            (Some("end_turn"), Some(_), None) if late => (None, Some("end_turn")),
            (_, _, Some(reason)) => (None, Some(reason.wire())),
            (Some("cancelled"), Some(_), None) => (None, None),
            (Some("end_turn"), None, None) if !late => {
                (Some(sha256(event.proposal.as_bytes())), None)
            }
            _ => return Err(Error::RequestConflict),
        };
        // A fresh handle may compare a receipt but cannot claim the first
        // result, even if a provider returns the same session identifier.
        let recorded = matches!(self.reads, ReadMode::Registered(_))
            && tx.execute(
                "UPDATE acp_reviews SET first_event=?1,recorded_at=?2,digest=?3
                 WHERE work_id=?4 AND binding=?5 AND created_at<=?2 AND first_event IS NULL",
                params![event.sequence, now, digest, s.work_id, b.scope],
            )? == 1;
        if recorded && let Some(reason) = end {
            tx.execute_batch(&format!(
                "CREATE TABLE IF NOT EXISTS acp_review_ends {REVIEW_ENDS_COLUMNS}"
            ))?;
            tx.execute(
                "INSERT INTO acp_review_ends(work_id,stop_reason) VALUES(?1,?2)",
                params![s.work_id, reason],
            )?;
        }
        let outcome = if recorded {
            match (digest, end, stopped) {
                (Some(_), _, _) => ReviewOutcome::Recorded,
                (None, None, _) => ReviewOutcome::Cancelled,
                (None, Some(_), Some(reason)) => ReviewOutcome::Stopped(reason),
                (None, Some(_), None) if failed => ReviewOutcome::Failed,
                (None, Some(_), None) => ReviewOutcome::EndedAfterCancel,
            }
        } else if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM acp_reviews WHERE work_id=?1 AND binding=?2
            AND recorded_at<=?3 AND first_event<=?4 AND digest IS ?5)",
            params![s.work_id, b.scope, now, event.sequence, digest],
            |r| r.get::<_, bool>(0),
        )? && end_reason(&tx, s.work_id)?.as_deref() == end
        {
            ReviewOutcome::Replay
        } else {
            return Err(Error::RequestConflict);
        };
        tx.commit()?;
        // Receipt inspection cannot confer capabilities on another connection.
        // A turn that ended without a proposal or a confirmed cancellation
        // leaves no follow-up turn on this transport.
        if matches!(self.turn, Turn::Restoring { .. })
            || !matches!(self.reads, ReadMode::Registered(_))
            || end.is_some()
        {
            self.disconnect();
            return Ok(outcome);
        }
        if digest.is_none() {
            self.policy.capabilities.cancel = true;
        }
        self.reads = ReadMode::NeedsRegistration;
        self.turn = Turn::Idle;
        Ok(outcome)
    }
}

impl Ledger {
    /// Consume the original live turn after reopening only the ledger.
    /// If the transport was lost or validation fails, inspect via resume_acp.
    /// Never renegotiate a session or send another prompt to recover work.
    /// Permission requests still open on the live turn are refused: send each
    /// returned reply once to its original ID so the prompt can still end.
    pub fn restore_acp_review(
        &self,
        mut turns: AcpTurns,
        current: &ConnectionScope,
        s: &ReviewScope<'_>,
        prompt_id: &Value,
        now: i64,
    ) -> Result<(AcpTurns, Vec<Value>), Error> {
        let ReadMode::Registered(original) = turns.reads else {
            return Err(Error::InvalidTransition);
        };
        if !turns.check_scope(current) {
            return Err(Error::InvalidTransition);
        }
        let cancelling = match &turns.turn {
            Turn::Running(id) if id == prompt_id => false,
            Turn::Cancelling(id) if id == prompt_id => true,
            _ => return Err(Error::InvalidTransition),
        };
        let tx = self.connection.unchecked_transaction()?;
        let b = turns.review_binding(&tx, s, now)?;
        let requested = cancel_time(&tx, s.work_id)?;
        if b.scope != original
            || cancelling != requested.is_some()
            || requested.is_some_and(|at| at > now)
            || !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM acp_reviews
                 WHERE work_id=?1 AND case_id=?2 AND prompt=?3 AND binding=?4
                   AND created_at<=?5 AND first_event IS NULL AND recorded_at IS NULL)",
                params![s.work_id, s.case_id, b.prompt, original, now],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(Error::RequestConflict);
        }
        let mut open: Vec<Value> = turns.pending.drain().map(|(id, _)| id).collect();
        open.sort_by_key(Value::to_string);
        let replies = open.iter().map(cancelled).collect();
        let caps = turns.policy.capabilities();
        turns.turn = Turn::Restoring {
            id: prompt_id.clone(),
            limits: CapabilitySet {
                provider: caps.provider.clone(),
                version: caps.version.clone(),
                read: false,
                tool_read: false,
                propose: false,
                cancel: false,
            },
        };
        Ok((turns, replies))
    }

    /// Read the local cursor and live obligations together. A missing response
    /// never authorizes retry. Inspect execution_status for the original ID.
    /// The case must still be active. An expired read grant ends new reads
    /// and decisions but not this owner inspection. After the case expires,
    /// only execution_status remains, for the stored owner.
    pub fn resume_acp(
        &self,
        owner: &FixtureCaller,
        case_id: &str,
        work_id: &str,
        now: i64,
    ) -> Result<ReviewStatus, Error> {
        let tx = self.connection.unchecked_transaction()?;
        decision::require_owner(&decision::active_case(&tx, case_id, now)?, owner)?;
        if !tx.table_exists(None, "acp_reviews")? {
            return Err(Error::CaseDenied);
        }
        let (first_event, recorded_at, proposal_digest) = tx
            .query_row(
                "SELECT first_event,recorded_at,digest FROM acp_reviews
             WHERE work_id=?1 AND case_id=?2 AND COALESCE(recorded_at,created_at)<=?3",
                params![work_id, case_id, now],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(Error::CaseDenied)?;
        let cancel_requested_at = cancel_time(&tx, work_id)?;
        if cancel_requested_at.is_some_and(|at| at > now) {
            return Err(Error::CaseDenied);
        }
        let terminal = match (first_event, proposal_digest, end_reason(&tx, work_id)?) {
            (None, _, _) => None,
            (Some(_), Some(_), _) => Some(ReviewTerminal::Proposal),
            (Some(_), None, None) => Some(ReviewTerminal::Cancelled),
            (Some(_), None, Some(reason)) if reason == "end_turn" => {
                Some(ReviewTerminal::EndedAfterCancel)
            }
            (Some(_), None, Some(reason)) if reason == "error" => Some(ReviewTerminal::Failed),
            (Some(_), None, Some(reason)) => Some(ReviewTerminal::Stopped(
                StopReason::parse(&reason).ok_or(Error::CaseDenied)?,
            )),
        };
        // Owner inspection lists every open execution and never picks one.
        // A handoff packet still accepts only one, see handoff::outstanding.
        let executions: Vec<OpenExecution> = handoff::open_executions(&tx, case_id)?
            .into_iter()
            .map(|(execution_id, open_items)| OpenExecution {
                execution_id,
                open_items,
            })
            .collect();
        let mut open_items = vec!["review_required"];
        for item in ["await_independent_readback", "await_cost_settlement"] {
            if executions.iter().any(|e| e.open_items.contains(&item)) {
                open_items.push(item);
            }
        }
        let execution_id = match executions.as_slice() {
            [only] => Some(only.execution_id.clone()),
            _ => None,
        };
        Ok(ReviewStatus {
            cancel_requested_at,
            first_event,
            recorded_at,
            proposal_digest,
            terminal,
            execution_id,
            open_items,
            executions,
        })
    }
}

#[cfg(test)]
#[path = "acp_attachment_recheck_test.rs"]
mod attachment_recheck_test;
