//! Enrutamiento determinista sin consultar a un modelo ni enviar contexto.
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Shell,
    Code,
    Debug,
    Review,
    Plan,
}

impl Agent {
    pub fn id(self) -> &'static str {
        match self {
            Self::Shell => "shell",
            Self::Code => "code",
            Self::Debug => "debug",
            Self::Review => "review",
            Self::Plan => "plan",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        [
            Self::Shell,
            Self::Code,
            Self::Debug,
            Self::Review,
            Self::Plan,
        ]
        .into_iter()
        .find(|r| r.id() == id)
    }
    pub fn instruction(self) -> &'static str {
        match self {
            Self::Shell => {
                "Eres especialista en terminales. Explica el efecto de cada orden. Propón el comando mínimo y una verificación. Si modifica o borra datos, explica primero el alcance y da una vista previa segura."
            }
            Self::Code => {
                "Eres especialista en desarrollo. Escribe una solución idiomática que se pueda ejecutar, acota los supuestos y añade pruebas pequeñas. Separa el código de los comandos de consola."
            }
            Self::Debug => {
                "Diagnostica el fallo. Separa lo que demuestra la evidencia de las hipótesis. Ofrece primero una comprobación de solo lectura y luego la corrección mínima con una forma de validarla."
            }
            Self::Review => {
                "Actúa como revisor independiente. Prioriza defectos verificables, impacto, corrección y pruebas. Si recibes una respuesta candidata, corrige sus errores y devuelve una respuesta final autónoma y útil para la petición original."
            }
            Self::Plan => {
                "Eres especialista en arquitectura. Propón un plan realizable por etapas cortas, indicando decisiones, riesgos, dependencias, validación y recuperación cuando proceda."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
    OpenCode,
    Kimi,
    DeepSeek,
    Warp,
    Local,
    Ollama,
}
impl Provider {
    pub fn id(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::Antigravity => "antigravity",
            Self::OpenCode => "opencode",
            Self::Kimi => "kimi",
            Self::DeepSeek => "deepseek",
            Self::Warp => "warp",
            Self::Local => "local",
            Self::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Quick,
    Standard,
    Deep,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Fast,
    #[default]
    Balanced,
    Quality,
}
impl Strategy {
    fn target(self, expected: Tier) -> Tier {
        match self {
            Self::Fast => Tier::Quick,
            Self::Quality => Tier::Deep,
            Self::Balanced => expected,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    pub provider: Provider,
    pub id: String,
    pub tier: Tier,
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// An installed client or downloaded model which still needs setup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
}
impl Model {
    pub fn new(provider: Provider, id: &str, tier: Tier) -> Self {
        Self {
            provider,
            id: id.into(),
            tier,
            key: format!("{}:{id}", provider.id()),
            label: None,
            unavailable: None,
        }
    }
    pub(crate) fn blocked(mut self, reason: &'static str) -> Self {
        self.unavailable = Some(reason);
        self
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Request {
    pub prompt: String,
    pub context: String,
    pub conversation: Vec<Exchange>,
    pub shell: String,
    pub agent: Option<Agent>,
    pub provider: Option<Provider>,
    pub model: Option<String>,
    pub strategy: Strategy,
    pub review: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
}
impl Request {
    pub fn new(text: &str) -> Self {
        Self {
            prompt: text.into(),
            ..Self::default()
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.prompt.trim().is_empty(),
            "Escribe una tarea para el agente."
        );
        ensure!(
            self.prompt.len() <= 16_384,
            "La tarea supera los 16 KiB. Acorta el mensaje."
        );
        ensure!(
            self.context.len() <= 32_768,
            "El adjunto supera los 32 KiB. Selecciona menos texto."
        );
        ensure!(
            self.shell.len() <= 64
                && self.conversation.len() <= 6
                && self
                    .conversation
                    .iter()
                    .map(|e| e.question.len() + e.answer.len())
                    .sum::<usize>()
                    <= 32_768,
            "El contexto es demasiado largo. Abre otra conversación."
        );
        Ok(())
    }
}
#[derive(Debug, Clone)]
pub struct History {
    pub key: String,
    pub agent: Agent,
    pub count: u32,
    pub errors: u32,
    pub avg_ms: u64,
    pub rated: u32,
    pub helpful: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    pub agent: Agent,
    pub model: Model,
    pub reason: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    pub reason: String,
    pub steps: Vec<Step>,
}

struct Intent {
    role: Agent,
    reason: &'static str,
    tier: Tier,
    follow_up: bool,
}

// Only user questions participate. Neither model answers nor attachment contents
// can introduce a specialist or a provider preference into a later turn.
fn classify(text: &str) -> Intent {
    use Agent::*;
    let mut folded = String::with_capacity(text.len());
    for ch in text.chars() {
        folded.push(match ch {
            'Á' | 'á' => 'a',
            'É' | 'é' => 'e',
            'Í' | 'í' => 'i',
            'Ó' | 'ó' => 'o',
            'Ú' | 'ú' | 'Ü' | 'ü' => 'u',
            'Ñ' | 'ñ' => 'n',
            '\u{0300}'..='\u{036f}' => continue,
            _ => ch.to_ascii_lowercase(),
        });
    }
    let mut best = (0, Shell, "Consulta general");
    let mut count = 0;
    let mut deep = false;
    let mut continuation = false;
    let (mut previous, mut before) = ("", "");
    for word in folded
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(512)
    {
        count += 1;
        if count <= 4 {
            continuation |= matches!(
                (previous, word),
                (
                    "",
                    "y" | "and"
                        | "ahora"
                        | "now"
                        | "sigue"
                        | "continua"
                        | "continue"
                        | "hazlo"
                        | "amplia"
                        | "explicalo"
                        | "detallalo"
                ) | ("otro" | "another", "ejemplo" | "example")
                    | ("mas", "detalles")
                    | ("more", "details")
                    | ("what" | "how", "about")
            );
        }
        deep |= matches!(
            word,
            "distribuida"
                | "distribuido"
                | "distributed"
                | "arquitectura"
                | "architecture"
                | "complejo"
                | "compleja"
                | "escalabilidad"
                | "concurrencia"
                | "concurrency"
                | "migration"
                | "migracion"
                | "produccion"
                | "production"
                | "rollback"
                | "seguridad"
                | "security"
        );
        // Earlier matches win ties. Phrase rules handle negation and multi-word requests.
        let signal = match (before, previous, word) {
            (_, "pull", "request") => Some((Review, 13)),
            (_, "segunda", "opinion")
            | (_, "second", "opinion")
            | (_, "security", "issues")
            | ("check", "this" | "the", "code" | "patch") => Some((Review, 13)),
            (_, "un" | "el" | "a" | "the", "comando" | "command") => Some((Shell, 10)),
            (
                "crea" | "crear" | "create",
                "una" | "un" | "a",
                "carpeta" | "directorio" | "directory" | "folder",
            ) => Some((Shell, 8)),
            (
                _,
                "no",
                "funciona" | "arranca" | "compila" | "abre" | "responde" | "inicia" | "carga"
                | "encuentra" | "puedo",
            )
            | (
                "no",
                "se",
                "inicia" | "abre" | "encuentra" | "puede" | "carga" | "ejecuta" | "instala"
                | "conecta",
            )
            | (
                "won" | "doesn" | "can" | "didn",
                "t",
                "start" | "run" | "build" | "work" | "open" | "load" | "connect",
            )
            | ("codigo", "de", "salida")
            | (_, "exit", "code")
            | (_, "permission", "denied")
            | (_, "acceso", "denegado")
            | (_, "not", "working" | "found") => Some((Debug, 12)),
            ("hoja", "de", "ruta") | (_, "en", "fases") | (_, "por", "etapas") => Some((Plan, 13)),
            _ => match word {
                "revisa" | "revisar" | "revision" | "review" | "audit" | "audita" | "auditar"
                | "revisame" | "auditoria" | "evalua" | "evaluar" => Some((Review, 14)),
                "diff" | "regresiones" | "regressions" | "vulnerabilidades" | "defectos"
                | "defects" => Some((Review, 6)),
                "debug" | "depura" | "depurar" | "diagnostica" | "diagnosticar" | "diagnostico"
                | "arregla" | "arreglo" | "arreglar" | "corrige" | "corregir" | "fix"
                | "soluciona" | "solucionar" => Some((Debug, 14)),
                "error" | "errores" | "fallo" | "falla" | "fallan" | "exception" | "panic"
                | "traceback" | "crash" | "crashes" | "failed" | "fail" | "failing" | "fails"
                | "bug" | "bugs" | "cuelga" | "roto" | "broken" | "stacktrace" | "eacces"
                | "eperm" | "timeout" | "panico" | "bloqueado" | "bloqueo" => Some((Debug, 11)),
                "plan" | "planifica" | "planificar" | "arquitectura" | "architecture"
                | "estrategia" | "roadmap" | "architect" => Some((Plan, 13)),
                "disena" | "disenar" | "design" | "migration" | "migracion" | "migrar"
                | "especificaciones" | "escalabilidad" => Some((Plan, 7)),
                "implementa" | "implementar" | "implement" | "escribe" | "escribir"
                | "escribeme" | "write" | "refactor" | "refactoriza" | "refactorizar"
                | "optimize" | "optimiza" | "optimizar" | "construye" | "programar" => {
                    Some((Code, 9))
                }
                "funcion" | "function" | "test" | "tests" | "script" | "parser" | "clase"
                | "algoritmo" | "programa" | "componente" | "component" | "converts" => {
                    Some((Code, 5))
                }
                "anade" | "anadir" | "desarrolla" | "desarrollar" | "convierte" | "convertir"
                | "convert" => Some((Code, 4)),
                "crea" | "crear" | "codigo" | "build" | "rust" | "python" | "typescript"
                | "javascript" | "api" | "sql" | "backend" | "frontend" | "cli" | "program" => {
                    Some((Code, 3))
                }
                "comando" | "comandos" | "command" | "commands" | "instala" | "instalar"
                | "instalo" | "install" | "listar" | "lista" => Some((Shell, 6)),
                "terminal" | "consola" | "shell" | "powershell" | "bash" | "cmd" | "directorio"
                | "carpeta" | "archivos" | "ls" | "cd" | "pwd" | "git" | "grep" | "mkdir"
                | "puerto" | "puertos" => Some((Shell, 2)),
                _ => None,
            },
        };
        if let Some((role, weight)) = signal {
            let rank = weight * 2 + usize::from(count <= 4);
            if rank > best.0 {
                best = (
                    rank,
                    role,
                    match role {
                        Review => "Revisión de cambios",
                        Debug => "Diagnóstico de un fallo",
                        Plan => "Planificación y diseño",
                        Code => "Desarrollo de código",
                        Shell => "Uso de la terminal",
                    },
                )
            }
        }
        before = previous;
        previous = word;
    }
    let tier = if deep || count >= 80 || matches!(best.1, Plan | Review) {
        Tier::Deep
    } else if best.1 == Shell && count < 26 {
        Tier::Quick
    } else {
        Tier::Standard
    };
    Intent {
        role: best.1,
        reason: best.2,
        tier,
        follow_up: continuation && count <= 16 && best.0 <= 7,
    }
}

fn infer(req: &Request) -> Intent {
    let current = classify(&req.prompt);
    if current.follow_up && req.agent.is_none() {
        for exchange in req.conversation.iter().rev() {
            let mut last = classify(&exchange.question);
            if !last.follow_up {
                last.reason = "Continuación de la consulta anterior";
                if current.tier == Tier::Deep {
                    last.tier = Tier::Deep;
                }
                return last;
            }
        }
    }
    current
}

fn choose(
    req: &Request,
    models: &[Model],
    history: &[History],
    agent: Agent,
    tier: Tier,
    previous: Option<Provider>,
) -> Result<Step> {
    let allowed = models
        .iter()
        .filter(|m| m.unavailable.is_none() && req.provider.is_none_or(|p| m.provider == p));
    if let Some(key) = &req.model {
        let Some(model) = allowed.into_iter().find(|m| m.key == *key) else {
            bail!(
                "El modelo elegido no está disponible. Actualiza los proveedores o elige otro modelo."
            )
        };
        return Ok(Step {
            agent,
            model: model.clone(),
            reason: "Modelo fijado manualmente".into(),
        });
    }
    let preferred = match agent {
        Agent::Review | Agent::Plan => Provider::Claude,
        _ => Provider::Codex,
    };
    let mut used_metrics = false;
    let mut used_ratings = false;
    let selected = allowed.enumerate().min_by_key(|(index, model)| {
        // Tier dominates. Recent reliability beats preference when samples are comparable.
        let mut penalty = (model.tier as i32 - tier as i32).abs() * 80;
        if model.provider != preferred {
            penalty += 8
        }
        if Some(model.provider) == previous {
            penalty += 20
        }
        if let Some(h) = history
            .iter()
            .find(|h| h.agent == agent && h.key == model.key && h.count >= 5)
        {
            used_metrics = true;
            penalty += (h.errors.saturating_mul(100) / h.count).min(100) as i32;
            let unit = if req.strategy == Strategy::Fast {
                500
            } else {
                2000
            };
            penalty += (h.avg_ms / unit).min(18) as i32;
            // Three or more votes move this role's score by at most ±18.
            if h.rated >= 3 {
                used_ratings = true;
                penalty += 18 - (h.helpful.saturating_mul(36) / h.rated).min(36) as i32;
            }
        }
        (penalty, *index)
    });
    let Some((_, model)) = selected else {
        bail!(
            "No hay modelos disponibles para esta selección. Comprueba los proveedores en Ajustes."
        )
    };
    let mut reason = match model.tier {
        Tier::Quick => "Prioriza la rapidez",
        Tier::Standard => "Equilibra tiempo y capacidad",
        Tier::Deep => "Prioriza el razonamiento",
    }
    .to_string();
    if used_metrics {
        reason.push_str(" con el historial local de errores y tiempos")
    }
    if used_ratings {
        reason.push_str(" y las valoraciones de este agente")
    }
    if previous.is_some_and(|p| p != model.provider) {
        reason.push_str(" y una segunda opinión de otro proveedor")
    }
    Ok(Step {
        agent,
        model: model.clone(),
        reason,
    })
}

#[derive(Debug, Serialize)]
pub struct Recommendation {
    pub agent: Agent,
    pub tier: Tier,
    pub reason: &'static str,
}

/// A recommendation needs no provider. An executable plan still requires a real model.
pub fn recommend(req: &Request) -> Result<Recommendation> {
    req.validate()?;
    let Intent {
        role: inferred,
        reason: why,
        mut tier,
        ..
    } = infer(req);
    let agent = req.agent.unwrap_or(inferred);
    if req.agent.is_some() && agent != inferred {
        tier = match agent {
            Agent::Shell => Tier::Quick,
            Agent::Code | Agent::Debug => Tier::Standard,
            _ => Tier::Deep,
        }
    }
    if req.context.len() > 6000 || req.conversation.iter().any(|e| e.answer.len() > 6000) {
        tier = Tier::Deep
    }
    Ok(Recommendation {
        agent,
        tier: req.strategy.target(tier),
        reason: if req.agent.is_some() {
            "Agente fijado manualmente"
        } else {
            why
        },
    })
}

pub fn route(req: &Request, models: &[Model], history: &[History]) -> Result<Plan> {
    let Recommendation {
        agent,
        tier,
        reason,
    } = recommend(req)?;
    let first = choose(req, models, history, agent, tier, None)?;
    let mut steps = vec![first];
    if req.review {
        let second = if agent == Agent::Review {
            Agent::Code
        } else {
            Agent::Review
        };
        steps.push(choose(
            req,
            models,
            history,
            second,
            req.strategy.target(Tier::Deep),
            Some(steps[0].model.provider),
        )?);
    }
    Ok(Plan {
        reason: reason.into(),
        steps,
    })
}
