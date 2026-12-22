//! Turns Claude Code, Codex and Gemini CLI log records into sessions, activities, token counts and quota windows.

use std::sync::OnceLock;

use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::js::{
    coalesce, finite, get, js_string, js_trim, js_trim_end, key, local_day, or, parse_json,
    timestamp, truthy, utf16_len, utf16_prefix,
};
use crate::Provider;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub id: String,
    pub session_id: String,
    pub provider: &'static str,
    pub kind: &'static str,
    pub at: i64,
    pub message: String,
    pub reason: &'static str,
    pub name: String,
    pub project: String,
    /// The tool call that asked the question (`undefined` is `Null`).
    #[serde(skip)]
    pub call_id: Value,
    #[serde(skip)]
    pub is_async: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quota {
    pub key: String,
    pub percent: f64,
    pub reported_at: i64,
    pub minutes: Value,
    pub resets_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage {
    pub at: i64,
    pub total: f64,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub provider: Provider,
    pub id: String,
    pub sidechain: bool,
    pub project: String,
    pub name: String,
    /// The model of the latest answer or turn, and when it was seen.
    pub model: String,
    pub model_at: i64,
    pub active: Option<Activity>,
    pub question: Option<Activity>,
    pub last_text: String,
    pub history: Vec<Activity>,
    pub progress_at: i64,
    pub turn: String,
    pub windows: IndexMap<String, Quota>,
    pub token_days: IndexMap<i64, f64>,
    /// The part of `token_days` spent while the turn ran on Amazon Ergo (Codex only).
    pub ergo_days: IndexMap<i64, f64>,
    /// The Ergo model of the latest Ergo turn, and whether the current turn runs on Ergo.
    pub ergo_model: String,
    pub on_ergo: bool,
    pub usage: IndexMap<String, Usage>,
    /// `None` after a truncated read: the next total becomes a baseline.
    pub previous_tokens: Option<f64>,
    pub initial_time: i64,
    pub modified: i64,
    pub truncated: bool,
}

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("valid regex"))
}

/// Strips terminal escapes, control and bidi characters and light Markdown, then limits the length.
pub fn clean(value: &Value, limit: usize) -> String {
    match value {
        Value::String(text) => clean_str(text, limit),
        _ => String::new(),
    }
}

pub fn clean_str(value: &str, limit: usize) -> String {
    static ANSI: OnceLock<Regex> = OnceLock::new();
    static CONTROL: OnceLock<Regex> = OnceLock::new();
    static LINK: OnceLock<Regex> = OnceLock::new();
    static HEADING: OnceLock<Regex> = OnceLock::new();
    static EMPHASIS: OnceLock<Regex> = OnceLock::new();
    let text = utf16_prefix(value, limit * 4);
    let text = regex(&ANSI, r"\x1b\[[0-?]*[ -/]*[@-~]").replace_all(text, "");
    let text = regex(
        &CONTROL,
        r"[\x00-\x08\x0b-\x1f\x7f\x{202a}-\x{202e}\x{2066}-\x{2069}]",
    )
    .replace_all(&text, "");
    let text = text.replace('\r', "");
    let text = regex(&LINK, r"!?\[([^\]\n]*)\]\([^\n)]*\)").replace_all(&text, "${1}");
    let text = regex(&HEADING, r"(?m)^\s{0,3}#{1,6}\s+").replace_all(&text, "");
    let text = regex(&EMPHASIS, r"\*\*|```").replace_all(&text, "");
    let text = js_trim(&text);
    if utf16_len(text) > limit {
        format!(
            "{}…",
            js_trim_end(utf16_prefix(text, limit.saturating_sub(1)))
        )
    } else {
        text.to_string()
    }
}

