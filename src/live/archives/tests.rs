use super::*;
use crate::analytics::Status;
use rusqlite::Connection;
use serde_json::json;
use std::{fs, io::Write};

fn fixture(dir: &Path, file: &str, data: &str) -> PathBuf {
    let path = dir.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, data).unwrap();
    path
}
fn opencode(dir: &Path) -> Connection {
    let db = Connection::open(fixture(dir, "opencode.db", "")).unwrap();
    db.execute_batch("CREATE TABLE session_v2(id TEXT, parent_id TEXT, directory TEXT,time_updated INTEGER);
      CREATE TABLE session_message(id TEXT,session_id TEXT,type TEXT,seq INTEGER,time_created INTEGER,time_updated INTEGER,data TEXT);").unwrap();
    db
}

#[test]
fn active_opencode_db_is_read_only_scoped_and_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    let db = opencode(dir.path());
    db.execute_batch("PRAGMA journal_mode=WAL;").unwrap();
    let now = now_ms();
    for (id, parent, cwd) in [
        ("ses_user", None, "C:/dev/project"),
        ("ses_child", Some("ses_user"), "C:/dev/project"),
        ("ses_headless", None, "C:/Temp/nexo-agent-9hH2dX"),
    ] {
        db.execute(
            "INSERT INTO session_v2 VALUES(?,?,?,?)",
            (id, parent, cwd, now),
        )
        .unwrap();
        for (seq, kind, data) in [
            (0, "user", json!({"text":"never export this"})),
            (
                1,
                "assistant",
                json!({"model":{"providerID":"ollama","id":"qwen3:4b"},"finish":"tool-calls","tokens":{"input":10,"cache":{"read":40,"write":2},"output":8,"reasoning":3}}),
            ),
            (
                2,
                "assistant",
                json!({"model":{"providerID":"ollama","id":"qwen3:4b"},"finish":"stop","tokens":{"input":22,"output":4},"cost":0.001}),
            ),
            (3, "idle", json!({"outcome":"succeeded"})),
        ] {
            let at = now - 3000 + seq * 1000;
            db.execute(
                "INSERT INTO session_message VALUES(?,?,?,?,?,?,?)",
                (
                    format!("msg_{id}_{seq}"),
                    id,
                    kind,
                    seq,
                    at,
                    at,
                    data.to_string(),
                ),
            )
            .unwrap();
        }
    }
    let file = dir.path().join("opencode.db");
    let store = Store::memory().unwrap();
    let before = fs::read(&file).unwrap();
    for _ in 0..2 {
        let mut archive = Archives::default();
        archive.refresh(&store, vec![(Kind::OpenCode, file.clone())]);
        let r = store.scoped_report(7, now, true).unwrap();
        assert_eq!(
            (r.external, r.tasks, r.summary.tokens, r.summary.cached),
            (1, 1, 89, 40)
        );
        assert_eq!(r.models[0].name, "ollama/qwen3:4b");
        assert_eq!(r.providers[0].name, "opencode");
        assert!(!r.csv().contains("never export"));
        assert_eq!(store.report(7, now).unwrap().tasks, 0);
    }
    assert_eq!(fs::read(file).unwrap(), before);
    store.clear().unwrap();
    Archives::default().refresh(
        &store,
        vec![(Kind::OpenCode, dir.path().join("opencode.db"))],
    );
    assert_eq!(store.scoped_report(7, now, true).unwrap().tasks, 0);
}

