//! Text models on this computer. The UI can select a catalogued ID. Only
//! the backend resolves that ID to a file, an executable or a loopback port.
use super::{Answer, Model, Provider, Tier, cli, clients, loopback, paths, protocol::Stream};
use anyhow::{Context, Result, ensure};
use futures_util::future::join_all;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::Read,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    process::{Child, Command},
    time::{sleep, timeout},
};

#[derive(Clone)]
pub(super) enum Target {
    Server { port: u16, name: String },
    Gguf { path: PathBuf, engine: PathBuf },
}

fn roots() -> Vec<PathBuf> {
    let home = paths::home();
    let mut dirs = vec![];
    if let Some(value) = env::var_os("NEXO_GGUF_DIR") {
        dirs.extend(
            env::split_paths(&value)
                .filter(|p| p.is_absolute())
                .take(16),
        );
    }
    if let Some(base) = devia() {
        dirs.push(base.join("Modelos"));
        for sub in children(&base).filter(|p| {
            p.file_name()
                .is_some_and(|s| s.to_string_lossy().starts_with("Temporal"))
        }) {
            dirs.push(sub.join("Modelos"));
        }
    }
    for sub in [
        "Models",
        "Modelos",
        "IA/Modelos",
        ".lmstudio/models",
        ".cache/lm-studio/models",
        "Documents/DevIA/Modelos",
    ] {
        dirs.push(home.join(sub));
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        // SAFETY: drive is a NUL-terminated UTF-16 drive root. Do not query
        // mapped network shares or walk an entire drive.
        let mask = unsafe { GetLogicalDrives() };
        for letter in b'C'..=b'Z' {
            let drive = [letter as u16, b':' as u16, b'\\' as u16, 0];
            if mask & (1 << (letter - b'A')) != 0
                && matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3)
            {
                dirs.push(PathBuf::from(format!("{}:\\IA\\Modelos", letter as char)));
            }
        }
    }
    dirs
}

fn devia() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("DevIA"))
}

fn children(root: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .take(512)
        .flatten()
        .map(|e| e.path())
}

fn engine() -> Option<PathBuf> {
    if let Some(exe) = paths::program("llama-server.exe") {
        return Some(exe);
    }
    let own = paths::home().join("IA/llama.cpp/llama-server.exe");
    if own.is_file() {
        return Some(own);
    }
    // DevIA records the active llama.cpp build in b<build>/server.txt.
    // Only accept its own local server, never a command or a model-side exe.
    let mut versions: Vec<_> = children(&devia()?)
        .filter_map(|dir| {
            let version = dir
                .file_name()?
                .to_str()?
                .strip_prefix('b')?
                .parse::<u32>()
                .ok()?;
            Some((version, dir))
        })
        .collect();
    versions.sort_unstable_by_key(|v| std::cmp::Reverse(v.0));
    versions.into_iter().find_map(|(_, base)| {
        let marker = base.join("server.txt");
        if fs::metadata(&marker).ok()?.len() > 4096 {
            return None;
        }
        let text = fs::read_to_string(marker).ok()?;
        let path = PathBuf::from(text.trim_start_matches('\u{feff}').trim());
        if !path.is_absolute() || !path.is_file() || path.file_name()? != "llama-server.exe" {
            return None;
        }
        let path = path.canonicalize().ok()?;
        (path.starts_with(base.canonicalize().ok()?) && path.file_name()? == "llama-server.exe")
            .then_some(path)
    })
}

fn ordinary(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reparse points and offline placeholders can traverse a junction or
        // trigger a multi-gigabyte download just by reading the header.
        if meta.file_attributes() & (0x400 | 0x1000 | 0x40000 | 0x400000) != 0 {
            return false;
        }
    }
    !meta.is_symlink()
}

