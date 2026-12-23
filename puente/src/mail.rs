//! SQLite mailbox. Each operation has one short transaction, never held while waiting.
//! The schema and its rules belong to the reference edition. Do not change them here.
use crate::{idle, text, win};
use rusqlite::{
    Connection, ErrorCode, OptionalExtension, Row, Transaction, TransactionBehavior, params,
    params_from_iter,
};
use serde_json::{Map, Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ACTIVE: i64 = 45 * 60;
pub const RETENTION: i64 = 30 * 86400;

#[derive(Debug)]
pub struct Error {
    pub code: &'static str,
    message: String,
    details: Map<String, Value>,
}
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Map::new(),
        }
    }
    fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }
    pub fn data(self) -> Value {
        let mut error = Map::new();
        error.insert("code".into(), self.code.into());
        error.insert("message".into(), self.message.into());
        error.extend(self.details);
        json!({ "error": error })
    }
}
fn storage() -> Error {
    Error::new(
        "STORAGE",
        "Buzón no disponible. Revisa la ruta y los permisos locales.",
    )
}
impl From<rusqlite::Error> for Error {
    fn from(_: rusqlite::Error) -> Self {
        storage()
    }
}
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        storage()
    }
}
pub fn check(ok: bool, code: &'static str, message: impl Into<String>) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::new(code, message))
    }
}

/// The worktree that contains a folder, or the folder itself.
pub fn project(folder: &str) -> Result<String> {
    let path = Path::new(text::string(folder, "carpeta", 4096)?);
    check(
        path.is_absolute(),
        "INVALID",
        "cwd debe ser una ruta absoluta.",
    )?;
    let missing = || Error::new("PROJECT", "La carpeta del proyecto no existe.");
    let root = fs::canonicalize(path).map_err(|_| missing())?;
    check(root.is_dir(), "PROJECT", missing().message)?;
    let root = root
        .ancestors()
        .find(|p| p.join(".git").exists())
        .unwrap_or(&root)
        .to_string_lossy()
        .into_owned();
    let plain = match root.strip_prefix(r"\\?\UNC\") {
        Some(share) => format!(r"\\{share}"),
        None => root.strip_prefix(r"\\?\").unwrap_or(&root).to_owned(),
    };
    Ok(win::normcase(&plain))
}

fn home() -> Result<PathBuf> {
    if let Some(home) = env::var_os("PUENTE_HOME") {
        let home = PathBuf::from(home);
        check(
            home.is_absolute(),
            "INVALID",
            "PUENTE_HOME debe ser absoluto.",
        )?;
        return Ok(home);
    }
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(env::var_os("USERPROFILE")?).join(r"AppData\Local")))
        .map(|local| local.join(r"Puente\state"))
        .ok_or_else(storage)
}

const SCHEMA: &str = "
CREATE TABLE sessions(
    id TEXT PRIMARY KEY, handle TEXT NOT NULL UNIQUE,
    project TEXT NOT NULL, client TEXT NOT NULL, identity TEXT NOT NULL,
    name TEXT NOT NULL, seen INTEGER NOT NULL, closed INTEGER NOT NULL DEFAULT 0,
    notified INTEGER NOT NULL DEFAULT 0,
    UNIQUE(project, client, identity)
);
CREATE INDEX recent ON sessions(project, seen);
CREATE TABLE messages(
    id INTEGER PRIMARY KEY AUTOINCREMENT, sender TEXT NOT NULL REFERENCES sessions(id),
    created INTEGER NOT NULL, body TEXT NOT NULL, reply INTEGER,
    target TEXT NOT NULL, retry_key TEXT,
    UNIQUE(sender, retry_key)
);
CREATE INDEX age ON messages(created);
CREATE TABLE deliveries(
    recipient TEXT NOT NULL REFERENCES sessions(id),
    message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    confirmed INTEGER, PRIMARY KEY(recipient, message)
);
CREATE INDEX receipts ON deliveries(message);
CREATE INDEX pending ON deliveries(recipient, confirmed, message);
CREATE TABLE claims(
    project TEXT NOT NULL, resource TEXT NOT NULL, owner TEXT NOT NULL REFERENCES sessions(id),
    expires INTEGER NOT NULL, PRIMARY KEY(project, resource)
);
CREATE INDEX claim_owner ON claims(owner);
CREATE TABLE housekeeping(id INTEGER PRIMARY KEY, last INTEGER NOT NULL);
INSERT INTO housekeeping VALUES(1,0);
PRAGMA user_version=1;
";

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
pub fn random_hex(bytes: usize) -> String {
    let mut raw = vec![0u8; bytes];
    getrandom::fill(&mut raw).expect("Windows siempre ofrece números aleatorios");
    raw.iter().map(|b| format!("{b:02x}")).collect()
}
/// Unpadded base64url of 24 random bytes, as in Python's `secrets.token_urlsafe(24)`.
pub fn random_token() -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut raw = [0u8; 24];
    getrandom::fill(&mut raw).expect("Windows siempre ofrece números aleatorios");
    raw.chunks(3)
        .flat_map(|c| {
            let n = u32::from(c[0]) << 16 | u32::from(c[1]) << 8 | u32::from(c[2]);
            [18, 12, 6, 0].map(|shift| char::from(ALPHABET[(n >> shift & 63) as usize]))
        })
        .collect()
}
pub fn identity_key(native: &str) -> Result<String> {
    Ok(win::sha256(text::string(native, "sesión", 512)?.as_bytes()))
}

