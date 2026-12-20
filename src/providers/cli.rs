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
            "--color",
            "never",
            "--json",
        ],
        Provider::Claude => vec![
            "--print",
            "--restricted",
            "--strict-mcp-config",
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

#[cfg(windows)]
fn job_for(child: &tokio::process::Child) -> Result<std::os::windows::io::OwnedHandle> {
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
    process(exe, args(model), model.provider, prompt, send).await
}

pub(super) async fn process(
    exe: &Path,
    options: Vec<String>,
    kind: Provider,
    prompt: &str,
    send: &mut impl FnMut(&str),
) -> Result<Answer> {
    let dir = tempfile::Builder::new()
        .prefix("nexo-agent-")
        .tempdir()
        .context("No se pudo preparar la carpeta temporal del agente.")?;
    let mut process = Command::new(exe);
    process
        .args(options)
        .current_dir(dir.path())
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
