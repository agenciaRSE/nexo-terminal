mod cli;
mod clients;
mod local;
mod loopback;
mod ollama;
mod protocol;

#[cfg(test)]
mod tests;

use crate::{
    paths,
    router::{Model, Provider, Tier},
};
use anyhow::{Context, Result};
use serde_json::Value;
use std::{collections::HashMap, path::PathBuf, time::Duration};

pub(crate) use protocol::Answer;

#[derive(Clone, Default)]
pub struct Catalog {
    pub models: Vec<Model>,
    codex: Option<PathBuf>,
    claude: Option<PathBuf>,
    clients: HashMap<Provider, clients::Client>,
    local: HashMap<String, local::Target>,
    port: u16,
}

fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id.len() <= 160
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:/@+".contains(&b))
}

fn codex_models(raw: &Value) -> Vec<Model> {
    raw["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            if entry["visibility"] != "list" {
                return None;
            }
            let id = entry["slug"].as_str().filter(|s| valid_id(s))?;
            let description = entry["description"]
                .as_str()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if description.contains("legacy") || description.contains("previous generation") {
                return None;
            }
            let has = |words: &[&str]| words.iter().any(|w| description.contains(w));
            let tier = if has(&[
                "most capable",
                "complex coding",
                "most powerful",
                "deep reasoning",
                "frontier",
            ]) {
                Tier::Deep
            } else if id.contains("mini")
                || id.contains("nano")
                || has(&[
                    "efficient",
                    "fast and affordable",
                    "easier tasks",
                    "low latency",
                    "fastest",
                    "lightweight",
                    "small model",
                ])
            {
                Tier::Quick
            } else {
                Tier::Standard
            };
            Some(Model::new(Provider::Codex, id, tier))
        })
        .take(24)
        .collect()
}

/// Command-line agents that a terminal of this computer can open.
#[cfg(feature = "desktop")]
pub(crate) fn agents() -> Vec<Provider> {
    let mut list = vec![];
    if claude_exe().is_some() {
        list.push(Provider::Claude);
    }
    if codex_exe().is_some() {
        list.push(Provider::Codex);
    }
    #[cfg(windows)]
    list.extend(clients::installed().into_iter().map(|(p, _)| p));
    list
}
fn codex_exe() -> Option<PathBuf> {
    paths::program("codex.exe").or_else(|| {
        let exe = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join(r"Programs\OpenAI\Codex\bin\codex.exe");
        exe.is_file().then_some(exe)
    })
}
pub(crate) fn claude_exe() -> Option<PathBuf> {
    paths::program("claude.exe").or_else(|| {
        let exe = paths::home().join(".local/bin/claude.exe");
        exe.is_file().then_some(exe)
    })
}

pub(crate) fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| paths::home().join(".codex"))
}

fn codex_cache() -> Vec<Model> {
    let path = codex_home().join("models_cache.json");
    let list = std::fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= 8 * 1024 * 1024)
        .and_then(|_| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .map(|value| codex_models(&value))
        .unwrap_or_default();
    if list.is_empty() {
        vec![Model::new(Provider::Codex, "default", Tier::Standard)]
    } else {
        list
    }
}

impl Catalog {
    /// Discover only local Ollama models. The port is fixed by the desktop, adjustable in local tests.
    pub async fn local(port: u16) -> Self {
        let models = tokio::time::timeout(Duration::from_secs(5), ollama::list(port))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or_default();
        Self {
            models,
            port,
            ..Default::default()
        }
    }
    pub fn installed() -> Self {
        #[cfg(debug_assertions)]
        if std::env::var_os("NEXO_QA_HOME").is_some() && std::env::var_os("NEXO_QA_PORT").is_some()
        {
            return Self::default();
        }
        let mut catalog = Self {
            port: 11434,
            ..Default::default()
        };
        catalog.codex = codex_exe();
        if catalog.codex.is_some() {
            catalog.models.extend(codex_cache())
        }
        catalog.claude = claude_exe();
        if catalog.claude.is_some() {
            for (id, tier) in [
                ("haiku", Tier::Quick),
                ("sonnet", Tier::Standard),
                ("opus", Tier::Deep),
            ] {
                catalog.models.push(Model::new(Provider::Claude, id, tier))
            }
        }
        catalog
    }
    pub async fn discover() -> Self {
        let mut catalog = Self::installed();
        // An isolated UI test can only substitute a loopback fixture in debug builds.
        #[cfg(debug_assertions)]
        if std::env::var_os("NEXO_QA_HOME").is_some()
            && let Some(port) = std::env::var("NEXO_QA_PORT")
                .ok()
                .and_then(|p| p.parse::<u16>().ok())
        {
            return Self::local(port).await;
        }
        let probes = clients::installed()
            .into_iter()
            .map(|(provider, client)| client.discover(provider));
        let (clients, local, ollama) = tokio::join!(
            futures_util::future::join_all(probes),
            local::discover(),
            Self::local(catalog.port)
        );
        for (provider, client, models) in clients {
            catalog.clients.insert(provider, client);
            catalog.models.extend(models);
        }
        for (model, target) in local {
            if let Some(target) = target {
                catalog.local.insert(model.key.clone(), target);
            }
            catalog.models.push(model)
        }
        catalog.models.extend(ollama.models);
        catalog
    }
    pub(crate) fn loads_weights(&self, m: &Model) -> bool {
        matches!(self.local.get(&m.key), Some(local::Target::Gguf { .. }))
    }
    pub(crate) async fn invoke(
        &self,
        m: &Model,
        prompt: &str,
        mut send: impl FnMut(&str),
    ) -> Result<Answer> {
        match m.provider {
            Provider::Codex => {
                cli::run(
                    self.codex.as_deref().context("Instala la CLI de Codex.")?,
                    m,
                    prompt,
                    &mut send,
                )
                .await
            }
            Provider::Claude => {
                cli::run(
                    self.claude.as_deref().context("Instala Claude Code.")?,
                    m,
                    prompt,
                    &mut send,
                )
                .await
            }
            Provider::Ollama => ollama::run(self.port, m, prompt, &mut send).await,
            Provider::Local => {
                self.local
                    .get(&m.key)
                    .context("El modelo local ya no está disponible. Actualiza el catálogo.")?
                    .run(prompt, &mut send)
                    .await
            }
            _ => {
                self.clients
                    .get(&m.provider)
                    .context("La CLI ya no está disponible. Actualiza el catálogo.")?
                    .run(m, prompt, &mut send)
                    .await
            }
        }
    }
}