fn gguf(path: &Path) -> bool {
    let mut header = [0; 24];
    fs::symlink_metadata(path).is_ok_and(|m| ordinary(&m) && m.is_file() && m.len() > 24)
        && fs::File::open(path)
            .and_then(|mut file| file.read_exact(&mut header))
            .is_ok()
        && &header[..4] == b"GGUF"
        && matches!(u32::from_le_bytes(header[4..8].try_into().unwrap()), 2 | 3)
        && header[8..16] != [0; 8]
        && header[16..24] != [0; 8]
}

fn weight_name(path: &Path) -> Option<String> {
    if !path.extension()?.eq_ignore_ascii_case("gguf") {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    let mut name = stem;
    if let Some((prefix, count)) = stem.rsplit_once("-of-")
        && count.len() == 5
        && count.bytes().all(|c| c.is_ascii_digit())
    {
        let (base, index) = prefix.rsplit_once('-')?;
        let total = count.parse::<u16>().ok()?;
        if index != "00001" || !(1..=128).contains(&total) {
            return None;
        }
        for part in 2..=total {
            if !gguf(&path.with_file_name(format!("{base}-{part:05}-of-{count}.gguf"))) {
                return None;
            }
        }
        name = base;
    }
    let id = name.replace(' ', "-");
    let lower = id.to_ascii_lowercase();
    // A DFlash file only drafts tokens for the model beside it.
    (id.len() <= 150
        && !lower.starts_with("dflash-")
        && clients::text_model(&id)
        && !["lora", "adapter", "projector", "clip-", "-imatrix"]
            .iter()
            .any(|s| lower.contains(s))
        && gguf(path))
    .then_some(id)
}

pub(super) fn weights(dirs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut found = BTreeMap::new();
    let mut stack: Vec<_> = dirs.iter().rev().map(|p| (p.clone(), 0)).collect();
    let mut remaining = 4096;
    while let Some((dir, depth)) = stack.pop() {
        if remaining == 0 {
            break;
        }
        if !dir.is_absolute()
            || !fs::symlink_metadata(&dir).is_ok_and(|meta| ordinary(&meta) && meta.is_dir())
        {
            continue;
        }
        for file in children(&dir) {
            remaining -= 1;
            if let Some(name) = weight_name(&file) {
                found
                    .entry(name.to_ascii_lowercase())
                    .or_insert((name, file));
            } else if depth < 4
                && fs::symlink_metadata(&file).is_ok_and(|m| m.is_dir() && ordinary(&m))
            {
                stack.push((file, depth + 1))
            }
            if remaining == 0 || found.len() >= 128 {
                break;
            }
        }
        if found.len() >= 128 {
            break;
        }
    }
    found.into_values().collect()
}

fn size_tier(id: &str) -> Tier {
    for s in id.split(['-', '_', '/']) {
        if let Some(n) = s
            .strip_suffix(['b', 'B'])
            .and_then(|n| n.parse::<f64>().ok())
        {
            return if n <= 4.0 {
                Tier::Quick
            } else if n > 14.0 {
                Tier::Deep
            } else {
                Tier::Standard
            };
        }
    }
    clients::tier(id)
}

/// The DFlash companion of Muse Glimmer 1.5, in the same folder and with any
/// quantization. It proposes tokens that the main model accepts or discards.
pub(super) fn draft(file: &Path) -> Option<PathBuf> {
    let model = file.file_stem()?.to_str()?.to_ascii_lowercase();
    if !model.starts_with("muse-glimmer-1.5-") {
        return None;
    }
    children(file.parent()?)
        .filter(|path| {
            path.extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("gguf"))
                && path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| {
                    s.to_ascii_lowercase()
                        .strip_prefix("dflash-")
                        .and_then(|s| s.rsplit_once('-'))
                        .is_some_and(|(base, _)| model.starts_with(&format!("{base}-")))
                })
                && gguf(path)
        })
        .min()
}