pub fn message_text(content: &Value) -> String {
    match content {
        Value::String(_) => clean(content, 700),
        Value::Array(blocks) => {
            let text = blocks
                .iter()
                .filter(|block| {
                    matches!(
                        get(block, "type").as_str(),
                        Some("text" | "input_text" | "output_text")
                    )
                })
                .map(|block| match get(block, "text") {
                    Value::Null => String::new(),
                    text => js_string(text),
                })
                .collect::<Vec<_>>()
                .join("\n");
            clean_str(&text, 700)
        }
        _ => String::new(),
    }
}

/// Gemini content is a string or a list of parts (`{text}`), with `thought` parts left out.
fn gemini_text(content: &Value) -> String {
    match content {
        Value::Array(parts) => {
            let text = parts
                .iter()
                .filter(|part| !truthy(get(part, "thought")))
                .filter_map(|part| match part {
                    Value::String(text) => Some(text.clone()),
                    _ => get(part, "text").as_str().map(str::to_string),
                })
                .collect::<Vec<_>>()
                .join("\n");
            clean_str(&text, 700)
        }
        _ => clean(content, 700),
    }
}

/// `path.win32.basename(cwd)`, cleaned.
pub fn project_name(cwd: &Value) -> String {
    let Value::String(cwd) = cwd else {
        return String::new();
    };
    let mut path = cwd.as_str();
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        path = &path[2..];
    }
    let path = path.trim_end_matches(['/', '\\']);
    let base = path.rsplit(['/', '\\']).next().unwrap_or("");
    clean_str(base, 70)
}

impl Session {
    pub fn new(provider: Provider, file: &std::path::Path, sidechain: bool) -> Session {
        static ROLLOUT: OnceLock<Regex> = OnceLock::new();
        let base = file
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let base = match base
            .strip_suffix(".jsonl")
            .or_else(|| base.strip_suffix(".json"))
        {
            Some(stem) if !stem.is_empty() => stem.to_string(),
            _ => base,
        };
        let id = regex(
            &ROLLOUT,
            r"^rollout-[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}-[0-9]{2}-[0-9]{2}-",
        )
        .replace(&base, "")
        .into_owned();
        Session {
            provider,
            id,
            sidechain,
            project: String::new(),
            name: String::new(),
            model: String::new(),
            model_at: 0,
            active: None,
            question: None,
            last_text: String::new(),
            history: Vec::new(),
            progress_at: 0,
            turn: String::new(),
            windows: IndexMap::new(),
            token_days: IndexMap::new(),
            ergo_days: IndexMap::new(),
            ergo_model: String::new(),
            on_ergo: false,
            usage: IndexMap::new(),
            previous_tokens: Some(0.0),
            initial_time: 0,
            modified: 0,
            truncated: false,
        }
    }

    pub fn activity(
        &self,
        kind: &'static str,
        at: i64,
        message: String,
        key: &str,
        reason: &'static str,
    ) -> Activity {
        activity(self.provider, &self.id, kind, at, message, key, reason)
    }

    fn working(&mut self, at: i64, message: String, fresh: bool) {
        if fresh || self.active.is_none() {
            self.active = Some(self.activity("working", at, message, "", ""));
            self.question = None;
            self.last_text.clear();
        } else if !message.is_empty() {
            if let Some(active) = self.active.as_mut() {
                active.message = message;
            }
        }
        self.progress_at = self.progress_at.max(at);
    }

    fn finish(&mut self, kind: &'static str, at: i64, message: String, key: &str) {
        self.active = None;
        self.question = None;
        self.last_text.clear();
        self.progress_at = self.progress_at.max(at);
        let entry = self.activity(kind, at, message, key, "");
        if self
            .history
            .last()
            .is_some_and(|previous| previous.id == entry.id)
        {
            self.history.pop();
        }
        self.history.push(entry);
        if self.history.len() > 16 {
            self.history.remove(0);
        }
    }

    fn bump(&mut self, at: i64) {
        self.progress_at = self.progress_at.max(at);
    }

