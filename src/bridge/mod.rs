//! Puente inside Nexo: one local mailbox that lets agents write to each other.
//! The files of each agent are the only record of what is connected.
mod edit;

use crate::{paths, providers, router::Provider};
use anyhow::{Context, Result, bail, ensure};
use edit::{Plan, json_object, ours};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

const SERVER: &[u8] = include_bytes!(env!("NEXO_PUENTE"));
const AGENTS: [Provider; 5] = [
    Provider::Claude,
    Provider::Codex,
    Provider::Antigravity,
    Provider::OpenCode,
    Provider::Kimi,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    On,
    Off,
    /// Connected by another installation of Puente. Nexo leaves it alone.
    External,
    /// Its settings cannot be read or changed safely.
    Blocked,
}
#[derive(Debug, Serialize)]
pub struct Agent {
    provider: Provider,
    link: Link,
    problem: Option<String>,
}

pub struct Bridge {
    home: PathBuf,
    claude: Option<PathBuf>,
    codex: PathBuf,
    kimi: PathBuf,
    local: PathBuf,
    /// Claude Code edits its own list of servers. Tests write the file directly.
    claude_exe: Option<PathBuf>,
    installed: fn() -> Vec<Provider>,
    turn: Mutex<()>,
}

fn folder(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}
/// Agents pass commands as text to different shells. These characters mean something in some of them.
fn plain(path: &str) -> bool {
    !path.contains(['&', '|', '<', '>', '^', '%', '!', '"', '$', '`', '\r', '\n'])
}
fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
fn quoted(path: &str) -> String {
    if path.contains(' ') {
        format!("\"{path}\"")
    } else {
        path.into()
    }
}
fn run(command: &mut Command, limit: Duration) -> Result<std::process::Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    let start = Instant::now();
    while child.try_wait()?.is_none() {
        if start.elapsed() > limit {
            let _ = child.kill();
            bail!("El programa no ha respondido a tiempo.");
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(child.wait_with_output()?)
}

impl Bridge {
    pub fn system() -> Self {
        #[cfg(debug_assertions)]
        if let Some(root) = folder("NEXO_QA_HOME") {
            return Self::isolated(&root, || {
                let list = env::var("NEXO_QA_AGENTS").unwrap_or_default();
                AGENTS
                    .into_iter()
                    .filter(|p| list.split(',').any(|id| id == p.id()))
                    .collect()
            });
        }
        let home = paths::home();
        Self {
            claude: folder("CLAUDE_CONFIG_DIR"),
            codex: providers::codex_home(),
            kimi: folder("KIMI_CODE_HOME").unwrap_or_else(|| home.join(".kimi-code")),
            local: folder("LOCALAPPDATA").unwrap_or_else(|| home.join(r"AppData\Local")),
            claude_exe: providers::claude_exe(),
            installed: providers::agents,
            turn: Mutex::default(),
            home,
        }
    }
    #[cfg(debug_assertions)]
    fn isolated(root: &Path, installed: fn() -> Vec<Provider>) -> Self {
        Self {
            home: root.into(),
            claude: None,
            codex: root.join(".codex"),
            kimi: root.join(".kimi-code"),
            local: root.join("AppData/Local"),
            claude_exe: None,
            installed,
            turn: Mutex::default(),
        }
    }

    fn exe(&self) -> PathBuf {
        self.local.join(edit::PLACE)
    }
    fn state(&self) -> String {
        self.local
            .join(r"Puente\state")
            .to_string_lossy()
            .replace('/', "\\")
    }
    fn claude_servers(&self) -> PathBuf {
        self.claude
            .as_ref()
            .unwrap_or(&self.home)
            .join(".claude.json")
    }
    fn claude_settings(&self) -> PathBuf {
        let folder = self.claude.clone();
        folder
            .unwrap_or_else(|| self.home.join(".claude"))
            .join("settings.json")
    }
    fn agy(&self, file: &str) -> PathBuf {
        self.home.join(".gemini/config").join(file)
    }
    fn opencode(&self) -> Result<PathBuf> {
        let base = self.home.join(".config/opencode");
        let (json, commented) = (base.join("opencode.json"), base.join("opencode.jsonc"));
        if !commented.exists() {
            return Ok(json);
        }
        ensure!(
            !json.exists(),
            "OpenCode tiene dos archivos de configuración, opencode.json y opencode.jsonc."
        );
        Ok(commented)
    }
    fn opencode_plugin(&self) -> PathBuf {
        self.home.join(".config/opencode/plugins/puente.js")
    }

    /// The server entry that an agent has now, whoever wrote it.
    fn entry(&self, provider: Provider) -> Result<Option<String>> {
        let content = |path: &Path| -> Result<String> {
            let raw = edit::read(path)?.unwrap_or_default();
            Ok(String::from_utf8_lossy(&raw)
                .trim_start_matches('\u{feff}')
                .into())
        };
        let json_at = |path: PathBuf, keys: &[&[&str]]| -> Result<Option<String>> {
            let doc = Value::Object(json_object(&content(&path)?, &path)?);
            Ok(keys
                .iter()
                .find_map(|keys| keys.iter().try_fold(&doc, |v, k| v.get(k)))
                .map(Value::to_string))
        };
        let servers: &[&[&str]] = &[&["mcpServers", "puente"]];
        match provider {
            Provider::Claude => json_at(self.claude_servers(), servers),
            Provider::Codex => {
                let doc = edit::toml_table(&content(&self.codex.join("config.toml"))?)?;
                let entry = doc.get("mcp_servers").and_then(|s| s.get("puente"));
                Ok(entry.map(|e| e.to_string()))
            }
            Provider::Antigravity => {
                let entry = json_at(self.agy("mcp_config.json"), servers)?;
                Ok(entry.or(json_at(self.agy("hooks.json"), &[&["puente"]])?))
            }
            Provider::OpenCode => json_at(
                self.opencode()?,
                &[&["mcp", "servers", "puente"], &["mcp", "puente"]],
            ),
            Provider::Kimi => json_at(self.kimi.join("mcp.json"), servers),
            _ => Ok(None),
        }
    }
    fn link(&self, provider: Provider) -> (Link, Option<String>) {
        match self.entry(provider) {
            Ok(None) => (Link::Off, None),
            Ok(Some(entry)) if ours(&entry) => (Link::On, None),
            Ok(Some(_)) => (Link::External, None),
            Err(e) => (Link::Blocked, Some(e.to_string())),
        }
    }
    /// The agents of this computer, and any other that is still connected.
    pub fn agents(&self) -> Vec<Agent> {
        let installed = (self.installed)();
        AGENTS
            .into_iter()
            .map(|provider| (provider, self.link(provider)))
            .filter(|(provider, (link, _))| installed.contains(provider) || *link == Link::On)
            .map(|(provider, (link, problem))| Agent {
                provider,
                link,
                problem,
            })
            .collect()
    }

    /// Connect or disconnect. Asking again for the current state changes nothing.
    pub fn set(&self, providers: &[Provider], on: bool) -> Vec<Agent> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        let ready = if on { self.install() } else { Ok(()) };
        let mut problems = vec![];
        for &provider in providers {
            let result = match (&ready, self.link(provider)) {
                (_, (Link::External, _)) => {
                    Err("Lo gestiona otra instalación de Puente. Nexo no la modifica.".into())
                }
                (_, (Link::Blocked, why)) => Err(why.unwrap_or_default()),
                (_, (Link::Off, _)) if !on => Ok(()),
                (Err(e), _) => Err(format!("{e:#}")),
                _ => self.change(provider, on).map_err(|e| format!("{e:#}")),
            };
            if let Err(problem) = result {
                problems.push((provider, problem));
            }
        }
        let mut agents = self.agents();
        for (provider, problem) in problems {
            if let Some(agent) = agents.iter_mut().find(|a| a.provider == provider) {
                agent.problem = Some(problem);
            }
        }
        if !on && !AGENTS.iter().any(|&p| self.link(p).0 == Link::On) {
            // A session that is still open keeps its own copy in use.
            let _ = fs::remove_file(self.exe());
        }
        agents
    }

    fn change(&self, provider: Provider, on: bool) -> Result<()> {
        let exe = slashes(&self.exe());
        let client = provider_name(provider);
        let env = json!({ "PUENTE_HOME": self.state() });
        let server = json!({"command":exe,"args":["mcp","--client",client],"env":env});
        let command = format!("{} hook --client {client}", quoted(&exe));
        let mut plan = Plan::default();
        let entry = |value: Value| on.then_some(value);
        match provider {
            Provider::Claude => {
                let call = |extra: &[&str], more: Value| {
                    let args = [&["hook", "--client", "claude"], extra].concat();
                    let mut handler = json!({"type":"command","command":exe,"args":args});
                    if let (Value::Object(handler), Value::Object(more)) = (&mut handler, more) {
                        handler.extend(more);
                    }
                    handler
                };
                let notice = call(&[], json!({"timeout":4}));
                // It waits in the background of an idle terminal, and wakes it up.
                let idle = call(
                    &["--idle"],
                    json!({"asyncRewake":true,"timeout":7 * 86400 + 60}),
                );
                let handlers = [
                    ("SessionStart", notice.clone()),
                    ("UserPromptSubmit", notice.clone()),
                    ("PostToolUse", notice.clone()),
                    ("SessionEnd", notice),
                    ("SessionStart", idle.clone()),
                    ("Stop", idle),
                ];
                plan.json(&self.claude_settings(), |doc| {
                    edit::hooks(doc, if on { &handlers } else { &[] })
                })?;
                let mut server = server;
                server["type"] = "stdio".into();
                if self.claude_exe.is_none() {
                    plan.json(&self.claude_servers(), |doc| {
                        edit::server(doc, &["mcpServers"], entry(server))
                    })?;
                    return plan.apply(&self.copies(), || Ok(()));
                }
                return plan.apply(&self.copies(), || self.register(on, &server));
            }
            Provider::Codex => {
                let lines = format!(
                    "[mcp_servers.puente]\ncommand = {}\nargs = [\"mcp\", \"--client\", \"codex\"]\nenv = {{ PUENTE_HOME = {} }}\n",
                    json!(exe),
                    env["PUENTE_HOME"]
                );
                plan.toml(
                    &self.codex.join("config.toml"),
                    on.then_some(&lines),
                    edit::codex_section,
                )?;
                let handler = json!({"type":"command","command":command,"timeout":4});
                let handlers = [
                    "SessionStart",
                    "UserPromptSubmit",
                    "PostToolUse",
                    "SessionEnd",
                ]
                .map(|event| (event, handler.clone()));
                plan.json(&self.codex.join("hooks.json"), |doc| {
                    edit::hooks(doc, if on { &handlers } else { &[] })
                })?;
                if on {
                    self.share_with_sandbox();
                }
            }
            Provider::Antigravity => {
                plan.json(&self.agy("mcp_config.json"), |doc| {
                    edit::server(doc, &["mcpServers"], entry(server))
                })?;
                let handler = json!([{"type":"command","command":command,"timeout":4}]);
                plan.json(&self.agy("hooks.json"), |doc| {
                    let hooks =
                        json!({"SessionStart":handler,"PreInvocation":handler,"Stop":handler});
                    edit::server(doc, &[], entry(hooks))
                })?;
            }
            Provider::OpenCode => {
                let server = json!({"type":"local","command":[exe,"mcp","--client",client],
                    "environment":env});
                plan.json(&self.opencode()?, |doc| {
                    // Older files list the servers directly under «mcp».
                    let mcp = doc.get("mcp").and_then(Value::as_object);
                    let nested = mcp.is_none_or(|m| {
                        m.is_empty() || m.contains_key("servers") || m.contains_key("defaults")
                    });
                    if !nested {
                        return edit::server(doc, &["mcp"], entry(server));
                    }
                    let mut server = server;
                    server["codemode"] = false.into();
                    edit::server(doc, &["mcp", "servers"], entry(server))
                })?;
                let plugin = self.opencode_plugin();
                let old = edit::read(&plugin)?;
                ensure!(
                    old.is_none_or(|raw| ours(&String::from_utf8_lossy(&raw))),
                    "Ya hay otro complemento en {}.",
                    plugin.display()
                );
                let script =
                    include_str!("opencode.js").replace("__PUENTE_EXE__", &json!(exe).to_string());
                plan.file(&plugin, on.then(|| script.into_bytes()))?;
            }
            Provider::Kimi => {
                plan.json(&self.kimi.join("mcp.json"), |doc| {
                    edit::server(doc, &["mcpServers"], entry(server))
                })?;
                let lines = ["SessionStart", "UserPromptSubmit", "SessionEnd"]
                    .map(|event| {
                        format!(
                            "[[hooks]]\nevent = \"{event}\"\ncommand = {}\ntimeout = 4\n",
                            json!(command)
                        )
                    })
                    .join("\n");
                plan.toml(
                    &self.kimi.join("config.toml"),
                    on.then_some(&lines),
                    edit::kimi_section,
                )?;
            }
            _ => bail!("Este agente no admite Puente desde Nexo."),
        }
        plan.apply(&self.copies(), || Ok(()))
    }

    /// Claude Code rewrites this file all the time, so let it make the change.
    fn register(&self, on: bool, server: &Value) -> Result<()> {
        let exe = self
            .claude_exe
            .as_ref()
            .context("No se encontró Claude Code.")?;
        let current = self.entry(Provider::Claude)?;
        let claude = |args: &[&str]| -> Result<()> {
            let mut command = Command::new(exe);
            command.current_dir(&self.home).args(args);
            for name in [
                "CLAUDECODE",
                "CLAUDE_CODE_SESSION_ID",
                "CLAUDE_CODE_ENTRYPOINT",
            ] {
                command.env_remove(name);
            }
            let done = run(&mut command, Duration::from_secs(45))?;
            ensure!(
                done.status.success(),
                "Claude Code no pudo cambiar su lista de servidores."
            );
            Ok(())
        };
        let same =
            |old: &String| serde_json::from_str::<Value>(old).is_ok_and(|old| old == *server);
        if current.is_some_and(|old| !on || !same(&old)) {
            claude(&["mcp", "remove", "--scope", "user", "puente"])?;
        }
        if on && self.entry(Provider::Claude)?.is_none() {
            let home = format!("PUENTE_HOME={}", self.state());
            let program = server["command"].as_str().unwrap_or_default();
            claude(&[
                "mcp", "add", "--scope", "user", "puente", "-e", &home, "--", program, "mcp",
                "--client", "claude",
            ])?;
        }
        ensure!(
            self.entry(Provider::Claude)?.is_some() == on,
            "Claude Code no ha guardado el cambio."
        );
        Ok(())
    }
    fn copies(&self) -> PathBuf {
        self.exe().with_file_name("copias")
    }

    /// Copy the program out of Nexo. Agents need a path that never moves.
    fn install(&self) -> Result<()> {
        let exe = self.exe();
        ensure!(
            plain(&slashes(&exe)),
            "La ruta de tu carpeta de usuario tiene caracteres que los agentes no admiten."
        );
        let folder = exe.parent().context("Ruta sin carpeta.")?;
        fs::create_dir_all(folder)?;
        for old in fs::read_dir(folder)?.flatten().map(|e| e.path()) {
            if old.extension().is_some_and(|e| e == "old") {
                let _ = fs::remove_file(old);
            }
        }
        if fs::read(&exe).is_ok_and(|current| current == SERVER) {
            return Ok(());
        }
        let fresh = folder.join(format!("puente-{}.exe", std::process::id()));
        let result = (|| {
            fs::write(&fresh, SERVER)?;
            // Windows may refuse unsigned programs. Find out before connecting anyone.
            let tried = run(
                Command::new(&fresh).arg("--version"),
                Duration::from_secs(20),
            );
            ensure!(
                tried.is_ok_and(|o| o.status.success() && o.stdout.starts_with(b"Puente ")),
                "Windows no ha permitido abrir Puente. No se ha cambiado nada."
            );
            // Open sessions keep running the old file under its new name.
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            let aside = folder.join(format!("puente-{stamp}.old"));
            let moved = exe.exists();
            if moved {
                fs::rename(&exe, &aside)?;
            }
            fs::rename(&fresh, &exe).inspect_err(|_| {
                if moved {
                    let _ = fs::rename(&aside, &exe);
                }
            })?;
            let _ = fs::remove_file(aside);
            Ok(())
        })();
        let _ = fs::remove_file(fresh);
        result
    }
    /// After an update of Nexo, connected agents get the version that comes with it.
    pub fn refresh(&self) -> Result<()> {
        let _turn = self.turn.lock().unwrap_or_else(|e| e.into_inner());
        if self.exe().is_file() && AGENTS.iter().any(|&p| self.link(p).0 == Link::On) {
            self.install()?;
        }
        Ok(())
    }
    /// The Windows sandbox of Codex runs hooks as another user, and a hook that
    /// cannot start blocks the message. Most computers do not have that group.
    fn share_with_sandbox(&self) {
        if let (Some(system), Some(folder)) = (folder("SystemRoot"), self.exe().parent()) {
            let _ = run(
                Command::new(system.join(r"System32\icacls.exe"))
                    .arg(folder)
                    .args(["/grant", "CodexSandboxUsers:(OI)(CI)RX", "/Q"]),
                Duration::from_secs(10),
            );
        }
    }
}
/// The name of each client in the protocol.
fn provider_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Antigravity => "agy",
        other => other.id(),
    }
}

#[cfg(test)]
mod tests;
