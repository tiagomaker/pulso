#![allow(dead_code)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{Local, SecondsFormat, TimeZone, Utc};
use serde_json::{json, Value};

/// `new Date(2026, 10, 30, 15, 0)` in local time.
pub fn now() -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, 30, 15, 0, 0)
        .unwrap()
        .timestamp_millis()
}

pub fn iso(at: i64) -> String {
    Utc.timestamp_millis_opt(at)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub fn turn(at: i64, kind: &str, fields: Value) -> Value {
    let mut payload = json!({ "type": kind, "turn_id": "turn-1" });
    if let Value::Object(extra) = fields {
        payload.as_object_mut().unwrap().extend(extra);
    }
    json!({ "timestamp": iso(at), "type": "event_msg", "payload": payload })
}

pub fn total(at: i64, count: i64) -> Value {
    turn(
        at,
        "token_count",
        json!({ "info": { "total_token_usage": { "total_tokens": count } } }),
    )
}

pub fn lines(records: &[Value]) -> String {
    records.iter().map(|record| format!("{record}\n")).collect()
}

/// A temporary folder removed on drop.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(prefix: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("{prefix}{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn join(&self, part: &str) -> PathBuf {
        self.0.join(part)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn touch(file: &Path, at: i64) {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(at as u64);
    let times = fs::FileTimes::new().set_accessed(time).set_modified(time);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_times(times)
        .unwrap();
}

pub fn write_at(file: &Path, data: impl AsRef<[u8]>, at: i64) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, data).unwrap();
    touch(file, at);
}

pub fn append_at(file: &Path, data: impl AsRef<[u8]>, at: i64) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap()
        .write_all(data.as_ref())
        .unwrap();
    touch(file, at);
}

pub fn read(file: &Path) -> Value {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}
