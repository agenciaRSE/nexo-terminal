use crate::paths;
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::{Sender, bounded};
use portable_pty::{ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

const IN_FLIGHT: usize = 256 * 1024;
const MAX_TABS: usize = 16;
#[derive(Debug)]
pub enum Packet {
    Bytes(Vec<u8>),
    Exit(u32),
}

#[derive(Serialize)]
pub struct Shell {
    pub id: &'static str,
    pub name: &'static str,
    #[serde(skip)]
    path: PathBuf,
}

pub fn shells() -> Vec<Shell> {
    let win = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32");
    let program_files = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    let candidates = [
        ("pwsh", "PowerShell 7", paths::program("pwsh.exe")),
        (
            "powershell",
            "PowerShell",
            Some(win.join(r"WindowsPowerShell\v1.0\powershell.exe")),
        ),
        ("cmd", "CMD", Some(win.join("cmd.exe"))),
        (
            "bash",
            "Git Bash",
            Some(program_files.join(r"Git\bin\bash.exe")),
        ),
        ("wsl", "WSL", Some(win.join("wsl.exe"))),
    ];
    candidates
        .into_iter()
        .filter_map(|(id, name, p)| {
            p.filter(|f| f.is_file())
                .map(|path| Shell { id, name, path })
        })
        .collect()
}

fn size(cols: u16, rows: u16) -> Result<PtySize> {
    ensure!(
        (2..=900).contains(&cols) && (1..=500).contains(&rows),
        "Dimensiones de consola inválidas."
    );
    Ok(PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    })
}

fn command(shell: &str, cwd: Option<String>) -> Result<CommandBuilder> {
    let s = shells()
        .into_iter()
        .find(|s| s.id == shell)
        .context("Intérprete no disponible.")?;
    let dir = cwd
        .filter(|s| !s.is_empty() && s != "~")
        .map(PathBuf::from)
        .unwrap_or_else(paths::home);
    ensure!(
        dir.is_absolute() && dir.is_dir(),
        "Indica una carpeta absoluta que exista."
    );
    let mut cmd = CommandBuilder::new(s.path);
    cmd.cwd(dir);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "Nexo");
    match shell {
        "powershell" | "pwsh" => cmd.args([
            "-NoLogo",
            "-NoProfile",
            "-NoExit",
            "-Command",
            include_str!("prompt.ps1"),
        ]),
        "cmd" => cmd.arg("/d"),
        "bash" => cmd.args(["--login", "-i"]),
        _ => {}
    }
    Ok(cmd)
}

#[derive(Default)]
struct Flow {
    progress: Mutex<(usize, bool)>,
    ready: Condvar,
}
impl Flow {
    fn reserve(&self, n: usize) -> bool {
        let mut state = self.progress.lock().unwrap();
        while state.0 + n > IN_FLIGHT && !state.1 {
            state = self.ready.wait(state).unwrap();
        }
        if state.1 {
            return false;
        }
        state.0 += n;
        true
    }
    fn release(&self, n: usize) {
        let mut state = self.progress.lock().unwrap();
        state.0 = state.0.saturating_sub(n);
        self.ready.notify_one();
    }
    fn stop(&self) {
        self.progress.lock().unwrap().1 = true;
        self.ready.notify_all();
    }
}

