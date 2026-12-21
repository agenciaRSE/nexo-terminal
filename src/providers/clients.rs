//! Windows CLI adapters. Only fixed executable/entry-point names from the user's
//! installation are launched, never a project shim or a shell command string.
use super::{Answer, Model, Provider, Tier, cli, paths, valid_id};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{process::Command, time::timeout};

#[derive(Clone)]
pub(super) enum Client {
    Antigravity(PathBuf),
    OpenCode {
        exe: PathBuf,
        v2: bool,
    },
    Kimi {
        node: PathBuf,
        script: PathBuf,
    },
    DeepSeek {
        exe: PathBuf,
        electron: bool,
    },
    Warp {
        exe: PathBuf,
        profile: Option<String>,
    },
}

fn absolute(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn file(path: PathBuf) -> Option<PathBuf> {
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn npm_entry(relative: &str) -> Option<PathBuf> {
    paths::program(relative).or_else(|| file(absolute("APPDATA")?.join("npm").join(relative)))
}

// Kimi Code's installer keeps versioned Node entries. The old kimi.exe can
// coexist with the new kimi2.cmd and just print a migration message.
fn kimi_entry(root: &Path) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .flatten()
        .take(128)
        .filter_map(|entry| {
            let version = entry
                .file_name()
                .to_str()?
                .split('.')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            let path = file(entry.path().join("dist/main.mjs"))?;
            Some((version, path))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, path)| path)
}

pub(super) fn installed() -> Vec<(Provider, Client)> {
    let home = paths::home();
    let local = absolute("LOCALAPPDATA");
    let bin =
        |name: &str| paths::program(name).or_else(|| file(home.join(".local/bin").join(name)));
    let app = |rel: &str| file(local.as_ref()?.join(rel));
    let mut list = Vec::new();
    if let Some(exe) = bin("agy.exe").or_else(|| app("agy/bin/agy.exe")) {
        list.push((Provider::Antigravity, Client::Antigravity(exe)));
    }
    let v2 = bin("opencode2.exe");
    if let Some(exe) = v2
        .clone()
        .or_else(|| bin("opencode.exe"))
        .or_else(|| file(home.join(".opencode/bin/opencode.exe")))
        .or_else(|| npm_entry("node_modules/opencode-ai/bin/opencode.exe"))
    {
        list.push((
            Provider::OpenCode,
            Client::OpenCode {
                exe,
                v2: v2.is_some(),
            },
        ));
    }
    if let Some(script) = kimi_entry(&home.join(".local/opt/kimi-code"))
        .or_else(|| npm_entry("node_modules/@moonshot-ai/kimi-code/dist/main.mjs"))
        && let Some(node) = paths::program("node.exe")
            .or_else(|| file(absolute("ProgramFiles")?.join("nodejs/node.exe")))
    {
        list.push((Provider::Kimi, Client::Kimi { node, script }));
    }
    if let Some(exe) = bin("dsh.exe") {
        list.push((
            Provider::DeepSeek,
            Client::DeepSeek {
                exe,
                electron: false,
            },
        ));
    } else if let Some(exe) = app("Programs/DeepSeek Harness/DeepSeek Harness.exe")
        && exe.with_file_name("resources").join("app.asar").is_file()
    {
        list.push((
            Provider::DeepSeek,
            Client::DeepSeek {
                exe,
                electron: true,
            },
        ));
    }
    if let Some(exe) = bin("oz.exe").or_else(|| app("Programs/Warp/warp.exe")) {
        let profile = env::var("NEXO_WARP_PROFILE").ok().filter(|s| valid_id(s));
        list.push((Provider::Warp, Client::Warp { exe, profile }));
    }
    list
}

pub(super) fn text_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    valid_id(id)
        && !id.split('/').any(|s| matches!(s, "" | "." | ".."))
        && ![
            "embedding",
            "embed-",
            "-embed",
            "rerank",
            "mmproj",
            "whisper",
            "text-to-speech",
        ]
        .iter()
        .any(|name| lower.contains(name))
}

