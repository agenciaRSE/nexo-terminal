use super::*;
use crate::analytics::{Status, now_ms};
use serde_json::{Value, json};
use std::io::Write;

fn feed(events: &mut Events, db: &Store, mut row: Value) {
    row["timestamp"] = json!("2026-03-01T10:00:00.900Z");
    events.read(&serde_json::to_vec(&row).unwrap(), db);
}
const START: i64 = 1772359200000;
fn event(kind: &str) -> Value {
    json!({"type":"event_msg","payload":{"type":kind}})
}
fn count(input: u64) -> Value {
    json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":input,"cached_input_tokens":30,"output_tokens":10}}}})
}

#[test]
fn codex_snapshots_are_per_turn_and_never_added_twice() {
    let db = Store::memory().unwrap();
    let mut e = Events::new(Provider::Codex, START);
    feed(&mut e, &db, event("task_started"));
    feed(
        &mut e,
        &db,
        json!({"type":"turn_context","payload":{"model":"gpt-test"}}),
    );
    feed(&mut e, &db, count(50));
    feed(&mut e, &db, count(65));
    e.flush(&db);
    let r = db.report(7, START + 3000).unwrap();
    assert_eq!(
        (r.summary.running, r.summary.tokens, r.summary.cached),
        (1, 75, 30)
    );
    assert_eq!(r.models[0].name, "gpt-test");
    feed(&mut e, &db, event("task_complete"));
    feed(&mut e, &db, event("task_started"));
    feed(&mut e, &db, count(100));
    e.flush(&db);
    let r = db.report(7, START + 3000).unwrap();
    assert_eq!(
        (
            r.tasks,
            r.summary.calls,
            r.summary.running,
            r.summary.tokens
        ),
        (2, 2, 1, 110)
    );
    for n in [15, 30, 30] {
        feed(
            &mut e,
            &db,
            json!({"type":"token_usage_record","payload":{"model":"gpt-test","turn_token_usage":{"input_tokens":n,"output_tokens":2,"cached_input_tokens":5}}}),
        );
        feed(&mut e, &db, count(100));
    }
    feed(&mut e, &db, event("turn_aborted"));
    let r = db.report(7, START + 3000).unwrap();
    assert_eq!(
        (
            r.summary.tokens,
            r.summary.cached,
            r.summary.ok,
            r.summary.cancelled,
            r.summary.running
        ),
        (107, 35, 1, 1, 0)
    );
    assert_eq!(r.summary.billed, 0);
    assert!(db.history(START + 3000).unwrap().is_empty());
}

#[test]
fn identical_start_times_survive_history_replay_and_transfer_to_nexo() {
    let db = Store::memory().unwrap();
    for external in [true, true, false, true] {
        let mut events = Events::session(Provider::Codex, START, "session", external);
        for _ in 0..2 {
            feed(&mut events, &db, event("task_started"));
            feed(&mut events, &db, event("task_complete"));
        }
        let r = db.scoped_report(7, START + 3000, true).unwrap();
        assert_eq!((r.tasks, r.summary.ok), (2, 2));
    }
    assert_eq!(db.report(7, START + 3000).unwrap().tasks, 2);
}

#[test]
fn resumes_ignore_prior_turns_and_foreign_sources() {
    let db = Store::memory().unwrap();
    let mut e = Events::new(Provider::Codex, START + 5000);
    feed(&mut e, &db, event("task_started"));
    feed(&mut e, &db, count(900));
    feed(&mut e, &db, event("task_complete"));
    e.flush(&db);
    assert_eq!(db.report(7, START + 6000).unwrap().tasks, 0);
    let mut e = Events::new(Provider::Codex, START);
    feed(
        &mut e,
        &db,
        json!({"type":"session_meta","payload":{"source":{"subagent":"test"}}}),
    );
    feed(&mut e, &db, event("task_started"));
    e.flush(&db);
    assert_eq!(db.report(7, START + 6000).unwrap().tasks, 0);
}

#[test]
fn claude_counts_blocks_once_and_no_content_is_retained() {
    let db = Store::memory().unwrap();
    let mut e = Events::new(Provider::Claude, START);
    feed(
        &mut e,
        &db,
        json!({"type":"ai-title","aiTitle":"Diseñar cuadro"}),
    );
    assert_eq!(e.name, "Diseñar cuadro");
    feed(
        &mut e,
        &db,
        json!({"type":"user","message":{"content":"NO EXPONER"}}),
    );
    for (id, stop) in [("a", "tool_use"), ("a", "tool_use"), ("b", "end_turn")] {
        feed(
            &mut e,
            &db,
            json!({"type":"assistant","message":{"id":id,"model":"claude-code","stop_reason":stop,"usage":{"input_tokens":5,"cache_creation_input_tokens":7,"cache_read_input_tokens":10,"output_tokens":3},"content":[{"type":"text","text":"NO EXPONER"}]}}),
        );
    }
    feed(
        &mut e,
        &db,
        json!({"type":"user","toolUseResult":{"content":"NO EXPONER"}}),
    );
    e.flush(&db);
    let r = db.report(7, START + 3000).unwrap();
    assert_eq!(
        (
            r.tasks,
            r.summary.running,
            r.summary.tokens,
            r.summary.cached
        ),
        (1, 0, 50, 20)
    );
    assert_eq!(r.recent[0].status, Status::Ok);
    let out = serde_json::to_string(&r).unwrap();
    assert!(!out.contains("NO EXPONER") && !out.contains("Diseñar cuadro"));
}

#[test]
fn tail_skips_huge_lines_keeps_partial_unicode_and_never_replays() {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(&vec![b'a'; 1024 * 1024 + 1]).unwrap();
    f.write_all(b"\nA\n\xc3").unwrap();
    let mut t = Tail::default();
    let mut out = vec![];
    t.read(f.reopen().unwrap(), |b| out.extend_from_slice(b))
        .unwrap();
    assert_eq!(out, b"A\n");
    f.write_all(b"\xb1\n").unwrap();
    for _ in 0..2 {
        t.read(f.reopen().unwrap(), |b| out.extend_from_slice(b))
            .unwrap();
    }
    assert_eq!(String::from_utf8(out).unwrap(), "A\nñ\n");
}

#[test]
fn process_marker_is_linked_by_writer_not_by_timestamp() {
    let f = tempfile::NamedTempFile::new().unwrap();
    assert!(win::writers(&f.reopen().unwrap()).contains(&std::process::id()));
    assert!(win::agents(&HashMap::new()).unwrap().is_empty());
    assert!(now_ms() > 0);
}

#[test]
fn interactive_codex_sources_count_once_and_headless_requests_are_excluded() {
    let db = Store::memory().unwrap();
    for (i, source) in ["cli", "vscode", "exec"].iter().enumerate() {
        let mut reader = Events::session(Provider::Codex, START, &i.to_string(), true);
        feed(
            &mut reader,
            &db,
            json!({"type":"session_meta","payload":{"source":source}}),
        );
        feed(&mut reader, &db, event("task_started"));
        feed(&mut reader, &db, count(50));
        feed(&mut reader, &db, event("task_complete"));
    }
    let all = db.scoped_report(7, START + 3000, true).unwrap();
    assert_eq!((all.tasks, all.external, all.summary.tokens), (2, 2, 120));
    assert_eq!(db.report(7, START + 3000).unwrap().tasks, 0);
}
