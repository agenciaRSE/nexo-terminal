//! Follow the local journals of interactive agents running inside Nexo.
//! A single background worker does the discovery, away from ConPTY and the UI.
mod archives;
mod events;
mod history;
pub(crate) use history::History;
mod sources;
#[cfg(test)]
mod tests;
mod win;

use crate::{analytics::Store, router::Provider, terminal::Terminals};
use events::Events;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

#[derive(Debug, Clone, Copy)]
struct AgentProcess {
    pid: u32,
    pane: u32,
    provider: Provider,
    since: i64,
}

#[derive(Default)]
struct Tail {
    offset: u64,
    partial: Vec<u8>,
    oversized: bool,
}
impl Tail {
    // Do not parse a trailing half record. Bound both the line allocation and
    // the work per poll in case a journal contains large tool results.
    fn read(&mut self, mut file: File, mut consume: impl FnMut(&[u8])) -> std::io::Result<()> {
        if file.metadata()?.len() < self.offset {
            // Do not replay old turns if the CLI compacted the file.
            self.offset = file.metadata()?.len();
            self.partial.clear();
            self.oversized = false;
            return Ok(());
        }
        file.seek(SeekFrom::Start(self.offset))?;
        const LIMIT: usize = 1024 * 1024;
        let mut reader = BufReader::with_capacity(32768, file.take(8 * 1024 * 1024));
        loop {
            if self.oversized {
                if reader.fill_buf()?.is_empty() {
                    break;
                }
                // Keep the flag if this chunk ends in the middle of a long line.
                let chunk = reader.fill_buf()?;
                let count = chunk
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(chunk.len(), |i| {
                        self.oversized = false;
                        i + 1
                    });
                reader.consume(count);
                self.offset += count as u64;
                continue;
            }
            let left = LIMIT - self.partial.len();
            let count = reader
                .by_ref()
                .take(left as u64)
                .read_until(b'\n', &mut self.partial)?;
            if count == 0 {
                break;
            }
            self.offset += count as u64;
            if self.partial.ends_with(b"\n") {
                consume(&self.partial);
                self.partial.clear();
            } else if self.partial.len() >= LIMIT {
                self.partial.clear();
                self.oversized = true;
            }
        }
        Ok(())
    }
}

struct Journal {
    tail: Tail,
    events: Events,
    pane: u32,
    title: String,
}
impl Journal {
    fn take(&mut self, path: &PathBuf, db: &Store) -> bool {
        if let Ok(file) = File::open(path) {
            let _ = self.tail.read(file, |line| self.events.read(line, db));
            self.events.flush(db);
        }
        std::mem::take(&mut self.events.changed)
    }
}

// The executable is only a display fallback. An OSC title or an arbitrary
// runtime name never enables an editor's keyboard shortcuts or journal reader.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Client {
    Provider(Provider),
    Program(String),
}

#[derive(Default)]
struct Discovery {
    agents: Vec<AgentProcess>,
    clients: BTreeMap<u32, Client>,
}

#[derive(Clone, Serialize, Default, PartialEq, Eq)]
pub(crate) struct Snapshot {
    titles: BTreeMap<u32, String>,
    clients: BTreeMap<u32, Client>,
    failed: bool,
}

#[derive(Default)]
struct Monitor {
    journals: HashMap<(u32, PathBuf), Journal>,
    observed: archives::observed::Observed,
    last: Snapshot,
}

impl Monitor {
    fn poll(&mut self, found: Discovery, db: &Store) -> Option<Snapshot> {
        let processes = found.agents.as_slice();
        let mut snapshot = Snapshot {
            clients: found.clients,
            ..Default::default()
        };
        let (mut changed, failed) = self.observed.poll(processes, db, &mut snapshot);
        snapshot.failed = failed;
        let mut present = HashMap::new();
        for src in sources::find(processes) {
            let p = src.process;
            let key = (p.pid, src.path);
            let mut j = self.journals.remove(&key).unwrap_or_else(|| Journal {
                tail: Tail::default(),
                events: Events::session(p.provider, p.since, &src.id, false),
                pane: p.pane,
                title: String::new(),
            });
            if !src.name.is_empty() {
                j.title = src.name
            }
            changed |= j.take(&key.1, db);
            j.events.notify(&j.title, j.pane);
            snapshot.failed |= j.events.failed;
            if !j.events.ignored {
                let name = if j.title.is_empty() {
                    &j.events.name
                } else {
                    &j.title
                };
                if !name.is_empty() {
                    snapshot.titles.insert(j.pane, name.clone());
                }
            }
            present.insert(key, j);
        }
        for (key, mut j) in self.journals.drain() {
            if processes.iter().any(|p| p.pid == key.0 && p.pane == j.pane) {
                // A writer marker can disappear briefly during an atomic save.
                // Keep the offset, but do not read again without ownership proof.
                present.insert(key, j);
            } else {
                changed |= j.take(&key.1, db);
                j.events.close(db);
                j.events.notify(&j.title, j.pane);
                changed |= j.events.changed;
                snapshot.failed |= j.events.failed;
            }
        }
        self.journals = present;
        if snapshot != self.last || changed {
            self.last = snapshot.clone();
            Some(snapshot)
        } else {
            None
        }
    }
}

pub(crate) struct Worker {
    stop: mpsc::Sender<()>,
    handle: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Worker {
    pub(crate) fn start(
        terminals: Arc<Terminals>,
        db: Arc<Store>,
        emit: impl Fn(Snapshot) + Send + 'static,
    ) -> Self {
        let (stop, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let mut monitor = Monitor::default();
            while let Err(RecvTimeoutError::Timeout) = rx.recv_timeout(Duration::from_secs(1)) {
                if let Some(processes) = win::agents(&terminals.roots())
                    && let Some(s) = monitor.poll(processes, &db)
                {
                    emit(s)
                }
            }
            monitor.poll(Discovery::default(), &db);
        });
        Self {
            stop,
            handle: Mutex::new(Some(handle)),
        }
    }
    pub(crate) fn stop(&self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.handle.lock().unwrap().take() {
            let _ = thread.join();
        }
    }
}
