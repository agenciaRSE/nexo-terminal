//! Print the same model keys as "Detectar de nuevo". Only an explicit
//! --check-gguf key requests a small, offline inference, with in-memory metrics.
use anyhow::{Context, Result, ensure};
use nexo_terminal::{
    agents::{Agents, Event},
    analytics::{Status, Store},
    providers::Catalog,
    router::{Provider, Request},
};
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let catalog = Catalog::discover().await;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() {
        for model in catalog.models {
            println!("{}\t{}", model.key, model.unavailable.unwrap_or(""));
        }
        return Ok(());
    }
    ensure!(
        args.len() == 2 && args[0] == "--check-gguf",
        "Se esperaba --check-gguf local:gguf/<nombre>."
    );
    let model = catalog
        .models
        .iter()
        .find(|m| {
            m.provider == Provider::Local
                && m.id.starts_with("gguf/")
                && m.key == args[1]
                && m.unavailable.is_none()
        })
        .context("Elige un GGUF disponible en este equipo.")?;
    let request = Request {
        prompt: "Cuánto es 2 + 3? Responde únicamente con el dígito del resultado.".into(),
        provider: Some(Provider::Local),
        model: Some(model.key.clone()),
        ..Default::default()
    };
    let agents = Agents::new(Arc::new(Store::memory()?), catalog);
    let mut text = String::new();
    let status = agents
        .run(1, request, &args[1..], |event| match event {
            Event::Text { delta } => text.push_str(&delta),
            Event::Notice { message } | Event::Progress { message } => eprintln!("{message}"),
            Event::Finish {
                status,
                usage,
                error,
                duration,
                ..
            } => eprintln!("{status:?} {duration} ms {usage:?} {error:?}"),
            _ => {}
        })
        .await?;
    ensure!(
        status == Status::Ok && !text.trim().is_empty(),
        "Falló la prueba local."
    );
    println!("{text}");
    Ok(())
}
