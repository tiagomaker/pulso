//! File helpers shared by the monitor and the integrations.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::js::parse_json;

#[derive(Debug)]
pub enum StorageError {
    NotFound,
    Io(io::Error),
    Parse,
}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::NotFound {
            StorageError::NotFound
        } else {
            StorageError::Io(error)
        }
    }
}

/// Reads a JSON file, ignoring a UTF-8 byte order mark.
pub fn read_json(file: &Path) -> Result<Value, StorageError> {
    let bytes = fs::read(file)?;
    let text = String::from_utf8_lossy(&bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    parse_json(text).ok_or(StorageError::Parse)
}

/// `read_json`, with `Null` for any failure.
pub fn try_json(file: &Path) -> Value {
    read_json(file).unwrap_or(Value::Null)
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_file: bool,
    pub is_dir: bool,
}

/// Directory entries sorted by name; the type is the entry's own (symlinks are not followed).
pub fn entries(dir: &Path) -> Vec<Entry> {
    let Ok(read) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut list: Vec<Entry> = read
        .filter_map(Result::ok)
        .map(|entry| {
            let kind = entry.file_type().ok();
            Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: entry.path(),
                is_file: kind.is_some_and(|kind| kind.is_file()),
                is_dir: kind.is_some_and(|kind| kind.is_dir()),
            }
        })
        .collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meta {
    pub size: u64,
    pub mtime_ms: i64,
    pub is_file: bool,
    pub is_dir: bool,
    pub ino: u64,
    pub mode: u32,
}

pub fn meta(info: &fs::Metadata) -> Meta {
    let mtime_ms = info
        .modified()
        .ok()
        .map(|time| match time.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_millis() as i64,
            Err(before) => -(before.duration().as_millis() as i64),
        })
        .unwrap_or(0);
    #[cfg(unix)]
    let (ino, mode) = {
        use std::os::unix::fs::MetadataExt;
        (info.ino(), info.mode())
    };
    #[cfg(not(unix))]
    let (ino, mode) = (
        0u64,
        if info.permissions().readonly() {
            0o444
        } else {
            0o666
        },
    );
    Meta {
        size: info.len(),
        mtime_ms,
        is_file: info.is_file(),
        is_dir: info.is_dir(),
        ino,
        mode,
    }
}

/// `fs.stat`, following symlinks; `None` on any error.
pub fn stat(file: &Path) -> Option<Meta> {
    fs::metadata(file).ok().map(|info| meta(&info))
}

pub fn temp_name(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{}.tmp", uuid::Uuid::new_v4()));
    PathBuf::from(name)
}

/// Writes pretty JSON atomically through a temporary file next to the target.
pub fn write_json(file: &Path, value: &Value, mode: u32) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = temp_name(file);
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(mode);
        }
        #[cfg(not(unix))]
        let _ = mode;
        let mut handle = options.open(&temp)?;
        let text = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
        handle.write_all(text.as_bytes())?;
        handle.write_all(b"\n")?;
        handle.sync_all()?;
        drop(handle);
        fs::rename(&temp, file)
    })();
    let _ = fs::remove_file(&temp);
    result
}
