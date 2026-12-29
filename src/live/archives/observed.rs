//! Attribute a native session only when its per-session file or lock belongs
//! to a process in a Nexo pane. A shared database, executable name, timestamp
//! or matching working directory alone cannot prove this.
use super::*;
#[cfg(test)]
use crate::live::win;
use crate::live::{
    Activity, AgentProcess, Client, Ended, Snapshot as LiveSnapshot, owners::Owners,
};
use crate::session::Conversation;
use serde::Deserialize;

pub(super) struct Binding {
    pub kind: Kind,
    pub process: AgentProcess,
    pub path: PathBuf,
}
#[derive(Default)]
pub(in crate::live) struct Observed {
    sessions: HashMap<(u32, PathBuf), Session>,
    pub(super) ended: Vec<Ended>,
}
struct Session {
    kind: Kind,
    pane: u32,
    since: i64,
    last: Option<Stamp>,
    active: Option<Measurement>,
    saved: HashSet<String>,
}
fn uses(path: &Path, owners: &mut Owners) -> Vec<u32> {
    if !regular(path) {
        return vec![];
    }
    owners.of(path).to_vec()
}

#[derive(Deserialize)]
struct Holder {
    pid: u32,
    hostname: Option<String>,
}

fn bindings(processes: &[AgentProcess], known: &mut Owners) -> Vec<Binding> {
    let mut list = Vec::new();
    let has = |provider| processes.iter().any(|p| p.provider == provider);
    let mut bind = |provider, kind, path: PathBuf, owners: &[u32]| {
        let mut matched = processes
            .iter()
            .filter(|p| p.provider == provider && owners.contains(&p.pid));
        if let Some(&process) = matched.next()
            && matched.next().is_none()
            && regular(&path)
        {
            list.push(Binding {
                kind,
                process,
                path,
            });
        }
    };
    if has(Provider::Antigravity) {
        let dir = discover::agy_home().join("presence");
        for lock in children(&dir, false).take(LIMIT) {
            if lock.extension().is_none_or(|x| x != "lock") {
                continue;
            }
            let Some(id) = lock
                .file_stem()
                .and_then(|n| n.to_str())
                .filter(|id| uuid(id))
            else {
                continue;
            };
            let owners = uses(&lock, known);
            if owners
                .iter()
                .any(|pid| processes.iter().any(|p| p.pid == *pid))
            {
                bind(
                    Provider::Antigravity,
                    Kind::Agy,
                    discover::agy_home()
                        .join("conversations")
                        .join(format!("{id}.db")),
                    &owners,
                );
            }
        }
    }
    if has(Provider::Kimi) {
        let root = profile("KIMI_CODE_HOME", ".kimi-code");
        let locks = root.join("locks/sessions");
        let host = std::env::var("COMPUTERNAME").unwrap_or_default();
        let mut owners = HashMap::new();
        for lock in children(&locks, false).take(1024) {
            if lock.extension().is_none_or(|x| x != "lock") {
                continue;
            }
            let Some(id) = lock
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| valid(s))
            else {
                continue;
            };
            if let Ok(bytes) = read_file(&lock, 8192)
                && let Ok(holder) = serde_json::from_slice::<Holder>(&bytes)
                && holder
                    .hostname
                    .as_ref()
                    .is_none_or(|n| n.is_empty() || n.eq_ignore_ascii_case(&host))
                && processes
                    .iter()
                    .any(|p| p.provider == Provider::Kimi && p.pid == holder.pid)
            {
                owners.insert(id.to_owned(), holder.pid);
            }
        }
        if !owners.is_empty() {
            for session in discover::sessions(&root) {
                if let Some(pid) = session
                    .file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|s| owners.get(s))
                {
                    bind(
                        Provider::Kimi,
                        Kind::Kimi,
                        session.join("agents/main/wire.jsonl"),
                        &[*pid],
                    )
                }
            }
        }
    }
    if has(Provider::DeepSeek) {
        for session in discover::sessions(&profile("DSH_HOME", ".dsh")) {
            for name in [
                "session.v4.jsonl.zstd",
                "session.v4.jsonl",
                "session.v3.jsonl",
            ] {
                let path = session.join(name);
                if regular(&path) {
                    let owners = uses(&path, known);
                    bind(Provider::DeepSeek, Kind::DeepSeek, path, &owners);
                    break;
                }
            }
        }
    }
    list
}

pub(super) fn labels(sources: &[Binding], snapshot: &mut LiveSnapshot) {
    // Refresh labels independently of metric stamps. A client with two
    // main journals open cannot be assigned a title unambiguously.
    let mut named = HashSet::new();
    for src in sources {
        let p = src.process;
        if matches!(snapshot.clients.get(&p.pane), Some(Client::Provider(owner)) if *owner != p.provider)
        {
            continue;
        }
        snapshot
            .clients
            .insert(p.pane, Client::Provider(p.provider));
        if src.kind == Kind::Agy
            && let Some(id) = src.path.file_stem().and_then(|s| s.to_str())
        {
            snapshot.owns(
                p.pane,
                Conversation {
                    provider: p.provider,
                    id: id.to_owned(),
                    cwd: None,
                },
            );
        }
        let title = match src.kind {
            Kind::Agy => agy::title(&src.path),
            Kind::Kimi | Kind::DeepSeek => journals::title(&src.path, src.kind),
            _ => None,
        };
        if let Some(title) = title.filter(|t| !t.trim().is_empty()) {
            if named.insert(p.pane) {
                snapshot.titles.insert(p.pane, title);
            } else {
                snapshot.titles.remove(&p.pane);
            }
        }
    }
}

