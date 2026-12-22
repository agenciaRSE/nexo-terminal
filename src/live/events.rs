//! Only deserialize the fields used for accounting. Never copy CLI messages,
//! command text, attachments, or prompt previews into the UI or SQLite.
use super::Ended;
use crate::{
    analytics::{Measurement, Status, Store, Usage, now_ms, task_id},
    router::{Agent, Provider},
};
use serde::Deserialize;
use std::collections::HashSet;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
    cached_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
}
impl Tokens {
    fn usage(&self) -> Usage {
        let cached = self.cached_input_tokens.or(self.cache_read_input_tokens);
        let input = self
            .input_tokens
            .saturating_add(self.cache_read_input_tokens.unwrap_or(0))
            .saturating_add(self.cache_creation_input_tokens.unwrap_or(0));
        Usage {
            input: Some(input),
            output: Some(self.output_tokens),
            cached,
            usd: None,
        }
    }
}
#[derive(Default, Deserialize)]
#[serde(default)]
struct Totals {
    total_token_usage: Option<Tokens>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Payload {
    #[serde(rename = "type")]
    kind: String,
    turn_id: Option<String>,
    model: Option<String>,
    info: Option<Totals>,
    turn_token_usage: Option<Tokens>,
    thread_token_usage: Option<Tokens>,
    duration_ms: Option<u64>,
    source: Option<serde_json::Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Tokens>,
    stop_reason: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    timestamp: Option<String>,
    payload: Payload,
    message: Message,
    is_sidechain: bool,
    entrypoint: Option<String>,
    is_meta: bool,
    tool_use_result: Option<serde::de::IgnoredAny>,
    #[serde(rename = "sourceToolAssistantUUID")]
    source_tool_assistant_uuid: Option<String>,
    request_id: Option<String>,
    ai_title: Option<String>,
    custom_title: Option<String>,
    is_api_error_message: bool,
}

fn time_ms(stamp: &str) -> Option<i64> {
    Some(
        (OffsetDateTime::parse(stamp, &Rfc3339)
            .ok()?
            .unix_timestamp_nanos()
            / 1_000_000) as i64,
    )
}

pub(super) fn valid(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 160
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_:/@+".contains(c))
}

struct Turn {
    id: Option<String>,
    measured: Measurement,
    has_turn_totals: bool,
    seen: HashSet<String>,
}

pub(super) struct Events {
    provider: Provider,
    since: i64,
    session: String,
    external: bool,
    pub name: String,
    custom: bool,
    model: String,
    active: Option<Turn>,
    last_start: Option<(i64, u32)>,
    previous: Usage,
    cumulative: Usage,
    pub ignored: bool,
    dirty: bool,
    pub changed: bool,
    pub failed: bool,
    ended: Vec<(Status, i64)>,
}

impl Events {
    #[cfg(test)]
    pub fn new(provider: Provider, since: i64) -> Self {
        Self::session(provider, since, "", false)
    }
    pub fn session(provider: Provider, since: i64, id: &str, external: bool) -> Self {
        Self {
            provider,
            since,
            session: id.to_owned(),
            external,
            name: String::new(),
            custom: false,
            model: "default".into(),
            active: None,
            last_start: None,
            previous: Usage::default(),
            cumulative: Usage::default(),
            ignored: false,
            dirty: false,
            changed: false,
            failed: false,
            ended: Vec::new(),
        }
    }

    fn set_model(&mut self, model: Option<String>) {
        if let Some(model) = model.filter(|v| valid(v)) {
            if let Some(turn) = &mut self.active
                && turn.measured.model != model
            {
                turn.measured.model.clone_from(&model);
                self.dirty = true;
            }
            self.model = model;
        }
    }