#[test]
fn kimi_wire_counts_steps_not_duplicated_snapshots_or_subagents() {
    let dir = tempfile::tempdir().unwrap();
    let now = now_ms();
    let path = fixture(dir.path(), "session_demo/agents/main/wire.jsonl", "");
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    for row in [
        json!({"type":"turn.prompt","agentId":"main","time":now-4000,"turnId":1,"input":"secret"}),
        json!({"type":"usage.record","agentId":"main","time":now-3000,"model":"kimi-k2.5","usageScope":"turn","usage":{"inputOther":31,"inputCacheRead":8,"inputCacheCreation":2,"output":7}}),
        json!({"type":"usage.record","agentId":"nested","time":now-2500,"model":"other","usage":{"inputOther":999,"output":9}}),
        json!({"type":"context.append_loop_event","time":now-2000,"event":{"usage":{"inputOther":31,"output":7}}}),
        json!({"type":"turn.ended","time":now-1000,"reason":"completed","durationMs":2800}),
        json!({"type":"turn.prompt","time":now-900,"turnId":2}),
        json!({"type":"turn.ended","time":now-800,"reason":"cancelled"}),
    ] {
        writeln!(file, "{row}").unwrap();
    }
    file.write_all(br#"{"type":"turn.prompt","time":"#).unwrap();
    let db = Store::memory().unwrap();
    let mut scan = Archives::default();
    for _ in 0..2 {
        scan.refresh(&db, vec![(Kind::Kimi, path.clone())]);
    }
    let report = db.scoped_report(7, now, true).unwrap();
    assert_eq!(
        (report.tasks, report.summary.ok, report.summary.cancelled),
        (2, 1, 1)
    );
    assert_eq!(
        (
            report.summary.measured,
            report.summary.tokens,
            report.summary.mean_ms
        ),
        (1, 48, 2800)
    );
    assert!(!report.csv().contains("secret"));
    fixture(
        dir.path(),
        "session_demo/state.json",
        r#"{"cwd":"C:\\Temp\\nexo-agent-abc123"}"#,
    );
    // The client may finish writing the session metadata after the journal.
    scan.refresh(&db, vec![(Kind::Kimi, path)]);
    assert_eq!(db.scoped_report(7, now, true).unwrap().tasks, 0);
}

#[test]
fn legacy_opencode_counts_one_user_turn_across_tool_calls_and_skips_corrupt_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "opencode.db", "");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE session(id TEXT, parent_id TEXT, directory TEXT);
         CREATE TABLE message(id TEXT, session_id TEXT, time_created INTEGER, time_updated INTEGER, data TEXT);
         INSERT INTO session VALUES('ses_a',NULL,'C:/dev');
         INSERT INTO session VALUES('ses_b','ses_a','C:/dev');",
    ).unwrap();
    let at = now_ms() - 10_000;
    for session in ["ses_a", "ses_b"] {
        for (i, data) in [
            json!({"role":"user","text":"private"}).to_string(),
            json!({"role":"assistant","modelID":"qwen","providerID":"local","finish":"tool-calls",
              "tokens":{"input":10,"output":4,"cache":{"read":6}}})
            .to_string(),
            "{".into(),
            json!({"role":"assistant","modelID":"qwen","providerID":"local","finish":"stop",
              "time":{"completed":at+3500},"tokens":{"input":15,"output":6}})
            .to_string(),
            json!({"role":"user"}).to_string(),
            json!({"role":"assistant","error":{"name":"MessageAbortedError"}}).to_string(),
        ]
        .into_iter()
        .enumerate()
        {
            let stamp = at + i as i64 * 1000;
            db.execute(
                "INSERT INTO message VALUES(?,?,?,?,?)",
                (i as i64, session, stamp, stamp, data),
            )
            .unwrap();
        }
    }
    let store = Store::memory().unwrap();
    Archives::default().refresh(&store, vec![(Kind::OpenCode, path)]);
    let report = store.scoped_report(7, now_ms(), true).unwrap();
    assert_eq!(
        (report.tasks, report.summary.ok, report.summary.cancelled),
        (2, 1, 1)
    );
    assert_eq!((report.summary.tokens, report.summary.mean_ms), (41, 3500));
    assert!(report.models.iter().any(|g| g.name == "local/qwen"));
    assert!(!report.csv().contains("private"));
}

#[test]
fn appended_deepseek_frames_do_not_lose_the_previous_snapshot_on_partial_writes() {
    use ruzstd::encoding::{CompressionLevel, compress_to_vec};
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "demo/session.v4.jsonl.zstd", "");
    let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
    let db = Store::memory().unwrap();
    let mut scan = Archives::default();
    let mut count = || {
        scan.refresh(&db, vec![(Kind::DeepSeek, path.clone())]);
        db.scoped_report(7, now_ms(), true).unwrap().summary.ok
    };
    let frame = |at: i64| {
        let text = format!(
            "{}\n{}\n",
            json!({"time":at,"type":"turn/start"}),
            json!({"time":at+400,"type":"turn/end","data":{"reason":{"kind":"completed"}}})
        );
        compress_to_vec(text.as_bytes(), CompressionLevel::Fastest)
    };
    file.write_all(&frame(now_ms() - 5000)).unwrap();
    assert_eq!(count(), 1);
    let second = frame(now_ms() - 2000);
    file.write_all(&second[..4]).unwrap();
    assert_eq!(count(), 1);
    file.write_all(&second[4..]).unwrap();
    assert_eq!(count(), 2);
}

