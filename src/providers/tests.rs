use super::protocol::Stream;
use super::*;
use serde_json::json;

#[test]
fn cli_catalogs_only_accept_real_unique_model_identifiers() {
    let models = clients::model_list(
        Provider::Antigravity,
        "Fetching available models...\nfamily-high\tFamily (High)\r\nfamily-high\tDuplicate\n--flag\tsecret\nfamily-low\tFamily (Low)\n",
    );
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].id, "family-high");
    assert_eq!(models[0].label.as_deref(), Some("Family (High)"));
    assert_eq!(models[0].tier, Tier::Deep);
    assert_eq!(models[1].tier, Tier::Quick);
    let models = clients::model_list(
        Provider::OpenCode,
        "WARN: cache\r\nopen/model\nopen/model\nopen/group/other\n--bogus/name\nfoo/foo&bad\nlocal/text-embedding-test\nfoo/../trick\n",
    );
    assert_eq!(
        models.iter().map(|m| &m.id).collect::<Vec<_>>(),
        ["open/model", "open/group/other"]
    );
    let models = clients::model_list(
        Provider::Warp,
        r#"[{"id":"auto"},{"id":"auto"},{"id":"-x"}]"#,
    );
    assert_eq!(models.len(), 1);
}

#[test]
fn kimi_reads_only_configured_aliases_and_keeps_secrets_out_of_the_catalog() {
    let list = clients::kimi_models(
        r#"
        default_model = "my/choice"
        [providers.acme]
        api_key = "private_do_not_display"
        [models.small]
        provider = "acme"
        model = "acme-lite"
        [models."my/choice"]
        provider = "acme"
        model = "acme-high"
        [models."--bad"]
        provider = "acme"
        model = "ignored"
        [models.incomplete]
        provider = "acme"
    "#,
    );
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].key, "kimi:my/choice");
    assert!(!serde_json::to_string(&list).unwrap().contains("private"));
    assert!(
        clients::kimi_models("[[hooks]]\nname='test'")[0]
            .unavailable
            .is_some()
    );
}

#[test]
fn deepseek_uses_the_model_of_the_active_headless_profile() {
    let raw = "- id: elsewhere\n    model: ignored\n- id: agent-default-model\n  config:\n    provider: deepseek-official\n    model: 'deepseek-flash'\n- id: other\n    model: wrong\n";
    assert_eq!(
        clients::deepseek_model(raw).as_deref(),
        Some("deepseek-official/deepseek-flash")
    );
    assert!(
        clients::deepseek_model(
            "- id: agent-default-model\n    model: foo\n- id: next\n    provider: bar"
        )
        .is_none()
    );
    assert!(clients::deepseek_model(&raw.replace("deepseek-flash", "--arg")).is_none());
    let raw = "- id: tool-bash\n- id: tool-fs\n- id: mcp-local\n- id: tool-registry-native\n- id: tool-plugin-example\n- id: skill-filesystem\n";
    let patch = clients::deepseek_patch(raw).unwrap();
    assert!(!patch.contains("registry"));
    assert!(patch.contains("mcp-local\n  disabled: true"));
    assert!(patch.contains("tool-plugin-example\n  disabled: true"));
    assert!(clients::deepseek_patch("- id: tool-bash").is_err());
}

#[test]
fn cli_streams_reject_errors_and_tool_turns_and_never_relay_diagnostics() {
    for (provider, event) in [
        (
            Provider::Antigravity,
            json!({"event":"error","message":"secret"}),
        ),
        (
            Provider::Antigravity,
            json!({"event":"result","result":{"status":"FAILURE","response":"secret"}}),
        ),
        (
            Provider::OpenCode,
            json!({"type":"step_finish","part":{"reason":"tool-calls"}}),
        ),
        (
            Provider::DeepSeek,
            json!({"type":"final","reason":{"kind":"error"},"text":"secret"}),
        ),
    ] {
        let mut stream = Stream::new(provider);
        let error = stream
            .feed(format!("{event}\n").as_bytes(), &mut |_| {
                panic!("leaked error text")
            })
            .unwrap_err();
        assert!(!error.to_string().contains("secret"));
    }
    let mut stream = Stream::new(Provider::Kimi);
    stream
        .feed(
            b"{\"role\":\"assistant\",\"content\":\"secret\",\"tool_calls\":[{}]}\n",
            &mut |_| panic!("tool call"),
        )
        .unwrap();
    assert!(stream.finish(&mut |_| {}).is_err());
}

