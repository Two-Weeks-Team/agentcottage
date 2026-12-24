//! Narrow ACP v1 client policy for an isolated, adapter-pinned read-only session.
//! The launcher must enforce process isolation and disable unmediated tools.
//! A protocol response is neither a sandbox nor a team appointment.

use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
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
    attach: bool,
    target: PathBuf,
    // A direct Read was granted to this single-prompt session.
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
            if let Some(options) = opened.get("configOptions")
                && reported_option(options, "mode")
                    .ok()?
                    .is_some_and(|m| m != mode)
            {
                return None;
            }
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
            attach: open && attach,
            target,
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

    /// Return a response only for an identifiable permission request. Unknown
    /// or ambiguous choices can never yield a persistent or one-shot grant.
    pub fn permission(&mut self, request: &Value) -> Option<Value> {
        let id = permission_id(request)?;
        let fresh = self.requests.insert(id.clone());
        let params = &request["params"];
        let call_id = params["toolCall"]["toolCallId"]
            .as_str()
            .unwrap_or_default();
        let new_call = self.calls.insert(call_id.to_owned());
        let allow = fresh
            && new_call
            && !call_id.trim().is_empty()
            && request.get("error").is_none()
            && request.get("result").is_none()
            && !self.granted
            && self.matches_read(params);
        let outcome = match choice(&params["options"], allow, self.adapter) {
            Some(option) => {
                // Only one direct Read of the document is ever approved.
                self.granted |= allow && option == "allow-once";
                json!({"outcome":"selected", "optionId":option})
            }
            None => json!({"outcome":"cancelled"}),
        };
        Some(json!({"jsonrpc":"2.0", "id":id, "result":{"outcome":outcome}}))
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