#[test]
fn warp_unknown_times_never_bias_latency_or_count_as_zero_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let path = fixture(dir.path(), "warp.sqlite", "");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(r#"CREATE TABLE ai_queries(id INTEGER,exchange_id TEXT, start_ts TEXT, output_status TEXT,model_id TEXT,working_directory TEXT);
       INSERT INTO ai_queries VALUES(1,'ex1',datetime('now','-15 minutes'),'"Completed"','model-a','C:/dev');
       INSERT INTO ai_queries VALUES(2,'ex2',datetime('now','-10 minutes'),'"Cancelled"','model-a','C:/dev');
       INSERT INTO ai_queries VALUES(3,'ex3',datetime('now','-95 days'),'"Completed"','old','C:/dev');"#).unwrap();
    let store = Store::memory().unwrap();
    Archives::default().refresh(&store, vec![(Kind::Warp, path)]);
    let report = store.scoped_report(90, now_ms(), true).unwrap();
    assert_eq!(
        (report.tasks, report.summary.cancelled, report.summary.ok),
        (2, 1, 1)
    );
    assert_eq!((report.summary.measured, report.summary.timed), (0, 0));
    assert!(report.csv().contains(";2;1;0;1;;;0;"));
}

#[test]
fn local_models_skip_edits_and_never_report_generated_steps_as_tokens() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let now = now_ms();
    let stamp: String = Connection::open_in_memory()
        .unwrap()
        .query_row(
            "SELECT strftime('%Y%m%d-%H%M%S','now','localtime','-1 minute')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let local = fixture(
        root,
        &format!("{stamp}-web-abcdef/encargo.txt"),
        "Test\n\nprivate\n\nCodigo · papel\nTiempo total  69.3 s\nEntrada  600 tokens\nSalida  1335 pasos de generación\n",
    );
    let older = fixture(
        root,
        &format!("{stamp}-old-234f18/encargo.txt"),
        "Test\n\nprivate\n\nBosque · Qwen4 35B-A3B · nota\nextra\n\nMétricas\nTiempo total  78,3 s\nEntrada  366 tokens\nSalida  2.147 pasos de generación\nVelocidad de generación  52,41 tokens/s\nFin\n",
    );
    let edit = fixture(
        root,
        &format!("{stamp}-edit-123abc/encargo.txt"),
        "Private\n\nBloque · Texto\nProyecto anterior  abc\n",
    );
    let lm=fixture(root,"1600000000000.conversation.json",&json!({"messages":[{"currentlySelected":1,"versions":[
        {"role":"assistant","createdAt":now-1000,"steps":[{"genInfo":{"identifier":"old"}}]},
        {"role":"assistant","steps":[{"stepIdentifier":format!("{}-0.1",now-900),"genInfo":{"indexedModelIdentifier":"test/my-model","stats":{"promptTokensCount":30,"predictedTokensCount":82}}}]}
    ]}]}).to_string());
    let ollama = fixture(root, "db.sqlite", "");
    let db = Connection::open(&ollama).unwrap();
    db.execute_batch("CREATE TABLE messages(id INTEGER,chat_id TEXT,role TEXT,model_name TEXT,stream INTEGER,created_at TEXT,updated_at TEXT);
        INSERT INTO messages VALUES(1,'chat','user','',0,datetime('now','-50 seconds'),NULL);
        INSERT INTO messages VALUES(2,'chat','assistant','llama3:8b',0,datetime('now','-49 seconds'),datetime('now','-45 seconds'));").unwrap();
    let store = Store::memory().unwrap();
    Archives::default().refresh(
        &store,
        vec![
            (Kind::Devia, local),
            (Kind::Devia, older),
            (Kind::Devia, edit),
            (Kind::LmStudio, lm),
            (Kind::Ollama, ollama),
        ],
    );
    let r = store.scoped_report(7, now_ms(), true).unwrap();
    assert_eq!(
        (
            r.tasks,
            r.summary.timed,
            r.summary.measured,
            r.summary.tokens
        ),
        (4, 3, 1, 112)
    );
    assert!(r.models.iter().any(|g| g.name == "DevIA/Qwen4"));
    assert!(r.models.iter().any(|g| g.name == "llama3:8b"));
    assert!(!r.csv().contains("private"));
}