type List = Vec<(Model, Option<Target>)>;
fn files() -> List {
    let exe = engine();
    let missing =
        "Se encontró el archivo GGUF. Añade llama-server.exe de llama.cpp al PATH para usarlo.";
    weights(&roots())
        .into_iter()
        .map(|(name, path)| {
            let mut model = Model::new(Provider::Local, &format!("gguf/{name}"), size_tier(&name));
            let target = exe.clone().map(|engine| Target::Gguf { engine, path });
            if target.is_none() {
                model = model.blocked(missing);
            }
            (model, target)
        })
        .collect()
}

fn ports() -> BTreeSet<u16> {
    let mut ports = BTreeSet::from([1234, 8080, 9931]);
    if devia().is_some_and(|p| p.is_dir()) {
        ports.extend(18761..=18766);
    }
    if let Ok(value) = env::var("NEXO_LOCAL_PORTS") {
        ports.extend(
            value
                .split(',')
                .filter_map(|s| s.trim().parse::<u16>().ok())
                .filter(|p| *p > 0)
                .take(16),
        );
    }
    ports
}

async fn remote_models(port: u16, token: Option<&str>) -> Result<Vec<String>> {
    let response = loopback::request(port, "/v1/models", None, token).await?;
    let raw = loopback::read_json(response).await?;
    let mut names = BTreeSet::new();
    for item in raw["data"]
        .as_array()
        .context("El servicio local no ofrece un catálogo compatible.")?
    {
        let Some(id) = item["id"].as_str() else {
            continue;
        };
        if clients::text_model(id)
            && id.len() <= 150
            && !id.to_ascii_lowercase().contains("cloud")
            && [
                "remote",
                "is_remote",
                "remote_host",
                "remote_model",
                "cloud",
            ]
            .iter()
            .all(|&k| item[k].is_null() || item[k] == false || item[k] == "")
            && !matches!(
                item["type"].as_str(),
                Some("embedding" | "embeddings" | "reranker" | "image" | "audio")
            )
        {
            names.insert(id.to_owned());
        }
        if names.len() >= 128 {
            break;
        }
    }
    Ok(names.into_iter().collect())
}

pub(super) async fn server(port: u16) -> List {
    let Ok(Ok(names)) = timeout(Duration::from_millis(1250), remote_models(port, None)).await
    else {
        return vec![];
    };
    names
        .into_iter()
        .map(|name| {
            let model = Model::new(Provider::Local, &format!("{port}/{name}"), size_tier(&name));
            (model, Some(Target::Server { port, name }))
        })
        .collect()
}

pub(super) async fn discover() -> List {
    let disk = timeout(Duration::from_secs(5), tokio::task::spawn_blocking(files));
    let (disk, services) = tokio::join!(disk, join_all(ports().into_iter().map(server)));
    let mut list = disk.ok().and_then(Result::ok).unwrap_or_default();
    list.extend(services.into_iter().flatten());
    list
}

async fn chat(
    port: u16,
    name: &str,
    token: Option<&str>,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    let mut request = json!({
        "model": name, "stream": true, "stream_options":{"include_usage":true},
        "messages":[{"role":"user","content":prompt}]
    });
    if token.is_some() {
        request["max_tokens"] = Value::from(6144);
        request["chat_template_kwargs"] = json!({"enable_thinking":false});
    }
    let mut res = loopback::request(
        port,
        "/v1/chat/completions",
        Some(serde_json::to_vec(&request)?),
        token,
    )
    .await?;
    let mut stream = Stream::new(Provider::Local);
    while let Some(frame) = res.frame().await {
        if let Ok(chunk) = frame?.into_data() {
            stream.feed(&chunk, send)?;
        }
    }
    stream.finish(send)
}

