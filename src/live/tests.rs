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
    assert!(win::agents(&HashMap::new()).unwrap().agents.is_empty());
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

#[test]
fn agy_renames_only_the_owned_pane() -> anyhow::Result<()> {
    use rusqlite::Connection;
    use std::{env, fs, process};

    const OWN: &str = "11111111-2222-4333-8444-555555555555";
    const OTHER: &str = "aaaaaaaa-bbbb-4ccc-8ddd-eeeeeeeeeeee";
    // The monitor also opens every marker. Keep the actual owner in a separate
    // process and scope all profile overrides to the child running the monitor.
    let Ok(owner) = env::var("NEXO_TEST_AGY_PID") else {
        let root = tempfile::tempdir()?;
        let home = root.path().join("gemini/antigravity-cli");
        fs::create_dir_all(home.join("presence"))?;
        let lock = File::create_new(home.join(format!("presence/{OWN}.lock")))?;
        lock.lock()?;
        let child = process::Command::new(env::current_exe()?)
            .args(["--exact", "live::tests::agy_renames_only_the_owned_pane"])
            .env("NEXO_TEST_AGY_PID", process::id().to_string())
            .env("NEXO_QA_HOME", root.path())
            .env_remove("NEXO_QA_LOCAL_HISTORY")
            .env("ANTIGRAVITY_CLI_HOME", &home)
            .output()?;
        assert!(
            child.status.success() && home.join("conversation_summaries.db").is_file(),
            "{}{}",
            String::from_utf8_lossy(&child.stdout),
            String::from_utf8_lossy(&child.stderr)
        );
        return Ok(());
    };

    let home = PathBuf::from(env::var_os("NEXO_QA_HOME").unwrap()).join("gemini/antigravity-cli");
    let agent = AgentProcess {
        pid: owner.parse()?,
        pane: 7,
        provider: Provider::Antigravity,
        since: START - 1000,
    };
    let lock = File::open(home.join(format!("presence/{OWN}.lock")))?;
    assert!(win::writers(&lock).contains(&agent.pid));
    fs::write(home.join(format!("presence/{OTHER}.lock")), b"")?;
    fs::create_dir(home.join("conversations"))?;
    let summaries = Connection::open(home.join("conversation_summaries.db"))?;
    summaries.execute_batch(
        "PRAGMA journal_mode=WAL;
         CREATE TABLE conversation_summaries(
             conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT, nesting_depth INTEGER,
             parent_conversation_id TEXT, workspace_uris TEXT, status TEXT, not_fully_idle INTEGER
         );",
    )?;
    for (id, title) in [(OWN, ""), (OTHER, "PRIVADO ajeno")] {
        summaries.execute(
            "INSERT INTO conversation_summaries VALUES(?,?,'PRIVADO preview',0,NULL,'[]','CASCADE_RUN_STATUS_IDLE',0)",
            (id, title),
        )?;
        // Protobuf fixtures: a user step at START, then 7 input and 3 output tokens.
        Connection::open(home.join(format!("conversations/{id}.db")))?.execute_batch(
            "CREATE TABLE steps(idx INTEGER,step_type INTEGER,status INTEGER,metadata BLOB);
             INSERT INTO steps VALUES(0,14,3,X'0A0608A09C90CD06'),(1,15,3,X'4A0410071803');",
        )?;
    }

    let db = Store::memory()?;
    let mut monitor = Monitor::default();
    let found = || Discovery {
        agents: vec![agent],
        clients: BTreeMap::from([(agent.pane, Client::Provider(agent.provider))]),
    };
    let initial = monitor.poll(found(), &db).expect("completed agy turn");
    assert!(!serde_json::to_string(&initial)?.contains("PRIVADO"));
    let before = db.report(7, START + 3000)?;
    assert_eq!(
        (before.tasks, before.summary.ok, before.summary.tokens),
        (1, 1, 10)
    );
    let before = serde_json::to_string(&before)?;
    assert!(!before.contains("PRIVADO"));
    for title in ["Plan de pruebas", "Revisión final"] {
        // Only the shared summary changes. The completed turn stays untouched.
        summaries.execute(
            "UPDATE conversation_summaries SET title=? WHERE conversation_id=?",
            (title, OWN),
        )?;
        let snapshot = monitor.poll(found(), &db).expect("agy title changed");
        assert_eq!(snapshot.sessions[&agent.pane].as_ref().unwrap().id, OWN);
        assert_eq!(
            snapshot.titles,
            BTreeMap::from([(agent.pane, title.to_owned())])
        );
        assert!(monitor.poll(found(), &db).is_none());
        assert_eq!(serde_json::to_string(&db.report(7, START + 3000)?)?, before);
    }
    assert!(
        monitor
            .poll(Discovery::default(), &db)
            .unwrap()
            .titles
            .is_empty()
    );
    assert_eq!(serde_json::to_string(&db.report(7, START + 3000)?)?, before);
    Ok(())
}

#[test]
fn a_finished_turn_is_reported_once_and_open_turns_are_active() {
    let db = Store::memory().unwrap();
    let mut e = Events::new(Provider::Codex, START);
    feed(&mut e, &db, event("task_started"));
    assert!(e.active() && e.notify("", 4).is_empty());
    let mut named = Events::session(Provider::Codex, START, "test", false);
    for kind in ["task_complete", "turn_failed", "turn_aborted"] {
        feed(&mut named, &db, event("task_started"));
        feed(&mut named, &db, event(kind));
    }
    let ended = named.notify("", 4);
    assert_eq!(
        ended.iter().map(|e| (e.pane, e.status)).collect::<Vec<_>>(),
        [(4, Status::Ok), (4, Status::Error), (4, Status::Cancelled)]
    );
    assert!(!named.active() && named.notify("", 4).is_empty());
    // A split pane with two journals shows the most urgent state.
    let mut s = Snapshot::default();
    for a in [Activity::Waiting, Activity::Working, Activity::Idle] {
        s.observe(4, a);
    }
    assert_eq!(s.activity[&4], Activity::Waiting);
    // Two different conversations in one pane cannot be resumed safely.
    let session = |id: &str| Conversation {
        provider: Provider::Codex,
        id: id.into(),
        cwd: None,
    };
    for (id, known) in [("a", true), ("a", true), ("b", false), ("a", false)] {
        s.owns(4, session(id));
        assert_eq!(s.sessions[&4].is_some(), known);
    }
}
