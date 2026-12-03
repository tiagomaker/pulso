//! Reads recent Claude Code, Codex and Gemini CLI logs incrementally and summarizes them into a snapshot.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::Value;

use crate::js::{get, js_string, key, local_day, parse_json, timestamp, truthy};
use crate::readers::{
    activity, clean, project_name, quota_window, Activity, Quota, Session, Usage,
};
use crate::sources::{local_label, Fixed, Source, SourceList, Sources};
use crate::storage::{entries, stat, try_json, Meta};
use crate::{now_ms, platform, Provider};

const MINUTE: i64 = 60_000;
const RECENT: i64 = 7 * 24 * 60 * MINUTE;
const ACTIVE_TIMEOUT: i64 = 90 * MINUTE;
const SCAN_INTERVAL: i64 = 8_000;
const MAX_FILES: usize = 180;
const MIB: u64 = 1024 * 1024;
const CHUNK_SIZE: u64 = 512 * 1024;
const MAX_LINE: usize = 3 * MIB as usize;
const HEAD_SIZE: usize = 96 * 1024;

#[derive(Clone, Debug)]
struct IndexEntry {
    file: PathBuf,
    sidechain: bool,
    info: Meta,
    source: String,
}

#[derive(Clone, Debug, Default)]
struct Index {
    paths: Vec<IndexEntry>,
    found: bool,
    partial: bool,
}

struct Reader {
    session: Session,
    offset: u64,
    drop_line: bool,
    pending: Vec<u8>,
    inode: u64,
}

/// A running Claude session (`status`) or an open Codex approval (`turn_id`, `message`).
#[derive(Clone, Debug, Default)]
struct Live {
    status: String,
    at: i64,
    project: String,
    name: String,
    message: String,
    turn_id: Value,
}