#[test]
fn plain_text_preserves_markdown_paragraphs() {
    let mut stream = Stream::new(Provider::Warp);
    stream.feed(b"One\n\nTwo\n", &mut |_| {}).unwrap();
    assert_eq!(stream.finish(&mut |_| {}).unwrap().text, "One\n\nTwo\n");
}

#[test]
fn local_files_require_a_real_gguf_and_all_shards_in_one_directory() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = vec![0u8; 100];
    bytes[..4].copy_from_slice(b"GGUF");
    bytes[4] = 3;
    bytes[8] = 1;
    bytes[16] = 1;
    let put = |name| fs::write(dir.path().join(name), &bytes).unwrap();
    put("Qwen4-35B-00001-of-00002.gguf");
    put("mmproj-BF16.gguf");
    put("text-embedding-test.gguf");
    put("orphan-00002-of-00002.gguf");
    fs::write(dir.path().join("broken.gguf"), b"GGUF").unwrap();
    put("tiny-3B.gguf");
    let scan = || local::weights(&[dir.path().to_owned()]);
    let found = scan();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "tiny-3B");
    put("Qwen4-35B-00002-of-00002.gguf");
    let all = scan();
    assert_eq!(all.len(), 2);
    assert!(
        all.iter()
            .any(|(name, file)| name == "Qwen4-35B"
                && file.ends_with("Qwen4-35B-00001-of-00002.gguf"))
    );
}

#[test]
fn a_dflash_file_is_paired_with_its_model_and_never_listed() {
    use std::fs;
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = vec![0u8; 100];
    bytes[..4].copy_from_slice(b"GGUF");
    bytes[4] = 3;
    bytes[8] = 1;
    bytes[16] = 1;
    let put = |name: &str| {
        let path = dir.path().join(name);
        fs::write(&path, &bytes).unwrap();
        path
    };
    let muse = put("Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf");
    let other = put("Qwen4-35B-Q4_K_M.gguf");
    assert_eq!(local::draft(&muse), None);
    put("dflash-Qwen4-35B-Q4_K_M.gguf");
    put("dflash-Muse-Glimmer-1.5-7B-Q4_K_M.gguf");
    assert_eq!(local::draft(&muse), None);
    let draft = put("dflash-Muse-Glimmer-1.5-30B-Q4_K_M.gguf");
    assert_eq!(local::draft(&muse), Some(draft));
    assert_eq!(local::draft(&other), None);
    let names: Vec<_> = local::weights(&[dir.path().to_owned()])
        .into_iter()
        .map(|w| w.0)
        .collect();
    assert_eq!(
        names,
        ["Muse-Glimmer-1.5-30B-UD-Q4_K_XL", "Qwen4-35B-Q4_K_M"]
    );
}

#[test]
fn new_providers_round_trip_and_can_be_pinned_in_a_comparison() {
    use crate::router::{Request, route};
    for id in [
        "antigravity",
        "opencode",
        "kimi",
        "deepseek",
        "warp",
        "local",
    ] {
        let provider: Provider = serde_json::from_value(json!(id)).unwrap();
        assert_eq!(provider.id(), id);
        assert_eq!(serde_json::to_value(provider).unwrap(), json!(id));
        let model = Model::new(provider, "sample/model", Tier::Standard);
        let mut req = Request {
            prompt: "hola".into(),
            provider: Some(provider),
            model: Some(model.key.clone()),
            ..Default::default()
        };
        let models = [Model::new(Provider::Codex, "other", Tier::Standard), model];
        assert_eq!(route(&req, &models, &[]).unwrap().steps[0].model, models[1]);
        req.model = Some(models[0].key.clone());
        assert!(route(&req, &models, &[]).is_err());
    }
}

#[test]
fn unavailable_installations_are_never_routed_even_when_pinned() {
    use crate::router::{Request, route};
    let m = Model::new(Provider::Kimi, "default", Tier::Standard).blocked("Configura Kimi.");
    let mut req = Request {
        prompt: "hola".into(),
        ..Default::default()
    };
    assert!(route(&req, std::slice::from_ref(&m), &[]).is_err());
    req.model = Some(m.key.clone());
    assert!(route(&req, &[m], &[]).is_err());
}

