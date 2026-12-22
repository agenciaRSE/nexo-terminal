use super::{Activity, AgentProcess, Provider, win};
use crate::paths;
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

#[derive(Debug)]
pub(super) struct Source {
    pub process: AgentProcess,
    pub path: PathBuf,
    pub id: String,
    pub name: String,
    // Only for clients that publish it. None falls back to the open turn.
    pub activity: Option<Activity>,
    // Folder whose project holds the conversation, if the client publishes it.
    pub cwd: Option<String>,
}

pub(super) fn profile(key: &str, default: &str) -> PathBuf {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("NEXO_QA_HOME")
        && std::env::var_os("NEXO_QA_LOCAL_HISTORY").is_none()
    {
        return PathBuf::from(dir).join(default.trim_start_matches('.'));
    }
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| paths::home().join(default))
}
pub(super) fn uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
pub(super) fn regular(p: &Path) -> bool {
    p.symlink_metadata().is_ok_and(|m| m.is_file())
}

fn days(ms: i64) -> impl Iterator<Item = String> {
    [0, -86400, 86400].into_iter().filter_map(move |offset| {
        let dt = OffsetDateTime::from_unix_timestamp(ms / 1000 + offset).ok()?;
        Some(format!(
            "{:04}/{:02}/{:02}",
            dt.year(),
            dt.month() as u8,
            dt.day()
        ))
    })
}
fn rollout(home: &Path, id: &str) -> Option<PathBuf> {
    // UUIDv7 embeds the creation time. The CLI partitions rollouts by local
    // calendar day, which may fall on either side of the UTC date.
    let ms = i64::from_str_radix(&id[..13].replace('-', ""), 16).ok()?;
    let suffix = format!("-{id}.jsonl");
    for day in days(ms) {
        let dir = home.join("sessions").join(day);
        let Ok(list) = fs::read_dir(dir) else {
            continue;
        };
        if let Some(entry) = list.flatten().find(|f| {
            f.file_name().to_string_lossy().ends_with(&suffix)
                && f.file_type().is_ok_and(|t| t.is_file())
        }) {
            return Some(entry.path());
        }
    }
    None
}

#[derive(Deserialize)]
struct Name {
    id: String,
    thread_name: String,
}

fn names(home: &Path, ids: &mut HashMap<String, Source>) {
    let Ok(mut f) = File::open(home.join("session_index.jsonl")) else {
        return;
    };
    let size = f.metadata().map_or(0, |m| m.len());
    if f.seek(SeekFrom::Start(size.saturating_sub(1024 * 1024)))
        .is_err()
    {
        return;
    }
    for line in BufReader::new(f.take(1024 * 1024))
        .lines()
        .map_while(Result::ok)
    {
        if let Ok(n) = serde_json::from_str::<Name>(&line)
            && let Some(src) = ids.get_mut(&n.id)
        {
            src.name = n.thread_name.chars().take(1024).collect()
        }
    }
}
fn codex(home: &Path, processes: &[AgentProcess]) -> Vec<Source> {
    let mut ids = HashMap::new();
    if let Ok(locks) = fs::read_dir(home.join("thread-writer-locks")) {
        for entry in locks.flatten() {
            let path = entry.path();
            let Some(id) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix(".lock"))
                .filter(|s| uuid(s))
            else {
                continue;
            };
            if !regular(&path) {
                continue;
            }
            let Ok(lock) = File::open(&path) else {
                continue;
            };
            let owners = win::writers(&lock);
            if let Some(&process) = processes.iter().find(|p| owners.contains(&p.pid))
                && let Some(path) = rollout(home, id)
            {
                ids.insert(
                    id.to_owned(),
                    Source {
                        process,
                        path,
                        id: id.to_owned(),
                        name: String::new(),
                        activity: None,
                        cwd: None,
                    },
                );
            }
        }
    }
    // Older CLIs may keep only the rollout open. Verify the writer PID here
    // too, never substitute "the newest" file, even for a single open pane.
    for &process in processes {
        if ids.values().any(|src| src.process.pid == process.pid) {
            continue;
        }
        for day in days(process.since) {
            let Ok(files) = fs::read_dir(home.join("sessions").join(day)) else {
                continue;
            };
            for entry in files.flatten() {
                let file = entry.file_name();
                let Some(stem) = file.to_str().and_then(|s| s.strip_suffix(".jsonl")) else {
                    continue;
                };
                let Some(id) = stem
                    .get(stem.len().saturating_sub(36)..)
                    .filter(|id| uuid(id))
                else {
                    continue;
                };
                if !regular(&entry.path()) {
                    continue;
                }
                if let Ok(f) = File::open(entry.path())
                    && win::writers(&f).contains(&process.pid)
                {
                    ids.insert(
                        id.to_owned(),
                        Source {
                            process,
                            path: entry.path(),
                            id: id.to_owned(),
                            name: String::new(),
                            activity: None,
                            cwd: None,
                        },
                    );
                }
            }
        }
    }
    if !ids.is_empty() {
        names(home, &mut ids)
    }
    ids.into_values().collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClaudeSession {
    pid: u32,
    session_id: String,
    cwd: String,
    name: Option<String>,
    kind: Option<String>,
    status: Option<String>,
    waiting_for: Option<String>,
}
fn claude_activity(status: Option<&str>, waiting_for: Option<&str>) -> Option<Activity> {
    match status? {
        "busy" => Some(Activity::Working),
        // A menu such as /model is opened by the user, not a question.
        "waiting" if waiting_for == Some("dialog open") => Some(Activity::Idle),
        "waiting" => Some(Activity::Waiting),
        "idle" => Some(Activity::Idle),
        _ => None,
    }
}
fn claude(home: &Path, process: AgentProcess) -> Option<Source> {
    let marker = home.join("sessions").join(format!("{}.json", process.pid));
    if !regular(&marker) {
        return None;
    }
    let s: ClaudeSession = serde_json::from_reader(File::open(marker).ok()?.take(65536)).ok()?;
    if s.pid != process.pid || !uuid(&s.session_id) || s.kind.is_some_and(|s| s != "interactive") {
        return None;
    }
    let project = s.cwd.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let file = format!("{}.jsonl", s.session_id);
    let projects = home.join("projects");
    let mut path = projects.join(project).join(&file);
    let cwd = regular(&path).then(|| s.cwd.clone());
    if cwd.is_none() {
        path = fs::read_dir(projects)
            .ok()?
            .flatten()
            .filter(|d| d.file_type().is_ok_and(|t| t.is_dir()))
            .map(|d| d.path().join(&file))
            .find(|p| regular(p))?;
    }
    Some(Source {
        process,
        path,
        activity: claude_activity(s.status.as_deref(), s.waiting_for.as_deref()),
        cwd,
        id: s.session_id,
        name: s.name.unwrap_or_default().chars().take(1024).collect(),
    })
}