struct Record {
    source: Source,
    index: [Index; 3],
    live: IndexMap<String, Live>,
    approvals: IndexMap<String, Live>,
    limits: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WindowOut {
    #[serde(flatten)]
    pub quota: Quota,
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSummary {
    pub id: &'static str,
    pub name: &'static str,
    pub tokens: f64,
    pub partial: bool,
    pub found: bool,
    pub windows: Vec<WindowOut>,
    pub last_activity: i64,
    /// The model the most recent main session used; empty when no log names one.
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SourceOut {
    pub id: String,
    pub label: String,
    pub platform: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Snapshot {
    pub providers: Vec<ProviderSummary>,
    pub rows: Vec<Activity>,
    pub sources: Vec<SourceOut>,
    pub at: i64,
}

/// The id of the Ergo card, which only appears once a Codex session has run on Amazon Ergo.
pub const ERGO_ID: &str = "ergo";

impl Snapshot {
    pub fn provider(&self, provider: Provider) -> &ProviderSummary {
        &self.providers[provider.index()]
    }

    /// The Ergo card, when a Codex session has used Amazon Ergo.
    pub fn ergo(&self) -> Option<&ProviderSummary> {
        self.providers.iter().find(|summary| summary.id == ERGO_ID)
    }
}

fn jsonl(name: &str) -> bool {
    name.ends_with(".jsonl")
}

fn codex_logs(directory: &Path, level: u32, paths: &mut Vec<(PathBuf, bool)>) {
    for entry in entries(directory) {
        if entry.is_dir && level < 4 {
            codex_logs(&entry.path, level + 1, paths);
        } else if entry.is_file && jsonl(&entry.name) {
            paths.push((entry.path, false));
        }
    }
}

fn claude_logs(directory: &Path, paths: &mut Vec<(PathBuf, bool)>) {
    for project in entries(directory).into_iter().filter(|entry| entry.is_dir) {
        for entry in entries(&project.path) {
            if entry.is_file && jsonl(&entry.name) {
                paths.push((entry.path.clone(), false));
            }
            if entry.is_dir {
                for sub in entries(&entry.path.join("subagents")) {
                    if sub.is_file && jsonl(&sub.name) {
                        paths.push((sub.path, true));
                    }
                }
            }
        }
    }
}

/// `tmp/<project>/chats/session-*.json`.
fn gemini_logs(directory: &Path, paths: &mut Vec<(PathBuf, bool)>) {
    for project in entries(directory).into_iter().filter(|entry| entry.is_dir) {
        for entry in entries(&project.path.join("chats")) {
            if entry.is_file && entry.name.ends_with(".json") {
                paths.push((entry.path, false));
            }
        }
    }
}

/// Newer Gemini CLI versions write the project folder to `tmp/<project>/.project_root`;
/// older ones name the folder after a hash of it, which says nothing.
fn gemini_project(file: &Path) -> String {
    let Some(folder) = file.parent().and_then(Path::parent) else {
        return String::new();
    };
    if let Ok(root) = std::fs::read_to_string(folder.join(".project_root")) {
        let name = project_name(&Value::String(root.trim().to_string()));
        if !name.is_empty() {
            return name;
        }
    }
    let name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if name.len() >= 32 && name.chars().all(|c| c.is_ascii_hexdigit()) {
        String::new()
    } else {
        project_name(&Value::String(name))
    }
}

fn sort_newest(paths: &mut [IndexEntry]) {
    paths.sort_by_key(|entry| std::cmp::Reverse(entry.info.mtime_ms));
}

fn index_sessions(provider: Provider, home: &Path, now: i64, source: &str) -> Index {
    let mut paths = Vec::new();
    if home.as_os_str().is_empty() {
        return Index {
            paths: Vec::new(),
            found: false,
            partial: false,
        };
    }
    match provider {
        Provider::Claude => claude_logs(&home.join("projects"), &mut paths),
        Provider::Codex => codex_logs(&home.join("sessions"), 0, &mut paths),
        Provider::Gemini => gemini_logs(&home.join("tmp"), &mut paths),
    }
    let found = !paths.is_empty();
    let mut recent: Vec<IndexEntry> = paths
        .into_iter()
        .filter_map(|(file, sidechain)| {
            let info = stat(&file)?;
            (info.is_file && info.mtime_ms >= now - RECENT).then(|| IndexEntry {
                file,
                sidechain,
                info,
                source: source.into(),
            })
        })
        .collect();
    sort_newest(&mut recent);
    Index {
        paths: recent,
        found,
        partial: false,
    }
}

fn merge_indexes<'a>(indexes: impl Iterator<Item = &'a Index>, now: i64) -> Index {
    let mut found = false;
    let mut recent = Vec::new();
    for index in indexes {
        found |= index.found;
        recent.extend(index.paths.iter().cloned());
    }
    sort_newest(&mut recent);
    let day = local_day(now);
    let partial = recent
        .iter()
        .skip(MAX_FILES)
        .any(|entry| entry.info.mtime_ms >= day);
    recent.truncate(MAX_FILES);
    Index {
        paths: recent,
        found,
        partial,
    }
}

fn new_reader(provider: Provider, entry: &IndexEntry, day: i64) -> Reader {
    let mut session = Session::new(provider, &entry.file, entry.sidechain);
    if provider == Provider::Gemini {
        // Whole JSON documents: always read from the start.
        return Reader {
            session,
            offset: 0,
            drop_line: false,
            pending: Vec::new(),
            inode: entry.info.ino,
        };
    }
    let max_bytes = if entry.info.mtime_ms >= day {
        128 * MIB
    } else {
        6 * MIB
    };
    let offset = entry.info.size.saturating_sub(max_bytes);
    session.truncated = offset > 0;
    if session.truncated {
        session.previous_tokens = None;
    }
    Reader {
        session,
        offset,
        drop_line: offset > 0,
        pending: Vec::new(),
        inode: entry.info.ino,
    }
}

fn accept_line(session: &mut Session, line: &[u8], modified: i64) {
    if line.is_empty() || line.len() > MAX_LINE {
        return;
    }
    // A malformed or partially written row cannot invalidate the rest of a session.
    if let Some(record) = parse_json(&String::from_utf8_lossy(line)) {
        if record.is_object() {
            session.take_record(&record, modified);
        }
    }
}

fn scan_chunk(reader: &mut Reader, chunk: &[u8], modified: i64) {
    let mut index = 0;
    while let Some(found) = chunk[index..].iter().position(|&byte| byte == b'\n') {
        let boundary = index + found;
        if !reader.drop_line {
            let segment = &chunk[index..boundary];
            if reader.pending.is_empty() {
                accept_line(&mut reader.session, segment, modified);
            } else {
                let mut line = std::mem::take(&mut reader.pending);
                line.extend_from_slice(segment);
                accept_line(&mut reader.session, &line, modified);
            }
        }
        reader.drop_line = false;
        reader.pending.clear();
        index = boundary + 1;
    }
    let tail = &chunk[index..];
    if reader.pending.len() + tail.len() > MAX_LINE {
        reader.drop_line = true;
        reader.pending = Vec::new();
    } else if !reader.drop_line && !tail.is_empty() {
        reader.pending.extend_from_slice(tail);
    }
}

fn read_up_to(file: &mut File, buffer: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buffer.len() {
        match file.read(&mut buffer[filled..])? {
            0 => break,
            count => filled += count,
        }
    }
    Ok(filled)
}

/// Recovers the session id and project from the start of a log that is read from the middle.
fn head_metadata(file: &mut File, session: &mut Session, modified: i64) -> std::io::Result<()> {
    let mut head = vec![0u8; HEAD_SIZE];
    file.seek(SeekFrom::Start(0))?;
    let read = read_up_to(file, &mut head)?;
    let text = String::from_utf8_lossy(&head[..read]);
    for line in text.split('\n').take(12) {
        let Some(record) = parse_json(line) else {
            continue;
        };
        match session.provider {
            Provider::Gemini => break,
            Provider::Codex => {
                if get(&record, "type") == "session_meta" {
                    session.take_record(&record, modified);
                    session.initial_time = 0;
                    break;
                }
            }
            Provider::Claude => {
                if record.is_null() {
                    continue;
                }
                let id = key(get(&record, "sessionId"));
                if !id.is_empty() {
                    session.id = id;
                }
                let project = project_name(get(&record, "cwd"));
                if !project.is_empty() {
                    session.project = project;
                }
                if !session.project.is_empty() {
                    break;
                }
            }
        }
    }
    Ok(())
}

fn read_log(entry: &IndexEntry, reader: &mut Reader) -> std::io::Result<()> {
    let info = entry.info;
    if reader.offset == info.size && reader.session.modified == info.mtime_ms {
        return Ok(());
    }
    if reader.session.provider == Provider::Gemini {
        return read_gemini(entry, reader);
    }
    let mut file = File::open(&entry.file)?;
    if reader.session.truncated && reader.session.modified == 0 {
        head_metadata(&mut file, &mut reader.session, info.mtime_ms)?;
    }
    let mut buffer = vec![0u8; CHUNK_SIZE as usize];
    file.seek(SeekFrom::Start(reader.offset))?;
    while reader.offset < info.size {
        let length = CHUNK_SIZE.min(info.size - reader.offset) as usize;
        let read = read_up_to(&mut file, &mut buffer[..length])?;
        if read == 0 {
            break;
        }
        scan_chunk(reader, &buffer[..read], info.mtime_ms);
        reader.offset += read as u64;
    }
    reader.session.modified = info.mtime_ms;
    Ok(())
}

/// Gemini CLI rewrites the whole session file on every message, so it is parsed again from scratch.
fn read_gemini(entry: &IndexEntry, reader: &mut Reader) -> std::io::Result<()> {
    let info = entry.info;
    if info.size > 64 * MIB {
        reader.offset = info.size;
        reader.session.modified = info.mtime_ms;
        return Ok(());
    }
    let bytes = std::fs::read(&entry.file)?;
    let Some(document) = parse_json(&String::from_utf8_lossy(&bytes)) else {
        // Caught mid-write: try again on the next change.
        return Ok(());
    };
    let mut session = Session::new(Provider::Gemini, &entry.file, entry.sidechain);
    session.project = gemini_project(&entry.file);
    session.take_gemini_file(&document, info.mtime_ms);
    session.modified = info.mtime_ms;
    reader.session = session;
    reader.offset = info.size;
    Ok(())
}

/// Field 22 of `/proc/<pid>/stat`: when the process started, which tells a reused pid apart.
fn proc_start(proc: &Path, pid: i64) -> String {
    let bytes = std::fs::read(proc.join(pid.to_string()).join("stat")).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let start = text.rfind(')').map_or(1, |position| position + 2);
    text.get(start..)
        .unwrap_or("")
        .split(' ')
        .nth(19)
        .unwrap_or("")
        .to_string()
}

fn is_alive(value: &Value, pid: i64, source: &Source, namespace: &str) -> bool {
    if let Some(proc) = &source.proc {
        // WSL processes cannot be signalled from Windows, but their /proc is visible through the share.
        let started = proc_start(proc, pid);
        return !started.is_empty()
            && value
                .get("procStart")
                .is_none_or(|recorded| js_string(recorded) == started);
    }
    if !namespace.is_empty() {
        if let Some(domain) = value.get("pidDomain").and_then(Value::as_str) {
            if !domain.ends_with(namespace) {
                return false;
            }
        }
    }
    u32::try_from(pid).is_ok_and(crate::process::pid_alive)
}

fn integer(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    (number.is_finite() && number.fract() == 0.0 && number.abs() < 9.0e15).then_some(number as i64)
}

fn json_files(directory: &Path) -> Vec<PathBuf> {
    entries(directory)
        .into_iter()
        .filter(|entry| entry.is_file && entry.name.ends_with(".json"))
        .map(|entry| entry.path)
        .collect()
}

fn live_claude(source: &Source) -> IndexMap<String, Live> {
    let namespace = if source.proc.is_none() {
        crate::process::pid_namespace()
    } else {
        String::new()
    };
    let mut mapping: IndexMap<String, Live> = IndexMap::new();
    for file in json_files(&source.claude.join("sessions")) {
        let value = try_json(&file);
        let session = get(&value, "sessionId");
        if !truthy(session) {
            continue;
        }
        let Some(pid) = integer(get(&value, "pid")).filter(|pid| *pid >= 1) else {
            continue;
        };
        if !is_alive(&value, pid, source, &namespace) {
            continue;
        }
        let when = crate::js::or(
            get(&value, "statusUpdatedAt"),
            crate::js::or(get(&value, "updatedAt"), get(&value, "startedAt")),
        );
        let at = timestamp(when);
        let id = js_string(session);
        if at >= mapping.get(&id).map_or(0, |live| live.at) {
            mapping.insert(
                id,
                Live {
                    status: get(&value, "status")
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    at,
                    project: project_name(get(&value, "cwd")),
                    name: clean(get(&value, "name"), 100),
                    ..Live::default()
                },
            );
        }
    }
    mapping
}

fn codex_approvals(home: &Path, now: i64) -> IndexMap<String, Live> {
    let mut records = IndexMap::new();
    for file in json_files(&home.join("pulso").join("approvals")) {
        let Some(info) = stat(&file) else { continue };
        if info.mtime_ms < now - ACTIVE_TIMEOUT {
            continue;
        }
        let value = try_json(&file);
        let Some(session) = get(&value, "sessionId").as_str() else {
            continue;
        };
        let at = timestamp(get(&value, "at"));
        if at == 0 {
            continue;
        }
        records.insert(
            session.to_string(),
            Live {
                at,
                turn_id: get(&value, "turnId").clone(),
                project: project_name(get(&value, "cwd")),
                message: clean(get(&value, "message"), 700),
                ..Live::default()
            },
        );
    }
    records
}

fn session_state(
    session: &Session,
    now: i64,
    live: Option<&Live>,
    approval: Option<&Live>,
) -> Option<Activity> {
    let is_recent = now - session.modified.max(session.progress_at) <= ACTIVE_TIMEOUT;
    let status = live.map(|live| live.status.as_str());
    if let Some(live) =
        live.filter(|live| live.status == "waiting" && live.at >= session.progress_at)
    {
        return Some(match &session.question {
            Some(question) => question.clone(),
            None => session.activity("waiting", live.at, String::new(), "", "attention"),
        });
    }
    if let Some(approval) = approval {
        let same_turn = session.turn.is_empty()
            || !truthy(&approval.turn_id)
            || approval.turn_id.as_str() == Some(session.turn.as_str());
        if approval.at > session.progress_at && same_turn {
            return Some(session.activity(
                "waiting",
                approval.at,
                approval.message.clone(),
                "",
                "approval",
            ));
        }
    }
    if let Some(live) = live.filter(|live| live.status == "idle") {
        let last = session
            .question
            .as_ref()
            .or(session.active.as_ref())
            .map_or(0, |activity| activity.at);
        if live.at >= last {
            return None;
        }
    }
    if session.question.is_some() && is_recent {
        return session.question.clone();
    }
    if let (Some("busy"), Some(live)) = (status, live) {
        return Some(match &session.active {
            Some(active) => active.clone(),
            None => session.activity("working", live.at, String::new(), "", ""),
        });
    }
    if is_recent {
        session.active.clone()
    } else {
        None
    }
}

fn unique_usage<'a>(sessions: impl Iterator<Item = &'a Session>, day: i64) -> f64 {
    let mut unique: IndexMap<&str, Usage> = IndexMap::new();
    for session in sessions {
        for (id, amount) in &session.usage {
            let merged = match unique.get(id.as_str()) {
                Some(earlier) => Usage {
                    at: earlier.at.min(amount.at),
                    total: earlier.total.max(amount.total),
                },
                None => *amount,
            };
            unique.insert(id, merged);
        }
    }
    unique
        .values()
        .filter(|amount| amount.at >= day)
        .map(|amount| amount.total)
        .sum()
}

fn window_summary<'a>(
    sessions: impl Iterator<Item = &'a Session>,
    from_claude: Option<&Value>,
    now: i64,
) -> Vec<WindowOut> {
    let mut windows: IndexMap<String, Quota> = IndexMap::new();
    if let Some(limits) = from_claude {
        let at = timestamp(get(limits, "at"));
        for (name, field) in [
            ("short", "five_hour"),
            ("weekly", "seven_day"),
            ("spend", "spend_limit"),
        ] {
            if let Some(quota) = quota_window(name, get(get(limits, "rateLimits"), field), at) {
                windows.insert(name.into(), quota);
            }
        }
    }
    for session in sessions {
        for (name, value) in &session.windows {
            if value.reported_at >= windows.get(name).map_or(0, |quota| quota.reported_at) {
                windows.insert(name.clone(), value.clone());
            }
        }
    }
    ["short", "weekly", "spend"]
        .into_iter()
        .filter_map(|name| {
            let quota = windows.get(name)?.clone();
            let stale = if quota.resets_at != 0 {
                quota.resets_at <= now
            } else {
                quota.reported_at < now - RECENT
            };
            Some(WindowOut { quota, stale })
        })
        .collect()
}

pub struct LocalMonitor {
    sources: Box<dyn SourceList>,
    readers: [IndexMap<PathBuf, Reader>; 3],
    index: [Option<Index>; 3],
    /// Per source: its last index, liveness and limits. A distro that stops keeps what it had, without being touched again.
    known: IndexMap<String, Record>,
    active: HashSet<String>,
    indexed_at: i64,
}

impl Default for LocalMonitor {
    fn default() -> Self {
        LocalMonitor::with_sources(Box::new(Sources::default()))
    }
}

impl LocalMonitor {
    /// A monitor for a single pair of homes.
    pub fn new(claude: impl Into<PathBuf>, codex: impl Into<PathBuf>) -> LocalMonitor {
        let source = Source {
            id: "local".into(),
            label: local_label().into(),
            platform: platform().into(),
            claude: claude.into(),
            codex: codex.into(),
            ..Source::default()
        };
        LocalMonitor::with_sources(Box::new(Fixed(vec![source])))
    }

