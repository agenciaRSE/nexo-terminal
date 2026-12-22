use super::{Provider, valid_id};
use crate::analytics::Usage;
use anyhow::{Result, bail, ensure};
use serde_json::Value;

#[derive(Default, Debug)]
pub(crate) struct Answer {
    pub text: String,
    pub model: Option<String>,
    pub usage: Usage,
}

pub(super) struct Stream {
    kind: Provider,
    pending: Vec<u8>,
    answer: Answer,
    done: bool,
    size: usize,
}
const MAX_LINE: usize = 2 * 1024 * 1024;
const MAX_ANSWER: usize = crate::projects::LIMIT;
fn tokens(value: &Value) -> Option<u64> {
    value.as_u64().filter(|n| *n <= 1_000_000_000)
}

impl Stream {
    pub fn new(kind: Provider) -> Self {
        Self {
            kind,
            pending: Vec::new(),
            answer: Answer::default(),
            done: false,
            size: 0,
        }
    }
    pub fn feed(&mut self, bytes: &[u8], send: &mut impl FnMut(&str)) -> Result<()> {
        self.size = self.size.saturating_add(bytes.len());
        ensure!(
            self.size <= 64 * 1024 * 1024,
            "El proveedor superó el límite de datos."
        );
        for part in bytes.split_inclusive(|c| *c == b'\n') {
            ensure!(
                self.pending.len() + part.len() <= MAX_LINE,
                "El proveedor envió un evento demasiado grande."
            );
            self.pending.extend_from_slice(part);
            if part.ends_with(b"\n") {
                self.line(send)?
            }
        }
        Ok(())
    }
    fn text(&mut self, delta: &str, send: &mut impl FnMut(&str)) -> Result<()> {
        ensure!(
            self.answer.text.len() + delta.len() <= MAX_ANSWER,
            "La respuesta supera los 512 KiB. Divide la tarea."
        );
        if !delta.is_empty() {
            self.answer.text.push_str(delta);
            send(delta)
        }
        Ok(())
    }
    fn line(&mut self, send: &mut impl FnMut(&str)) -> Result<()> {
        if self.kind == Provider::Warp {
            let bytes = std::mem::take(&mut self.pending);
            self.text(std::str::from_utf8(&bytes)?, send)?;
            self.done = true;
            return Ok(());
        }
        if self.pending.iter().all(u8::is_ascii_whitespace) {
            self.pending.clear();
            return Ok(());
        }
        let mut line = self.pending.trim_ascii();
        if self.kind == Provider::Local {
            if line.starts_with(b":") || line.starts_with(b"event:") {
                self.pending.clear();
                return Ok(());
            }
            if let Some(data) = line.strip_prefix(b"data:") {
                line = data.trim_ascii();
            }
            if line == b"[DONE]" {
                self.pending.clear();
                self.done = true;
                return Ok(());
            }
        }
        let v: Value = serde_json::from_slice(line)
            .map_err(|_| anyhow::anyhow!("El proveedor no devolvió eventos JSON válidos."))?;
        self.pending.clear();
        let kind = v["type"].as_str().unwrap_or_default();
        let usage = &v["usage"];
        let n = |s: &str| tokens(&usage[s]);
        if v["is_error"] == true
            || kind == "turn.failed"
            || kind == "error"
            || (self.kind == Provider::Antigravity && v["event"] == "error")
            || v.get("error").is_some_and(|e| !e.is_null())
        {
            bail!(failure_message(&v.to_string()))
        }
        match self.kind {
            Provider::Codex => match kind {
                "item.completed" if v["item"]["type"] == "agent_message" => {
                    if let Some(t) = v["item"]["text"].as_str() {
                        if !self.answer.text.is_empty() {
                            self.text("\n\n", send)?
                        }
                        self.text(t, send)?;
                    }
                }
                "turn.completed" => {
                    self.answer.usage = Usage {
                        input: n("input_tokens"),
                        cached: n("cached_input_tokens"),
                        output: n("output_tokens"),
                        usd: None,
                    };
                    self.done = true;
                }
                _ => {}
            },
            Provider::Claude => match kind {
                "system" if v["subtype"] == "init" => {
                    self.answer.model = v["model"]
                        .as_str()
                        .filter(|s| valid_id(s))
                        .map(str::to_owned);
                }
                "stream_event" if v["event"]["delta"]["type"] == "text_delta" => {
                    if let Some(t) = v["event"]["delta"]["text"].as_str() {
                        self.text(t, send)?
                    }
                }
                "result" => {
                    if let Some(t) = v["result"].as_str() {
                        if self.answer.text.is_empty() {
                            self.text(t, send)?
                        } else if let Some(tail) = t.strip_prefix(self.answer.text.as_str()) {
                            self.text(tail, send)?
                        }
                    }
                    let cached = n("cache_read_input_tokens");
                    let created = n("cache_creation_input_tokens").unwrap_or(0);
                    self.answer.usage = Usage {
                        input: n("input_tokens").map(|i| i + created + cached.unwrap_or(0)),
                        output: n("output_tokens"),
                        cached,
                        usd: v["total_cost_usd"].as_f64(),
                    };
                    self.done = true;
                }
                _ => {}
            },
            Provider::Antigravity => {
                // Intermediate steps include reasoning and tool diagnostics. Only
                // the final envelope contains the complete user-facing answer.
                if v["event"] == "result" {
                    let result = &v["result"];
                    if result["status"] != "SUCCESS" {
                        bail!(failure_message(&result.to_string()))
                    }
                    self.text(result["response"].as_str().unwrap_or_default(), send)?;
                    let usage = &result["usage"];
                    self.answer.usage = Usage {
                        input: tokens(&usage["input_tokens"]),
                        cached: tokens(&usage["cache_read_tokens"]),
                        output: tokens(&usage["output_tokens"]),
                        usd: None,
                    };
                    self.done = true;
                }
            }
            Provider::OpenCode => {
                let part = &v["part"];
                match kind {
                    "text" if part["type"] == "text" => {
                        self.text(part["text"].as_str().unwrap_or_default(), send)?;
                    }
                    "step_finish" => {
                        ensure!(
                            part["reason"] == "stop",
                            "OpenCode no completó la respuesta de texto."
                        );
                        let t = &part["tokens"];
                        let cached = tokens(&t["cache"]["read"]);
                        let created = tokens(&t["cache"]["write"]).unwrap_or(0);
                        self.answer.usage = Usage {
                            input: tokens(&t["input"]).map(|i| i + created + cached.unwrap_or(0)),
                            cached,
                            output: tokens(&t["output"]),
                            usd: part["cost"].as_f64().filter(|c| c.is_finite() && *c >= 0.0),
                        };
                        self.done = true;
                    }
                    _ => {}
                }
            }
            Provider::Kimi => {
                if v["role"] == "assistant"
                    && v["tool_calls"].is_null()
                    && let Some(s) = v["content"].as_str()
                {
                    self.text(s, send)?;
                    self.done = true;
                }
            }
            Provider::DeepSeek => match kind {
                "status" if v["phase"] == "step_end" => {
                    let cached = n("cacheReadTokens");
                    self.answer.usage = Usage {
                        input: n("inputTokens")
                            .map(|i| i + cached.unwrap_or(0) + n("cacheWriteTokens").unwrap_or(0)),
                        cached,
                        output: n("outputTokens"),
                        usd: None,
                    }
                }
                "final" => {
                    if v["reason"]["kind"] != "completed" {
                        bail!(failure_message(&v.to_string()))
                    }
                    self.text(v["text"].as_str().unwrap_or_default(), send)?;
                    self.done = true;
                }
                _ => {}
            },
            Provider::Warp => unreachable!(), // Plain text, checked above.
            Provider::Local => {
                let choice = &v["choices"][0];
                if let Some(content) = choice["delta"]["content"]
                    .as_str()
                    .or_else(|| choice["message"]["content"].as_str())
                {
                    self.text(content, send)?;
                }
                if let Some(reason) = choice["finish_reason"].as_str() {
                    ensure!(
                        reason == "stop",
                        "El modelo local no completó la respuesta. Acorta la tarea o el contexto."
                    );
                    self.done = true;
                }
                if usage.is_object() {
                    self.answer.usage = Usage {
                        input: n("prompt_tokens"),
                        output: n("completion_tokens"),
                        cached: tokens(&usage["prompt_tokens_details"]["cached_tokens"]),
                        usd: None,
                    };
                }
            }
            Provider::Ollama => {
                if let Some(t) = v["message"]["content"].as_str() {
                    self.text(t, send)?
                }
                if v["done"] == true {
                    self.answer.usage = Usage {
                        input: v["prompt_eval_count"].as_u64(),
                        output: v["eval_count"].as_u64(),
                        ..Default::default()
                    };
                    self.done = true;
                }
            }
        }
        Ok(())
    }
    pub fn finish(mut self, send: &mut impl FnMut(&str)) -> Result<Answer> {
        if !self.pending.is_empty() {
            self.line(send)?
        }
        ensure!(
            self.done,
            "Se interrumpió la respuesta del proveedor. Inténtalo otra vez."
        );
        ensure!(
            !self.answer.text.trim().is_empty(),
            "El proveedor terminó sin devolver texto."
        );
        Ok(self.answer)
    }
}

/// Do not relay arbitrary stderr: CLIs can include credentials or the original prompt there.
pub(super) fn failure_message(error: &str) -> &'static str {
    let s = error.to_lowercase();
    if [
        "login",
        "log in",
        "authenticat",
        "not logged",
        "unauthorized",
        "401",
        "api key",
        "api_key",
        "sign in",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "Falta iniciar sesión en la CLI del proveedor. Hazlo desde la terminal y vuelve a intentarlo."
    } else if [
        "quota",
        "usage limit",
        "rate limit",
        "exhausted",
        "429",
        "credit balance",
    ]
    .iter()
    .any(|k| s.contains(k))
    {
        "Se alcanzó un límite de uso. Elige otro modelo o espera a que se renueve la cuota."
    } else if s.contains("model")
        && (s.contains("available") || s.contains("not found") || s.contains("support"))
    {
        "Este modelo no está disponible en tu cuenta. Selecciona otro."
    } else if s.contains("unknown option") || s.contains("unexpected argument") {
        "La CLI no admite las opciones necesarias. Actualiza el proveedor en el equipo."
    } else {
        "El proveedor no pudo completar la tarea. Revisa la conexión y la sesión o cambia de modelo."
    }
}
