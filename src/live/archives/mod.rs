//! Metadata from clients which store whole turns in snapshots, SQLite or wire logs.
//! This reader never runs a CLI or sends a prompt. Unsupported files are independent.
mod agy;
mod apps;
mod discover;
mod journals;
pub(super) mod observed;
mod opencode;
#[cfg(test)]
mod tests;

use super::{
    events::valid,
    history::children,
    sources::{profile, regular, uuid},
};
use crate::{
    analytics::{Measurement, Status, Store, Usage, now_ms, task_id},
    router::{Agent, Provider},
};
use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

const WINDOW: i64 = 91 * 86_400_000;
const LIMIT: usize = 50_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Agy,
    OpenCode,
    Kimi,
    DeepSeek,
    Warp,
    Ollama,
    LmStudio,
    Devia,
}

impl Kind {
    fn read(self, path: &Path, since: i64) -> Result<Vec<Measurement>> {
        match self {
            Self::Agy => agy::turns(path, since),
            Self::OpenCode => opencode::turns(path, since),
            Self::Kimi | Self::DeepSeek => journals::turns(path, self),
            Self::Warp => apps::warp(path, since),
            Self::Ollama => apps::ollama(path, since),
            Self::LmStudio => apps::lm_studio(path),
            Self::Devia => apps::devia(path),
        }
    }
}

fn database(path: &Path) -> Result<Connection> {
    // Do not use immutable=1: the most recent committed rows can be in the WAL.
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    db.busy_timeout(Duration::from_millis(45))?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA trusted_schema=OFF; PRAGMA temp_store=MEMORY;")?;
    Ok(db)
}

fn exists(db: &Connection, table: &str) -> bool {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name=? AND type='table')",
        [table],
        |r| r.get(0),
    )
    .unwrap_or(false)
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    ensure!(regular(path));
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit);
    Ok(bytes)
}

// Nexo's own headless calls already have definitive records, including ratings.
fn nexo(dir: &str) -> bool {
    let dir = dir.trim_end_matches(['/', '\\']);
    dir.rsplit(['/', '\\'])
        .next()
        .is_some_and(|s| s.to_ascii_lowercase().starts_with("nexo-agent-"))
}

fn turn(provider: Provider, id: &str, at: i64) -> Measurement {
    Measurement {
        task: task_id(),
        started: at,
        agent: Agent::Shell,
        provider,
        model: "default".into(),
        key: format!("cli:{}:{id}:{at}", provider.id()),
        duration: 0,
        status: Status::Running,
        usage: Usage::default(),
    }
}
fn model(m: &mut Measurement, name: &str) {
    if valid(name) {
        m.model = name.into();
    }
}
fn add_usage(m: &mut Measurement, u: Usage) {
    let add =
        |a: Option<u64>, b: Option<u64>| b.map(|x| a.unwrap_or_default().saturating_add(x)).or(a);
    m.usage.input = add(m.usage.input, u.input);
    m.usage.output = add(m.usage.output, u.output);
    m.usage.cached = add(m.usage.cached, u.cached);
    if let Some(usd) = u.usd.filter(|n| n.is_finite() && *n >= 0.0) {
        *m.usage.usd.get_or_insert(0.0) += usd;
    }
}
fn finish(m: &mut Measurement, at: i64, status: Status) {
    m.duration = at.saturating_sub(m.started).clamp(0, 86_400_000) as u64;
    m.status = status;
}

#[derive(PartialEq)]
struct Stamp {
    file: (u64, SystemTime),
    wal: Option<(u64, SystemTime)>,
    session: Option<(u64, SystemTime)>,
}
fn stamp(path: &Path, kind: Kind) -> Option<Stamp> {
    fn info(p: &Path) -> Option<(u64, SystemTime)> {
        let meta = p.symlink_metadata().ok()?;
        meta.is_file()
            .then_some((meta.len(), meta.modified().ok()?))
    }
    let file = info(path)?;
    let wal = if matches!(path.extension()?.to_str()?, "db" | "sqlite") {
        let mut name = path.as_os_str().to_os_string();
        name.push("-wal");
        info(Path::new(&name))
    } else {
        None
    };
    let session = match kind {
        Kind::Kimi | Kind::DeepSeek => info(&journals::session_dir(path).join("state.json")),
        _ => None,
    };
    Some(Stamp { file, wal, session })
}
struct Snapshot {
    stamp: Stamp,
    scanned: Instant,
    tasks: Vec<i64>,
    unfinished: bool,
}

#[derive(Default)]
pub(in crate::live) struct Archives {
    files: HashMap<PathBuf, Snapshot>,
}

impl Archives {
    pub(in crate::live) fn sync(&mut self, db: &Store) {
        self.refresh(db, discover::files())
    }
    fn refresh(&mut self, db: &Store, sources: Vec<(Kind, PathBuf)>) {
        let now = now_ms();
        let cutoff = SystemTime::now() - Duration::from_millis(WINDOW as u64);
        let mut present = HashSet::new();
        for (kind, path) in sources {
            let Some(stamp) = stamp(&path, kind) else {
                continue;
            };
            if stamp.file.1 < cutoff && stamp.wal.is_none_or(|(_, t)| t < cutoff) {
                continue;
            }
            if !present.insert(path.clone()) {
                continue;
            }
            if self.files.get(&path).is_some_and(|prev| {
                !prev.unfinished
                    && prev.stamp == stamp
                    && (stamp.wal.is_none() || prev.scanned.elapsed() < Duration::from_secs(12))
            }) {
                continue;
            }
            // Keep the last complete snapshot if the writer is busy or midway through a rewrite.
            let Ok(rows) = kind.read(&path, now - WINDOW) else {
                continue;
            };
            let mut tasks = Vec::with_capacity(rows.len());
            let unfinished = kind == Kind::Agy
                && rows
                    .last()
                    .is_some_and(|m| m.status == Status::Running && m.started > now - 86_400_000);
            for row in rows {
                if row.status == Status::Running {
                    continue;
                }
                if (now - WINDOW..=now + 1000).contains(&row.started) && db.external(&row).is_ok() {
                    tasks.push(row.task)
                }
            }
            // An active client can finish by updating its summary file alone.
            if let Some(old) = self.files.insert(
                path,
                Snapshot {
                    stamp,
                    scanned: Instant::now(),
                    tasks,
                    unfinished,
                },
            ) {
                for t in old.tasks {
                    db.hide_external(t)
                }
            }
        }
        self.files.retain(|p, s| {
            if present.contains(p) {
                return true;
            }
            for &t in &s.tasks {
                db.hide_external(t)
            }
            false
        });
    }
}