    pub fn with_sources(sources: Box<dyn SourceList>) -> LocalMonitor {
        LocalMonitor {
            sources,
            readers: [IndexMap::new(), IndexMap::new(), IndexMap::new()],
            index: [None, None, None],
            known: IndexMap::new(),
            active: HashSet::new(),
            indexed_at: 0,
        }
    }

    fn update_logs(&mut self, provider: Provider, day: i64, rescan: bool) {
        let chosen = self.index[provider.index()]
            .as_ref()
            .map(|index| index.paths.clone())
            .unwrap_or_default();
        let readers = &mut self.readers[provider.index()];
        let wanted: HashSet<&PathBuf> = chosen.iter().map(|entry| &entry.file).collect();
        readers.retain(|file, _| wanted.contains(file));
        for original in &chosen {
            if !self.active.contains(&original.source) {
                continue;
            }
            let info = if rescan {
                Some(original.info)
            } else {
                stat(&original.file)
            };
            let Some(info) = info else { continue };
            let entry = IndexEntry {
                info,
                ..original.clone()
            };
            let stale = match readers.get(&entry.file) {
                Some(reader) => reader.offset > info.size || reader.inode != info.ino,
                None => true,
            };
            if stale {
                readers.insert(entry.file.clone(), new_reader(provider, &entry, day));
            }
            let reader = readers.get_mut(&entry.file).expect("reader exists");
            if read_log(&entry, reader).is_err() {
                readers.shift_remove(&entry.file);
            }
        }
    }