    /// Applies one log record. `fallback` is used when the record has no timestamp.
    pub fn take_record(&mut self, record: &Value, fallback: i64) {
        if !record.is_object() {
            return;
        }
        let original = timestamp(get(record, "timestamp"));
        if original > 0 && self.initial_time == 0 {
            self.initial_time = original;
        }
        let at = if original != 0 { original } else { fallback };
        match self.provider {
            Provider::Claude => self.take_claude(record, at),
            Provider::Codex => self.take_codex(record, at),
            Provider::Gemini => self.take_gemini(record, at),
        }
    }

    /// A whole Gemini CLI session file: `{sessionId, startTime, messages: [...]}`.
    pub fn take_gemini_file(&mut self, file: &Value, fallback: i64) {
        let id = key(get(file, "sessionId"));
        if !id.is_empty() {
            self.id = id;
        }
        let start = timestamp(get(file, "startTime"));
        if start > 0 {
            self.initial_time = start;
        }
        if let Value::Array(messages) = get(file, "messages") {
            for message in messages {
                self.take_record(message, fallback);
            }
        }
    }

    /// One Gemini CLI message: `{id, timestamp, type: user|gemini|error|info, content, tokens, toolCalls}`.
    fn take_gemini(&mut self, record: &Value, at: i64) {
        let id = key(get(record, "id"));
        match get(record, "type").as_str().unwrap_or("") {
            "user" => self.working(at, String::new(), true),
            "gemini" => {
                self.set_model(get(record, "model"), at);
                if let Some(total) =
                    finite(get(get(record, "tokens"), "total")).filter(|total| *total > 0.0)
                {
                    *self.token_days.entry(local_day(at)).or_insert(0.0) += total;
                }
                let text = gemini_text(get(record, "content"));
                if !text.is_empty() {
                    self.last_text = text.clone();
                }
                if has_length(get(record, "toolCalls")) || text.is_empty() {
                    self.working(at, text, false);
                } else {
                    self.finish("done", at, text, &id);
                }
            }
            "error" => {
                let text = gemini_text(get(record, "content"));
                self.finish("error", at, text, &id);
            }
            _ => self.bump(at),
        }
    }

    fn take_codex_usage(&mut self, payload: &Value, at: i64) {
        let total = finite(get(
            get(get(payload, "info"), "total_token_usage"),
            "total_tokens",
        ));
        if let Some(total) = total.filter(|total| *total >= 0.0) {
            let delta = match self.previous_tokens {
                Some(previous) if total >= previous => total - previous,
                _ => 0.0,
            };
            self.previous_tokens = Some(total);
            if delta > 0.0 {
                *self.token_days.entry(local_day(at)).or_insert(0.0) += delta;
                if self.on_ergo {
                    *self.ergo_days.entry(local_day(at)).or_insert(0.0) += delta;
                }
            }
        }
        let limits = get(payload, "rate_limits");
        let id = get(limits, "limit_id");
        if !truthy(limits) || (truthy(id) && id.as_str() != Some("codex")) {
            return;
        }
        for (name, value) in [
            ("short", get(limits, "primary")),
            ("weekly", get(limits, "secondary")),
        ] {
            if let Some(quota) = quota_window(name, value, at) {
                if self
                    .windows
                    .get(name)
                    .map_or(0, |existing| existing.reported_at)
                    <= at
                {
                    self.windows.insert(name.to_string(), quota);
                }
            }
        }
    }

