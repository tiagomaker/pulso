//! Small helpers that reproduce JavaScript value semantics on `serde_json::Value`.

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone};
use serde_json::{Number, Value};

pub static NULL: Value = Value::Null;

/// `value?.[key]`, with `undefined` represented as `Null`.
pub fn get<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&NULL)
}

/// JavaScript truthiness.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `a || b`.
pub fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if truthy(a) {
        a
    } else {
        b
    }
}

/// `a ?? b`.
pub fn coalesce<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() {
        b
    } else {
        a
    }
}

/// `Number.isFinite(value) ? value : None`.
pub fn finite(value: &Value) -> Option<f64> {
    value.as_f64().filter(|f| f.is_finite())
}

fn number_string(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    let f = n.as_f64().unwrap_or(0.0);
    format!("{f}")
}

/// `String(value)`.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_string(n),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                if item.is_null() {
                    String::new()
                } else {
                    js_string(item)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// A truthy value as a string, or `""` (the common `value || ''` pattern).
pub fn key(value: &Value) -> String {
    if truthy(value) {
        js_string(value)
    } else {
        String::new()
    }
}

/// Number of UTF-16 code units, which is what `String.prototype.length` counts.
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// `text.slice(0, units)` without splitting a character.
pub fn utf16_prefix(text: &str, units: usize) -> &str {
    let mut count = 0;
    for (index, ch) in text.char_indices() {
        count += ch.len_utf16();
        if count > units {
            return &text[..index];
        }
    }
    text
}

fn js_space(ch: char) -> bool {
    (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}'
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(js_space)
}

pub fn js_trim_end(text: &str) -> &str {
    text.trim_end_matches(js_space)
}

/// `Date.parse(text) || 0` for the formats agents write (ISO 8601).
pub fn parse_date(text: &str) -> i64 {
    let text = text.trim();
    if let Ok(date) = DateTime::parse_from_rfc3339(text) {
        return date.timestamp_millis();
    }
    for format in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(text, format) {
            return Local
                .from_local_datetime(&naive)
                .earliest()
                .map_or(0, |d| d.timestamp_millis());
        }
    }
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return date
            .and_hms_opt(0, 0, 0)
            .map_or(0, |d| d.and_utc().timestamp_millis());
    }
    0
}

/// Accepts seconds or milliseconds since the epoch, or a date string.
pub fn timestamp(value: &Value) -> i64 {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.is_finite() && f > 0.0 => {
                (if f < 1e11 { f * 1000.0 } else { f }).round() as i64
            }
            _ => 0,
        },
        Value::String(s) => parse_date(s),
        _ => 0,
    }
}

/// Local midnight of the day that contains `at`.
pub fn local_day(at: i64) -> i64 {
    let Some(moment) = Local.timestamp_millis_opt(at).earliest() else {
        return at;
    };
    let date = moment.date_naive();
    // When midnight does not exist (a DST jump), JavaScript moves forward to the first valid hour.
    for hour in 0..4 {
        if let Some(start) = date
            .and_hms_opt(hour, 0, 0)
            .and_then(|t| Local.from_local_datetime(&t).earliest())
        {
            return start.timestamp_millis();
        }
    }
    at
}

/// Parses JSON like `JSON.parse`, which also accepts lone UTF-16 surrogates in escapes.
pub fn parse_json(text: &str) -> Option<Value> {
    match serde_json::from_str(text) {
        Ok(value) => Some(value),
        Err(_) if text.contains("\\u") || text.contains("\\U") => {
            serde_json::from_str(&fix_surrogates(text)).ok()
        }
        Err(_) => None,
    }
}

fn hex4(bytes: &[u8]) -> Option<u16> {
    if bytes.len() < 4 {
        return None;
    }
    u16::from_str_radix(std::str::from_utf8(&bytes[..4]).ok()?, 16).ok()
}

/// Replaces `\uD800`–`\uDFFF` escapes that are not part of a valid pair with `�`.
fn fix_surrogates(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }
        if bytes[i + 1] != b'u' {
            i += 2;
            continue;
        }
        let Some(unit) = hex4(&bytes[i + 2..]) else {
            i += 2;
            continue;
        };
        if (0xD800..0xDC00).contains(&unit) {
            let pair = bytes.get(i + 6..i + 8) == Some(b"\\u")
                && hex4(&bytes[i + 8..]).is_some_and(|low| (0xDC00..0xE000).contains(&low));
            if pair {
                i += 12;
                continue;
            }
        }
        if (0xD800..0xE000).contains(&unit) {
            out.push_str(&text[last..i]);
            out.push_str("\\uFFFD");
            last = i + 6;
        }
        i += 6;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn javascript_semantics() {
        assert!(
            !truthy(&json!(0)) && !truthy(&json!("")) && truthy(&json!([])) && truthy(&json!({}))
        );
        assert_eq!(timestamp(&json!(1_700_000_000)), 1_700_000_000_000);
        assert_eq!(timestamp(&json!(1_700_000_000_123i64)), 1_700_000_000_123);
        assert_eq!(
            timestamp(&json!("2026-11-30T18:00:00.000Z")),
            1_796_061_600_000
        );
        assert_eq!(timestamp(&json!(-5)), 0);
        assert_eq!(utf16_len("a😀"), 3);
        assert_eq!(utf16_prefix("a😀b", 2), "a");
        assert_eq!(js_string(&json!(3.0)), "3");
        let value = parse_json(r#"{"a":"x\ud83d y","b":"😀"}"#).unwrap();
        assert_eq!(value["a"], "x\u{fffd} y");
        assert_eq!(value["b"], "😀");
    }
}