    fn rescan_sources(&mut self, now: i64) {
        let sources = self.sources.list(now);
        self.active = sources.iter().map(|source| source.id.clone()).collect();
        for source in sources {
            let index = Provider::ALL
                .map(|provider| index_sessions(provider, source.home(provider), now, &source.id));
            match self.known.get_mut(&source.id) {
                Some(record) => {
                    record.source = source;
                    record.index = index;
                }
                None => {
                    let record = Record {
                        source: source.clone(),
                        index,
                        live: IndexMap::new(),
                        approvals: IndexMap::new(),
                        limits: Value::Null,
                    };
                    self.known.insert(source.id, record);
                }
            }
        }
        for (id, record) in self.known.iter_mut() {
            if !self.active.contains(id) {
                // A stopped distro cannot have running agents or open approvals.
                record.live.clear();
                record.approvals.clear();
            }
        }
        for provider in Provider::ALL {
            let at = provider.index();
            self.index[at] = Some(merge_indexes(
                self.known.values().map(|record| &record.index[at]),
                now,
            ));
        }
        self.indexed_at = now;
    }

    /// The source where a provider was used most recently. Integrations are installed there.
    pub fn target(&self, provider: Provider) -> Option<Source> {
        let mut best: Option<&Source> = None;
        let mut newest = -1;
        for record in self.known.values() {
            if !self.active.contains(&record.source.id) {
                continue;
            }
            let index = &record.index[provider.index()];
            let latest = index
                .paths
                .first()
                .map_or(if index.found { 0 } else { -1 }, |entry| {
                    entry.info.mtime_ms
                });
            if latest > newest {
                best = Some(&record.source);
                newest = latest;
            }
        }
        best.or_else(|| self.known.get("local").map(|record| &record.source))
            .cloned()
    }

