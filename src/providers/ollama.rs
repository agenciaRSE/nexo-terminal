use super::loopback::{read_json, request};
use super::{
    Model, Provider, Tier,
    protocol::{Answer, Stream},
    valid_id,
};
use anyhow::{Context, Result, ensure};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::{collections::HashSet, time::Duration};
use tokio::{
    task::JoinSet,
    time::{Instant, timeout, timeout_at},
};

async fn metadata(port: u16, name: Option<&str>) -> Result<Value> {
    let res = match name {
        Some(name) => {
            request(
                port,
                "/api/show",
                Some(serde_json::to_vec(&json!({"model":name}))?),
                None,
            )
            .await?
        }
        None => request(port, "/api/tags", None, None).await?,
    };
    read_json(res).await
}

fn local(entry: &Value) -> bool {
    ["remote_host", "remote_model"]
        .iter()
        .all(|key| entry[*key].is_null() || entry[*key] == "")
}

// Model size on disk varies by quantization. Prefer the parameter count when reported.
fn estimate(info: &Value, bytes: u64) -> Tier {
    if let Some(size) = info["details"]["parameter_size"].as_str() {
        let size = size.trim();
        let b = size
            .strip_suffix(['B', 'b'])
            .and_then(|v| v.trim().parse::<f64>().ok())
            .or_else(|| {
                size.strip_suffix(['M', 'm'])
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .map(|n| n / 1000.0)
            });
        if let Some(n) = b.filter(|n| n.is_finite() && *n > 0.0) {
            return if n <= 4.0 {
                Tier::Quick
            } else if n <= 14.0 {
                Tier::Standard
            } else {
                Tier::Deep
            };
        }
    }
    match bytes {
        0..=3_000_000_000 => Tier::Quick,
        3_000_000_001..=11_000_000_000 => Tier::Standard,
        _ => Tier::Deep,
    }
}

async fn inspect(port: u16, name: &str) -> Result<Value> {
    let info = timeout(Duration::from_millis(1500), metadata(port, Some(name)))
        .await
        .context("Ollama tardó demasiado al comprobar el modelo.")??;
    ensure!(
        local(&info)
            && info["capabilities"]
                .as_array()
                .is_some_and(|caps| caps.iter().any(|c| c == "completion")),
        "Ollama no confirmó que el modelo genere texto en este equipo. Actualiza el catálogo."
    );
    Ok(info)
}

pub(super) async fn list(port: u16) -> Result<Vec<Model>> {
    let raw = timeout(Duration::from_millis(950), metadata(port, None)).await??;
    let entries = raw["models"]
        .as_array()
        .context("Catálogo no disponible.")?;
    let mut seen = HashSet::new();
    let mut candidates = entries
        .iter()
        .filter_map(|m| {
            let name = m["name"].as_str().filter(|s| valid_id(s))?;
            if !local(m) || name.to_ascii_lowercase().contains("cloud") || !seen.insert(name) {
                return None;
            }
            Some((name.to_owned(), m["size"].as_u64().unwrap_or(5_000_000_000)))
        })
        .take(100)
        .enumerate();
    // Keep discovery asynchronous, bounded and stable even when model details arrive out of order.
    let mut pending = JoinSet::new();
    let mut models = vec![];
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        while pending.len() < 4 {
            let Some((index, (name, size))) = candidates.next() else {
                break;
            };
            pending.spawn(async move {
                let info = inspect(port, &name).await.ok()?;
                Some((
                    index,
                    Model::new(Provider::Ollama, &name, estimate(&info, size)),
                ))
            });
        }
        let Ok(Some(out)) = timeout_at(deadline, pending.join_next()).await else {
            break;
        };
        if let Ok(Some(model)) = out {
            models.push(model)
        }
    }
    models.sort_unstable_by_key(|(index, _)| *index);
    Ok(models.into_iter().map(|(_, model)| model).collect())
}

pub(super) async fn run(
    port: u16,
    model: &Model,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    // A user can replace an alias after discovery. Check it before sharing the task.
    inspect(port, &model.id).await?;
    let body = serde_json::to_vec(
        &json!({"model":model.id,"stream":true,"messages":[{"role":"user","content":prompt}]}),
    )?;
    let mut stream = Stream::new(Provider::Ollama);
    let mut res = request(port, "/api/chat", Some(body), None).await?;
    while let Some(frame) = res.frame().await {
        if let Ok(chunk) = frame?.into_data() {
            stream.feed(&chunk, send)?
        }
    }
    stream.finish(send)
}
