mod common;

use std::path::PathBuf;

use common::*;
use pulso_core::{LocalMonitor, Provider};
use serde_json::{json, Value};

struct Fixture {
    _folder: Folder,
    monitor: LocalMonitor,
    claude_home: PathBuf,
    codex_home: PathBuf,
    codex_log: PathBuf,
    claude_log: PathBuf,
}

fn fixture() -> Fixture {
    let folder = Folder::new("pulso-monitor-");
    let codex_home = folder.join("codex");
    let claude_home = folder.join("claude");
    Fixture {
        monitor: LocalMonitor::new(&claude_home, &codex_home),
        codex_log: codex_home
            .join("sessions/2026/11/30/rollout-2026-11-30T14-12-01-codex-id.jsonl"),
        claude_log: claude_home.join("projects/project/claude-id.jsonl"),
        claude_home,
        codex_home,
        _folder: folder,
    }
}

fn codex(at: i64, kind: &str, payload: Value) -> Value {
    json!({ "timestamp": iso(at), "type": kind, "payload": payload })
}

fn claude(at: i64, kind: &str, fields: Value) -> Value {
    let mut record = json!({ "timestamp": iso(at), "type": kind, "sessionId": "claude-id", "cwd": "/home/example/project" });
    record
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    record
}

#[test]
fn codex_daily_deltas_partial_utf8_and_stale_limits() {
    let mut f = fixture();
    let now = now();
    let total_limits = |at: i64, count: i64, limits: Value| {
        turn(
            at,
            "token_count",
            json!({ "info": { "total_token_usage": { "total_tokens": count } }, "rate_limits": limits }),
        )
    };
    write_at(
        &f.codex_log,
        lines(&[
            codex(
                now - 93_600_000,
                "session_meta",
                json!({ "id": "codex-id", "cwd": "C:\\Users\\example\\project" }),
            ),
            total(now - 90_000_000, 500),
            turn(now - 90_000, "task_started", json!({})),
            total_limits(
                now - 20_000,
                670,
                json!({ "limit_id": "codex",
                "primary": { "used_percent": 40, "window_minutes": 300, "resets_at": (now + 30_000) as f64 / 1000.0 },
                "secondary": { "used_percent": 81, "window_minutes": 10080, "resets_at": (now - 10_000) as f64 / 1000.0 } }),
            ),
            total(now - 10_000, 670),
        ]),
        now,
    );
    let completed = format!(
        "{}\n",
        turn(
            now,
            "task_complete",
            json!({ "last_agent_message": "Migration validated ✅" })
        )
    );
    let bytes = completed.as_bytes();
    let split = completed.find('✅').unwrap() + 2;
    append_at(&f.codex_log, &bytes[..split], now);

    let snapshot = f.monitor.collect(now, false);
    let account = snapshot.provider(Provider::Codex);
    assert_eq!(account.tokens, 170.0);
    let windows: Vec<(f64, bool)> = account
        .windows
        .iter()
        .map(|w| (w.quota.percent, w.stale))
        .collect();
    assert_eq!(windows, vec![(40.0, false), (81.0, true)]);
    assert_eq!(snapshot.rows[0].kind, "working");

    append_at(&f.codex_log, &bytes[split..], now);
    let snapshot = f.monitor.collect(now + 2_500, false);
    let rows: Vec<_> = snapshot
        .rows
        .iter()
        .map(|r| (r.kind, r.project.as_str(), r.message.as_str()))
        .collect();
    assert_eq!(rows, vec![("done", "project", "Migration validated ✅")]);
    assert_eq!(snapshot.provider(Provider::Codex).tokens, 170.0);
}

