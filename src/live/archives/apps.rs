//! Only client-reported usage belongs here. Installed weights, benchmark
//! reports, download dates, shell commands and model catalogues are not calls.
use super::*;
use serde::Deserialize;

pub(super) fn warp(path: &Path, since: i64) -> Result<Vec<Measurement>> {
    let db = database(path)?;
    // ai_queries has an exchange id and a start timestamp. The cumulative
    // credits in agent_conversations cannot be allocated to individual turns.
    let mut q = db.prepare(
        "SELECT exchange_id, CAST(unixepoch(start_ts,'subsec')*1000 AS INTEGER) AS ms,
        output_status,model_id FROM ai_queries WHERE ms>=? AND
        coalesce(working_directory,'') NOT LIKE '%nexo-agent-%' ORDER BY id DESC LIMIT 50000",
    )?;
    let mut rows = q.query([since])?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    while let Some(r) = rows.next()? {
        let (Ok(id), Ok(start), Ok(state)) = (
            r.get::<_, String>(0),
            r.get::<_, i64>(1),
            r.get::<_, String>(2),
        ) else {
            continue;
        };
        if !valid(&id) || id.len() > 100 || !seen.insert(id.clone()) {
            continue;
        }
        let mut m = turn(Provider::Warp, &id, start);
        m.status = match state.trim_matches('"').to_ascii_lowercase().as_str() {
            "completed" | "success" | "succeeded" => Status::Ok,
            "cancelled" | "canceled" | "interrupted" | "aborted" => Status::Cancelled,
            "error" | "failed" => Status::Error,
            _ => continue,
        };
        if let Ok(name) = r.get::<_, String>(3) {
            model(&mut m, &name)
        }
        out.push(m);
    }
    Ok(out)
}

pub(super) fn ollama(path: &Path, since: i64) -> Result<Vec<Measurement>> {
    let db = database(path)?;
    // A chat can contain multiple tool/assistant records per user message.
    let mut q = db.prepare(
        "SELECT chat_id,id,role,model_name,stream,
            CAST(unixepoch(created_at,'subsec')*1000 AS INTEGER) AS ms,
            CAST(unixepoch(updated_at,'subsec')*1000 AS INTEGER)
        FROM messages WHERE role IN('user','assistant') AND ms>=? ORDER BY chat_id,id LIMIT 100000",
    )?;
    let mut rows = q.query([since])?;
    let mut active: Option<Measurement> = None;
    let mut chat = String::new();
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let (Ok(id), Ok(role), Ok(at)) = (
            row.get::<_, String>(0),
            row.get::<_, String>(2),
            row.get::<_, i64>(5),
        ) else {
            continue;
        };
        if chat != id || role == "user" {
            if let Some(m) = active.take()
                && m.status == Status::Ok
            {
                out.push(m)
            }
            chat = id;
        }
        if role == "user" {
            active = Some(turn(
                Provider::Ollama,
                &format!("desktop-{}", row.get::<_, i64>(1)?),
                at,
            ));
        } else if let Some(m) = &mut active {
            if let Ok(name) = row.get::<_, String>(3) {
                model(m, &name)
            }
            let done = row.get::<_, i64>(6).unwrap_or(at);
            let status = if row.get::<_, bool>(4).unwrap_or(false) {
                Status::Running
            } else {
                Status::Ok
            };
            finish(m, done, status);
        }
    }
    out.extend(active.filter(|m| m.status == Status::Ok));
    Ok(out)
}