    fn take_codex(&mut self, record: &Value, at: i64) {
        let p = get(record, "payload");
        if !p.is_object() && !p.is_array() {
            return;
        }
        let record_type = get(record, "type").as_str().unwrap_or("");
        let kind = get(p, "type").as_str().unwrap_or("");
        if record_type == "session_meta" {
            let id = key(get(p, "id"));
            if !id.is_empty() {
                self.id = id;
            }
            self.set_project(get(p, "cwd"));
            self.sidechain = self.sidechain
                || get(p, "thread_source").as_str() == Some("subagent")
                || truthy(get(get(p, "source"), "subagent"));
        }
        if record_type == "turn_context" {
            self.set_project(get(p, "cwd"));
            // Subagent turns count too: their tokens are billed like any other.
            let model = clean(get(p, "model"), 60);
            if !model.is_empty() {
                self.on_ergo = is_ergo(&model);
                if self.on_ergo {
                    self.ergo_model = model;
                }
            }
        }
        if record_type == "event_msg" && kind == "token_count" {
            self.take_codex_usage(p, at);
        }
        if self.sidechain {
            return;
        }
        // The Codex card names the OpenAI model; Ergo turns show on the Ergo card.
        if record_type == "turn_context" && !self.on_ergo {
            self.set_model(get(p, "model"), at);
        }

        if record_type == "event_msg" {
            match kind {
                "task_started" | "turn_started" => {
                    self.turn = key(get(p, "turn_id"));
                    self.working(at, String::new(), true);
                }
                "task_complete" | "turn_completed" => {
                    let error = get(p, "error");
                    let mut message =
                        clean(or(get(p, "last_agent_message"), get(error, "message")), 700);
                    if message.is_empty() {
                        message = self.last_text.clone();
                    }
                    let turn = key(get(p, "turn_id"));
                    self.finish(
                        if truthy(error) { "error" } else { "done" },
                        at,
                        message,
                        &turn,
                    );
                }
                "turn_aborted" => {
                    let turn = key(get(p, "turn_id"));
                    self.finish("stopped", at, String::new(), &turn);
                }
                "agent_message" => {
                    let text = clean(get(p, "message"), 700);
                    if !text.is_empty() {
                        self.last_text = text.clone();
                        if self.active.is_some() && get(p, "phase").as_str() == Some("commentary") {
                            self.working(at, text, false);
                        }
                    }
                }
                "item_completed" => {
                    let item = get(p, "item");
                    if truthy(item) {
                        let item_type = get(item, "type").as_str().unwrap_or("");
                        if item_type == "AgentMessage" {
                            let text = message_text(get(item, "content"));
                            if !text.is_empty() {
                                self.last_text = text.clone();
                            }
                            if self.active.is_some()
                                && get(item, "phase").as_str() == Some("commentary")
                                && !text.is_empty()
                            {
                                self.working(at, text, false);
                            }
                            if has_length(get(item, "questions")) {
                                let item_id = key(get(item, "id"));
                                self.question = Some(self.activity(
                                    "waiting",
                                    at,
                                    questions(get(item, "questions")),
                                    &item_id,
                                    "input",
                                ));
                            }
                        } else if item_type == "UserMessage"
                            && self
                                .question
                                .as_ref()
                                .is_some_and(|question| at > question.at)
                        {
                            self.question = None;
                        } else if matches!(
                            item_type,
                            "CommandExecution" | "FileChange" | "McpToolCall" | "DynamicToolCall"
                        ) {
                            self.bump(at);
                        }
                    }
                }
                _ => {}
            }
        }

        if record_type != "response_item" {
            return;
        }
        if kind == "message" && get(p, "role").as_str() == Some("assistant") {
            let text = message_text(get(p, "content"));
            if !text.is_empty() {
                self.last_text = text.clone();
            }
            if self.active.is_some()
                && get(p, "phase").as_str() == Some("commentary")
                && !text.is_empty()
            {
                self.working(at, text, false);
            }
        }
        let name = get(p, "name").as_str().unwrap_or("");
        if kind == "function_call"
            && matches!(name, "request_user_input" | "request_user_input_async")
        {
            let args = match get(p, "arguments") {
                Value::String(text) => parse_json(text).unwrap_or(Value::Null),
                _ => Value::Null,
            };
            let call = get(p, "call_id").clone();
            let mut question = self.activity(
                "waiting",
                at,
                questions(get(&args, "questions")),
                &key(&call),
                "input",
            );
            question.call_id = call;
            question.is_async = name.ends_with("_async");
            self.question = Some(question);
        }
        if kind == "function_call_output" {
            let call = get(p, "call_id");
            if truthy(call)
                && self
                    .question
                    .as_ref()
                    .is_some_and(|question| &question.call_id == call && !question.is_async)
            {
                self.question = None;
            }
            self.bump(at);
        }
    }

