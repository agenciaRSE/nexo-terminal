use super::protocol::Stream;
use super::*;
use serde_json::json;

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
        {"slug":"model-old","visibility":"list","description":"Legacy model"},
        {"slug":"internal","visibility":"hide"},
        {"slug":"--arg","visibility":"list"}
    ]});
    let models = codex_models(&raw);
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].tier, Tier::Deep);
    assert_eq!(models[1].tier, Tier::Quick);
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
    let out = cli::process(&exe, args, Provider::Codex, "hola ñ; exit 97", &mut |_| {})
        .await
        .unwrap();
    assert_eq!(out.text, "ok");
    assert_eq!(out.usage.input, Some(8));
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
        } else {
            assert!(flat.contains("--sandbox read-only"));
            assert!(flat.contains("--disable shell_tool"));
            assert!(flat.contains("--disable apps"));
            assert!(flat.contains("web_search=\"disabled\""));
        }
    }
}