#[derive(Deserialize)]
struct Conversation {
    messages: Vec<Selection>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Selection {
    currently_selected: Option<usize>,
    versions: Vec<Version>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Version {
    role: String,
    steps: Vec<Step>,
    created_at: Option<i64>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Step {
    step_identifier: Option<String>,
    gen_info: Option<Generation>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Generation {
    indexed_model_identifier: Option<String>,
    identifier: Option<String>,
    stats: Option<Stats>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Stats {
    prompt_tokens_count: Option<u64>,
    predicted_tokens_count: Option<u64>,
    total_time_sec: Option<f64>,
}
pub(super) fn lm_studio(path: &Path) -> Result<Vec<Measurement>> {
    let file = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let id = file.strip_suffix(".conversation.json").unwrap_or_default();
    ensure!(valid(id) && id.len() < 90);
    let chat = serde_json::from_slice::<Conversation>(&read_file(path, 32 * 1024 * 1024)?)?;
    let mut result = Vec::new();
    for (i, msg) in chat.messages.iter().enumerate().take(LIMIT) {
        let Some(ver) = msg.versions.get(
            msg.currently_selected
                .unwrap_or_else(|| msg.versions.len().saturating_sub(1)),
        ) else {
            continue;
        };
        if ver.role != "assistant" {
            continue;
        }
        let Some(at) = ver.created_at.or_else(|| {
            ver.steps
                .iter()
                .find_map(|s| s.step_identifier.as_ref()?.split('-').next()?.parse().ok())
        }) else {
            continue;
        };
        let mut m = turn(Provider::Local, &format!("lmstudio-{id}-{i}"), at);
        m.status = Status::Ok;
        for gen_info in ver.steps.iter().filter_map(|s| s.gen_info.as_ref()) {
            if let Some(name) = gen_info
                .indexed_model_identifier
                .as_deref()
                .or(gen_info.identifier.as_deref())
            {
                model(&mut m, name)
            }
            if let Some(t) = &gen_info.stats {
                add_usage(
                    &mut m,
                    Usage {
                        input: t.prompt_tokens_count,
                        output: t.predicted_tokens_count,
                        ..Usage::default()
                    },
                );
                if let Some(secs) = t.total_time_sec.filter(|s| (0.0..86400.0).contains(s)) {
                    m.duration = m.duration.saturating_add((secs * 1000.0).round() as u64);
                }
            }
        }
        if m.model != "default" || m.usage.output.is_some() {
            result.push(m)
        }
    }
    Ok(result)
}

// DevIA's generator records its local wall clock at completion in the directory.
// Manual edits and copied blocks have no generation footer.
pub(super) fn devia(path: &Path) -> Result<Vec<Measurement>> {
    let key = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let Some(stamp) = key.get(..15) else {
        return Ok(vec![]);
    };
    ensure!(stamp.bytes().enumerate().all(|(i, c)| if i == 8 {
        c == b'-'
    } else {
        c.is_ascii_digit()
    }));
    let bytes = read_file(path, 64 * 1024)?;
    let raw = std::str::from_utf8(&bytes)?;
    let mut lines = raw.lines().rev().take(7);
    let mut name = None;
    let mut elapsed = None;
    let mut input = None;
    let mut output = None;
    let mut footer = false;
    for line in &mut lines {
        if line.is_empty() {
            break;
        }
        if let Some(s) = line
            .strip_prefix("Tiempo total  ")
            .and_then(|s| s.strip_suffix(" s"))
        {
            elapsed = s
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|s| (0.0..86400.0).contains(s));
            footer = true;
        } else if let Some(n) = line
            .strip_prefix("Entrada  ")
            .and_then(|s| s.strip_suffix(" tokens"))
        {
            input = n.replace('.', "").parse().ok()
        } else if let Some(n) = line
            .strip_prefix("Salida  ")
            .and_then(|s| s.strip_suffix(" tokens generados"))
        {
            output = n.replace('.', "").parse().ok()
        } else if let Some((alias, "noche" | "papel" | "bosque" | "cobalto")) =
            line.split_once(" · ")
            && (footer || raw.trim_end().ends_with(line))
            && valid(alias)
        {
            name = Some(alias);
            break;
        }
    }
    // Older reports use a style first, followed by a known model family and
    // the parameter count. Only accept that header together with a time footer.
    if name.is_none()
        && footer
        && let Some(line) = raw.lines().nth(4)
        && let Some((style, rest)) = line.split_once(" · ")
        && matches!(style, "Noche" | "Papel" | "Bosque" | "Cobalto")
        && let Some(alias @ ("Qwen4" | "Qwen38" | "Muse" | "DeepSeek" | "Codigo" | "Rapido")) =
            rest.split_whitespace().next()
    {
        name = Some(alias)
    }
    let Some(alias) = name else { return Ok(vec![]) };
    let date = format!(
        "{}-{}-{} {}:{}:{}",
        &stamp[..4],
        &stamp[4..6],
        &stamp[6..8],
        &stamp[9..11],
        &stamp[11..13],
        &stamp[13..15]
    );
    let at: i64 =
        Connection::open_in_memory()?
            .query_row("SELECT unixepoch(?,'utc')*1000", [date], |r| r.get(0))?;
    let duration = (elapsed.unwrap_or_default() * 1000.).round() as i64;
    let mut m = turn(
        Provider::Local,
        &format!("devia-{stamp}-{alias}"),
        at - duration,
    );
    model(&mut m, &format!("DevIA/{alias}"));
    finish(&mut m, at, Status::Ok);
    m.usage = Usage {
        input,
        output,
        ..Usage::default()
    };
    Ok(vec![m])
}