    fn set_project(&mut self, cwd: &Value) {
        let project = project_name(cwd);
        if !project.is_empty() {
            self.project = project;
        }
    }

    fn set_model(&mut self, model: &Value, at: i64) {
        let model = clean(model, 60);
        // Claude Code writes `<synthetic>` on messages that no model produced.
        if !model.is_empty() && !model.starts_with('<') && at >= self.model_at {
            self.model = model;
            self.model_at = at;
        }
    }

    fn take_claude_usage(&mut self, message: &Value, usage_key: &str, at: i64) {
        let usage = get(message, "usage");
        if !truthy(usage) || usage_key.is_empty() {
            return;
        }
        let total: f64 = [
            "input_tokens",
            "output_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ]
        .iter()
        .map(|field| finite(get(usage, field)).map_or(0.0, |value| value.max(0.0)))
        .sum();
        if total == 0.0 || total.is_nan() {
            return;
        }
        let previous = self.usage.get(usage_key).copied();
        self.usage.insert(
            usage_key.to_string(),
            Usage {
                at: previous.map_or(at, |previous| previous.at).min(at),
                total: previous.map_or(0.0, |previous| previous.total).max(total),
            },
        );
    }

    fn take_claude(&mut self, record: &Value, at: i64) {
        static INTERRUPTED: OnceLock<Regex> = OnceLock::new();
        static INTERNAL: OnceLock<Regex> = OnceLock::new();
        let id = key(get(record, "sessionId"));
        if !id.is_empty() {
            self.id = id;
        }
        self.set_project(get(record, "cwd"));
        let record_type = get(record, "type").as_str().unwrap_or("");
        if matches!(record_type, "custom-title" | "ai-title") {
            let name = clean(or(get(record, "customTitle"), get(record, "aiTitle")), 100);
            if !name.is_empty() {
                self.name = name;
            }
        }
        let message = get(record, "message");
        let uuid = key(get(record, "uuid"));
        if record_type == "assistant" && truthy(message) {
            let usage_key = key(or(get(message, "id"), get(record, "uuid")));
            self.take_claude_usage(message, &usage_key, at);
        }
        if self.sidechain || truthy(get(record, "isSidechain")) {
            return;
        }
        if record_type == "assistant" {
            self.set_model(get(message, "model"), at);
        }

        // The summary Claude Code writes after compacting has the shape of a prompt, but nobody asked for anything.
        if record_type == "user"
            && get(message, "role").as_str() == Some("user")
            && !truthy(get(record, "isMeta"))
            && !truthy(get(record, "isCompactSummary"))
        {
            let content = get(message, "content");
            let blocks: &[Value] = content.as_array().map_or(&[], Vec::as_slice);
            // `blocks.find(part => part.type === ...)` throws on a null part, which drops the record.
            let Some(result) = find_type(blocks, "tool_result") else {
                return;
            };
            if let Some(result) = result {
                let call = self
                    .question
                    .as_ref()
                    .map_or(&Value::Null, |question| &question.call_id);
                if get(result, "tool_use_id") == call {
                    self.question = None;
                }
                self.bump(at);
                return;
            }
            let text = message_text(content);
            if regex(
                &INTERRUPTED,
                r"(?i)^\[(Request interrupted|Interrupted by user)",
            )
            .is_match(&text)
            {
                if self.active.is_some() || self.question.is_some() {
                    self.finish("stopped", at, String::new(), &uuid);
                }
            } else if (!text.is_empty()
                || blocks
                    .iter()
                    .any(|block| get(block, "type").as_str() == Some("image")))
                && !regex(
                    &INTERNAL,
                    r"^<(local-command|command-(name|message)|bash-(input|stdout|stderr)|task-notification|system-reminder)",
                )
                .is_match(&text)
            {
                self.working(at, String::new(), true);
            }
            return;
        }

        if record_type == "assistant" && truthy(message) {
            let content = get(message, "content");
            let text = message_text(content);
            let tool = match content.as_array() {
                Some(blocks) => match find_type(blocks, "tool_use") {
                    Some(tool) => tool,
                    None => return,
                },
                None => None,
            };
            if truthy(get(record, "isApiErrorMessage")) || truthy(get(record, "apiError")) {
                self.finish("error", at, text, &uuid);
                return;
            }
            if !text.is_empty() {
                self.last_text = text.clone();
            }
            let tool_name = tool.map_or("", |tool| get(tool, "name").as_str().unwrap_or(""));
            if let Some(tool) =
                tool.filter(|_| matches!(tool_name, "AskUserQuestion" | "ExitPlanMode"))
            {
                let call = get(tool, "id").clone();
                let reason = if tool_name == "ExitPlanMode" {
                    "approval"
                } else {
                    "input"
                };
                let mut question = self.activity(
                    "waiting",
                    at,
                    questions(get(get(tool, "input"), "questions")),
                    &key(&call),
                    reason,
                );
                question.call_id = call;
                self.question = Some(question);
            } else if tool.is_some() && self.question.is_none() {
                self.working(at, String::new(), false);
            } else if !text.is_empty()
                && get(message, "stop_reason").as_str() == Some("end_turn")
                && tool.is_none()
            {
                self.finish("done", at, text, &uuid);
            } else if !text.is_empty() && self.active.is_some() {
                self.working(at, text, false);
            }
        }

        if record_type == "system"
            && get(record, "subtype").as_str() == Some("turn_duration")
            && self.active.is_some()
            && !self.last_text.is_empty()
        {
            let text = self.last_text.clone();
            self.finish("done", at, text, &uuid);
        }
    }
}

/// `blocks.find(part => part.type === kind)`: `None` when a null part would throw.
fn find_type<'a>(blocks: &'a [Value], kind: &str) -> Option<Option<&'a Value>> {
    for block in blocks {
        if block.is_null() {
            return None;
        }
        if get(block, "type").as_str() == Some(kind) {
            return Some(Some(block));
        }
    }
    Some(None)
}

