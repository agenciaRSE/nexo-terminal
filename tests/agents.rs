use nexo_terminal::{
    agents::{Agents, Event},
    analytics::{Status, Store, now_ms},
    providers::Catalog,
    router::*,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

fn read_request(s: &TcpStream) -> (String, Vec<u8>) {
    let mut read = BufReader::new(s);
    let mut path = String::new();
    read.read_line(&mut path).unwrap();
    let mut len = 0;
    loop {
        let mut line = String::new();
        read.read_line(&mut line).unwrap();
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some(size) = line.to_lowercase().strip_prefix("content-length: ") {
            len = size.trim().parse().unwrap()
        }
    }
    let mut body = vec![0; len];
    read.read_exact(&mut body).unwrap();
    (path, body)
}
fn respond(s: &mut TcpStream, body: &str) {
    write!(s,"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    for piece in body.as_bytes().chunks(7) {
        s.write_all(piece).unwrap()
    }
}

fn metadata(server: &TcpListener, changed: bool) {
    let (mut con, _) = server.accept().unwrap();
    let (path, body) = read_request(&con);
    assert!(path.starts_with("POST /api/show "));
    let input: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(input.as_object().unwrap().len(), 1);
    let name = input["model"].as_str().unwrap();
    let details = if changed || name == "alias" {
        json!({"capabilities":["completion"], "remote_host":"https://example.org"})
    } else if name == "vector" {
        json!({"capabilities":["embedding"]})
    } else if name == "quantized" {
        json!({"capabilities":["completion","thinking"], "details":{"parameter_size":"32.0B"}})
    } else {
        json!({"capabilities":["completion"]})
    };
    respond(&mut con, &details.to_string());
}

#[tokio::test]
async fn catalog_drops_remote_aliases_embeddings_and_duplicates_before_routing() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let job = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        read_request(&s);
        respond(
            &mut s,
            r#"{"models":[{"name":"vector"},{"name":"alias"},{"name":"quantized","size":2100000000},{"name":"quantized"}]}"#,
        );
        for _ in 0..3 {
            metadata(&server, false);
        }
    });
    let c = Catalog::local(port).await;
    assert_eq!(
        c.models,
        vec![Model::new(Provider::Ollama, "quantized", Tier::Deep)]
    );
    job.join().unwrap();
}

#[tokio::test]
async fn rechecks_local_capability_before_sharing_a_message() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let job = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        read_request(&s);
        respond(
            &mut s,
            r#"{"models":[{"name":"test:7b","size":5000000000}]}"#,
        );
        metadata(&server, false);
        metadata(&server, true);
    });
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), Catalog::local(port).await);
    let result = runner
        .run(
            19,
            Request::new("QA private input"),
            &["ollama:test:7b".into()],
            |_| {},
        )
        .await
        .unwrap();
    assert_eq!(result, Status::Error);
    assert_eq!(store.report(7, now_ms()).unwrap().summary.errors, 1);
    job.join().unwrap();
}

