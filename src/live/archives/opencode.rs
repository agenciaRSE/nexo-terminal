//! OpenCode stores tokens on each assistant message, including tool round trips.
//! Both DB generations exist on Windows. The part tables repeat the same usage.
use super::*;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Reply {
    #[serde(rename = "providerID")]
    provider: String,
    #[serde(rename = "modelID")]
    model_id: String,
    model: Option<Model>,
    time: Timing,
    finish: Option<String>,
    outcome: Option<String>,
    error: Option<Failure>,
    summary: bool,
    tokens: Option<Tokens>,
    cost: Option<f64>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Model {
    #[serde(rename = "providerID")]
    provider: String,
    id: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Failure {
    name: String,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Timing {
    completed: Option<i64>,
}
#[derive(Deserialize)]
struct Tokens {
    input: u64,
    output: u64,
    #[serde(default)]
    reasoning: u64,
    cache: Option<Cache>,
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Cache {
    read: u64,
    write: u64,
}

pub(super) fn turns(path: &Path, since: i64) -> Result<Vec<Measurement>> {
    let db = database(path)?;
    let mut result = Vec::new();
    if exists(&db, "session_message") && exists(&db, "session_v2") {
        read(&db, since, true, &mut result)?;
    }
    if exists(&db, "message") && exists(&db, "session") {
        read(&db, since, false, &mut result)?;
    }
    Ok(result)
}
fn read(db: &Connection, since: i64, v2: bool, out: &mut Vec<Measurement>) -> Result<()> {
    let sql = if v2 {
        "SELECT m.session_id, m.type, m.time_created,m.time_updated,
          CASE WHEN m.type<>'user' AND length(m.data)<=2097152 THEN m.data END
          FROM session_message m JOIN session_v2 s ON s.id=m.session_id
          WHERE s.parent_id IS NULL AND s.directory NOT LIKE '%nexo-agent-%'
            AND m.time_created>=? AND m.type IN ('user','assistant','idle','error')
          ORDER BY m.session_id,m.seq LIMIT 100000"
    } else {
        "SELECT m.session_id, json_extract(m.data,'$.role'),m.time_created,m.time_updated,
          CASE WHEN json_extract(m.data,'$.role')='assistant' THEN m.data END
          FROM message m JOIN session s ON s.id=m.session_id
          WHERE s.parent_id IS NULL AND s.directory NOT LIKE '%nexo-agent-%'
            AND m.time_created>=? AND length(m.data)<=2097152 AND json_valid(m.data)
          ORDER BY m.session_id,m.time_created,m.id LIMIT 100000"
    };
    let mut statement = db.prepare(sql)?;
    let mut rows = statement.query([since])?;
    let mut session = String::new();
    let mut active: Option<Measurement> = None;
    while let Some(row) = rows.next()? {
        let (Ok(id), Ok(kind), Ok(at), Ok(updated)) = (
            row.get::<_, String>(0),
            row.get::<_, String>(1),
            row.get::<_, i64>(2),
            row.get::<_, i64>(3),
        ) else {
            continue;
        };
        if !valid(&id) || id.len() > 100 {
            continue;
        }
        if id != session || kind == "user" {
            if let Some(prev) = active.take() {
                out.push(prev)
            }
            session = id;
        }
        if kind == "user" {
            active = Some(turn(Provider::OpenCode, &session, at));
            continue;
        }
        let Some(m) = &mut active else { continue };
        let Ok(raw) = row.get_ref(4)?.as_bytes() else {
            continue;
        };
        let Ok(reply) = serde_json::from_slice::<Reply>(raw) else {
            continue;
        };
        if kind == "idle" {
            let status = match reply.outcome.as_deref() {
                Some("failed" | "error") => Status::Error,
                Some("cancelled" | "canceled" | "interrupted") => Status::Cancelled,
                Some("succeeded") if m.status == Status::Running && m.model != "default" => {
                    Status::Ok
                }
                _ => continue,
            };
            finish(m, at, status);
            continue;
        }
        if kind == "error" {
            finish(m, at, Status::Error);
            continue;
        }
        if kind != "assistant" || reply.summary {
            continue;
        }
        let choice = reply.model.unwrap_or(Model {
            provider: reply.provider,
            id: reply.model_id,
        });
        if valid(&choice.id) {
            if valid(&choice.provider) && !choice.id.starts_with(&format!("{}/", choice.provider)) {
                model(m, &format!("{}/{}", choice.provider, choice.id))
            } else {
                model(m, &choice.id)
            }
        }
        let mut usage = Usage {
            usd: reply.cost,
            ..Usage::default()
        };
        if let Some(t) = reply.tokens {
            usage.cached = t.cache.as_ref().map(|c| c.read);
            let cache = t.cache.unwrap_or_default();
            usage.input = Some(
                t.input
                    .saturating_add(cache.read)
                    .saturating_add(cache.write),
            );
            usage.output = Some(t.output.saturating_add(t.reasoning));
        }
        add_usage(m, usage);
        let status = if let Some(error) = reply.error {
            if error.name.to_lowercase().contains("abort") {
                Status::Cancelled
            } else {
                Status::Error
            }
        } else {
            match reply.finish.as_deref() {
                Some("tool-calls" | "tool_use" | "tool_calls") => Status::Running,
                Some("error" | "content-filter") => Status::Error,
                Some("aborted" | "cancelled" | "canceled") => Status::Cancelled,
                None if reply.time.completed.is_none() => Status::Running,
                _ => Status::Ok,
            }
        };
        finish(m, reply.time.completed.unwrap_or(updated), status);
    }
    out.extend(active);
    Ok(())
}