/// Whether a model name is Amazon Ergo, as Bedrock (`global.amazon.ergo-1.0`), Hugging Face
/// (`amazon/Ergo-1.0`) or a local server (`ergo-1.0`) name it.
pub fn is_ergo(model: &str) -> bool {
    static ERGO: OnceLock<Regex> = OnceLock::new();
    regex(&ERGO, r"(?i)(^|[./:_-])ergo([-._:]|$)").is_match(model)
}

fn has_length(value: &Value) -> bool {
    match value {
        Value::Array(items) => !items.is_empty(),
        Value::String(text) => !text.is_empty(),
        Value::Object(_) => truthy(get(value, "length")),
        _ => false,
    }
}

pub fn activity(
    provider: Provider,
    session: &str,
    kind: &'static str,
    at: i64,
    message: String,
    key: &str,
    reason: &'static str,
) -> Activity {
    let suffix = if key.is_empty() {
        at.to_string()
    } else {
        key.to_string()
    };
    Activity {
        id: format!("{}:{session}:{kind}:{suffix}", provider.id()),
        session_id: session.to_string(),
        provider: provider.id(),
        kind,
        at,
        message,
        reason,
        name: String::new(),
        project: String::new(),
        call_id: Value::Null,
        is_async: false,
    }
}

pub fn quota_window(name: &str, value: &Value, reported_at: i64) -> Option<Quota> {
    if !truthy(value) {
        return None;
    }
    let percent = coalesce(
        coalesce(get(value, "usedPercent"), get(value, "used_percent")),
        get(value, "used_percentage"),
    );
    let percent = finite(percent).filter(|percent| *percent >= 0.0)?;
    let fallback = match name {
        "short" => Value::from(300),
        "weekly" => Value::from(10080),
        _ => Value::Null,
    };
    let minutes = coalesce(
        coalesce(
            get(value, "windowDurationMins"),
            get(value, "window_minutes"),
        ),
        &fallback,
    )
    .clone();
    Some(Quota {
        key: name.to_string(),
        percent: percent.min(100.0),
        reported_at,
        minutes,
        resets_at: timestamp(coalesce(get(value, "resetsAt"), get(value, "resets_at"))),
    })
}

