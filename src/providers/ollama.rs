use super::{
    Model, Provider, Tier,
    protocol::{Answer, Stream},
    valid_id,
};
use anyhow::{Context, Result, ensure};
use http_body_util::{BodyExt, Full};
use hyper::{
    Request,
    body::{Bytes, Incoming},
    client::conn::http1,
};
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use tokio::net::TcpStream;

// The only HTTP destination is loopback. No redirects, configurable host or proxy resolution.
async fn request(port: u16, body: Option<Vec<u8>>) -> Result<Incoming> {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .context("Ollama no responde en este equipo.")?;
    let (mut client, connection) = http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let head = if body.is_some() {
        Request::post("/api/chat")
    } else {
        Request::get("/api/tags")
    };
    let req = head
        .header("Host", format!("127.0.0.1:{port}"))
        .header("Content-Type", "application/json")
        .header("Connection", "close")
        .body(Full::new(Bytes::from(body.unwrap_or_default())))?;
    let response = client
        .send_request(req)
        .await
        .context("No hay respuesta de Ollama.")?;
    ensure!(
        response.status().is_success(),
        "Ollama rechazó la petición. Comprueba el modelo instalado."
    );
    Ok(response.into_body())
}

pub(super) async fn list(port: u16) -> Result<Vec<Model>> {
    let mut res = request(port, None).await?;
    let mut bytes = Vec::new();
    while let Some(frame) = res.frame().await {
        if let Ok(chunk) = frame?.into_data() {
            ensure!(
                bytes.len() + chunk.len() <= 1024 * 1024,
                "Catálogo demasiado grande."
            );
            bytes.extend_from_slice(&chunk)
        }
    }
    let raw: Value = serde_json::from_slice(&bytes)?;
    let entries = raw["models"]
        .as_array()
        .context("Catálogo no disponible.")?;
    Ok(entries
        .iter()
        .filter_map(|m| {
            let name = m["name"].as_str().filter(|s| valid_id(s))?;
            if !m["remote_host"].is_null()
                || !m["remote_model"].is_null()
                || name.to_ascii_lowercase().contains("cloud")
            {
                return None;
            }
            let tier = match m["size"].as_u64().unwrap_or(5_000_000_000) {
                0..=3_000_000_000 => Tier::Quick,
                3_000_000_001..=11_000_000_000 => Tier::Standard,
                _ => Tier::Deep,
            };
            Some(Model::new(Provider::Ollama, name, tier))
        })
        .take(100)
        .collect())
}

pub(super) async fn run(
    port: u16,
    model: &Model,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    let body = serde_json::to_vec(
        &json!({"model":model.id,"stream":true,"messages":[{"role":"user","content":prompt}]}),
    )?;
    let mut stream = Stream::new(Provider::Ollama);
    let mut res = request(port, Some(body)).await?;
    while let Some(frame) = res.frame().await {
        if let Ok(chunk) = frame?.into_data() {
            stream.feed(&chunk, send)?
        }
    }
    stream.finish(send)
}