    pub fn snapshot(&mut self) -> Snapshot {
        self.collect(now_ms(), false)
    }

    pub fn collect(&mut self, now: i64, force: bool) -> Snapshot {
        let rescan = force || now - self.indexed_at >= SCAN_INTERVAL || self.index[0].is_none();
        let day = local_day(now);
        if rescan {
            self.rescan_sources(now);
        }
        for provider in Provider::ALL {
            self.update_logs(provider, day, rescan);
        }
        for record in self.known.values_mut() {
            if !self.active.contains(&record.source.id) {
                continue;
            }
            record.live = live_claude(&record.source);
            record.approvals = codex_approvals(&record.source.codex, now);
            let limits = try_json(&record.source.claude.join("pulso").join("limits.json"));
            if truthy(&limits) {
                record.limits = limits;
            }
        }

        let merge = |pick: fn(&Record) -> &IndexMap<String, Live>| {
            let mut merged: IndexMap<String, Live> = IndexMap::new();
            for record in self.known.values() {
                for (id, value) in pick(record) {
                    if value.at >= merged.get(id).map_or(0, |earlier| earlier.at) {
                        merged.insert(id.clone(), value.clone());
                    }
                }
            }
            merged
        };
        let live = merge(|record| &record.live);
        let approvals = merge(|record| &record.approvals);
        let mut limits: Vec<&Value> = self
            .known
            .values()
            .map(|record| &record.limits)
            .filter(|limits| truthy(limits))
            .collect();
        limits.sort_by(|first, second| {
            timestamp(get(second, "at")).cmp(&timestamp(get(first, "at")))
        });
        let claude_limits = limits.first().copied();

        let mut rows: Vec<Activity> = Vec::new();
        let mut providers = Vec::new();
        let mut ergo_summary = None;
        for provider in Provider::ALL {
            let at = provider.index();
            let sessions: Vec<&Session> = self.readers[at]
                .values()
                .map(|reader| &reader.session)
                .collect();
            let mut lives = match provider {
                Provider::Claude => live.clone(),
                Provider::Codex => approvals.clone(),
                Provider::Gemini => IndexMap::new(),
            };
            let mut displayed: HashSet<&str> = HashSet::new();
            for session in &sessions {
                if session.sidechain || !displayed.insert(session.id.as_str()) {
                    continue;
                }
                let source = lives.shift_remove(&session.id);
                let current = match provider {
                    Provider::Claude => session_state(session, now, source.as_ref(), None),
                    Provider::Codex => session_state(session, now, None, source.as_ref()),
                    Provider::Gemini => session_state(session, now, None, None),
                };
                let name = source
                    .as_ref()
                    .map(|source| source.name.clone())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| session.name.clone());
                let project = if session.project.is_empty() {
                    source
                        .as_ref()
                        .map(|source| source.project.clone())
                        .unwrap_or_default()
                } else {
                    session.project.clone()
                };
                for entry in session.history.iter().chain(current.as_ref()) {
                    rows.push(Activity {
                        name: name.clone(),
                        project: project.clone(),
                        ..entry.clone()
                    });
                }
            }
            for (id, source) in lives {
                if provider == Provider::Claude
                    && source.status != "waiting"
                    && source.status != "busy"
                {
                    continue;
                }
                let kind = if source.status == "busy" {
                    "working"
                } else {
                    "waiting"
                };
                let reason = if provider == Provider::Codex {
                    "approval"
                } else {
                    "attention"
                };
                let mut row = activity(
                    provider,
                    &id,
                    kind,
                    source.at,
                    source.message.clone(),
                    "",
                    reason,
                );
                row.name = source.name;
                row.project = source.project;
                rows.push(row);
            }
            let index = self.index[at].as_ref().expect("indexed");
            let today = |days: &IndexMap<i64, f64>| days.get(&day).copied().unwrap_or(0.0);
            // Ergo turns run inside Codex but are billed by Amazon Bedrock, so they get their own card.
            let ergo_tokens: f64 = sessions
                .iter()
                .map(|session| today(&session.ergo_days))
                .sum();
            let tokens = match provider {
                Provider::Claude => unique_usage(sessions.iter().copied(), day),
                Provider::Codex | Provider::Gemini => (sessions
                    .iter()
                    .map(|session| today(&session.token_days))
                    .sum::<f64>()
                    - ergo_tokens)
                    .max(0.0),
            };
            let partial = index.partial
                || sessions.iter().any(|session| {
                    session.truncated
                        && session.modified >= day
                        && (session.initial_time == 0 || session.initial_time >= day)
                });
            let limits = if provider == Provider::Claude {
                claude_limits
            } else {
                None
            };
            providers.push(ProviderSummary {
                id: provider.id(),
                name: provider.name(),
                tokens,
                partial,
                found: index.found || rows.iter().any(|row| row.provider == provider.id()),
                windows: window_summary(sessions.iter().copied(), limits, now),
                last_activity: sessions
                    .iter()
                    .map(|session| session.modified)
                    .fold(0, i64::max),
                model: sessions
                    .iter()
                    .filter(|session| !session.sidechain && !session.model.is_empty())
                    .max_by_key(|session| session.model_at)
                    .map_or_else(String::new, |session| session.model.clone()),
            });
            if provider == Provider::Codex {
                let ergo: Vec<&Session> = sessions
                    .iter()
                    .copied()
                    .filter(|session| !session.ergo_model.is_empty())
                    .collect();
                if !ergo.is_empty() {
                    ergo_summary = Some(ProviderSummary {
                        id: ERGO_ID,
                        name: "Ergo",
                        tokens: ergo_tokens,
                        partial,
                        found: true,
                        windows: Vec::new(),
                        last_activity: ergo
                            .iter()
                            .map(|session| session.modified)
                            .fold(0, i64::max),
                        model: ergo
                            .iter()
                            .max_by_key(|session| session.modified)
                            .map_or_else(String::new, |session| session.ergo_model.clone()),
                    });
                }
            }
        }
        // After the three agents, so `Snapshot::provider` keeps indexing them by `Provider::index`.
        providers.extend(ergo_summary);

        let sources = self
            .known
            .values()
            .filter(|record| {
                self.active.contains(&record.source.id)
                    && record.index.iter().any(|index| index.found)
            })
            .map(|record| SourceOut {
                id: record.source.id.clone(),
                label: record.source.label.clone(),
                platform: record.source.platform.clone(),
            })
            .collect();

        // Keep current work and requests visible even when several newer turns have finished.
        let is_open = |row: &Activity| row.kind == "working" || row.kind == "waiting";
        let (mut open, mut history): (Vec<Activity>, Vec<Activity>) =
            rows.into_iter().partition(is_open);
        open.sort_by_key(|row| std::cmp::Reverse(row.at));
        history.sort_by_key(|row| std::cmp::Reverse(row.at));
        history.truncate(70);
        open.extend(history);
        Snapshot {
            providers,
            rows: open,
            sources,
            at: now,
        }
    }
}