impl Observed {
    pub(in crate::live) fn poll(
        &mut self,
        processes: &[AgentProcess],
        owners: &mut Owners,
        db: &Store,
        snapshot: &mut LiveSnapshot,
    ) -> (bool, bool) {
        let sources = bindings(processes, owners);
        labels(&sources, snapshot);
        let result = self.update(sources, processes, db);
        snapshot.ended.append(&mut self.ended);
        for session in self.sessions.values().filter(|s| s.active.is_some()) {
            snapshot.observe(session.pane, Activity::Working);
        }
        result
    }
    pub(super) fn update(
        &mut self,
        bindings: Vec<Binding>,
        processes: &[AgentProcess],
        db: &Store,
    ) -> (bool, bool) {
        let mut changed = false;
        let mut failed = false;
        for Binding {
            kind,
            process,
            path,
        } in bindings
        {
            let Some(sig) = stamp(&path, kind) else {
                continue;
            };
            let state = self
                .sessions
                .entry((process.pid, path.clone()))
                .or_insert_with(|| Session {
                    kind,
                    pane: process.pane,
                    since: process.since,
                    last: None,
                    active: None,
                    saved: HashSet::new(),
                });
            if state.since != process.since
                || (state.last.as_ref() == Some(&sig) && state.active.is_none())
            {
                continue;
            }
            let Ok(turns) = kind.read(&path, process.since) else {
                continue;
            };
            // The first read may contain turns that ended before Nexo saw them.
            let followed = state.last.is_some();
            state.last = Some(sig);
            let latest = turns.last().map(|m| m.started);
            for mut m in turns {
                if m.started < state.since
                    || state.saved.contains(&m.key)
                    || (m.status == Status::Running && Some(m.started) != latest)
                {
                    continue;
                }
                if let Some(old) = state.active.take() {
                    if old.key == m.key {
                        m.task = old.task
                    } else {
                        db.discard_live(old.task)
                    }
                }
                if db.record(&m).is_err() {
                    failed = true;
                    db.discard_live(m.task);
                    state.last = None;
                    continue;
                }
                changed = true;
                if m.status == Status::Running {
                    state.active = Some(m)
                } else {
                    if followed {
                        self.ended.push(Ended {
                            pane: process.pane,
                            status: m.status,
                            delivered: false,
                        });
                    }
                    state.saved.insert(m.key);
                }
            }
        }
        self.sessions.retain(|(pid, path), session| {
            if processes
                .iter()
                .any(|p| p.pid == *pid && session.since == p.since)
            {
                return true;
            }
            if let Some(mut pending) = session.active.take() {
                // On close, only complete an already observed turn, never a later one.
                if let Ok(turns) = session.kind.read(path, session.since)
                    && let Some(mut m) = turns
                        .into_iter()
                        .find(|m| m.key == pending.key && m.status != Status::Running)
                {
                    m.task = pending.task;
                    pending = m;
                } else {
                    finish(&mut pending, now_ms(), Status::Cancelled)
                }
                if db.record(&pending).is_err() {
                    db.discard_live(pending.task);
                    failed = true
                }
                changed = true;
            }
            false
        });
        (changed, failed)
    }
}

#[cfg(test)]
#[test]
#[ignore = "read only, set NEXO_TEST_AGY_ROOTS to the shell PIDs of named agy sessions"]
fn local_agy_titles() -> Result<()> {
    // Use real process ancestry and open file markers, without reading any
    // conversation steps or printing names, file paths or identifiers.
    let mut roots = HashMap::new();
    for pid in std::env::var("NEXO_TEST_AGY_ROOTS")?.split(',') {
        let pane = roots.len() as u32 + 1;
        roots.insert(pid.trim().parse::<u32>()?, pane);
    }
    let found = win::agents(&roots).expect("process snapshot");
    let sources = bindings(&found.agents, &mut Owners::default());
    let mut snapshot = LiveSnapshot {
        clients: found.clients,
        ..Default::default()
    };
    labels(&sources, &mut snapshot);
    for pane in roots.values() {
        ensure!(matches!(
            snapshot.clients.get(pane),
            Some(Client::Provider(Provider::Antigravity))
        ));
        ensure!(snapshot.titles.contains_key(pane));
        ensure!(sources.iter().any(|b| b.kind == Kind::Agy
            && b.process.pane == *pane
            && agy::title(&b.path).as_ref() == snapshot.titles.get(pane)));
    }
    println!("Verified {} named Antigravity panes", roots.len());
    Ok(())
}