// ConPTY often returns a single line per ReadFile. Avoid an IPC call per line:
// An idle terminal flushes immediately. During bursts the producer wakes the
// consumer on size or age, even on Windows versions with coarse timer resolution.
// At most 64 KiB waits here, in addition to the 256 KiB awaiting paint acknowledgements.
const BATCH_BYTES: usize = 16 * 1024;
const BATCH_AGE: Duration = Duration::from_millis(2);
#[derive(Default)]
struct Buffer {
    data: Vec<u8>,
    closed: bool,
    started: Option<Instant>,
    ready: bool,
    echo_budget: usize,
}
#[derive(Default)]
struct Pending {
    buffer: Mutex<Buffer>,
    changed: Condvar,
}
impl Pending {
    // Don't wait for a batch when the user has just typed something. Limit
    // this exception by bytes so a command printing megabytes stays batched.
    fn interactive(&self) {
        let mut buf = self.buffer.lock().unwrap();
        buf.echo_budget = 512;
        if !buf.data.is_empty() {
            self.changed.notify_one()
        }
    }
    fn push(&self, bytes: &[u8]) -> bool {
        let mut buf = self.buffer.lock().unwrap();
        while !buf.closed && buf.data.len() + bytes.len() > 64 * 1024 {
            buf.ready = true;
            self.changed.notify_one();
            buf = self.changed.wait(buf).unwrap();
        }
        if buf.closed {
            return false;
        }
        let old = buf.data.len();
        if old == 0 {
            buf.started = Some(Instant::now())
        }
        buf.data.extend_from_slice(bytes);
        if !buf.ready {
            let aged = buf.started.is_some_and(|t| t.elapsed() >= BATCH_AGE);
            buf.ready = buf.data.len() >= BATCH_BYTES || aged;
            if old == 0 || buf.ready {
                self.changed.notify_one()
            }
        }
        true
    }
    fn finish(&self) {
        self.buffer.lock().unwrap().closed = true;
        self.changed.notify_all();
    }
    fn pull(&self, last: Option<Instant>) -> Option<Vec<u8>> {
        let mut buf = self.buffer.lock().unwrap();
        while !buf.closed && buf.data.is_empty() {
            buf = self.changed.wait(buf).unwrap();
        }
        if buf.data.is_empty() {
            return None;
        }
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(8)) {
            let wait = BATCH_AGE.saturating_sub(buf.started.unwrap().elapsed());
            buf = self
                .changed
                .wait_timeout_while(buf, wait, |b| !b.closed && !b.ready && b.echo_budget == 0)
                .unwrap()
                .0;
        }
        let bytes = std::mem::take(&mut buf.data);
        buf.echo_budget = buf.echo_budget.saturating_sub(bytes.len());
        buf.ready = false;
        buf.started = None;
        self.changed.notify_one();
        Some(bytes)
    }
}

type Master = Arc<Mutex<Option<Box<dyn MasterPty + Send>>>>;
struct Session {
    pid: Option<u32>,
    master: Master,
    input: Sender<Vec<u8>>,
    killer: Option<Box<dyn ChildKiller + Send + Sync>>,
    output: Arc<Pending>,
    flow: Arc<Flow>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.flow.stop();
        self.output.finish();
        if let Some(killer) = &mut self.killer {
            let _ = killer.kill();
        }
    }
}

