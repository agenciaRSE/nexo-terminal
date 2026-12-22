//! Manual smoke test helper, not part of Nexo. Run a COPY as codex.exe or
//! claude.exe with isolated profile directories in a debug terminal.
use serde_json::{Value, json};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, BufRead, Write},
    path::PathBuf,
    process,
};
use time::OffsetDateTime;

fn stamp() -> String {
    let t = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        t.year(),
        t.month() as u8,
        t.day(),
        t.hour(),
        t.minute(),
        t.second(),
        t.millisecond()
    )
}
fn send(path: &std::path::Path, mut row: Value) {
    row["timestamp"] = json!(stamp());
    let mut f = OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    writeln!(f, "{row}").unwrap();
    f.flush().unwrap();
}
fn main() {
    let root = PathBuf::from(env::var_os("NEXO_QA_HOME").expect("Use a separate test profile"));
    let codex = env::current_exe().unwrap().file_stem().unwrap() == "codex";
    let profile = root.join(if codex { "codex" } else { "claude" });
    let pid = process::id();
    let t = OffsetDateTime::now_utc();
    let ms = (t.unix_timestamp_nanos() / 1_000_000) as u64;
    // `claude --resume <id>` and `codex resume <id>` continue the same session.
    let args: Vec<_> = env::args().skip(1).collect();
    let id = match args.as_slice() {
        [verb, id] if verb.ends_with("resume") => id.clone(),
        _ => format!("{:08x}-{:04x}-7777-8888-{:012x}", ms >> 16, ms & 65535, pid),
    };
    let cwd = env::current_dir().unwrap().to_string_lossy().into_owned();
    let name = if codex {
        "Revisar el flujo de permisos en Windows y probar los atajos"
    } else {
        "Comparar diseños de la portada"
    };
    let mut _marker = None;
    let log = if codex {
        let day = profile.join(format!(
            "sessions/{:04}/{:02}/{:02}",
            t.year(),
            t.month() as u8,
            t.day()
        ));
        fs::create_dir_all(&day).unwrap();
        let locks = profile.join("thread-writer-locks");
        fs::create_dir_all(&locks).unwrap();
        _marker = Some(fs::File::create(locks.join(format!("{id}.lock"))).unwrap());
        send(
            &profile.join("session_index.jsonl"),
            json!({"id":id,"thread_name":name}),
        );
        let f = day.join(format!("rollout-2026-01-01-{id}.jsonl"));
        send(
            &f,
            json!({"type":"session_meta","payload":{"source":"cli"}}),
        );
        send(
            &f,
            json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"test"}}),
        );
        send(
            &f,
            json!({"type":"turn_context","payload":{"model":"gpt-fixture"}}),
        );
        f
    } else {
        let sessions = profile.join("sessions");
        let project = profile
            .join("projects")
            .join(cwd.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&sessions).unwrap();
        fs::write(
            sessions.join(format!("{pid}.json")),
            json!({"pid":pid,"sessionId":id,"cwd":cwd,"kind":"interactive","name":name})
                .to_string(),
        )
        .unwrap();
        let f = project.join(format!("{id}.jsonl"));
        send(
            &f,
            json!({"type":"user","message":{"content":"private test input"}}),
        );
        f
    };
    // Same status that Claude Code publishes, and the title that Codex uses.
    let status = |value: &str, reason: Option<&str>| {
        if !codex {
            fs::write(
                profile.join(format!("sessions/{pid}.json")),
                json!({"pid":pid,"sessionId":id,"cwd":cwd,"kind":"interactive","name":name,"status":value,"waitingFor":reason}).to_string(),
            )
            .unwrap();
        } else if value == "waiting" {
            print!("\x1b]0;[ ! ] Action Required | nexo\x07");
        } else {
            print!("\x1b]0;nexo\x07");
        }
    };
    status("busy", None);
    println!("NEXOCOPY123");
    println!("READY {id}");
    let mut n = 0;
    for line in io::stdin().lock().lines().map_while(Result::ok) {
        let cmd = line.trim();
        if cmd == "quit" {
            break;
        }
        match cmd {
            "ask" => status("waiting", Some("permission prompt")),
            "menu" => status("waiting", Some("dialog open")),
            "finish" => status("idle", None),
            _ => status("busy", None),
        }
        if matches!(cmd, "ask" | "menu" | "answer") {
            println!("OK {cmd}");
            continue;
        }
        if cmd == "next" && !codex {
            send(
                &log,
                json!({"type":"user","message":{"content":"private test input"}}),
            );
            continue;
        }
        if cmd == "rename" && codex {
            send(
                &profile.join("session_index.jsonl"),
                json!({"id":id,"thread_name":"Corregir los atajos"}),
            );
        } else if cmd == "next" && codex {
            send(
                &log,
                json!({"type":"event_msg","payload":{"type":"task_started","turn_id":"test2"}}),
            );
        } else if cmd == "finish" && codex {
            send(
                &log,
                json!({"type":"event_msg","payload":{"type":"task_complete"}}),
            );
        } else if codex {
            n += 1;
            send(
                &log,
                json!({"type":"token_usage_record","payload":{"turn_token_usage":{"input_tokens":100*n,"cached_input_tokens":50,"output_tokens":5*n}}}),
            );
        } else {
            n += 1;
            let stop = if cmd == "finish" {
                "end_turn"
            } else {
                "tool_use"
            };
            send(
                &log,
                json!({"type":"assistant","message":{"id":n.to_string(),"model":"claude-fixture","stop_reason":stop,"usage":{"input_tokens":7,"cache_read_input_tokens":3,"output_tokens":2}}}),
            );
        }
        println!("OK {n}");
    }
}
