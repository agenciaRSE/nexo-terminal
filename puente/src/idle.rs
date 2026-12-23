//! One background Claude hook per idle conversation, including its other projects.
use crate::{
    mail::{Mail, RETENTION, Result, busy, identity_key, now, random_hex},
    win::Parent,
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

/// Finish before the host's own timeout. A new Stop renews the wait.
const MAX_WAIT: i64 = 7 * 86400;
const HEARTBEAT: i64 = 300;

type Batch = Vec<(String, i64)>;

fn has_table(db: &Connection, name: &str) -> Result<bool> {
    Ok(db
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name=?",
            [name],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}
/// Sessions that would notice a message now. The second table belongs to
/// `puente wait`, a command of the Python edition.
pub fn listeners(db: &Connection, project: &str, now: i64) -> Result<HashSet<String>> {
    let mut found = HashSet::new();
    for (table, query) in [
        (
            "claude_idle",
            "SELECT s.id FROM sessions s JOIN claude_idle w ON w.identity=s.identity
             WHERE s.client='claude' AND s.project=? AND s.closed=0 AND w.expires>?",
        ),
        (
            "session_waiters",
            "SELECT s.id FROM sessions s JOIN session_waiters w ON w.session_id=s.id
             WHERE s.project=? AND s.closed=0 AND w.expires>?",
        ),
    ] {
        if has_table(db, table)? {
            for id in db
                .prepare(query)?
                .query_map(params![project, now], |r| r.get(0))?
            {
                found.insert(id?);
            }
        }
    }
    Ok(found)
}
/// A new prompt or the end of the session supersedes the last wait, whatever its folder.
pub fn cancel(mail: &Mail, native: &str) -> Result<()> {
    if mail.exists() {
        let db = mail.connection()?;
        if has_table(&db, "claude_idle")? {
            db.execute(
                "DELETE FROM claude_idle WHERE identity=?",
                [identity_key(native)?],
            )?;
        }
    }
    Ok(())
}

/// Never select a body, a handle, a project path or even a display name.
fn pending(db: &Connection, identity: &str, now: i64) -> rusqlite::Result<Vec<(String, i64, i64)>> {
    db.prepare_cached(
        "SELECT s.id, count(*), max(d.message)
         FROM sessions s JOIN deliveries d ON s.id=d.recipient JOIN messages m ON m.id=d.message
         WHERE s.client='claude' AND s.identity=? AND s.closed=0 AND d.confirmed IS NULL
           AND d.message>s.notified AND m.created>? AND m.target!='*'
         GROUP BY s.id ORDER BY s.id",
    )?
    .query_map(params![identity, now - RETENTION], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    })?
    .collect()
}
/// None keeps waiting. An empty batch means that this wait was superseded.
fn look(
    db: &mut Connection,
    identity: &str,
    lease: &str,
    refresh: bool,
) -> rusqlite::Result<Option<Batch>> {
    let now = now();
    let owns = |db: &Connection| {
        db.prepare_cached("SELECT 1 FROM claude_idle WHERE identity=? AND lease=?")?
            .exists([identity, lease])
    };
    if !owns(db)? {
        return Ok(Some(vec![]));
    }
    if !refresh && pending(db, identity, now)?.is_empty() {
        return Ok(None);
    }
    // Serialize with the other hooks, ack and other waiters. Never hold a lock while idle.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !owns(&tx)? {
        return Ok(Some(vec![]));
    }
    if refresh {
        tx.execute(
            "UPDATE claude_idle SET expires=? WHERE identity=?",
            params![now + 2 * HEARTBEAT, identity],
        )?;
        tx.execute(
            "UPDATE sessions SET seen=? WHERE client='claude' AND identity=? AND closed=0",
            params![now, identity],
        )?;
    }
    let batch = pending(&tx, identity, now)?;
    for (id, _, newest) in &batch {
        tx.execute(
            "UPDATE sessions SET notified=? WHERE id=?",
            params![newest, id],
        )?;
    }
    tx.commit()?;
    Ok((!batch.is_empty()).then(|| batch.into_iter().map(|(id, n, _)| (id, n)).collect()))
}

/// Wait for committed messages without reading them. Ends with the host program.
pub fn wait(mail: &Mail, native: &str) -> Result<Batch> {
    let (identity, lease) = (identity_key(native)?, random_hex(16));
    let parent = Parent::open()?;
    mail.transaction(true, |db, now| {
        // Additive, so existing servers and older databases keep working.
        db.execute(
            "CREATE TABLE IF NOT EXISTS claude_idle(
             identity TEXT PRIMARY KEY, lease TEXT NOT NULL, expires INTEGER NOT NULL)",
            [],
        )?;
        // A long system sleep must not evict other live waiters when the PC resumes.
        db.execute("DELETE FROM claude_idle WHERE expires<=?", [now - MAX_WAIT])?;
        db.execute(
            "INSERT OR REPLACE INTO claude_idle VALUES(?,?,?)",
            params![identity, lease, now + 2 * HEARTBEAT],
        )?;
        Ok(())
    })?;
    let mut db = mail.connection()?;
    let start = Instant::now();
    let (mut refreshed, mut version): (Option<Instant>, i64) = (None, -1);
    let mut result = Ok(vec![]);
    while start.elapsed() < Duration::from_secs(MAX_WAIT as u64) {
        let refresh =
            refreshed.is_none_or(|t| t.elapsed() >= Duration::from_secs(HEARTBEAT as u64));
        let step = db
            .pragma_query_value(None, "data_version", |r| r.get::<_, i64>(0))
            .and_then(|changed| {
                if !refresh && changed == version {
                    return Ok(None);
                }
                let found = look(&mut db, &identity, &lease, refresh)?;
                version = changed;
                if refresh {
                    refreshed = Some(Instant::now());
                }
                Ok(found)
            });
        match step {
            Ok(Some(batch)) => {
                result = Ok(batch);
                break;
            }
            Err(e) if !busy(&e) => {
                result = Err(e.into());
                break;
            }
            _ => {}
        }
        if parent.ended(Duration::from_secs(1)) {
            break;
        }
    }
    let _ = db.execute(
        "DELETE FROM claude_idle WHERE identity=? AND lease=?",
        [&identity, &lease],
    );
    result
}