#[derive(Default)]
pub struct Terminals {
    inner: Mutex<HashMap<u32, Session>>,
}
impl Terminals {
    pub fn open<F>(
        &self,
        id: u32,
        shell: &str,
        cwd: Option<String>,
        cols: u16,
        rows: u16,
        sink: F,
    ) -> Result<()>
    where
        F: Fn(Packet) -> bool + Send + 'static,
    {
        let dims = size(cols, rows)?;
        let cmd = command(shell, cwd)?;
        let master: Master = Arc::default();
        let flow = Arc::new(Flow::default());
        let pending = Arc::new(Pending::default());
        let (input, keys) = bounded::<Vec<u8>>(128);
        let (exit, code) = bounded(1);
        {
            // Reserve the slot before spawning. Other tabs can keep writing and
            // acknowledging bytes while a shell is being loaded by Windows.
            let mut map = self.inner.lock().unwrap();
            ensure!(!map.contains_key(&id), "La sesión ya existe.");
            ensure!(
                map.len() < MAX_TABS,
                "Cierra una sesión para abrir otra. Se permiten 16 a la vez."
            );
            map.insert(
                id,
                Session {
                    pid: None,
                    master: master.clone(),
                    input,
                    killer: None,
                    output: pending.clone(),
                    flow: flow.clone(),
                },
            );
        }
        let spawned = (|| -> Result<_> {
            let pair = native_pty_system()
                .openpty(dims)
                .context("ConPTY no ha podido crear la consola.")?;
            let reader = pair.master.try_clone_reader()?;
            let writer = pair.master.take_writer()?;
            let child = pair
                .slave
                .spawn_command(cmd)
                .context("No se ha podido iniciar el intérprete.")?;
            Ok((pair.master, reader, writer, child))
        })();
        let (mut reader, mut writer, mut child) = {
            let mut map = self.inner.lock().unwrap();
            let slot = map.get_mut(&id).filter(|s| Arc::ptr_eq(&s.flow, &flow));
            let (handle, reader, writer, mut child) = match spawned {
                Ok(handles) => handles,
                Err(e) => {
                    if slot.is_some() {
                        map.remove(&id);
                    }
                    return Err(e);
                }
            };
            let Some(session) = slot else {
                drop(map);
                let _ = child.kill();
                bail!("Se cerró la sesión durante el inicio.")
            };
            *master.lock().unwrap() = Some(handle);
            session.pid = child.process_id();
            session.killer = Some(child.clone_killer());
            (reader, writer, child)
        };
        // Keep both blocking pipe operations off the WebView thread and independent of each other.
        thread::spawn(move || {
            for data in keys {
                if writer.write_all(&data).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            let result = child.wait().map(|s| s.exit_code()).unwrap_or(1);
            let _ = exit.send(result);
            // Closing the pseudoconsole makes the read side see EOF after its last bytes.
            let handle = master.lock().unwrap().take();
            drop(handle);
        });
        let stream = pending.clone();
        thread::spawn(move || {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                };
                if !stream.push(&buf[..n]) {
                    return;
                }
            }
            stream.finish();
        });
        thread::spawn(move || {
            let mut last = None;
            while let Some(bytes) = pending.pull(last) {
                if !flow.reserve(bytes.len()) || !sink(Packet::Bytes(bytes)) {
                    pending.finish();
                    return;
                }
                last = Some(Instant::now());
            }
            let _ = sink(Packet::Exit(code.recv().unwrap_or(1)));
        });
        Ok(())
    }

    pub fn write(&self, id: u32, text: &str) -> Result<()> {
        ensure!(text.len() <= 65_536, "Entrada demasiado larga.");
        let map = self.inner.lock().unwrap();
        let Some(s) = map.get(&id) else {
            bail!("Sesión cerrada.")
        };
        s.output.interactive();
        s.input
            .try_send(text.as_bytes().to_vec())
            .map_err(|_| anyhow::anyhow!("La consola no admite más entrada por ahora."))?;
        Ok(())
    }
    pub fn resize(&self, id: u32, cols: u16, rows: u16) -> Result<()> {
        let dims = size(cols, rows)?;
        let master = self
            .inner
            .lock()
            .unwrap()
            .get(&id)
            .context("Sesión cerrada.")?
            .master
            .clone();
        let guard = master.lock().unwrap();
        guard.as_ref().context("Sesión finalizada.")?.resize(dims)
    }
    pub fn ack(&self, id: u32, n: usize) {
        if let Some(s) = self.inner.lock().unwrap().get(&id) {
            s.flow.release(n)
        }
    }
    #[cfg(all(windows, feature = "desktop"))]
    pub(crate) fn roots(&self) -> HashMap<u32, u32> {
        self.inner
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(&id, session)| Some((session.pid?, id)))
            .collect()
    }
    pub fn close(&self, id: u32) {
        let closed = self.inner.lock().unwrap().remove(&id);
        drop(closed);
    }
    pub fn close_all(&self) {
        let closed = std::mem::take(&mut *self.inner.lock().unwrap());
        drop(closed);
    }
}