#[test]
fn legacy_kimi_and_deepseek_use_completed_turns_only() {
    let temp = tempfile::tempdir().unwrap();
    let at = now_ms() - 5000;
    let kimi=fixture(temp.path(),"kid/wire.jsonl",&[("TurnBegin",json!({})),("StatusUpdate",json!({"message_id":"a","token_usage":{"input_other":3,"output":4,"input_cache_read":2}})),("TurnEnd",json!({}))]
        .iter().enumerate().map(|(i,(key,data))|format!("{}\n",json!({"timestamp":(at+i as i64*1000) as f64/1000.,"message":{"type":key,"payload":data}}))).collect::<String>());
    let journal=[
        json!({"type":"session","cwd":"C:/test","delegationDepth":0}),
        json!({"type":"turn/start","time":at}),
        json!({"type":"request/context","time":at+500,"data":{"provider":"deepseek","model":"ds-test"}}),
        json!({"type":"assistant/message","time":at+800,"data":{"usage":{"inputTokens":10,"outputTokens":2,"cacheReadTokens":2}}}),
        json!({"type":"turn/end","time":at+1000,"data":{"reason":{"kind":"completed"}}}),
        json!({"type":"turn/start","time":at+2000})
    ].iter().map(|row|format!("{row}\n")).collect::<String>();
    let dsh = fixture(temp.path(), "session-dsh/session.v4.jsonl", &journal);
    let store = Store::memory().unwrap();
    Archives::default().refresh(&store, vec![(Kind::Kimi, kimi), (Kind::DeepSeek, dsh)]);
    let r = store.scoped_report(7, now_ms(), true).unwrap();
    assert_eq!((r.tasks, r.summary.ok, r.summary.tokens), (2, 2, 23));
    assert!(r.recent.iter().all(|m| m.status == Status::Ok));
    assert!(r.models.iter().any(|g| g.name == "deepseek/ds-test"));
}

#[test]
fn owner_proof_promotes_a_turn_not_a_whole_session() {
    use super::observed::{Binding, Observed};
    use crate::live::AgentProcess;
    let temp = tempfile::tempdir().unwrap();
    let db = Store::memory().unwrap();
    let at = now_ms() - 5000;
    let journal = fixture(
        temp.path(),
        "session_demo/agents/main/wire.jsonl",
        &format!(
            "{}\n{}\n{}\n",
            json!({"type":"turn.prompt","time":at-3000}),
            json!({"type":"turn.ended","time":at-2500,"reason":"completed"}),
            json!({"type":"turn.prompt","time":at})
        ),
    );
    let proc = AgentProcess {
        pid: std::process::id(),
        pane: 9,
        provider: Provider::Kimi,
        since: at - 2000,
    };
    let owner = || Binding {
        kind: Kind::Kimi,
        process: proc,
        path: journal.clone(),
    };
    let mut live = Observed::default();
    let mut external = Archives::default();
    let read = |ext: &mut Archives| ext.refresh(&db, vec![(Kind::Kimi, journal.clone())]);
    read(&mut external);
    live.update(vec![owner()], &[proc], &db);
    // The turn that ended before the first read is history, not news.
    assert!(live.ended.is_empty());
    assert_eq!(db.report(7, now_ms()).unwrap().summary.running, 1);
    let mut file = fs::OpenOptions::new().append(true).open(&journal).unwrap();
    writeln!(file,"{}",json!({"type":"usage.record","model":"test","time":at+500,"usage":{"inputOther":8,"output":2}})).unwrap();
    writeln!(
        file,
        "{}",
        json!({"type":"turn.ended","reason":"completed","time":at+1600})
    )
    .unwrap();
    read(&mut external);
    for _ in 0..2 {
        live.update(vec![owner()], &[proc], &db);
    }
    assert_eq!(live.ended.len(), 1);
    assert_eq!((live.ended[0].pane, live.ended[0].status), (9, Status::Ok));
    live.update(vec![], &[], &db);
    let all = db.scoped_report(7, now_ms(), true).unwrap();
    let ours = db.report(7, now_ms()).unwrap();
    assert_eq!((all.tasks, all.external, all.summary.tokens), (2, 1, 10));
    assert_eq!(
        (
            ours.tasks,
            ours.summary.running,
            ours.summary.ok,
            ours.summary.tokens
        ),
        (1, 0, 1, 10)
    );
    assert_eq!(ours.recent[0].origin, "terminal");
    db.clear().unwrap();
    live.update(vec![owner()], &[proc], &db);
    assert_eq!(db.report(7, now_ms()).unwrap().tasks, 0);
}

