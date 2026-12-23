use super::{
    Model, Provider,
    protocol::{Answer, Stream, failure_message},
};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::process::Stdio;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub(super) fn args(model: &Model) -> Vec<String> {
    let mut args = match model.provider {
        Provider::Codex => vec![
            "exec",
            "--ephemeral",
            "--ignore-user-config",
            "--skip-git-repo-check",
            "--no-subagents",
            "--sandbox",
            "read-only",
            "--disable",
            "shell_tool",
            "--disable",
            "apps",
            "-c",
            "web_search=\"disabled\"",
            "-c",
            "project_doc_max_bytes=0",
            "-c",
            "skills.include_instructions=false",
            "-c",
            "skills.bundled.enabled=false",
            "--color",
            "never",
            "--json",
        ],
        Provider::Claude => vec![
            "--print",
            "--restricted",
            "--strict-mcp-config",
            "--settings",
            r#"{"autoMemoryEnabled":false,"pluginConfigs":{"cc-plugin-agents-md@builtin":{"options":{"instructionFiles":"managed-only"}}},"claudeMdExcludes":["**/CLAUDE.md","**/AGENTS.md","**/CLAUDE.local.md"]}"#,
            "--system-prompt",
            "You are a Nexo text assistant. Do not access files, commands or tools. Answer only from the provided user message.",
            "--tools",
            "",
            "--disable-slash-commands",
            "--no-session-persistence",
            "--permission-mode",
            "dontAsk",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
        ],
        _ => unreachable!(),
    };
    if model.id != "default" {
        args.extend(["--model", model.id.as_str()])
    }
    if model.provider == Provider::Codex {
        args.push("-")
    }
    args.into_iter().map(str::to_owned).collect()
}

// project_doc_max_bytes is independent of the global AGENTS.md in CODEX_HOME.
// In that case run with an empty profile under the same protected directory.
// Only the CLI reads its own login, through a file symlink. Never copy a token,
// move the user's instructions or use hard links that break session refresh.
#[cfg(windows)]
pub(super) fn isolated_codex_home(home: &Path) -> Result<Option<tempfile::TempDir>> {
    use std::os::windows::fs::symlink_file;
    if !home.join("AGENTS.override.md").try_exists()? && !home.join("AGENTS.md").try_exists()? {
        return Ok(None);
    }
    let profile = tempfile::Builder::new().prefix("nexo-").tempdir_in(home)?;
    let session = home.join("auth.json");
    if session.try_exists()? {
        symlink_file(&session, profile.path().join("auth.json"))?;
    }
    Ok(Some(profile))
}

#[cfg(windows)]
pub(super) fn job_for(child: &tokio::process::Child) -> Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    let handle = child
        .raw_handle()
        .context("El proveedor se cerró antes de tiempo.")?;
    // SAFETY: CreateJobObjectW returns a new, owned handle or null. The child handle
    // remains borrowed through both calls. Windows copies the entire limits structure.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(job.as_raw_handle(), handle) == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
        Ok(job)
    }
}

pub(super) async fn run(
    exe: &Path,
    model: &Model,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    let mut command = Command::new(exe);
    #[cfg(windows)]
    let _profile = if model.provider == Provider::Codex {
        let home = super::codex_home();
        let profile = isolated_codex_home(&home)
            .context("No se pudieron aislar las instrucciones globales de Codex. Windows debe permitir enlaces simbólicos en el perfil. No se envió la consulta.")?;
        command.env(
            "CODEX_HOME",
            profile.as_ref().map_or(home.as_path(), |p| p.path()),
        );
        profile
    } else {
        None
    };
    if model.provider == Provider::Claude {
        command
            .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
    }
    command.args(args(model));
    let dir = directory()?;
    process(command, dir.path(), model.provider, prompt, send).await
}

pub(super) fn directory() -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix("nexo-agent-")
        .tempdir()
        .context("No se pudo preparar la carpeta temporal del agente.")
}

/// Read a catalogue, never a turn. Limit both output and lifetime, even
/// when a CLI is offline or tries to start an interactive login.
pub(super) async fn probe(mut command: Command) -> Option<String> {
    const LIMIT: u64 = 512 * 1024;
    let dir = directory().ok()?;
    command
        .current_dir(dir.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("NO_COLOR", "1")
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut child = command.spawn().ok()?;
    #[cfg(windows)]
    let _job = job_for(&child).ok()?;
    let mut bytes = vec![];
    child
        .stdout
        .take()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .ok()?;
    if bytes.len() as u64 > LIMIT || !child.wait().await.ok()?.success() {
        return None;
    }
    String::from_utf8(bytes).ok()
}

pub(super) async fn process(
    mut process: Command,
    dir: &Path,
    kind: Provider,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    // A one-shot consultation is not a session that other agents can write to.
    process
        .env("PUENTE_DISABLE_HOOKS", "1")
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    process.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut child = process
        .spawn()
        .context("No se ha podido abrir la CLI del proveedor.")?;
    #[cfg(windows)]
    let _job = job_for(&child).context("No se ha podido supervisar el proceso del proveedor.")?;
    let mut input = child.stdin.take().context("No hay entrada para la CLI.")?;
    let mut output = child.stdout.take().context("No hay salida de la CLI.")?;
    let mut errors = child
        .stderr
        .take()
        .context("No se pudo leer el estado de la CLI.")?;
    // All three pipes are serviced concurrently, including when a CLI rejects its options.
    let write = async move {
        input.write_all(prompt.as_bytes()).await?;
        input.shutdown().await
    };
    let stderr = async move {
        let mut buf = [0u8; 4096];
        let mut bytes = Vec::new();
        loop {
            let n = errors.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            if bytes.len() < 16 * 1024 {
                bytes.extend_from_slice(&buf[..n]);
            }
        }
        Ok::<_, anyhow::Error>(bytes)
    };
    let mut parser = Stream::new(kind);
    let stdout = async {
        let mut buf = [0u8; 8192];
        loop {
            let n = output.read(&mut buf).await?;
            if n == 0 {
                break;
            }
            parser.feed(&buf[..n], send)?;
        }
        Ok::<_, anyhow::Error>(())
    };
    let ((), errors, written) = tokio::try_join!(stdout, stderr, async { Ok(write.await) })?;
    if !child.wait().await?.success() {
        bail!(failure_message(&String::from_utf8_lossy(&errors)))
    }
    written.context("El proveedor no aceptó la petición.")?;
    parser.finish(send)
}