fn questions(args: &Value) -> String {
    let Value::Array(items) = args else {
        return String::new();
    };
    let lines = items
        .iter()
        .map(|question| {
            or(
                or(get(question, "question"), get(question, "title")),
                get(question, "header"),
            )
        })
        .filter(|value| truthy(value))
        .map(js_string)
        .collect::<Vec<_>>();
    clean_str(&lines.join("\n"), 700)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn recognizes_ergo_model_names() {
        for name in [
            "global.amazon.ergo-1.0",
            "us.amazon.ergo-1.0",
            "amazon.ergo-1.0",
            "amazon/Ergo-1.0",
            "ergo",
            "Ergo-1.0-turbo",
        ] {
            assert!(is_ergo(name), "{name}");
        }
        for name in [
            "gpt-5-codex",
            "ergonomic-7b",
            "cergo-1",
            "claude-opus-5-5",
            "",
        ] {
            assert!(!is_ergo(name), "{name}");
        }
    }

    #[test]
    fn cleaning_matches_javascript() {
        assert_eq!(
            clean(
                &json!("## Title\n**bold** [link](http://x) \x1b[31mred\x1b[0m\r"),
                700
            ),
            "Title\nbold link red"
        );
        assert_eq!(clean(&json!(5), 700), "");
        assert_eq!(clean_str("abcdef", 4), "abc…");
        assert_eq!(project_name(&json!("C:\\Users\\ana\\project\\")), "project");
        assert_eq!(project_name(&json!("/home/u/project")), "project");
        assert_eq!(
            message_text(
                &json!([{ "type": "text", "text": "a" }, { "type": "image" }, { "type": "output_text", "text": "b" }])
            ),
            "a\nb"
        );
        let session = Session::new(
            Provider::Codex,
            std::path::Path::new("/x/rollout-2026-11-30T10-00-00-abc.jsonl"),
            false,
        );
        assert_eq!(session.id, "abc");
    }

    #[test]
    fn gemini_sessions_count_tokens_and_finish() {
        let file = json!({
            "sessionId": "g-1",
            "startTime": "2026-11-30T10:00:00.000Z",
            "messages": [
                { "id": "1", "timestamp": "2026-11-30T10:00:00.000Z", "type": "user", "content": "hi" },
                { "id": "2", "timestamp": "2026-11-30T10:00:05.000Z", "type": "gemini", "content": "", "toolCalls": [{ "name": "ls" }], "tokens": { "total": 100 } },
                { "id": "3", "timestamp": "2026-11-30T10:00:09.000Z", "type": "gemini", "content": [{ "text": "thinking", "thought": true }, { "text": "**Ready**" }], "tokens": { "total": 50 } }
            ]
        });
        let mut session = Session::new(
            Provider::Gemini,
            std::path::Path::new("/x/session-2026-11-30T10-00-g1.json"),
            false,
        );
        assert_eq!(session.id, "session-2026-11-30T10-00-g1");
        session.take_gemini_file(&file, 0);
        assert_eq!(session.id, "g-1");
        assert!(session.active.is_none());
        assert_eq!(
            session.history.last().map(|entry| entry.message.as_str()),
            Some("Ready")
        );
        assert_eq!(session.token_days.values().sum::<f64>(), 150.0);

        let mut running = Session::new(Provider::Gemini, std::path::Path::new("/x/s.json"), false);
        running.take_gemini_file(&json!({ "messages": [{ "type": "user", "timestamp": "2026-11-30T10:00:00Z", "content": "x" }] }), 0);
        assert!(running.active.is_some());
    }
}