impl Target {
    pub(super) async fn run(&self, prompt: &str, send: &mut impl FnMut(&str)) -> Result<Answer> {
        match self {
            Self::Server { port, name } => {
                let models = timeout(Duration::from_secs(4), remote_models(*port, None))
                    .await
                    .context("El servidor local no respondió a tiempo.")??;
                ensure!(
                    models.contains(name),
                    "El modelo ya no está en ese servidor local. Actualiza el catálogo."
                );
                chat(*port, name, None, prompt, send).await
            }
            Self::Gguf { path, engine } => generate(engine, path, prompt, send).await,
        }
    }
}

// One private, temporary llama.cpp server per turn. No listening service or
// model load during discovery. Dropping this future closes the Windows job.
struct Engine {
    child: Child,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
    port: u16,
    key: String,
    alias: String,
}

async fn generate(
    engine: &Path,
    file: &Path,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    let draft = draft(file);
    let mut server = match start(engine, file, draft.as_deref()).await {
        // An older llama.cpp or a tight memory budget can reject the draft.
        Err(_) if draft.is_some() => start(engine, file, None).await?,
        started => started?,
    };
    let result = chat(server.port, &server.alias, Some(&server.key), prompt, send).await;
    let _ = server.child.kill().await;
    result
}

async fn start(engine: &Path, file: &Path, draft: Option<&Path>) -> Result<Engine> {
    let name = weight_name(file)
        .context("Falta el GGUF o una de sus partes. Vuelve a detectar los modelos.")?;
    let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port();
    let mut nonce = [0u8; 32];
    getrandom::fill(&mut nonce)
        .map_err(|_| anyhow::anyhow!("No se pudo iniciar el servidor local privado."))?;
    let key = format!(
        "{:032x}",
        u128::from_le_bytes(nonce[..16].try_into().unwrap())
    );
    let alias = format!(
        "nexo-{:032x}",
        u128::from_le_bytes(nonce[16..].try_into().unwrap())
    );
    let mut command = Command::new(engine);
    for (k, _) in env::vars_os() {
        if k.to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("LLAMA_ARG_")
        {
            command.env_remove(k);
        }
    }
    command
        .current_dir(engine.parent().context("No se encontró llama.cpp.")?)
        .env("LLAMA_API_KEY", &key)
        .args([
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--offline",
            "--no-webui",
            "--no-slots",
            "--no-mmproj",
            "--alias",
            &alias,
            "-np",
            "1",
            "-c",
            "12288",
            "-m",
        ])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if name.to_ascii_lowercase().starts_with("qwen4-") {
        command.args([
            "--load-mode",
            "mmap",
            "--lazy-mode",
            "on",
            "-ot",
            "per_layer_token_embd=CPU",
        ]);
    }
    // This family ignores enable_thinking and defaults to its highest effort,
    // which can use up the whole answer before writing it.
    if name.to_ascii_lowercase().starts_with("muse-glimmer-1.5-") {
        command.args(["--reasoning-effort", "low"]);
    }
    if let Some(draft) = draft {
        command
            .arg("-md")
            .arg(draft)
            .args(["--spec-type", "draft-dflash2"]);
    }
    #[cfg(windows)]
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .context("No se pudo abrir llama-server.exe.")?;
    #[cfg(windows)]
    let _job = cli::job_for(&child).context("No se pudo supervisar llama.cpp.")?;
    let load_error = "llama.cpp no pudo cargar el modelo. Comprueba la memoria libre, los archivos y la versión del motor.";
    timeout(Duration::from_secs(240), async {
        loop {
            ensure!(child.try_wait()?.is_none(), "{load_error}");
            let poll = remote_models(port, Some(&key));
            if let Ok(Ok(names)) = timeout(Duration::from_secs(2), poll).await
                && names.contains(&alias)
                && child.try_wait()?.is_none()
            {
                return Ok::<(), anyhow::Error>(());
            }
            sleep(Duration::from_millis(350)).await;
        }
    })
    .await
    .context("llama.cpp tardó más de cuatro minutos en cargar el modelo.")??;
    Ok(Engine {
        child,
        #[cfg(windows)]
        _job,
        port,
        key,
        alias,
    })
}