fn setup(server: TcpListener, count: usize) -> std::thread::JoinHandle<Vec<Value>> {
    std::thread::spawn(move || {
        let mut responses = Vec::new();
        let (mut con, _) = server.accept().unwrap();
        let (path, _) = read_request(&con);
        assert!(path.starts_with("GET /api/tags "));
        respond(&mut con,&json!({"models":[{"name":"lab:1b","size":800000000},{"name":"lab:32b","size":20000000000_u64},{"name":"remote:cloud","remote_host":"https://example.org"},{"name":"--evil"}]}).to_string());
        metadata(&server, false);
        metadata(&server, false);
        for i in 0..count {
            metadata(&server, false);
            let (mut s, _) = server.accept().unwrap();
            let (path, body) = read_request(&s);
            assert!(path.starts_with("POST /api/chat "));
            let v: Value = serde_json::from_slice(&body).unwrap();
            responses.push(v);
            let start = json!({"message":{"content":"Prueba ñ "},"done":false});
            let end = json!({"message":{"content":i.to_string()},"prompt_eval_count":24,"eval_count":9,"done":true});
            respond(&mut s, &format!("{start}\n{end}\n"));
        }
        responses
    })
}
#[tokio::test]
async fn runs_two_real_http_steps_using_only_explicit_text_and_records_usage() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let requests = setup(server, 2);
    let catalog = Catalog::local(port).await;
    assert_eq!(catalog.models.len(), 2);
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), catalog);
    let mut req = Request::new("Dame un comando para mostrar archivos");
    req.context = "mi muestra".into();
    req.review = true;
    let mut events = vec![];
    let result = runner
        .run(
            44,
            req,
            &["ollama:lab:1b".into(), "ollama:lab:32b".into()],
            |e| events.push(e),
        )
        .await
        .unwrap();
    assert_eq!(result, Status::Ok);
    let text = events
        .iter()
        .filter_map(|e| {
            if let Event::Text { delta } = e {
                Some(delta.as_str())
            } else {
                None
            }
        })
        .collect::<String>();
    assert_eq!(text, "Prueba ñ 0Prueba ñ 1");
    let received = requests.join().unwrap();
    assert_eq!(received[0]["model"], "lab:1b");
    assert_eq!(received[1]["model"], "lab:32b");
    assert!(received[0].to_string().contains("mi muestra"));
    assert!(received[1].to_string().contains("Prueba ñ 0"));
    let report = store.report(7, now_ms()).unwrap();
    assert_eq!(report.tasks, 1);
    assert_eq!(report.summary.tokens, 66);
    assert_eq!(report.summary.ok, 2);
}

#[tokio::test]
async fn cancel_drops_the_active_request_without_calling_the_reviewer() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let job = std::thread::spawn(move || {
        let (mut s, _) = server.accept().unwrap();
        read_request(&s);
        respond(
            &mut s,
            r#"{"models":[{"name":"test:7b","size":5000000000}]}"#,
        );
        metadata(&server, false);
        metadata(&server, false);
        let (s, _) = server.accept().unwrap();
        read_request(&s);
        std::thread::sleep(Duration::from_millis(500));
    });
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), Catalog::local(port).await);
    let mut req = Request::new("test");
    req.review = true;
    let keys = vec!["ollama:test:7b".into(); 2];
    let (result, _) = tokio::join!(runner.run(10, req, &keys, |_| {}), async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        runner.cancel(10)
    });
    assert_eq!(result.unwrap(), Status::Cancelled);
    let r = store.report(7, now_ms()).unwrap();
    assert_eq!((r.summary.calls, r.summary.cancelled), (1, 1));
    job.join().unwrap();
}

#[tokio::test]
async fn blocks_a_changed_destination_before_running_any_provider() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let requests = setup(server, 0);
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), Catalog::local(port).await);
    assert!(
        runner
            .run(99, Request::new("pwd"), &["claude:opus".into()], |_| {})
            .await
            .is_err()
    );
    assert_eq!(store.report(7, now_ms()).unwrap().summary.calls, 0);
    requests.join().unwrap();
}

fn comparison() -> nexo_terminal::agents::Comparison {
    serde_json::from_value(json!({
        "prompt": "Crea un proyecto de prueba\ncon Unicode ñ",
        "context": "Mismo contexto",
        "shell": "PowerShell",
        "provider": "ollama",
        "output": "project",
        "sessions": [
            {"id": 40, "agent": "code", "model": "ollama:lab:1b"},
            {"id": 41, "agent": "code", "model": "ollama:lab:32b"}
        ]
    }))
    .unwrap()
}

