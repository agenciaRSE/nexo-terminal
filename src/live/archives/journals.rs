//! Kimi Code 1/2 and DeepSeek Harness. Deserialize only per-turn fields;
//! input, messages, tool arguments, system prompts and outputs are skipped.
use super::*;
use ruzstd::decoding::StreamingDecoder;
use serde::Deserialize;
use std::io::{BufRead, BufReader};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Counts {
    #[serde(alias = "input_other", alias = "inputTokens")]
    input_other: Option<u64>,
    #[serde(alias = "outputTokens")]
    output: Option<u64>,
    #[serde(alias = "input_cache_read", alias = "cacheReadTokens")]
    input_cache_read: Option<u64>,
    #[serde(alias = "input_cache_creation", alias = "cacheWriteTokens")]
    input_cache_creation: Option<u64>,
}
impl Counts {
    fn usage(self) -> Usage {
        Usage {
            input: self.input_other.map(|v| {
                v.saturating_add(self.input_cache_read.unwrap_or(0))
                    .saturating_add(self.input_cache_creation.unwrap_or(0))
            }),
            output: self.output,
            cached: self.input_cache_read,
            usd: None,
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct LegacyPayload {
    token_usage: Option<Counts>,
    message_id: Option<String>,
    model: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Legacy {
    #[serde(rename = "type")]
    kind: String,
    payload: LegacyPayload,
}
#[derive(Default, Deserialize)]
struct Reason {
    #[serde(default)]
    kind: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Step {
    reason: Option<Reason>,
    model: Option<String>,
    provider: Option<String>,
    usage: Option<Counts>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    time: Option<i64>,
    timestamp: Option<f64>,
    agent_id: Option<String>,
    usage_scope: Option<String>,
    model: Option<String>,
    model_alias: Option<String>,
    usage: Option<Counts>,
    duration_ms: Option<u64>,
    reason: Option<String>,
    message: Option<Legacy>,
    cwd: Option<String>,
    delegation_depth: u32,
    data: Option<Step>,
}
#[derive(Deserialize)]
struct State {
    cwd: Option<String>,
    #[serde(rename = "parentId")]
    parent: Option<String>,
    // Some releases store a flag or null instead of a custom name. An
    // unexpected title type must not disable subagent filtering for metrics.
    #[serde(default)]
    title: serde_json::Value,
    #[serde(default, rename = "customTitle")]
    custom: serde_json::Value,
}

impl State {
    fn read(dir: &Path) -> Option<Self> {
        let bytes = read_file(&dir.join("state.json"), 1024 * 1024).ok()?;
        serde_json::from_slice(&bytes).ok()
    }
    fn excluded(&self) -> bool {
        self.parent.is_some() || self.cwd.as_deref().is_some_and(nexo)
    }
}

pub(super) fn title(path: &Path, kind: Kind) -> Option<String> {
    let dir = session_dir(path);
    let id = dir
        .file_name()?
        .to_str()
        .filter(|id| valid(id) && id.len() <= 112)?;
    let state = State::read(dir);
    if state.as_ref().is_some_and(State::excluded) {
        return None;
    }
    let value = match kind {
        Kind::Kimi => {
            let state = state?;
            state
                .custom
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .or_else(|| state.title.as_str())?
                .to_owned()
        }
        Kind::DeepSeek => {
            let root = dir.ancestors().nth(3)?;
            let cache = root
                .join("storages/session_projcache/sessions")
                .join(format!("{id}.json"));
            let bytes = read_file(&cache, 1024 * 1024).ok()?;
            let meta: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
            let title = meta.pointer("/record/rows/title/val")?;
            title
                .as_str()
                .or_else(|| title.get("title")?.as_str())?
                .to_owned()
        }
        _ => return None,
    };
    Some(value.chars().take(1024).collect())
}

fn read_log(path: &Path) -> Result<Vec<u8>> {
    const MAX: u64 = 64 * 1024 * 1024;
    if !path.extension().is_some_and(|x| x == "zstd") {
        return read_file(path, MAX);
    }
    let mut file = BufReader::new(File::open(path)?.take(MAX));
    let mut bytes = Vec::new();
    // An appended turn can have its own Zstandard frame.
    while !file.fill_buf()?.is_empty() {
        let frame = StreamingDecoder::new(&mut file)?;
        frame
            .take(MAX + 1 - bytes.len() as u64)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= MAX);
    }
    Ok(bytes)
}
fn status(reason: &str) -> Status {
    match reason {
        "completed" | "done" | "stop" | "success" | "TurnEnd" => Status::Ok,
        "cancelled" | "canceled" | "aborted" | "interrupted" | "TurnCancelled" => Status::Cancelled,
        _ => Status::Error,
    }
}
pub(super) fn session_dir(path: &Path) -> &Path {
    if path.parent().is_some_and(|p| p.ends_with("agents/main")) {
        path.ancestors().nth(3)
    } else {
        path.parent()
    }
    .unwrap_or(path)
}
pub(super) fn turns(path: &Path, kind: Kind) -> Result<Vec<Measurement>> {
    let session = session_dir(path);
    let id = session
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    ensure!(valid(id) && id.len() <= 112);
    if State::read(session).as_ref().is_some_and(State::excluded) {
        return Ok(vec![]);
    }
    let provider = if kind == Kind::Kimi {
        Provider::Kimi
    } else {
        Provider::DeepSeek
    };
    let mut out = Vec::new();
    let mut active: Option<Measurement> = None;
    let mut chosen = String::new();
    let mut seen = HashSet::new();
    let bytes = read_log(path)?;
    for line in bytes.split_inclusive(|&b| b == b'\n') {
        if !line.ends_with(b"\n") || line.len() > 2 * 1024 * 1024 {
            continue;
        }
        let Ok(ev) = serde_json::from_slice::<Event>(line) else {
            continue;
        };
        if ev.agent_id.as_deref().is_some_and(|a| a != "main") {
            continue;
        }
        if ev.kind == "session" && (ev.delegation_depth > 0 || ev.cwd.as_deref().is_some_and(nexo))
        {
            return Ok(vec![]);
        }
        let legacy = ev.message.unwrap_or_default();
        let event = if legacy.kind.is_empty() {
            ev.kind.as_str()
        } else {
            &legacy.kind
        };
        let Some(at) = ev.time.or_else(|| ev.timestamp.map(|s| (s * 1000.) as i64)) else {
            continue;
        };
        if event == "profile.bind" {
            chosen = ev.model_alias.unwrap_or_default();
        }
        if matches!(event, "turn.prompt" | "TurnBegin" | "turn/start") {
            if let Some(mut m) = active.take() {
                finish(&mut m, at, Status::Cancelled);
                out.push(m);
            }
            seen.clear();
            let mut m = turn(provider, id, at);
            model(&mut m, &chosen);
            active = Some(m);
            continue;
        }
        let Some(m) = &mut active else { continue };
        let data = ev.data.unwrap_or_default();
        match event {
            "usage.record" if ev.usage_scope.as_deref().is_none_or(|s| s == "turn") => {
                if let Some(name) = ev.model {
                    model(m, &name)
                }
                if let Some(t) = ev.usage {
                    add_usage(m, t.usage())
                }
            }
            "StatusUpdate" => {
                let p = legacy.payload;
                if let Some(name) = p.model {
                    model(m, &name)
                }
                if let Some(t) = p.token_usage
                    && p.message_id.is_none_or(|id| seen.insert(id))
                {
                    add_usage(m, t.usage());
                }
            }
            "request/context" => {
                if let Some(name) = data.model {
                    if let Some(p) = data.provider.filter(|p| valid(p)) {
                        model(m, &format!("{p}/{name}"))
                    } else {
                        model(m, &name)
                    }
                }
            }
            "assistant/message" => {
                if let Some(t) = data.usage {
                    add_usage(m, t.usage())
                }
            }
            "turn.ended" | "turn/end" | "TurnEnd" | "TurnCancelled" | "TurnError" => {
                let reason = ev.reason.or_else(|| data.reason.map(|r| r.kind));
                finish(m, at, status(reason.as_deref().unwrap_or(event)));
                if let Some(ms) = ev.duration_ms {
                    m.duration = ms.min(86_400_000)
                }
                out.extend(active.take());
            }
            _ => {}
        }
        if out.len() >= LIMIT {
            break;
        }
    }
    out.extend(active);
    Ok(out)
}