#[test]
fn claude_dedupes_streaming_usage_and_resolves_live_request() {
    let mut f = fixture();
    let now = now();
    let assistant = |at: i64, content: Value, output: i64, stop: &str, id: &str| {
        claude(
            at,
            "assistant",
            json!({ "uuid": format!("{id}-{output}"), "message": { "id": id, "content": content, "stop_reason": stop,
            "usage": { "input_tokens": 25, "cache_read_input_tokens": 100, "output_tokens": output } } }),
        )
    };
    let question = json!([{ "type": "tool_use", "name": "AskUserQuestion", "id": "q1", "input": { "questions": [{ "question": "Which period?" }] } }]);
    write_at(
        &f.claude_log,
        lines(&[
            claude(
                now - 30_000,
                "user",
                json!({ "message": { "role": "user", "content": "Generate report" } }),
            ),
            assistant(now - 25_000, json!([]), 2, "tool_use", "msg1"),
            assistant(now - 24_000, question.clone(), 5, "tool_use", "msg1"),
        ]),
        now,
    );
    let mut branch = assistant(now - 24_000, question, 5, "tool_use", "msg1");
    branch["sessionId"] = json!("branch");
    branch["isSidechain"] = json!(true);
    write_at(
        &f.claude_home.join("projects/copy/branch.jsonl"),
        lines(&[branch]),
        now,
    );
    let live = f.claude_home.join("sessions/session.json");
    let pid = std::process::id();
    write_at(&live, json!({ "pid": pid, "sessionId": "claude-id", "status": "waiting", "statusUpdatedAt": now - 10_000 }).to_string(), now);
    write_at(
        &f.claude_home.join("pulso/limits.json"),
        json!({ "at": now, "rateLimits": { "five_hour": { "used_percentage": 22, "resets_at": (now + 3_600_000) as f64 / 1000.0 } } }).to_string(),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    assert_eq!(snapshot.providers[0].tokens, 130.0);
    assert_eq!(snapshot.providers[0].windows[0].quota.percent, 22.0);
    let rows: Vec<_> = snapshot
        .rows
        .iter()
        .map(|r| (r.kind, r.message.as_str()))
        .collect();
    assert_eq!(rows, vec![("waiting", "Which period?")]);

    append_at(
        &f.claude_log,
        lines(&[
            claude(
                now + 500,
                "user",
                json!({ "message": { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "q1" }] } }),
            ),
            assistant(
                now + 700,
                json!([{ "type": "text", "text": "Report ready." }]),
                10,
                "end_turn",
                "msg2",
            ),
        ]),
        now,
    );
    write_at(&live, json!({ "pid": pid, "sessionId": "claude-id", "status": "idle", "statusUpdatedAt": now + 1_000 }).to_string(), now);
    let snapshot = f.monitor.collect(now + 2_500, false);
    assert_eq!(snapshot.providers[0].tokens, 265.0);
    let rows: Vec<_> = snapshot
        .rows
        .iter()
        .map(|r| (r.kind, r.message.as_str()))
        .collect();
    assert_eq!(rows, vec![("done", "Report ready.")]);
}