    fn begin(&mut self, id: Option<String>, at: i64, db: &Store) {
        if self
            .active
            .as_ref()
            .is_some_and(|t| t.id.is_some() && t.id == id)
        {
            return;
        }
        self.finish(Status::Cancelled, at, None, db);
        self.previous = self.cumulative;
        // Distinct turns may start within the same timestamp resolution.
        // Both readers replay the same order. Keep the existing key for the first.
        let ordinal = match self.last_start {
            Some((previous, n)) if previous == at => n.saturating_add(1),
            _ => 0,
        };
        self.last_start = Some((at, ordinal));
        let mut key = format!("cli:{}:{}:{}", self.provider.id(), self.session, at);
        if ordinal > 0 {
            key.push_str(&format!(":{ordinal}"));
        }
        self.active = Some(Turn {
            id,
            has_turn_totals: false,
            seen: HashSet::new(),
            measured: Measurement {
                task: task_id(),
                started: at,
                agent: Agent::Shell,
                provider: self.provider,
                model: self.model.clone(),
                key,
                status: Status::Running,
                duration: 0,
                usage: Usage::default(),
            },
        });
        self.dirty = true;
    }
    fn save(&self, m: &Measurement, db: &Store) -> bool {
        (if self.external {
            db.external(m)
        } else {
            db.record(m)
        })
        .is_err()
    }
    pub fn active(&self) -> bool {
        self.active.is_some()
    }
    pub fn hide_external(&mut self, db: &Store) {
        if let Some(t) = &self.active {
            db.hide_external(t.measured.task);
            self.dirty = true;
        }
    }
    pub fn flush(&mut self, db: &Store) {
        if self.dirty
            && let Some(turn) = &self.active
        {
            self.failed = self.save(&turn.measured, db);
            self.changed = true;
            self.dirty = false;
        }
    }
    fn finish(&mut self, status: Status, at: i64, duration: Option<u64>, db: &Store) {
        let Some(mut turn) = self.active.take() else {
            return;
        };
        let m = &mut turn.measured;
        m.status = status;
        m.duration = duration
            .unwrap_or_else(|| at.saturating_sub(m.started).max(0) as u64)
            .min(86_400_000);
        if !self.external && !self.session.is_empty() {
            self.ended.push((status, at));
        }
        self.failed = self.save(m, db);
        if self.failed {
            db.discard_live(m.task)
        }
        self.dirty = false;
        self.changed = true;
    }
    // Only observed pane events may notify. Rebuilding history must be silent.
    pub fn notify(&mut self, title: &str, pane: u32) -> Vec<Ended> {
        let name = if title.is_empty() { &self.name } else { title };
        self.ended
            .drain(..)
            .map(|(status, at)| Ended {
                pane,
                status,
                delivered: crate::notify::terminal(
                    &self.session,
                    name,
                    pane,
                    self.provider,
                    status,
                    at,
                ),
            })
            .collect()
    }
    pub fn close(&mut self, db: &Store) {
        self.finish(Status::Cancelled, now_ms(), None, db);
    }
    pub fn read(&mut self, line: &[u8], db: &Store) {
        if self.ignored {
            return;
        }
        // A single attached image or command result can be megabytes. Reject
        // unrelated event types by their headers before deserializing.
        let prefix = String::from_utf8_lossy(&line[..line.len().min(220)]);
        if prefix.contains(r#""type":"response_item""#)
            || prefix.contains(r#""type":"world_state""#)
            || prefix.contains(r#""type":"item_completed""#)
            || prefix.contains(r#""type":"api-request""#)
            || prefix.contains(r#""type":"api-request-blob""#)
        {
            return;
        }
        let Ok(row) = serde_json::from_slice::<Entry>(line) else {
            return;
        };
        if row.is_sidechain
            || (self.external && row.entrypoint.as_deref().is_some_and(|v| v != "cli"))
        {
            return;
        }
        let at = row.timestamp.as_deref().and_then(time_ms);
        match self.provider {
            Provider::Codex => self.codex(row, at, db),
            Provider::Claude => self.claude(row, at, db),
            _ => {}
        }
    }

    fn codex(&mut self, row: Entry, at: Option<i64>, db: &Store) {
        let p = row.payload;
        let kind = if row.kind == "event_msg" {
            p.kind.as_str()
        } else {
            row.kind.as_str()
        };
        if kind == "session_meta" {
            // Some versions label interactive TUI rollouts as vscode. Keep both
            // interactive sources, excluding headless exec and nested agents.
            self.ignored = p.source.is_some_and(|v| v != "cli" && v != "vscode");
            return;
        }
        let Some(at) = at else { return };
        let totals = p
            .thread_token_usage
            .or_else(|| p.info.and_then(|i| i.total_token_usage));
        if let Some(t) = &totals {
            self.cumulative = t.usage()
        }
        // On resume, learn only the previous token baseline and model. Older
        // turns may have run outside Nexo or already have been counted.
        if at < self.since {
            if kind == "turn_context" {
                self.set_model(p.model)
            }
            return;
        }
        if kind == "task_started" || kind == "turn_started" {
            self.begin(p.turn_id, at, db);
            return;
        }
        if let Some(active) = &self.active
            && let (Some(a), Some(b)) = (&active.id, &p.turn_id)
            && a != b
        {
            return;
        }
        match kind {
            "turn_context" => self.set_model(p.model),
            "token_usage_record" | "token_count" => {
                self.set_model(p.model);
                let Some(turn) = &mut self.active else { return };
                if let Some(t) = p.turn_token_usage {
                    turn.has_turn_totals = true;
                    turn.measured.usage = t.usage();
                } else if !turn.has_turn_totals && totals.is_some() {
                    let delta = |n: Option<u64>, base: Option<u64>| {
                        n.map(|n| n.saturating_sub(base.unwrap_or(0)))
                    };
                    turn.measured.usage = Usage {
                        input: delta(self.cumulative.input, self.previous.input),
                        output: delta(self.cumulative.output, self.previous.output),
                        cached: delta(self.cumulative.cached, self.previous.cached),
                        usd: None,
                    };
                } else {
                    return;
                }
                self.dirty = true;
            }
            "task_complete" | "turn_completed" | "turn_complete" => {
                self.finish(Status::Ok, at, p.duration_ms, db)
            }
            "turn_aborted" | "task_aborted" => self.finish(Status::Cancelled, at, None, db),
            "error" | "turn_failed" => self.finish(Status::Error, at, None, db),
            _ => {}
        }
    }

    fn claude(&mut self, row: Entry, at: Option<i64>, db: &Store) {
        if !self.external
            && let Some(title) = row
                .custom_title
                .or_else(|| (!self.custom).then_some(row.ai_title).flatten())
        {
            self.custom |= row.kind == "custom-title";
            self.name = title.chars().take(1024).collect();
        }
        let Some(at) = at.filter(|t| *t >= self.since) else {
            return;
        };
        if row.kind == "user"
            && !row.is_meta
            && row.tool_use_result.is_none()
            && row.source_tool_assistant_uuid.is_none()
        {
            if self.active.is_none() {
                self.begin(None, at, db)
            }
            return;
        }
        if row.kind != "assistant" || self.active.is_none() {
            return;
        }
        self.set_model(row.message.model);
        let turn = self.active.as_mut().unwrap();
        // One API response may be stored once per content block.
        let fresh = row
            .message
            .id
            .or(row.request_id)
            .is_some_and(|id| turn.seen.insert(id));
        if fresh && let Some(tokens) = row.message.usage {
            let u = tokens.usage();
            let acc = &mut turn.measured.usage;
            let add =
                |a: Option<u64>, b: Option<u64>| b.map(|b| a.unwrap_or(0).saturating_add(b)).or(a);
            acc.input = add(acc.input, u.input);
            acc.output = add(acc.output, u.output);
            acc.cached = add(acc.cached, u.cached);
            self.dirty = true;
        }
        if row.is_api_error_message {
            self.finish(Status::Error, at, None, db)
        } else if let Some(reason) = row.message.stop_reason.as_deref()
            && !matches!(reason, "tool_use" | "pause_turn")
        {
            self.finish(Status::Ok, at, None, db)
        }
    }
}