#[test]
fn cli_streams_keep_only_the_final_answer_and_account_for_cache_once() {
    let examples = [
        (
            Provider::Antigravity,
            vec![
                json!({"event":"step_update","step_update":{"text_delta":"hidden"}}),
                json!({"event":"result","result":{"status":"SUCCESS","response":"¡Sí!","usage":{"input_tokens":12,"cache_read_tokens":2,"output_tokens":2}}}),
            ],
        ),
        (
            Provider::OpenCode,
            vec![
                json!({"type":"reasoning","part":{"text":"hidden"}}),
                json!({"type":"text","part":{"type":"text","text":"¡Sí!"}}),
                json!({"type":"step_finish","part":{"reason":"stop","tokens":{"input":10,"output":2,"cache":{"read":2,"write":0}}}}),
            ],
        ),
        (
            Provider::Kimi,
            vec![
                json!({"role":"meta","type":"system.version","version":"2.10.1"}),
                json!({"role":"assistant","content":"¡Sí!"}),
                json!({"role":"meta","type":"session.resume_hint","content":"private session"}),
            ],
        ),
        (
            Provider::DeepSeek,
            vec![
                json!({"type":"text","text":"¡Sí!"}),
                json!({"type":"status","phase":"step_end","usage":{"inputTokens":10,"outputTokens":2,"cacheReadTokens":2}}),
                json!({"type":"final","reason":{"kind":"completed"},"text":"¡Sí!"}),
            ],
        ),
    ];
    for (provider, lines) in examples {
        let mut stream = Stream::new(provider);
        let mut response = String::new();
        let mut send = |text: &str| response.push_str(text);
        let transcript = lines
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\r\n");
        for bytes in transcript.as_bytes().chunks(1) {
            stream.feed(bytes, &mut send).unwrap();
        }
        let answer = stream.finish(&mut send).unwrap();
        assert_eq!(response, "¡Sí!");
        assert_eq!(answer.text, response);
        if provider != Provider::Kimi {
            assert_eq!(answer.usage.input, Some(12));
            assert_eq!(answer.usage.cached, Some(2));
            assert_eq!(answer.usage.output, Some(2));
        }
    }
}

#[test]
fn local_chat_stream_handles_sse_utf8_reasoning_and_truncation() {
    let mut stream = Stream::new(Provider::Local);
    let mut out = String::new();
    let mut send = |s: &str| out.push_str(s);
    let body = concat!(
        ": keep-alive\r\n\r\n",
        "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hidden\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"niño\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":2}}\n\n",
        "data: [DONE]\n\n"
    );
    for bytes in body.as_bytes().chunks(1) {
        stream.feed(bytes, &mut send).unwrap();
    }
    let answer = stream.finish(&mut send).unwrap();
    assert_eq!(out, "niño");
    assert_eq!(answer.usage.input, Some(3));
    assert_eq!(answer.usage.output, Some(2));
    let mut truncated = Stream::new(Provider::Local);
    assert!(
        truncated
            .feed(
                b"data: {\"choices\":[{\"finish_reason\":\"length\"}]}\n",
                &mut |_| {}
            )
            .is_err()
    );
}

#[test]
fn codex_hides_private_events_and_does_not_double_count_cached_tokens() {
    let mut stream = Stream::new(Provider::Codex);
    let mut text = String::new();
    let mut send = |s: &str| text.push_str(s);
    for line in [
        json!({"type":"item.completed","item":{"type":"reasoning","text":"ignored"}}),
        json!({"type":"item.completed","item":{"type":"command_execution","aggregated_output":"not user text"}}),
        json!({"type":"item.completed","item":{"type":"agent_message","text":"Respuesta"}}),
        json!({"type":"turn.completed","usage":{"input_tokens":42,"cached_input_tokens":9,"output_tokens":5}}),
    ] {
        stream
            .feed(format!("{line}\n").as_bytes(), &mut send)
            .unwrap();
    }
    let out = stream.finish(&mut send).unwrap();
    assert_eq!(text, "Respuesta");
    assert_eq!(out.text, text);
    assert_eq!(out.usage.input, Some(42));
    assert_eq!(out.usage.cached, Some(9));
    assert_eq!(out.usage.output, Some(5));
    assert!(out.usage.usd.is_none());
}