pub struct Me {
    pub id: String,
    pub handle: String,
    pub project: String,
    name: String,
    seen: i64,
    closed: bool,
    notified: i64,
}
fn me(row: &Row) -> rusqlite::Result<Me> {
    Ok(Me {
        id: row.get("id")?,
        handle: row.get("handle")?,
        project: row.get("project")?,
        name: row.get("name")?,
        seen: row.get("seen")?,
        closed: row.get("closed")?,
        notified: row.get("notified")?,
    })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Event {
    Start,
    Prompt,
    Tool,
    End,
}
pub struct Session {
    pub id: String,
    pub handle: String,
    pub pending: i64,
    name: String,
    project: String,
    client: String,
}
impl Session {
    pub fn json(self) -> Map<String, Value> {
        let value = json!({"id":self.id,"handle":self.handle,"client":self.client,"name":self.name,
            "project":self.project,"pending":self.pending});
        match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        }
    }
}

pub struct Mail {
    path: PathBuf,
    timeout: Duration,
}
impl Mail {
    pub fn open(timeout: Duration) -> Result<Self> {
        Self::at(&home()?, timeout)
    }
    pub fn at(home: &Path, timeout: Duration) -> Result<Self> {
        fs::create_dir_all(home)?;
        Ok(Self {
            path: home.join("mail.sqlite3"),
            timeout,
        })
    }
    pub fn exists(&self) -> bool {
        self.path.exists()
    }
    pub fn connection(&self) -> Result<Connection> {
        let db = Connection::open(&self.path)?;
        db.busy_timeout(self.timeout)?;
        db.pragma_update(None, "foreign_keys", true)?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(db)
    }
    pub fn transaction<T>(
        &self,
        write: bool,
        work: impl FnOnce(&Transaction, i64) -> Result<T>,
    ) -> Result<T> {
        let version =
            |db: &Connection| db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0));
        let mut db = self.connection()?;
        let found = version(&db)?;
        check(
            matches!(found, 0 | 1),
            "VERSION",
            "Actualiza Puente para abrir este buzón.",
        )?;
        if found == 0 {
            // A second simultaneous first user may finish creation before we lock.
            for retry in 1..=5 {
                match db.pragma_update(None, "journal_mode", "WAL") {
                    Err(e) if retry < 5 && busy(&e) => sleep(Duration::from_millis(30 * retry)),
                    result => {
                        result?;
                        break;
                    }
                }
            }
        }
        let tx = db.transaction_with_behavior(if write || found == 0 {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        })?;
        if found == 0 && version(&tx)? == 0 {
            tx.execute_batch(SCHEMA)?;
        }
        let now = now();
        if write
            && tx.query_row("SELECT last FROM housekeeping", [], |r| r.get::<_, i64>(0))?
                < now - 3600
        {
            tx.execute("DELETE FROM claims WHERE expires <= ?", [now])?;
            tx.execute("DELETE FROM messages WHERE created <= ?", [now - RETENTION])?;
            tx.execute(
                "DELETE FROM sessions WHERE seen <= ?
                 AND id NOT IN (SELECT sender FROM messages)
                 AND id NOT IN (SELECT recipient FROM deliveries)
                 AND id NOT IN (SELECT owner FROM claims)",
                [now - RETENTION],
            )?;
            tx.execute("UPDATE housekeeping SET last=?", [now])?;
        }
        let value = work(&tx, now)?;
        tx.commit()?;
        Ok(value)
    }

    fn me(db: &Connection, now: i64, handle: &str, touch: bool) -> Result<Me> {
        check(
            text::is_token(handle),
            "HANDLE",
            "Usa el identificador privado devuelto por connect.",
        )?;
        let me = db
            .query_row("SELECT * FROM sessions WHERE handle=?", [handle], me)
            .optional()?
            .ok_or_else(|| {
                Error::new("HANDLE", "Buzón inexistente o caducado. Vuelve a conectar.")
            })?;
        if touch && (me.closed || now > me.seen) {
            db.execute(
                "UPDATE sessions SET closed=0, seen=? WHERE id=?",
                params![now, me.id],
            )?;
        }
        Ok(me)
    }
    /// Pending messages and the newest of them.
    fn counts(db: &Connection, id: &str, now: i64) -> Result<(i64, i64)> {
        Ok(db.query_row(
            "SELECT count(*), coalesce(max(message),0)
             FROM deliveries d JOIN messages m ON m.id=d.message
             WHERE recipient=? AND confirmed IS NULL AND created>?",
            params![id, now - RETENTION],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }

    /// Join or resume a mailbox. Returns nothing when a hook has nothing to say.
    pub fn connect(
        &self,
        project: &str,
        client: &str,
        native: &str,
        name: Option<&str>,
        event: Option<Event>,
    ) -> Result<Option<Session>> {
        let client = text::fold(&text::label(client, "cliente")?);
        let identity = identity_key(native)?;
        let name = name.map(|n| text::label(n, "nombre")).transpose()?;
        let find = |db: &Connection| {
            db.query_row(
                "SELECT * FROM sessions WHERE project=? AND client=? AND identity=?",
                params![project, client, identity],
                me,
            )
            .optional()
        };
        let session = |me: Me, pending| Session {
            id: me.id,
            handle: me.handle,
            pending,
            name: me.name,
            project: project.into(),
            client: client.clone(),
        };
        // Most events change nothing. Answer them without taking the write lock.
        if matches!(event, Some(Event::Tool | Event::Prompt)) && self.exists() {
            let quick = self.transaction(false, |db, now| {
                let Some(me) = find(db)?.filter(|m| !m.closed && now - m.seen < 60) else {
                    return Ok(None);
                };
                let (pending, latest) = Self::counts(db, &me.id, now)?;
                Ok(match event {
                    Some(Event::Tool) if latest <= me.notified => Some(None),
                    Some(Event::Prompt) if pending == 0 => Some(Some(session(me, 0))),
                    _ => None,
                })
            })?;
            if let Some(answer) = quick {
                return Ok(answer);
            }
        }
        self.transaction(true, |db, now| {
            let row = find(db)?;
            if event == Some(Event::End) {
                if let Some(me) = row {
                    Self::close(db, &me.id)?;
                }
                return Ok(None);
            }
            let me = match row {
                Some(mut me) => {
                    let name = name.unwrap_or_else(|| me.name.clone());
                    if me.closed || now != me.seen || me.name != name {
                        db.execute(
                            "UPDATE sessions SET name=?,seen=?,closed=0 WHERE id=?",
                            params![name, now, me.id],
                        )?;
                    }
                    me.name = name;
                    me
                }
                None => {
                    let me = Me {
                        id: format!("@{}", random_hex(7)),
                        handle: format!("p_{}", random_token()),
                        project: project.into(),
                        name: name.unwrap_or_else(|| client.clone()),
                        seen: now,
                        closed: false,
                        notified: 0,
                    };
                    db.execute(
                        "INSERT INTO sessions(id,handle,project,client,identity,name,seen)
                         VALUES(?,?,?,?,?,?,?)",
                        params![me.id, me.handle, project, client, identity, me.name, now],
                    )?;
                    me
                }
            };
            let (pending, latest) = Self::counts(db, &me.id, now)?;
            if event.is_some() {
                let fresh = latest > me.notified;
                if event == Some(Event::Tool) && !fresh {
                    return Ok(None);
                }
                if fresh {
                    db.execute(
                        "UPDATE sessions SET notified=? WHERE id=?",
                        params![latest, me.id],
                    )?;
                }
            }
            Ok(Some(session(me, pending)))
        })
    }

    pub fn peers(&self, handle: &str, all: bool) -> Result<Value> {
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, true)?;
            let waiting = idle::listeners(db, &me.project, now)?;
            let mut peers = db
                .prepare(
                    "SELECT id,name,client,seen,closed FROM sessions WHERE project=? AND id != ?
                     AND (? OR (closed=0 AND seen>?)) ORDER BY seen DESC,id LIMIT 201",
                )?
                .query_map(params![me.project, me.id, all, now - ACTIVE], |r| {
                    let (id, client): (String, String) = (r.get(0)?, r.get(2)?);
                    let (seen, closed): (i64, bool) = (r.get(3)?, r.get(4)?);
                    let listening = waiting.contains(&id);
                    let mut peer = json!({"id":id,"name":r.get::<_, String>(1)?,"client":client,
                        "seen":seen,"active":!closed && seen > now - ACTIVE});
                    if client == "claude" || listening {
                        peer["listening"] = listening.into();
                    }
                    Ok(peer)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut claims = db
                .prepare(
                    "SELECT resource,owner,expires FROM claims WHERE project=?
                     AND expires>? ORDER BY resource LIMIT 201",
                )?
                .query_map(params![me.project, now], |r| {
                    Ok(json!({"resource":r.get::<_, String>(0)?,"owner":r.get::<_, String>(1)?,
                        "expires":r.get::<_, i64>(2)?}))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let more = peers.len() > 200 || claims.len() > 200;
            peers.truncate(200);
            claims.truncate(200);
            Ok(json!({"id":me.id,"name":me.name,"project":me.project,
                "pending":Self::counts(db, &me.id, now)?.0,"peers":peers,"claims":claims,"more":more}))
        })
    }

    fn recipients(
        db: &Connection,
        now: i64,
        me: &Me,
        to: Option<&str>,
        reply_to: Option<i64>,
    ) -> Result<Vec<String>> {
        let Some(to) = to else {
            let sender = db
                .query_row(
                    "SELECT sender FROM deliveries d JOIN messages m ON d.message=m.id
                     WHERE d.recipient=? AND d.message=? AND m.created>?",
                    params![me.id, reply_to, now - RETENTION],
                    |r| r.get(0),
                )
                .optional()?;
            return sender.map(|s| vec![s]).ok_or_else(|| {
                Error::new("MESSAGE", "Solo se puede responder a un mensaje recibido.")
            });
        };
        let direct = text::is_address(to);
        let mut found = db
            .prepare(
                "SELECT id,name FROM sessions WHERE project=? AND id != ?
                 AND CASE WHEN ? THEN id=? ELSE closed=0 AND seen>? END ORDER BY id",
            )?
            .query_map(params![me.project, me.id, direct, to, now - ACTIVE], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<rusqlite::Result<Vec<(String, String)>>>()?;
        if !direct && to != "*" {
            let wanted = text::fold(to);
            found.retain(|(_, name)| text::fold(name) == wanted);
        }
        let ids: Vec<String> = found.into_iter().map(|(id, _)| id).collect();
        if to != "*" && ids.len() > 1 {
            return Err(Error::new(
                "AMBIGUOUS",
                "Hay varias sesiones con ese nombre. Elige un @id.",
            )
            .with("candidates", ids));
        }
        check(
            !ids.is_empty(),
            "DESTINATION",
            "No hay destinatario en el proyecto. Consulta peers o usa un @id.",
        )?;
        Ok(ids)
    }
    fn sent(db: &Connection, id: i64, duplicate: bool) -> Result<Value> {
        let recipients = db
            .prepare("SELECT recipient FROM deliveries WHERE message=? ORDER BY recipient")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(json!({"id":id,"recipients":recipients,"duplicate":duplicate}))
    }
    pub fn send(
        &self,
        handle: &str,
        body: &str,
        to: Option<&str>,
        reply_to: Option<i64>,
        key: Option<&str>,
    ) -> Result<Value> {
        check(
            to.is_some() != reply_to.is_some(),
            "INVALID",
            "Indica to o reply_to.",
        )?;
        let to = to
            .map(|t| text::string(t, "destino", 80).map(str::trim))
            .transpose()?;
        let key = key.map(|k| text::string(k, "key", 128)).transpose()?;
        let body = text::body(body)?;
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, true)?;
            let target = to.unwrap_or("");
            if let Some(key) = key {
                let old: Option<(i64, String, Option<i64>, String)> = db
                    .query_row(
                        "SELECT id,target,reply,body FROM messages WHERE sender=? AND retry_key=?",
                        params![me.id, key],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()?;
                if let Some((id, old_target, old_reply, old_body)) = old {
                    check(
                        old_target == target && old_reply == reply_to && old_body == body,
                        "KEY",
                        "Esta clave ya corresponde a otro envío.",
                    )?;
                    return Self::sent(db, id, true);
                }
            }
            let recipients = Self::recipients(db, now, &me, to, reply_to)?;
            db.execute(
                "INSERT INTO messages(sender,created,body,reply,target,retry_key)
                 VALUES(?,?,?,?,?,?)",
                params![me.id, now, body, reply_to, target, key],
            )?;
            let id = db.last_insert_rowid();
            for recipient in recipients {
                db.execute(
                    "INSERT INTO deliveries(recipient,message) VALUES(?,?)",
                    params![recipient, id],
                )?;
            }
            Self::sent(db, id, false)
        })
    }

    pub fn inbox(
        &self,
        handle: &str,
        limit: i64,
        after: i64,
        history: bool,
        timeout: Duration,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value> {
        let start = Instant::now();
        let read = |db: &Connection, id: &str, now: i64| -> Result<Vec<Value>> {
            Ok(db
                .prepare_cached(
                    "SELECT m.id,m.sender,s.name,m.created,m.body,m.reply,d.confirmed
                     FROM deliveries d
                     JOIN messages m ON d.message=m.id JOIN sessions s ON s.id=m.sender
                     WHERE d.recipient=? AND d.message>? AND (? OR d.confirmed IS NULL)
                     AND m.created>? ORDER BY d.message LIMIT ?",
                )?
                .query_map(
                    params![id, after, history, now - RETENTION, limit + 1],
                    |r| {
                        Ok(
                            json!({"id":r.get::<_, i64>(0)?,"from":r.get::<_, String>(1)?,
                            "name":r.get::<_, String>(2)?,"created":r.get::<_, i64>(3)?,
                            "text":r.get::<_, String>(4)?,"reply_to":r.get::<_, Option<i64>>(5)?,
                            "confirmed":r.get::<_, Option<i64>>(6)?}),
                        )
                    },
                )?
                .collect::<rusqlite::Result<_>>()?)
        };
        let answer = |db: &Connection, id: &str, now: i64, mut rows: Vec<Value>| -> Result<Value> {
            let more = rows.len() as i64 > limit;
            rows.truncate(limit as usize);
            Ok(json!({"messages":rows,"more":more,
                "pending":Self::counts(db, id, now)?.0,"untrusted":true}))
        };
        let over =
            || start.elapsed() >= timeout || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        let (id, found) = self.transaction(true, |db, now| {
            let id = Self::me(db, now, handle, true)?.id;
            let rows = read(db, &id, now)?;
            let found = if !rows.is_empty() || over() {
                Some(answer(db, &id, now, rows)?)
            } else {
                None
            };
            Ok((id, found))
        })?;
        if let Some(found) = found {
            return Ok(found);
        }
        let mut db = self.connection()?;
        loop {
            sleep(
                Duration::from_millis(if start.elapsed().as_secs() < 10 {
                    50
                } else {
                    100
                })
                .min(timeout.saturating_sub(start.elapsed())),
            );
            let tx = db.transaction()?;
            let now = now();
            let rows = read(&tx, &id, now)?;
            if !rows.is_empty() || over() {
                return answer(&tx, &id, now, rows);
            }
        }
    }

    pub fn ack(&self, handle: &str, ids: &[i64]) -> Result<Value> {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids.dedup();
        let marks = vec!["?"; ids.len()].join(",");
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, true)?;
            let known: i64 = db.query_row(
                &format!(
                    "SELECT count(*) FROM deliveries d JOIN messages m ON d.message=m.id
                     WHERE m.created>{} AND d.recipient=? AND d.message IN ({marks})",
                    now - RETENTION
                ),
                params_from_iter(
                    std::iter::once(rusqlite::types::Value::from(me.id.clone()))
                        .chain(ids.iter().map(|&n| n.into())),
                ),
                |r| r.get(0),
            )?;
            check(
                known == ids.len() as i64,
                "MESSAGE",
                "Solo se pueden confirmar mensajes recibidos.",
            )?;
            let mut changed = 0;
            for id in &ids {
                changed += db.execute(
                    "UPDATE deliveries SET confirmed=? WHERE recipient=? AND message=?
                     AND confirmed IS NULL",
                    params![now, me.id, id],
                )?;
            }
            Ok(json!({"ids":ids,"changed":changed}))
        })
    }
    pub fn receipt(&self, handle: &str, id: i64) -> Result<Value> {
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, true)?;
            let rows = db
                .prepare(
                    "SELECT d.recipient,d.confirmed FROM messages m
                     JOIN deliveries d ON m.id=d.message WHERE m.sender=? AND m.id=? AND m.created>?
                     ORDER BY d.recipient",
                )?
                .query_map(params![me.id, id, now - RETENTION], |r| {
                    Ok(json!({"recipient":r.get::<_, String>(0)?,
                        "confirmed":r.get::<_, Option<i64>>(1)?}))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            check(
                !rows.is_empty(),
                "MESSAGE",
                "Solo se pueden consultar los mensajes enviados por esta sesión.",
            )?;
            let pending = rows.iter().filter(|r| r["confirmed"].is_null()).count();
            Ok(json!({"id":id,"pending":pending,"deliveries":rows}))
        })
    }
    pub fn reserve(
        &self,
        handle: &str,
        resources: &[&str],
        ttl: i64,
        release: bool,
    ) -> Result<Value> {
        let mut paths = resources
            .iter()
            .map(|r| text::resource(r))
            .collect::<Result<Vec<_>>>()?;
        paths.sort();
        paths.dedup();
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, true)?;
            for path in &paths {
                let taken: Option<(String, i64)> = db
                    .query_row(
                        "SELECT owner,expires FROM claims WHERE project=? AND resource=?",
                        params![me.project, path],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                if let Some((owner, expires)) = taken
                    && owner != me.id
                    && expires > now
                {
                    return Err(Error::new(
                        if release { "OWNER" } else { "BUSY" },
                        "Otra sesión tiene reservado este recurso.",
                    )
                    .with("resource", path.as_str())
                    .with("owner", owner)
                    .with("expires", expires));
                }
                if release {
                    db.execute(
                        "DELETE FROM claims WHERE project=? AND resource=? AND owner=?",
                        params![me.project, path, me.id],
                    )?;
                } else {
                    db.execute(
                        "INSERT OR REPLACE INTO claims VALUES(?,?,?,?)",
                        params![me.project, path, me.id, now + ttl],
                    )?;
                }
            }
            Ok(json!({"resources":paths,"expires":(!release).then_some(now + ttl),"released":release}))
        })
    }
    fn close(db: &Connection, id: &str) -> Result<()> {
        db.execute("DELETE FROM claims WHERE owner=?", [id])?;
        db.execute("UPDATE sessions SET closed=1 WHERE id=?", [id])?;
        Ok(())
    }
    pub fn leave(&self, handle: &str) -> Result<Value> {
        self.transaction(true, |db, now| {
            let me = Self::me(db, now, handle, false)?;
            Self::close(db, &me.id)?;
            Ok(json!({"closed":me.id}))
        })
    }
}
pub fn busy(error: &rusqlite::Error) -> bool {
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mail() -> (tempfile::TempDir, Mail) {
        let dir = tempfile::tempdir().unwrap();
        let mail = Mail::at(&dir.path().join("state"), Duration::from_secs(6)).unwrap();
        (dir, mail)
    }
    fn join(mail: &Mail, native: &str, event: Option<Event>) -> Option<Session> {
        mail.connect("p", "claude", native, None, event).unwrap()
    }
    #[test]
    fn a_reply_and_its_receipt_make_the_full_exchange() {
        let (_dir, mail) = mail();
        let (a, b) = (
            join(&mail, "a", None).unwrap(),
            join(&mail, "b", None).unwrap(),
        );
        assert!(text::is_token(&a.handle) && text::is_address(&a.id));
        assert_eq!(join(&mail, "a", None).unwrap().handle, a.handle);
        let zero = Duration::ZERO;
        let sent = mail
            .send(&a.handle, "¿Listo?", Some(&b.id), None, Some("k"))
            .unwrap();
        let again = mail
            .send(&a.handle, "¿Listo?", Some(&b.id), None, Some("k"))
            .unwrap();
        assert_eq!(
            (&again["id"], &again["duplicate"]),
            (&sent["id"], &json!(true))
        );
        let id = sent["id"].as_i64().unwrap();
        let inbox = mail.inbox(&b.handle, 20, 0, false, zero, None).unwrap();
        assert_eq!(inbox["messages"][0]["text"], "¿Listo?");
        assert_eq!(mail.receipt(&a.handle, id).unwrap()["pending"], 1);
        assert_eq!(mail.ack(&a.handle, &[id]).unwrap_err().code, "MESSAGE");
        mail.send(&b.handle, "Sí", None, Some(id), None).unwrap();
        assert_eq!(mail.ack(&b.handle, &[id, id]).unwrap()["changed"], 1);
        assert_eq!(mail.receipt(&a.handle, id).unwrap()["pending"], 0);
        assert_eq!(
            mail.inbox(&a.handle, 20, 0, false, zero, None).unwrap()["messages"][0]["reply_to"],
            id
        );
        assert_eq!(
            mail.send(&a.handle, "x", Some("nadie"), None, None)
                .unwrap_err()
                .code,
            "DESTINATION"
        );
        join(&mail, "c", None).unwrap();
        let several = mail
            .send(&a.handle, "x", Some("CLAUDE"), None, None)
            .unwrap_err();
        assert_eq!(several.code, "AMBIGUOUS");
        assert_eq!(
            several.data()["error"]["candidates"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn a_wait_ends_with_the_message_and_hooks_announce_it_once() {
        let (_dir, mail) = mail();
        let (a, b) = (
            join(&mail, "a", None).unwrap(),
            join(&mail, "b", None).unwrap(),
        );
        std::thread::scope(|s| {
            s.spawn(|| {
                sleep(Duration::from_millis(150));
                mail.send(&a.handle, "ya", Some("*"), None, None).unwrap()
            });
            let got = mail
                .inbox(&b.handle, 20, 0, false, Duration::from_secs(5), None)
                .unwrap();
            assert_eq!(got["messages"][0]["text"], "ya");
        });
        assert_eq!(join(&mail, "b", Some(Event::Tool)).unwrap().pending, 1);
        assert!(join(&mail, "b", Some(Event::Tool)).is_none());
        assert_eq!(join(&mail, "b", Some(Event::Prompt)).unwrap().pending, 1);
        assert!(join(&mail, "b", Some(Event::End)).is_none());
        let peers = mail.peers(&a.handle, false).unwrap();
        assert_eq!(peers["peers"], json!([]));
        assert_eq!(
            mail.peers(&a.handle, true).unwrap()["peers"][0]["active"],
            false
        );
    }
    #[test]
    fn reservations_are_atomic_and_leave_with_their_owner() {
        let (_dir, mail) = mail();
        let (a, b) = (
            join(&mail, "a", None).unwrap(),
            join(&mail, "b", None).unwrap(),
        );
        mail.reserve(&a.handle, &[r"src\App.ts"], 900, false)
            .unwrap();
        let busy = mail
            .reserve(&b.handle, &["otro", "src/app.ts"], 900, false)
            .unwrap_err();
        assert_eq!(busy.data()["error"]["owner"], a.id);
        assert_eq!(
            mail.peers(&b.handle, false).unwrap()["claims"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        mail.leave(&a.handle).unwrap();
        mail.reserve(&b.handle, &["src/app.ts"], 900, false)
            .unwrap();
        assert!(mail.reserve(&b.handle, &["src/app.ts"], 900, true).unwrap()["expires"].is_null());
    }
    #[test]
    fn several_first_users_create_one_mailbox() {
        let (_dir, mail) = mail();
        std::thread::scope(|s| {
            for i in 0..8 {
                let mail = &mail;
                s.spawn(move || join(mail, &i.to_string(), None).unwrap());
            }
        });
        let me = join(&mail, "0", None).unwrap();
        assert_eq!(
            mail.peers(&me.handle, false).unwrap()["peers"]
                .as_array()
                .unwrap()
                .len(),
            7
        );
    }
    #[test]
    fn the_project_is_the_nearest_worktree() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join(r"Repo Ñ\src\ui");
        fs::create_dir_all(&inner).unwrap();
        fs::write(dir.path().join(r"Repo Ñ\.git"), "gitdir: x").unwrap();
        let found = project(&inner.to_string_lossy()).unwrap();
        assert!(
            found.ends_with(r"\repo ñ") && !found.starts_with(r"\\?\"),
            "{found}"
        );
        assert_eq!(project(r"C:\no existe\nada").unwrap_err().code, "PROJECT");
        assert_eq!(project("src").unwrap_err().code, "INVALID");
    }
}