#[tokio::test]
async fn comparison_sends_the_same_input_concurrently_and_keeps_both_projects_separate() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let requests = std::thread::spawn(move || {
        let (mut con, _) = server.accept().unwrap();
        read_request(&con);
        respond(
            &mut con,
            r#"{"models":[{"name":"lab:1b"},{"name":"lab:32b"}]}"#,
        );
        metadata(&server, false);
        metadata(&server, false);
        let mut chats = vec![];
        // Withhold all completions until both providers have received their input.
        for _ in 0..4 {
            let (mut s, _) = server.accept().unwrap();
            let (path, body) = read_request(&s);
            if path.starts_with("POST /api/show ") {
                respond(&mut s, r#"{"capabilities":["completion"]}"#);
            } else {
                assert!(path.starts_with("POST /api/chat "));
                let v: Value = serde_json::from_slice(&body).unwrap();
                chats.push((s, v));
            }
        }
        assert_eq!(chats.len(), 2);
        assert_eq!(chats[0].1["messages"], chats[1].1["messages"]);
        let input = chats[0].1["messages"][0]["content"].as_str().unwrap();
        assert!(input.contains("<<<NEXO_FILE"));
        let payload: Value =
            serde_json::from_str(input.split_once("\nEntrada JSON:\n").unwrap().1).unwrap();
        assert_eq!(payload["tarea"], comparison().prompt);
        assert_eq!(payload["adjunto"], "Mismo contexto");
        assert_eq!(payload["conversacion"], json!([]));
        assert!(payload["respuesta_candidata"].is_null());
        for (mut s, v) in chats.into_iter().rev() {
            let model = v["model"].as_str().unwrap();
            let body = format!("<<<NEXO_FILE index.html>>>\n{model}\n<<<NEXO_END>>>");
            respond(&mut s,&json!({"message":{"content":body},"done":true,"prompt_eval_count":24,"eval_count":9}).to_string());
        }
    });
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), Catalog::local(port).await);
    let events = std::sync::Mutex::new(Vec::new());
    tokio::time::timeout(
        Duration::from_secs(8),
        runner.compare(comparison(), |id, e| events.lock().unwrap().push((id, e))),
    )
    .await
    .unwrap()
    .unwrap();
    requests.join().unwrap();
    let events = events.into_inner().unwrap();
    for (id, name) in [(40, "lab:1b"), (41, "lab:32b")] {
        let session = events
            .iter()
            .filter(|(i, _)| *i == id)
            .map(|(_, e)| e)
            .collect::<Vec<_>>();
        assert!(matches!(session.last(), Some(Event::End)));
        assert!(session.iter().any(
            |e| matches!(e,Event::Project{project} if project.files[0].content==format!("{name}\n"))
        ));
        let task = session
            .iter()
            .find_map(|e| match e {
                Event::Finish {
                    task,
                    status: Status::Ok,
                    ..
                } => *task,
                _ => None,
            })
            .unwrap();
        runner.rate(task, Agent::Code, Some(id == 40)).unwrap();
    }
    let report = store.report(7, now_ms()).unwrap();
    assert_eq!(
        (
            report.tasks,
            report.summary.ok,
            report.summary.helpful,
            report.summary.rated
        ),
        (2, 2, 1, 2)
    );
    assert_eq!(report.summary.tokens, 66);
}

#[tokio::test]
async fn comparison_rejects_bad_batches_before_contacting_even_the_first_provider() {
    let store = Arc::new(Store::memory().unwrap());
    let mut catalog = Catalog::default();
    catalog.models = vec![
        Model::new(Provider::Ollama, "lab:1b", Tier::Quick),
        Model::new(Provider::Ollama, "lab:32b", Tier::Deep),
    ];
    let runner = Agents::new(store.clone(), catalog);
    for case in 0..9 {
        let mut req = comparison();
        match case {
            0 => req.sessions[1].model = "ollama:missing".into(),
            1 => req.sessions[1].id = 40,
            2 => req.sessions[1].model = "ollama:lab:1b".into(),
            3 => req.provider = Some(Provider::Claude),
            4 => req.sessions.truncate(1),
            5 => req.retry = true,
            6 => req.prompt = "á".repeat(8193),
            7 => req.partial = Some("una línea\n".into()),
            _ => req.sessions.extend(
                comparison()
                    .sessions
                    .into_iter()
                    .chain(comparison().sessions),
            ),
        }
        let result = runner
            .compare(req, |_, _| panic!("rejected before dispatch"))
            .await;
        assert!(result.is_err());
    }
    assert_eq!(store.report(7, now_ms()).unwrap().summary.calls, 0);
}