#[test]
fn codex_permission_request_until_new_tool_activity() {
    let mut f = fixture();
    let now = now();
    write_at(
        &f.codex_log,
        lines(&[
            codex(now - 12_000, "session_meta", json!({ "id": "codex-id" })),
            turn(now - 11_000, "task_started", json!({})),
        ]),
        now,
    );
    write_at(
        &f.codex_home.join("pulso/approvals/approval.json"),
        json!({ "sessionId": "codex-id", "turnId": "turn-1", "at": now - 10_000, "message": "Run the tests?" }).to_string(),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    let rows: Vec<_> = snapshot.rows.iter().map(|r| (r.kind, r.reason)).collect();
    assert_eq!(rows, vec![("waiting", "approval")]);
    append_at(
        &f.codex_log,
        lines(&[turn(
            now + 1000,
            "item_completed",
            json!({ "item": { "type": "CommandExecution" } }),
        )]),
        now,
    );
    let snapshot = f.monitor.collect(now + 2_500, false);
    let kinds: Vec<_> = snapshot.rows.iter().map(|r| r.kind).collect();
    assert_eq!(kinds, vec!["working"]);
}

fn prompt(at: i64, text: &str) -> Value {
    claude(
        at,
        "user",
        json!({ "message": { "role": "user", "content": text } }),
    )
}

fn compact_summary(at: i64) -> Value {
    let mut record = prompt(
        at,
        "This session is being continued from a previous conversation that ran out of context.",
    );
    record["isCompactSummary"] = json!(true);
    record["isVisibleInTranscriptOnly"] = json!(true);
    record
}

#[test]
fn claude_compaction_keeps_the_running_turn() {
    let mut f = fixture();
    let now = now();
    let started = now - 40 * 60_000;
    write_at(
        &f.claude_log,
        lines(&[
            prompt(started, "Migrate the database"),
            claude(
                now - 60_000,
                "assistant",
                json!({ "uuid": "step", "message": { "id": "step", "content": [{ "type": "text", "text": "Running the migration" }] } }),
            ),
            compact_summary(now - 10_000),
        ]),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    let rows: Vec<_> = snapshot
        .rows
        .iter()
        .map(|r| (r.kind, r.at, r.message.as_str()))
        .collect();
    assert_eq!(rows, vec![("working", started, "Running the migration")]);
}

#[test]
fn claude_compaction_and_shell_commands_do_not_start_a_turn() {
    let now = now();
    for record in [
        compact_summary(now - 10_000),
        prompt(now - 10_000, "<bash-input>git status</bash-input>"),
        prompt(
            now - 10_000,
            "<bash-stdout>clean</bash-stdout><bash-stderr></bash-stderr>",
        ),
    ] {
        let mut f = fixture();
        write_at(
            &f.claude_log,
            lines(&[
                prompt(now - 60_000, "Write the report"),
                claude(
                    now - 30_000,
                    "assistant",
                    json!({ "uuid": "end", "message": { "id": "end", "content": [{ "type": "text", "text": "Report ready." }], "stop_reason": "end_turn" } }),
                ),
                record.clone(),
            ]),
            now,
        );
        let snapshot = f.monitor.collect(now, false);
        let kinds: Vec<_> = snapshot.rows.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, vec!["done"], "{record}");
    }
}

#[test]
fn claude_model_comes_from_the_newest_main_session() {
    let mut f = fixture();
    let now = now();
    let answer = |at: i64, session: &str, model: &str| {
        claude(
            at,
            "assistant",
            json!({ "sessionId": session, "uuid": format!("{session}-{at}"), "message": { "model": model, "content": [] } }),
        )
    };
    write_at(
        &f.claude_log,
        lines(&[
            answer(now - 20_000, "claude-id", "claude-example-1"),
            answer(now - 10_000, "claude-id", "<synthetic>"),
        ]),
        now,
    );
    write_at(
        &f.claude_home.join("projects/older/older-id.jsonl"),
        lines(&[answer(now - 60_000, "older-id", "claude-example-0")]),
        now,
    );
    let mut branch = answer(now - 1_000, "branch", "claude-example-subagent");
    branch["isSidechain"] = json!(true);
    write_at(
        &f.claude_home.join("projects/copy/branch.jsonl"),
        lines(&[branch]),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    assert_eq!(
        snapshot.provider(Provider::Claude).model,
        "claude-example-1"
    );
    assert_eq!(snapshot.provider(Provider::Codex).model, "");
}

#[test]
fn codex_model_follows_the_latest_turn_context() {
    let mut f = fixture();
    let now = now();
    let context = |at: i64, model: &str| {
        codex(
            at,
            "turn_context",
            json!({ "cwd": "/home/example/project", "model": model }),
        )
    };
    write_at(
        &f.codex_log,
        lines(&[
            codex(now - 30_000, "session_meta", json!({ "id": "codex-id" })),
            context(now - 20_000, "gpt-example-1"),
        ]),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    assert_eq!(snapshot.provider(Provider::Codex).model, "gpt-example-1");

    append_at(
        &f.codex_log,
        lines(&[context(now + 1_000, "gpt-example-2")]),
        now + 2_500,
    );
    let snapshot = f.monitor.collect(now + 2_500, false);
    assert_eq!(snapshot.provider(Provider::Codex).model, "gpt-example-2");
}

#[test]
fn ergo_turns_inside_codex_get_their_own_card() {
    let mut f = fixture();
    let now = now();
    let context = |at: i64, model: &str| {
        codex(
            at,
            "turn_context",
            json!({ "cwd": "/home/example/project", "model": model }),
        )
    };
    write_at(
        &f.codex_log,
        lines(&[
            codex(now - 60_000, "session_meta", json!({ "id": "codex-id" })),
            total(now - 59_000, 0),
            context(now - 50_000, "gpt-example-1"),
            total(now - 40_000, 300),
        ]),
        now,
    );
    let snapshot = f.monitor.collect(now, false);
    assert!(
        snapshot.ergo().is_none(),
        "no Ergo card before an Ergo turn"
    );
    assert_eq!(snapshot.providers.len(), 3);
    assert_eq!(snapshot.provider(Provider::Codex).tokens, 300.0);

    append_at(
        &f.codex_log,
        lines(&[
            context(now + 1_000, "global.amazon.ergo-1.0"),
            total(now + 1_500, 1_000),
        ]),
        now + 2_500,
    );
    let snapshot = f.monitor.collect(now + 2_500, false);
    let codex = snapshot.provider(Provider::Codex);
    assert_eq!(codex.tokens, 300.0);
    assert_eq!(codex.model, "gpt-example-1");
    let ergo = snapshot.ergo().expect("Ergo card");
    assert_eq!(snapshot.providers.len(), 4);
    assert_eq!((ergo.id, ergo.name), ("ergo", "Ergo"));
    assert_eq!(ergo.tokens, 700.0);
    assert_eq!(ergo.model, "global.amazon.ergo-1.0");
    assert!(ergo.windows.is_empty());

    // Switching back to a GPT model goes back to counting for Codex.
    append_at(
        &f.codex_log,
        lines(&[
            context(now + 3_000, "gpt-example-1"),
            total(now + 3_500, 1_100),
        ]),
        now + 5_000,
    );
    let snapshot = f.monitor.collect(now + 5_000, false);
    assert_eq!(snapshot.provider(Provider::Codex).tokens, 400.0);
    assert_eq!(snapshot.ergo().expect("Ergo card").tokens, 700.0);
}