#[test]
fn journal_titles_use_only_explicit_main_session_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let kimi = fixture(
        root,
        "sessions/test/k1/agents/main/wire.jsonl",
        r#"{"input":"private"}"#,
    );
    let set = |state: serde_json::Value| {
        fixture(root, "sessions/test/k1/state.json", &state.to_string());
        journals::title(&kimi, Kind::Kimi)
    };
    assert_eq!(
        set(json!({"title":"initial","customTitle":"Nuevo título"})).as_deref(),
        Some("Nuevo título")
    );
    assert_eq!(
        set(json!({"customTitle":" ","title":"actual"})).as_deref(),
        Some("actual")
    );
    assert_eq!(
        set(json!({"customTitle":false,"title":"actual"})).as_deref(),
        Some("actual")
    );
    for state in [
        json!({"title":"child","parentId":"p"}),
        json!({"title":"internal","cwd":r"C:\Temp\nexo-agent-1223"}),
        json!({"input":"private","preview":"private"}),
    ] {
        assert!(set(state).is_none());
    }
    assert_eq!(
        set(json!({"title":"ñ".repeat(4096)}))
            .unwrap()
            .chars()
            .count(),
        1024
    );

    let dsh = fixture(root, "sessions/test/d1/session.v4.jsonl", "");
    let dlabel = |val: serde_json::Value| {
        let data = json!({"record":{"rows":{"title":{"val":val},"titleInput":{"val":"private"}}}});
        fixture(
            root,
            "storages/session_projcache/sessions/d1.json",
            &data.to_string(),
        );
        journals::title(&dsh, Kind::DeepSeek)
    };
    assert!(dlabel(json!(null)).is_none());
    assert_eq!(dlabel(json!("uno")).as_deref(), Some("uno"));
    assert_eq!(dlabel(json!({"title":"dos"})).as_deref(), Some("dos"));
    fixture(root, "sessions/test/d1/state.json", r#"{"parentId":"p"}"#);
    assert!(dlabel(json!("child")).is_none());
}

#[test]
fn conflicting_journals_do_not_rename_the_same_pane() {
    use crate::live::{AgentProcess, Client, Snapshot};
    use observed::Binding;
    let dir = tempfile::tempdir().unwrap();
    let make = |id: &str| {
        let root = dir.path().join(id);
        fixture(&root, "state.json", &json!({"title":id}).to_string());
        Binding {
            kind: Kind::Kimi,
            process: AgentProcess {
                pid: 77,
                provider: Provider::Kimi,
                pane: 4,
                since: 123,
            },
            path: fixture(&root, "agents/main/wire.jsonl", ""),
        }
    };
    let sources = [make("a"), make("b"), make("c")];
    let mut snap = Snapshot::default();
    observed::labels(&sources, &mut snap);
    assert_eq!(snap.clients[&4], Client::Provider(Provider::Kimi));
    assert!(snap.titles.is_empty());
    let mut snap = Snapshot::default();
    snap.clients.insert(4, Client::Provider(Provider::Codex));
    observed::labels(&sources[..1], &mut snap);
    assert!(snap.titles.is_empty());
    assert_eq!(snap.clients[&4], Client::Provider(Provider::Codex));
}