#[tokio::test]
async fn cancelling_one_session_does_not_stop_its_peers_or_leak_data_into_a_retry() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let job = setup(server, 2);
    let store = Arc::new(Store::memory().unwrap());
    let runner = Agents::new(store.clone(), Catalog::local(port).await);
    let mut group = comparison();
    group.output = nexo_terminal::agents::Output::Answer;
    group.sessions[0].agent = Agent::Plan;
    group.sessions[0].model = "ollama:lab:32b".into();
    runner
        .compare(group, |id, e| {
            if id == 40 && matches!(e, Event::Start { .. }) {
                runner.cancel(id);
            }
            if let Event::Finish { status, .. } = e {
                assert_eq!(
                    status,
                    if id == 40 {
                        Status::Cancelled
                    } else {
                        Status::Ok
                    }
                );
            }
        })
        .await
        .unwrap();
    let mut retry = comparison();
    retry.sessions.truncate(1);
    retry.retry = true;
    retry.output = nexo_terminal::agents::Output::Answer;
    runner.compare(retry, |_, _| {}).await.unwrap();
    let reqs = job.join().unwrap();
    assert_eq!(reqs[0]["messages"], reqs[1]["messages"]);
    assert_eq!(reqs[0]["model"], "lab:32b");
    assert_eq!(reqs[1]["model"], "lab:1b");
    let stats = store.report(7, now_ms()).unwrap().summary;
    assert_eq!((stats.calls, stats.ok, stats.cancelled), (3, 2, 1));
}

#[tokio::test]
async fn a_cut_project_is_completed_with_its_continuation() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let job = std::thread::spawn(move || {
        let (mut con, _) = server.accept().unwrap();
        read_request(&con);
        respond(&mut con, r#"{"models":[{"name":"lab:1b"}]}"#);
        metadata(&server, false);
        loop {
            let (mut con, _) = server.accept().unwrap();
            let (path, body) = read_request(&con);
            if path.starts_with("POST /api/show ") {
                respond(&mut con, r#"{"capabilities":["completion"]}"#);
                continue;
            }
            let v: Value = serde_json::from_slice(&body).unwrap();
            let input = v["messages"][0]["content"].as_str().unwrap().to_owned();
            let rest = "<h1>Primera línea</h1>\n<p>Final</p>\n<<<NEXO_END>>>";
            respond(
                &mut con,
                &json!({"message":{"content":rest},"done":true}).to_string(),
            );
            return input;
        }
    });
    let runner = Agents::new(
        Arc::new(Store::memory().unwrap()),
        Catalog::local(port).await,
    );
    let mut req = comparison();
    req.sessions.truncate(1);
    req.retry = true;
    req.partial = Some("<<<NEXO_FILE index.html>>>\n<h1>Primera línea</h1>\n<p>Fi".into());
    let events = std::sync::Mutex::new(Vec::new());
    runner
        .compare(req, |_, e| events.lock().unwrap().push(e))
        .await
        .unwrap();
    let input = job.join().unwrap();
    let payload: Value =
        serde_json::from_str(input.split_once("\nEntrada JSON:\n").unwrap().1).unwrap();
    assert_eq!(
        payload["respuesta_parcial"],
        "<<<NEXO_FILE index.html>>>\n<h1>Primera línea</h1>\n"
    );
    let events = events.into_inner().unwrap();
    let content = "<h1>Primera línea</h1>\n<p>Final</p>\n";
    assert!(
        events.iter().any(
            |e| matches!(e, Event::Project { project } if project.files[0].content == content)
        )
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Whole { text } if text.contains(content)))
    );
}