pub(super) fn tier(id: &str) -> Tier {
    let name = id.to_ascii_lowercase();
    let has = |parts: &[&str]| parts.iter().any(|s| name.contains(s));
    if has(&[
        "-low", "-mini", "-nano", "-flash", "-lite", "haiku", "-fast",
    ]) {
        Tier::Quick
    } else if has(&[
        "-high",
        "-xhigh",
        "-max",
        "opus",
        "reasoning",
        "-pro",
        "-r1",
    ]) {
        Tier::Deep
    } else {
        Tier::Standard
    }
}

pub(super) fn model_list(provider: Provider, raw: &str) -> Vec<Model> {
    let mut seen = HashSet::new();
    let mut models = vec![];
    let mut push = |id: &str, label: Option<&str>| {
        if models.len() >= 512 || !text_model(id) || !seen.insert(id.to_owned()) {
            return;
        }
        let mut m = Model::new(provider, id, tier(id));
        m.label = label
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 120
                    && s.chars().all(|c| c == ' ' || c.is_ascii_graphic())
            })
            .map(str::to_owned);
        models.push(m);
    };
    if provider == Provider::Warp {
        if let Ok(entries) = serde_json::from_str::<Vec<Value>>(raw) {
            for entry in entries {
                if let Some(id) = entry["id"].as_str() {
                    push(id, None)
                }
            }
        }
    } else {
        for line in raw.lines().map(str::trim) {
            match provider {
                Provider::Antigravity => {
                    if let Some((id, label)) = line.split_once('\t') {
                        push(id, Some(label.trim()));
                    }
                }
                Provider::OpenCode if line.contains('/') => push(line, None),
                _ => {}
            }
        }
    }
    models
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct KimiConfig {
    default_model: String,
    models: BTreeMap<String, KimiModel>,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct KimiModel {
    model: String,
    provider: String,
}

pub(super) fn kimi_models(raw: &str) -> Vec<Model> {
    // Select aliases, not provider URLs, access tokens or environment values.
    let cfg: KimiConfig = toml::from_str(raw.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut models: Vec<_> = cfg
        .models
        .iter()
        .filter(|(alias, entry)| {
            text_model(alias) && !entry.provider.is_empty() && text_model(&entry.model)
        })
        .take(512)
        .map(|(alias, entry)| Model::new(Provider::Kimi, alias, tier(&entry.model)))
        .collect();
    models.sort_by_key(|m| m.id != cfg.default_model);
    if models.is_empty() {
        models.push(
            Model::new(Provider::Kimi, "default", Tier::Standard)
                .blocked("Abre Kimi Code en la terminal, usa /login y pulsa «Detectar de nuevo»."),
        );
    }
    models
}

fn kimi_config() -> String {
    let path = absolute("KIMI_CODE_HOME")
        .unwrap_or_else(|| paths::home().join(".kimi-code"))
        .join("config.toml");
    fs::metadata(&path)
        .ok()
        .filter(|m| m.len() <= 1024 * 1024)
        .and_then(|_| fs::read_to_string(path).ok())
        .unwrap_or_default()
}

fn warp_command(exe: &Path) -> Command {
    let mut command = Command::new(exe);
    command
        .env("WARP_CLI_MODE", "1")
        .env_remove("WARP_AGENT_CONFIG_FILE");
    command
}

fn open_code(exe: &Path, v2: bool) -> Command {
    let mut command = Command::new(exe);
    let config = if v2 {
        json!({"permissions":[{"action":"*","resource":"*","effect":"deny"}],
               "policies":[{"action":"tool.use","resource":"*","effect":"deny"}]})
    } else {
        json!({"permission":{"*":"deny"},"share":"disabled","snapshot":false})
    };
    command
        .env("OPENCODE_CONFIG_CONTENT", config.to_string())
        .env("OPENCODE_DISABLE_CLAUDE_CODE", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1");
    command
}

impl Client {
    async fn list(&mut self, provider: Provider) -> Option<Vec<Model>> {
        let mut command = match self {
            Self::Antigravity(exe) => Command::new(exe),
            Self::OpenCode { exe, v2 } => {
                if !*v2 {
                    let mut version = Command::new(&*exe);
                    version.arg("--version");
                    *v2 = cli::probe(version)
                        .await?
                        .split_whitespace()
                        .any(|part| part.trim_start_matches('v').starts_with("2."));
                }
                open_code(exe, *v2)
            }
            Self::Kimi { .. } => return Some(kimi_models(&kimi_config())),
            Self::DeepSeek { exe, electron } => {
                let (id, _) = deepseek_profile(exe, *electron).await.ok()?;
                return Some(vec![Model::new(provider, &id, tier(&id))]);
            }
            Self::Warp { exe, .. } => warp_command(exe),
        };
        match self {
            Self::Warp { .. } => {
                command.args(["model", "list", "--output-format", "json"]);
            }
            Self::OpenCode { v2, .. } => {
                command.args(["models", if *v2 { "--standalone" } else { "--pure" }]);
            }
            _ => {
                command.arg("models");
            }
        }
        let raw = cli::probe(command).await?;
        let mut models = model_list(provider, &raw);
        if matches!(self, Self::Warp { profile: None, .. }) {
            for model in &mut models {
                model.unavailable = Some(
                    "Warp necesita un perfil sin permisos de herramientas. Indica su ID en NEXO_WARP_PROFILE.",
                );
            }
        }
        (!models.is_empty()).then_some(models)
    }
    pub(super) async fn discover(mut self, provider: Provider) -> (Provider, Self, Vec<Model>) {
        let models = timeout(Duration::from_secs(10), self.list(provider))
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| {
                let reason = "CLI instalada. No se pudo leer el catálogo. Comprueba la sesión y pulsa «Detectar de nuevo».";
                vec![Model::new(provider, "default", Tier::Standard).blocked(reason)]
            });
        (provider, self, models)
    }

    pub(super) async fn run(
        &self,
        model: &Model,
        prompt: &str,
        send: &mut impl FnMut(&str),
    ) -> Result<Answer> {
        let dir = cli::directory()?;
        let work = dir.path();
        let input;
        let mut text = prompt;
        let command = match self {
            Self::Antigravity(exe) => {
                let mut cmd = Command::new(exe);
                let settings = json!({
                    "allowNonWorkspaceAccess":false,
                    "permissions":{"allow":[],"deny":[
                        "command(*)","unsandboxed(*)","read_file(*)","write_file(*)",
                        "read_url(*)","execute_url(*)","download_url(*)","mcp(*)"
                    ]}
                });
                cmd.args([
                    "--no-server",
                    "--mode",
                    "plan",
                    "--disable-slash-commands",
                    "--settings",
                ])
                .arg(settings.to_string())
                .args([
                    "--model",
                    &model.id,
                    "--input-format",
                    "stream-json",
                    "--output-format",
                    "stream-json",
                ]);
                input = format!("{}\n", json!({"event":"user","message":{"content":prompt}}));
                text = &input;
                cmd
            }
            Self::OpenCode { exe, v2 } => {
                let mut cmd = open_code(exe, *v2);
                cmd.args([
                    "run", "--format", "json", "--title", "Nexo", "--model", &model.id,
                ]);
                if *v2 {
                    cmd.args(["--standalone", "--archived"]);
                } else {
                    cmd.arg("--pure");
                }
                cmd
            }
            Self::Kimi { node, script } => {
                // -p only takes argv. Supply it inside Node after reading stdin,
                // so even long multi-line prompts never enter Windows' command line.
                const ENTRY: &str = "import {readFileSync} from 'node:fs'; import {pathToFileURL} from 'node:url'; process.argv.push('--prompt',readFileSync(0,'utf-8')); await import(pathToFileURL(process.argv[1]).href)";
                let agent = work.join("nexo.md");
                fs::write(
                    &agent,
                    "---\nname: nexo\ndescription: Nexo text assistant\ntools: []\nsubagents: []\n---\nAnswer only from the provided text.\n",
                )?;
                let mut cmd = Command::new(node);
                cmd.args(["--input-type=module", "--eval", ENTRY, "--"])
                    .arg(script)
                    .args([
                        "--model",
                        &model.id,
                        "--output-format",
                        "stream-json",
                        "--agent-file",
                    ])
                    .arg(agent)
                    .arg("--skills-dir")
                    .arg(work);
                cmd
            }
            Self::DeepSeek { exe, electron } => {
                let (id, patch) = deepseek_profile(exe, *electron).await?;
                ensure!(
                    id == model.id,
                    "Ha cambiado el modelo de DeepSeek Harness. Vuelve a detectar los modelos."
                );
                let policy = work.join("nexo.yml");
                fs::write(&policy, patch)?;
                let mut cmd = headless(exe, *electron);
                cmd.env("DSH_PERMISSION_MODE", "read-only")
                    .arg("--patch")
                    .arg(policy)
                    .args(["--permission-mode", "read-only", "--json", "-"]);
                cmd
            }
            Self::Warp { exe, profile } => {
                let profile = profile
                    .as_deref()
                    .context("Configura un perfil de texto de Warp.")?;
                // Oz accepts a named local skill as a prompt source. Do not pass
                // user input via --prompt, upload snapshots or share a session.
                let folder = work.join(".agents/skills/nexo");
                fs::create_dir_all(&folder)?;
                fs::write(
                    folder.join("SKILL.md"),
                    format!("---\nname: nexo\ndescription: Nexo text request\n---\n{prompt}"),
                )?;
                let mut cmd = warp_command(exe);
                cmd.args([
                    "agent",
                    "run",
                    "--profile",
                    profile,
                    "--model",
                    &model.id,
                    "--no-snapshot",
                    "--output-format",
                    "text",
                    "--skill",
                    "nexo",
                ]);
                text = "";
                cmd
            }
        };
        cli::process(command, work, model.provider, text, send).await
    }
}

fn headless(exe: &Path, electron: bool) -> Command {
    let mut cmd = Command::new(exe);
    if electron {
        let cli = exe
            .with_file_name("resources")
            .join("app.asar/dsh/node_modules/@deepseek-ai/dsh-desktop-host/lib/cli.js");
        cmd.env("ELECTRON_RUN_AS_NODE", "1")
            .arg("--expose-internals")
            .arg(cli);
    }
    cmd.args(["--profile", "headless"]);
    cmd
}

async fn deepseek_profile(exe: &Path, electron: bool) -> Result<(String, String)> {
    let mut probe = headless(exe, electron);
    probe.arg("--dump-config");
    let config = cli::probe(probe)
        .await
        .context("No se pudo comprobar el perfil de DeepSeek Harness.")?;
    let id =
        deepseek_model(&config).context("Falta el modelo predeterminado de DeepSeek Harness.")?;
    Ok((id, deepseek_patch(&config)?))
}

// The headless CLI cannot select a different model per call. Identify the
// configured destination without publishing or retaining the profile dump.
pub(super) fn deepseek_model(config: &str) -> Option<String> {
    let mut lines = config.lines();
    lines.find(|line| line.trim_end() == "- id: agent-default-model")?;
    let mut provider = None;
    let mut model = None;
    for line in lines.take_while(|line| !line.starts_with("- ")) {
        let field = |key| {
            let id = line.strip_prefix(key)?.trim().trim_matches(['\'', '"']);
            text_model(id).then_some(id)
        };
        provider = provider.or_else(|| field("    provider: "));
        model = model.or_else(|| field("    model: "));
    }
    let id = format!("{}/{}", provider?, model?);
    text_model(&id).then_some(id)
}

pub(super) fn deepseek_patch(config: &str) -> Result<String> {
    let mut patch = String::new();
    for id in config
        .lines()
        .filter_map(|line| line.strip_prefix("- id: "))
    {
        let id = id.trim();
        if (id.starts_with("tool-")
            && !matches!(
                id,
                "tool-registry-native" | "tool-registry-ptc" | "tool-result-pruner"
            ))
            || (id.starts_with("mcp-") && id != "mcp-resources")
            || matches!(
                id,
                "agent-instructions" | "skill-filesystem" | "session-title-llm"
            )
        {
            ensure!(
                valid_id(id),
                "No se pudo restringir el perfil de DeepSeek Harness."
            );
            patch.push_str(&format!("- id: {id}\n  disabled: true\n"));
        }
    }
    ensure!(
        patch.contains("id: tool-fs\n")
            && (patch.contains("id: tool-bash\n") || patch.contains("id: tool-pwsh\n")),
        "Versión incompatible de DeepSeek Harness."
    );
    Ok(patch)
}