#[tokio::test]
async fn loopback_chat_refreshes_the_catalog_before_sending_text() {
    use tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    let service = tokio::spawn(async move {
        let catalog = r#"{"data":[{"id":"test/chat@q4"},{"id":"test/chat@q4"},{"id":"rerank-base"},{"id":"cloud-a"},{"id":"foreign","remote":true},{"id":"remote","remote_host":"example.org"},{"id":"vector","type":"embedding"},{"id":"--flag"}]}"#;
        let answer = "data: {\"choices\":[{\"delta\":{\"content\":\"sí\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
        for (index, body) in [catalog, catalog, answer, r#"{"data":[{"id":"other"}]}"#]
            .iter()
            .enumerate()
        {
            let (mut con, _) = server.accept().await.unwrap();
            let mut reader = BufReader::new(&mut con);
            let mut first = String::new();
            reader.read_line(&mut first).await.unwrap();
            let mut length = 0;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).await.unwrap();
                if header.trim().is_empty() {
                    break;
                }
                assert!(!header.to_ascii_lowercase().starts_with("authorization:"));
                if let Some(size) = header.to_lowercase().strip_prefix("content-length:") {
                    length = size.trim().parse().unwrap();
                }
            }
            if index == 2 {
                assert!(first.starts_with("POST /v1/chat/completions "));
                let mut buf = vec![0; length];
                reader.read_exact(&mut buf).await.unwrap();
                let request: Value = serde_json::from_slice(&buf).unwrap();
                assert_eq!(request["model"], "test/chat@q4");
                assert_eq!(
                    request["messages"],
                    json!([{"role":"user","content":"prueba ñ"}])
                );
                assert_eq!(request["stream"], true);
                assert!(request.get("tools").is_none());
            } else {
                assert!(first.starts_with("GET /v1/models "));
                assert_eq!(length, 0);
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            con.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let mut group = local::server(port).await;
    assert_eq!(group.len(), 1);
    let (model, target) = group.remove(0);
    assert_eq!(model.key, format!("local:{port}/test/chat@q4"));
    let target = target.unwrap();
    let answer = target.run("prueba ñ", &mut |_| {}).await.unwrap();
    assert_eq!(answer.text, "sí");
    let changed = target
        .run("must not be shared", &mut |_| {})
        .await
        .unwrap_err();
    assert!(changed.to_string().contains("ya no está"));
    service.await.unwrap();
}

#[test]
fn claude_parses_partial_utf8_lines_real_model_cache_and_price() {
    let mut stream = Stream::new(Provider::Claude);
    let mut text = String::new();
    let mut send = |s: &str| text.push_str(s);
    let transcript=[
        json!({"type":"system","subtype":"init","model":"claude-sonnet-4-7"}),
        json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"¡Bien!"}}}),
        json!({"type":"assistant","message":{"content":[{"type":"text","text":"¡Bien!"}]}}),
        json!({"type":"result","result":"¡Bien!","is_error":false,"usage":{"input_tokens":40,"output_tokens":6,"cache_read_input_tokens":7,"cache_creation_input_tokens":2},"total_cost_usd":0.001})
    ].map(|v|v.to_string()).join("\r\n");
    for b in transcript.as_bytes().chunks(1) {
        stream.feed(b, &mut send).unwrap()
    }
    let out = stream.finish(&mut send).unwrap();
    assert_eq!(text, "¡Bien!");
    assert_eq!(out.text, text);
    assert_eq!(out.model.as_deref(), Some("claude-sonnet-4-7"));
    assert_eq!(out.usage.input, Some(49));
    assert_eq!(out.usage.output, Some(6));
    assert_eq!(out.usage.cached, Some(7));
    assert_eq!(out.usage.usd, Some(0.001));
}

#[test]
fn errors_and_incomplete_streams_are_never_successful_answers() {
    let mut s = Stream::new(Provider::Codex);
    s.feed(b"{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"partial\"}}\n",&mut |_|{}).unwrap();
    assert!(s.finish(&mut |_| {}).is_err());
    let mut s = Stream::new(Provider::Ollama);
    assert!(
        s.feed(b"{\"error\":\"private-token-123\"}\n", &mut |_| {})
            .unwrap_err()
            .to_string()
            .find("private-token")
            .is_none()
    );
    let mut s = Stream::new(Provider::Claude);
    assert!(s.feed(&vec![b'a'; 3 * 1024 * 1024], &mut |_| {}).is_err());
}

