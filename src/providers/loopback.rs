use anyhow::{Context, Result, ensure};
use http_body_util::{BodyExt, Full};
use hyper::{
    Request,
    body::{Bytes, Incoming},
    client::conn::http1,
};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use std::net::Ipv4Addr;
use tokio::net::TcpStream;

// The only HTTP destination is loopback. No redirects, configurable host or proxy resolution.
pub(super) async fn request(
    port: u16,
    endpoint: &'static str,
    body: Option<Vec<u8>>,
    token: Option<&str>,
) -> Result<Incoming> {
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .await
        .context("No responde el servidor de modelos de este equipo.")?;
    let (mut client, connection) = http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });
    let mut head = if body.is_some() {
        Request::post(endpoint)
    } else {
        Request::get(endpoint)
    };
    if let Some(key) = token {
        head = head.header("Authorization", format!("Bearer {key}"));
    }
    let req = head
        .header("Host", format!("127.0.0.1:{port}"))
        .header("Content-Type", "application/json")
        .header("Connection", "close")
        .body(Full::new(Bytes::from(body.unwrap_or_default())))?;
    let response = client
        .send_request(req)
        .await
        .context("El servidor local no respondió.")?;
    ensure!(
        response.status().is_success(),
        "El servidor local rechazó la petición (HTTP {}). Comprueba el modelo y el tamaño del contexto.",
        response.status().as_u16(),
    );
    Ok(response.into_body())
}

pub(super) async fn read_json(mut res: Incoming) -> Result<Value> {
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
    Ok(serde_json::from_slice(&bytes)?)
}
