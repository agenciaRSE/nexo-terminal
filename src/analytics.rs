//! Only typed usage metadata crosses this boundary. No user or assistant text.
use crate::router::{Agent, History, Provider};
use anyhow::{Result, ensure};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
    sync::Mutex,
    time::Duration,
};

pub fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}
pub fn task_id() -> i64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static LAST: AtomicI64 = AtomicI64::new(0);
    // Keep distinct microsecond IDs for simultaneous tasks and exact integers in JS.
    let now = (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1000) as i64;
    let mut last = LAST.load(Ordering::Relaxed);
    loop {
        let next = now.max(last + 1);
        match LAST.compare_exchange_weak(last, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(previous) => last = previous,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize)]
pub struct Usage {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cached: Option<u64>,
    pub usd: Option<f64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,
    Ok,
    Error,
    Cancelled,
}
impl Status {
    fn id(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Cancelled => "cancelled",
        }
    }
}
pub struct Measurement {
    pub task: i64,
    pub started: i64,
    pub agent: Agent,
    pub provider: Provider,
    pub model: String,
    pub key: String,
    pub duration: u64,
    pub status: Status,
    pub usage: Usage,
}
#[derive(Debug, Serialize)]
pub struct Recent {
    pub started: i64,
    pub origin: &'static str,
    pub agent: String,
    pub provider: String,
    pub model: String,
    pub duration: u64,
    pub status: Status,
    pub usage: Usage,
    pub helpful: Option<bool>,
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub calls: u64,
    pub running: u64,
    pub ok: u64,
    pub errors: u64,
    pub cancelled: u64,
    pub measured: u64,
    pub tokens: u64,
    pub input: u64,
    pub output: u64,
    pub cached: u64,
    pub cache_measured: u64,
    pub usd: f64,
    pub billed: u64,
    pub timed: u64,
    pub mean_ms: u64,
    pub p95_ms: u64,
    pub rated: u64,
    pub helpful: u64,
    #[serde(skip)]
    durations: Vec<u64>,
}
impl Stats {
    fn add(&mut self, r: &Recent) {
        self.calls += 1;
        match r.status {
            Status::Running => self.running += 1,
            Status::Ok => {
                self.ok += 1;
                // Some clients keep the start time only. An unknown duration
                // must not lower either latency statistic.
                if r.duration > 0 || r.origin != "local" {
                    self.timed += 1;
                    self.durations.push(r.duration)
                }
            }
            Status::Error => self.errors += 1,
            Status::Cancelled => self.cancelled += 1,
        }
        if let Some(helpful) = r.helpful {
            self.rated += 1;
            self.helpful += u64::from(helpful);
        }
        let u = r.usage;
        if let (Some(a), Some(b)) = (u.input, u.output) {
            self.measured += 1;
            self.tokens += a + b;
            self.input += a;
            self.output += b;
            if let Some(cached) = u.cached {
                self.cached += cached;
                self.cache_measured += 1;
            }
        }
        if let Some(usd) = u.usd {
            self.billed += 1;
            self.usd += usd
        }
    }
    fn finish(&mut self) {
        if let Some(mean) = self.durations.iter().sum::<u64>().checked_div(self.timed) {
            self.mean_ms = mean;
            let index = (self.timed * 95).div_ceil(100) as usize - 1;
            self.p95_ms = *self.durations.select_nth_unstable(index).1;
            self.durations = Vec::new();
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Group {
    pub name: String,
    pub provider: String,
    pub stats: Stats,
}
type Groups = BTreeMap<(String, String), Stats>;
fn groups(map: Groups, sort: bool) -> Vec<Group> {
    let mut list = map
        .into_iter()
        .map(|((name, provider), mut stats)| {
            stats.finish();
            Group {
                name,
                provider,
                stats,
            }
        })
        .collect::<Vec<_>>();
    if sort {
        list.sort_by_key(|g| std::cmp::Reverse(g.stats.calls))
    }
    list
}
#[derive(Debug, Serialize)]
pub struct Report {
    pub tasks: usize,
    pub external: usize,
    pub summary: Stats,
    pub models: Vec<Group>,
    pub providers: Vec<Group>,
    pub agents: Vec<Group>,
    pub days: Vec<Group>,
    pub recent: Vec<Recent>,
}

impl Report {
    pub fn csv(&self) -> String {
        use std::fmt::Write;
        fn cell(s: &str) -> String {
            let s = s.replace(['\r', '\n', '\t'], " ").replace('"', "\"\"");
            let prefix = if s.trim_start().starts_with(['=', '+', '-', '@']) {
                "'"
            } else {
                ""
            };
            format!("\"{prefix}{s}\"")
        }
        let mut csv = String::from(crate::lang::pick(
            "\u{feff}Desde;Hasta;Proveedor;Modelo;Llamadas;Correctas;Errores;Canceladas;Duración media (ms);P95 (ms);Llamadas con tokens;Entrada;Salida;En caché;Llamadas con coste;Coste comunicado (USD);Valoraciones;Útiles;En curso\r\n",
            "\u{feff}From;To;Provider;Model;Calls;Successful;Errors;Cancelled;Average duration (ms);P95 (ms);Calls with tokens;Input;Output;Cached;Calls with cost;Reported cost (USD);Ratings;Helpful;In progress\r\n",
        ));
        let from = self.days.first().map_or("", |d| d.name.as_str());
        let to = self.days.last().map_or("", |d| d.name.as_str());
        for g in &self.models {
            let s = &g.stats;
            let number = |n: u64| {
                if s.measured > 0 {
                    n.to_string()
                } else {
                    String::new()
                }
            };
            let cached = if s.cache_measured > 0 {
                s.cached.to_string()
            } else {
                String::new()
            };
            let latency = |n: u64| {
                if s.timed > 0 {
                    n.to_string()
                } else {
                    String::new()
                }
            };
            let price = if s.billed > 0 {
                format!("{:.6}", s.usd).replace('.', ",")
            } else {
                String::new()
            };
            let _ = write!(
                csv,
                "{from};{to};{};{};{};{};{};{};{};{};{};{};{};{};{};{price};{};{};{}\r\n",
                cell(&g.provider),
                cell(&g.name),
                s.calls,
                s.ok,
                s.errors,
                s.cancelled,
                latency(s.mean_ms),
                latency(s.p95_ms),
                s.measured,
                number(s.input),
                number(s.output),
                cached,
                s.billed,
                s.rated,
                s.helpful,
                s.running
            );
        }
        csv
    }
}

pub struct Store(Mutex<Connection>);
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }
    pub fn memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(db: Connection) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(2))?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL;
            PRAGMA synchronous=NORMAL;
            PRAGMA secure_delete=ON;
            PRAGMA temp_store=MEMORY;
            PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS runs(
                id INTEGER PRIMARY KEY,
                task INTEGER NOT NULL,
                started INTEGER NOT NULL,
                agent TEXT NOT NULL,
                provider TEXT NOT NULL,
                model TEXT NOT NULL,
                requested TEXT NOT NULL,
                duration INTEGER NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('ok','error','cancelled')),
                input INTEGER, output INTEGER, cached INTEGER, usd REAL
            ) STRICT;
            CREATE INDEX IF NOT EXISTS runs_started ON runs(started);
            CREATE TEMP TABLE live AS SELECT * FROM runs WHERE 0;
            CREATE UNIQUE INDEX temp.live_task ON live(task);
            CREATE INDEX IF NOT EXISTS runs_request ON runs(requested);
            CREATE TABLE IF NOT EXISTS history_reset(id INTEGER PRIMARY KEY, cleared INTEGER NOT NULL);
            CREATE TEMP TABLE external AS SELECT * FROM runs WHERE 0;
            CREATE UNIQUE INDEX temp.external_key ON external(requested);
            CREATE INDEX temp.external_task ON external(task);
            CREATE INDEX IF NOT EXISTS runs_task ON runs(task,agent);
            CREATE TABLE IF NOT EXISTS feedback(
                run INTEGER PRIMARY KEY REFERENCES runs(id) ON DELETE CASCADE,
                helpful INTEGER NOT NULL CHECK(helpful IN (0,1))
            ) STRICT;",
        )?;
        Ok(Self(Mutex::new(db)))
    }
    pub fn record(&self, r: &Measurement) -> Result<()> {
        self.save(r, false)
    }
    #[cfg(all(windows, feature = "desktop"))]
    pub(crate) fn external(&self, r: &Measurement) -> Result<()> {
        self.save(r, true)
    }
    fn save(&self, r: &Measurement, external: bool) -> Result<()> {
        ensure!(
            r.model.len() <= 160 && r.key.len() <= 192 && r.duration <= 86_400_000,
            "Metadatos fuera de rango."
        );
        let u = r.usage;
        ensure!(
            [u.input, u.output, u.cached]
                .into_iter()
                .flatten()
                .all(|n| n <= 1_000_000_000)
                && u.usd.is_none_or(|x| (0.0..=1_000_000.0).contains(&x)),
            "Consumo fuera de rango."
        );
        // The connection lock makes the hand-off from live to saved atomic for readers.
        // A temporary row never survives a crash or appears as a successful response.
        let db = self.0.lock().unwrap();
        if !external
            && r.key.starts_with("cli:")
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM runs WHERE requested=?1
             UNION ALL SELECT 1 FROM history_reset WHERE cleared>=?2)",
                (&r.key, r.started),
                |row| row.get::<_, bool>(0),
            )?
        {
            db.execute("DELETE FROM live WHERE task=?", [r.task])?;
            return Ok(());
        }
        let sql = if external {
            // Reconstructed history is session-local. A confirmed Nexo measurement
            // always wins, regardless of which reader saw the event first.
            if db.query_row(
                "SELECT EXISTS(SELECT 1 FROM runs WHERE requested=?1
                UNION ALL SELECT 1 FROM live WHERE requested=?1
                UNION ALL SELECT 1 FROM history_reset WHERE cleared>=?2)",
                (&r.key, r.started),
                |row| row.get::<_, bool>(0),
            )? {
                return Ok(());
            }
            "INSERT OR REPLACE INTO external(task,started,agent,provider,model,requested,duration,status,input,output,cached,usd)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)"
        } else if r.status == Status::Running {
            "INSERT OR REPLACE INTO live(task,started,agent,provider,model,requested,duration,status,input,output,cached,usd)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)"
        } else {
            db.execute("DELETE FROM live WHERE task=?", [r.task])?;
            "INSERT INTO runs(task,started,agent,provider,model,requested,duration,status,input,output,cached,usd)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?)"
        };
        if !external && r.key.starts_with("cli:") {
            db.execute("DELETE FROM external WHERE requested=?", [&r.key])?;
        }
        db.execute(
            sql,
            params![
                r.task,
                r.started,
                r.agent.id(),
                r.provider.id(),
                r.model,
                r.key,
                r.duration as u32,
                r.status.id(),
                u.input.map(|n| n as u32),
                u.output.map(|n| n as u32),
                u.cached.map(|n| n as u32),
                u.usd
            ],
        )?;
        Ok(())
    }
    #[cfg(all(windows, feature = "desktop"))]
    pub(crate) fn hide_external(&self, task: i64) {
        let _ = self
            .0
            .lock()
            .unwrap()
            .execute("DELETE FROM external WHERE task=?", [task]);
    }
    pub(crate) fn discard_live(&self, task: i64) {
        let _ = self
            .0
            .lock()
            .unwrap()
            .execute("DELETE FROM live WHERE task=?", [task]);
    }
    pub fn rate(&self, task: i64, agent: Agent, value: Option<bool>) -> Result<()> {
        use rusqlite::OptionalExtension;
        let db = self.0.lock().unwrap();
        let id = db
            .query_row(
                "SELECT id FROM runs WHERE task=? AND agent=? AND status='ok'",
                (task, agent.id()),
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .ok_or_else(|| anyhow::anyhow!("No hay métricas guardadas para esta respuesta."))?;
        if let Some(helpful) = value {
            db.execute("INSERT INTO feedback(run,helpful) VALUES (?,?) ON CONFLICT(run) DO UPDATE SET helpful=excluded.helpful",(id,helpful))?;
        } else {
            db.execute("DELETE FROM feedback WHERE run=?", [id])?;
        }
        Ok(())
    }
    pub fn clear(&self) -> Result<()> {
        let db = self.0.lock().unwrap();
        ensure!(
            !db.query_row("SELECT EXISTS(SELECT 1 FROM live)", [], |r| r
                .get::<_, bool>(0))?,
            "Espera a que terminen las tareas antes de borrar el historial."
        );
        let tx = db.unchecked_transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO history_reset(id,cleared) VALUES(1,?)",
            [now_ms()],
        )?;
        tx.execute_batch("DELETE FROM runs; DELETE FROM external;")?;
        tx.commit()?;
        db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    pub fn history(&self, now: i64) -> Result<Vec<History>> {
        let db = self.0.lock().unwrap();
        let mut stmt=db.prepare_cached("SELECT requested,agent,count(*),sum(status='error'),
            CAST(coalesce(avg(CASE WHEN status='ok' THEN duration END),0) AS INTEGER),
            count(helpful),coalesce(sum(helpful),0)
            FROM runs LEFT JOIN feedback ON run=runs.id WHERE started BETWEEN ? AND ? AND status!='cancelled' AND requested!='' AND substr(requested,1,4)!='cli:' GROUP BY requested,agent")?;
        let rows = stmt.query_map((now - 30 * 86_400_000, now), |r| {
            Ok(History {
                key: r.get(0)?,
                agent: Agent::from_id(&r.get::<_, String>(1)?).unwrap_or(Agent::Shell),
                count: r.get(2)?,
                errors: r.get(3)?,
                avg_ms: r.get::<_, u32>(4)?.into(),
                rated: r.get(5)?,
                helpful: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn report(&self, span: u32, now: i64) -> Result<Report> {
        self.scoped_report(span, now, false)
    }
    pub fn scoped_report(&self, span: u32, now: i64, device: bool) -> Result<Report> {
        ensure!([7, 30, 90].contains(&span), "Periodo no admitido.");
        let db = self.0.lock().unwrap();
        let mut days = Groups::new();
        let mut calendar = db.prepare_cached(
            "WITH RECURSIVE d(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM d WHERE i+1<?1)
            SELECT date(?2/1000,'unixepoch','localtime','-'||i||' days') FROM d",
        )?;
        for day in calendar.query_map((span, now), |r| r.get::<_, String>(0))? {
            days.insert((day?, String::new()), Stats::default());
        }
        let start = days.first_key_value().unwrap().0.0.clone();
        let mut stmt = db.prepare_cached(
            "SELECT task,started,agent,provider,model,duration,status,input,output,cached,usd,
            date(started/1000,'unixepoch','localtime'), helpful,history,substr(requested,1,4)='cli:' FROM
            (SELECT *,0 AS history FROM runs UNION ALL SELECT *,0 FROM live
              UNION ALL SELECT *,1 FROM external WHERE ?3 AND NOT EXISTS
              (SELECT 1 FROM runs WHERE runs.requested=external.requested)) AS activity
            LEFT JOIN feedback ON run=activity.id
            WHERE started BETWEEN unixepoch(?1,'utc')*1000 AND ?2 ORDER BY started DESC, id DESC",
        )?;
        let mut rows = stmt.query((start, now, device))?;
        let mut external = 0;
        let mut tasks = HashSet::new();
        let mut recent = Vec::new();
        let mut summary = Stats::default();
        let mut models = Groups::new();
        let mut providers = Groups::new();
        let mut agents = Groups::new();
        while let Some(row) = rows.next()? {
            tasks.insert(row.get::<_, i64>(0)?);
            let status = match row.get::<_, String>(6)?.as_str() {
                "running" => Status::Running,
                "ok" => Status::Ok,
                "cancelled" => Status::Cancelled,
                _ => Status::Error,
            };
            let started = row.get(1)?;
            let r = Recent {
                started,
                origin: if row.get::<_, bool>(13)? {
                    external += 1;
                    "local"
                } else if row.get::<_, bool>(14)? {
                    "terminal"
                } else {
                    "nexo"
                },
                agent: row.get(2)?,
                provider: row.get(3)?,
                model: row.get(4)?,
                duration: if status == Status::Running {
                    now.saturating_sub(started) as u64
                } else {
                    row.get::<_, u32>(5)?.into()
                },
                status,
                usage: Usage {
                    input: row.get::<_, Option<u32>>(7)?.map(u64::from),
                    output: row.get::<_, Option<u32>>(8)?.map(u64::from),
                    cached: row.get::<_, Option<u32>>(9)?.map(u64::from),
                    usd: row.get(10)?,
                },
                helpful: row.get(12)?,
            };
            summary.add(&r);
            models
                .entry((r.model.clone(), r.provider.clone()))
                .or_default()
                .add(&r);
            providers
                .entry((r.provider.clone(), String::new()))
                .or_default()
                .add(&r);
            agents
                .entry((r.agent.clone(), String::new()))
                .or_default()
                .add(&r);
            days.entry((row.get(11)?, String::new()))
                .or_default()
                .add(&r);
            if recent.len() < 40 {
                recent.push(r)
            }
        }
        summary.finish();
        Ok(Report {
            tasks: tasks.len(),
            external,
            summary,
            models: groups(models, true),
            providers: groups(providers, true),
            agents: groups(agents, true),
            days: groups(days, false),
            recent,
        })
    }
}