#[test]
fn reads_local_codex_metadata_and_drops_hidden_unsafe_or_obsolete_entries() {
    let raw = json!({"models":[
        {"slug":"gpt-main","visibility":"list","description":"Our most capable model"},
        {"slug":"gpt-mini","visibility":"list","description":"Fast, small model"},
        {"slug":"sample-small","visibility":"list","description":"Fast and affordable model for easier tasks"},
        {"slug":"model-old","visibility":"list","description":"Legacy model"},
        {"slug":"internal","visibility":"hide"},
        {"slug":"--arg","visibility":"list"}
    ]});
    let models = codex_models(&raw);
    assert_eq!(models.len(), 3);
    assert_eq!(models[0].tier, Tier::Deep);
    assert_eq!(models[1].tier, Tier::Quick);
    assert_eq!(models[2].tier, Tier::Quick);
}

#[cfg(windows)]
#[tokio::test]
async fn real_child_pipes_handle_unicode_and_do_not_use_the_prompt_as_a_command_line() {
    let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let script = r#"[Console]::InputEncoding=[Text.Encoding]::UTF8; $s=[Console]::In.ReadToEnd()
if($s -ne 'hola ñ; exit 97'){exit 19}
[Console]::WriteLine('{"type":"item.completed","item":{"type":"agent_message","text":"ok"}}')
[Console]::WriteLine('{"type":"turn.completed","usage":{"input_tokens":8,"output_tokens":1}}')"#;
    let args = vec![
        "-NoProfile".to_string(),
        "-NonInteractive".into(),
        "-Command".into(),
        script.into(),
    ];
    let mut command = tokio::process::Command::new(&exe);
    command.args(args);
    let out = cli::process(
        command,
        cli::directory().unwrap().path(),
        Provider::Codex,
        "hola ñ; exit 97",
        &mut |_| {},
    )
    .await
    .unwrap();
    assert_eq!(out.text, "ok");
    assert_eq!(out.usage.input, Some(8));
}

#[cfg(windows)]
#[test]
fn temporary_profile_leaves_user_files_alone_and_excludes_global_instructions() {
    let home = tempfile::tempdir().unwrap();
    assert!(cli::isolated_codex_home(home.path()).unwrap().is_none());
    std::fs::write(home.path().join("AGENTS.md"), "private").unwrap();
    let fake = home.path().join("auth.json");
    std::fs::write(&fake, "synthetic").unwrap();
    let profile = match cli::isolated_codex_home(home.path()) {
        Ok(Some(dir)) => dir,
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .and_then(|e| e.raw_os_error())
                == Some(1314) =>
        {
            // Windows without symlink privileges must fail closed before sending.
            assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 2);
            return;
        }
        _ => panic!("Expected an isolated profile"),
    };
    let path = profile.path().to_owned();
    assert_eq!(path.parent(), Some(home.path()));
    assert!(!path.join("AGENTS.md").exists());
    assert_eq!(std::fs::read_link(path.join("auth.json")).unwrap(), fake);
    drop(profile);
    assert!(!path.exists());
    assert_eq!(std::fs::read_to_string(fake).unwrap(), "synthetic");
    assert_eq!(
        std::fs::read_to_string(home.path().join("AGENTS.md")).unwrap(),
        "private"
    );
}

#[test]
fn cli_arguments_do_not_expose_user_text_or_grant_command_execution() {
    for p in [Provider::Codex, Provider::Claude] {
        let options = cli::args(&Model::new(p, "some-model", Tier::Standard));
        let flat = options.join(" ");
        assert!(!flat.contains("bypass"));
        if p == Provider::Claude {
            assert!(options.windows(2).any(|p| p == ["--tools", ""]));
            assert!(flat.contains("--restricted"));
            let settings = options
                .windows(2)
                .find(|p| p[0] == "--settings")
                .expect("restricted context");
            let value: Value = serde_json::from_str(&settings[1]).unwrap();
            assert_eq!(value["autoMemoryEnabled"], false);
            assert_eq!(
                value["pluginConfigs"]["cc-plugin-agents-md@builtin"]["options"]["instructionFiles"],
                "managed-only"
            );
            assert!(flat.contains("--strict-mcp-config"));
            assert!(flat.contains("--no-session-persistence"));
        } else {
            assert!(flat.contains("--sandbox read-only"));
            assert!(flat.contains("--disable shell_tool"));
            assert!(flat.contains("--disable apps"));
            assert!(flat.contains("web_search=\"disabled\""));
            assert!(flat.contains("project_doc_max_bytes=0"));
            assert!(flat.contains("skills.include_instructions=false"));
            assert!(flat.contains("--ephemeral"));
            assert!(flat.contains("--ignore-user-config"));
        }
    }
}