pub(super) fn find(agents: &[AgentProcess]) -> Vec<Source> {
    if agents.is_empty() {
        return vec![];
    }
    let processes: Vec<_> = agents
        .iter()
        .copied()
        .filter(|p| p.provider == Provider::Codex)
        .collect();
    let mut sources = if processes.is_empty() {
        vec![]
    } else {
        codex(&profile("CODEX_HOME", ".codex"), &processes)
    };
    let home = profile("CLAUDE_CONFIG_DIR", ".claude");
    sources.extend(
        agents
            .iter()
            .filter(|p| p.provider == Provider::Claude)
            .filter_map(|&p| claude(&home, p)),
    );
    sources
}

pub(super) fn claude_live(home: &Path) -> std::collections::HashSet<String> {
    fs::read_dir(home.join("sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension()?.to_str()? != "json" || !regular(&path) {
                return None;
            }
            let info: ClaudeSession =
                serde_json::from_reader(File::open(&path).ok()?.take(65536)).ok()?;
            if path.file_stem()?.to_str()?.parse::<u32>().ok()? != info.pid || !win::alive(info.pid)
            {
                return None;
            }
            Some(info.session_id)
        })
        .collect()
}

#[cfg(test)]
#[test]
fn claude_status_separates_questions_from_menus_and_unknown_values() {
    let read = |json: &str| {
        let s: ClaudeSession = serde_json::from_str(json).unwrap();
        claude_activity(s.status.as_deref(), s.waiting_for.as_deref())
    };
    let row = |extra: &str| format!(r#"{{"pid":1,"sessionId":"a","cwd":"C:"{extra}}}"#);
    assert_eq!(read(&row("")), None);
    assert_eq!(read(&row(r#","status":"other""#)), None);
    assert_eq!(read(&row(r#","status":"busy""#)), Some(Activity::Working));
    assert_eq!(read(&row(r#","status":"idle""#)), Some(Activity::Idle));
    for reason in ["permission prompt", "input needed"] {
        assert_eq!(
            read(&row(&format!(
                r#","status":"waiting","waitingFor":"{reason}""#
            ))),
            Some(Activity::Waiting)
        );
    }
    assert_eq!(
        read(&row(r#","status":"waiting","waitingFor":"dialog open""#)),
        Some(Activity::Idle)
    );
}
