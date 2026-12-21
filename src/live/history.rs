//! Lazy, read-only reconstruction of CLI usage. Source logs and titles are
//! never copied to the metrics database. Only complete JSON lines advance.
use super::{
    Tail,
    archives::Archives,
    events::Events,
    sources::{self, uuid},
    win,
};
use crate::{
    analytics::{Store, now_ms},
    router::Provider,
};
use std::{
    collections::HashMap,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};
#[derive(Default)]
pub(crate) struct History {
    next: Option<Instant>,
    files: HashMap<PathBuf, Record>,
    archives: Archives,
}
struct Record {
    provider: Provider,
    id: String,
    tail: Tail,
    events: Events,
    live: bool,
}

pub(super) fn children(parent: &Path, dirs: bool) -> impl Iterator<Item = PathBuf> + use<> {
    fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(move |e| {
            let kind = e.file_type().ok()?;
            (if dirs { kind.is_dir() } else { kind.is_file() }).then(|| e.path())
        })
}

fn recent(path: &Path, cutoff: SystemTime) -> Option<(String, SystemTime)> {
    if path.extension()?.to_str()? != "jsonl" {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    let id = stem.get(stem.len().checked_sub(36)?..)?;
    if !uuid(id) {
        return None;
    }
    let modified = path.metadata().ok()?.modified().ok()?;
    (modified >= cutoff).then(|| (id.to_string(), modified))
}

impl History {
    pub fn sync(&mut self, db: &Store) {
        self.read(
            db,
            &sources::profile("CODEX_HOME", ".codex"),
            &sources::profile("CLAUDE_CONFIG_DIR", ".claude"),
        );
        self.archives.sync(db);
    }
    fn read(&mut self, db: &Store, codex: &Path, claude: &Path) {
        if self.next.is_none_or(|t| Instant::now() >= t) {
            let minimum = Duration::from_secs(91 * 86400);
            let cutoff = SystemTime::now() - minimum;
            let since = now_ms() - minimum.as_millis() as i64;
            let days = children(&codex.join("sessions"), true)
                .flat_map(|year| children(&year, true))
                .flat_map(|month| children(&month, true));
            let codex_files = days
                .flat_map(|day| children(&day, false))
                .filter(|file| {
                    file.file_name()
                        .is_some_and(|s| s.to_string_lossy().starts_with("rollout-"))
                })
                .map(|p| (Provider::Codex, p));
            let claude_files = children(&claude.join("projects"), true)
                .flat_map(|project| children(&project, false))
                .map(|p| (Provider::Claude, p));
            for (provider, path) in codex_files.chain(claude_files) {
                let Some((id, _)) = recent(&path, cutoff) else {
                    continue;
                };
                self.files.entry(path).or_insert_with(|| Record {
                    provider,
                    events: Events::session(provider, since, &id, true),
                    id,
                    tail: Tail::default(),
                    live: false,
                });
            }
            self.next = Some(Instant::now() + Duration::from_secs(6));
        }
        let claude_live = sources::claude_live(claude);
        for (path, rec) in &mut self.files {
            if rec.events.ignored {
                continue;
            }
            let Ok(size) = fs::metadata(path).map(|m| m.len()) else {
                if rec.live {
                    rec.events.hide_external(db);
                    rec.live = false;
                }
                continue;
            };
            if size < rec.tail.offset {
                rec.tail.offset = size;
                rec.tail.partial.clear();
                rec.tail.oversized = false;
            }
            if rec.tail.offset == size && !rec.live && !rec.events.active() {
                continue;
            }
            if rec.tail.offset != size {
                while rec.tail.offset < size {
                    let start = rec.tail.offset;
                    let Ok(file) = File::open(path) else { break };
                    if rec
                        .tail
                        .read(file, |line| rec.events.read(line, db))
                        .is_err()
                        || rec.events.ignored
                        || start == rec.tail.offset
                    {
                        break;
                    }
                }
            }
            if rec.events.active() {
                let open = match rec.provider {
                    Provider::Claude => claude_live.contains(&rec.id),
                    Provider::Codex => File::open(
                        codex
                            .join("thread-writer-locks")
                            .join(format!("{}.lock", rec.id)),
                    )
                    .or_else(|_| File::open(path))
                    .is_ok_and(|f| {
                        win::writers(&f)
                            .iter()
                            .any(|&pid| pid != std::process::id())
                    }),
                    _ => false,
                };
                if open {
                    rec.events.flush(db)
                } else if rec.live {
                    rec.events.hide_external(db)
                }
                rec.live = open;
            } else {
                rec.live = false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn imports_once_respects_origin_scope_and_never_undoes_clear() {
        let dir = tempfile::tempdir().unwrap();
        let db = Store::memory().unwrap();
        let path = dir.path().join("projects/project");
        fs::create_dir_all(&path).unwrap();
        let id = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
        let mut f = File::create(path.join(format!("{id}.jsonl"))).unwrap();
        let now = time::OffsetDateTime::now_utc() - time::Duration::minutes(1);
        let stamp = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.000Z",
            now.year(),
            now.month() as u8,
            now.day(),
            now.hour(),
            now.minute(),
            now.second()
        );
        for row in [
            serde_json::json!({"type":"user","timestamp":stamp,"message":{"content":"private"}}),
            serde_json::json!({"type":"assistant","timestamp":stamp,"message":{"id":"m","model":"claude","stop_reason":"end_turn","usage":{"input_tokens":10,"output_tokens":5}}}),
        ] {
            writeln!(f, "{row}").unwrap();
        }
        let scan = || History::default().read(&db, dir.path(), dir.path());
        scan();
        scan();
        let r = db.scoped_report(7, now_ms(), true).unwrap();
        assert_eq!((r.external, r.tasks, r.summary.tokens), (1, 1, 15));
        assert_eq!(db.report(7, now_ms()).unwrap().tasks, 0);
        let m = crate::analytics::Measurement {
            task: 1,
            started: r.recent[0].started,
            agent: crate::router::Agent::Shell,
            provider: Provider::Claude,
            model: "claude".into(),
            key: format!("cli:claude:{id}:{}", r.recent[0].started),
            duration: 12,
            status: crate::analytics::Status::Ok,
            usage: r.recent[0].usage,
        };
        db.record(&m).unwrap();
        scan();
        let r = db.scoped_report(7, now_ms(), true).unwrap();
        assert_eq!((r.external, r.tasks, r.summary.tokens), (0, 1, 15));
        db.clear().unwrap();
        scan();
        assert_eq!(db.scoped_report(7, now_ms(), true).unwrap().tasks, 0);
    }

    #[test]
    #[ignore = "explicit read-only check on this device, prints aggregate counts only"]
    fn local_history_preview() {
        let db = Store::memory().unwrap();
        let mut h = History::default();
        for _ in 0..2 {
            let begin = Instant::now();
            h.sync(&db);
            println!("Scan {:?} for {} journals", begin.elapsed(), h.files.len());
            for span in [7, 30, 90] {
                let r = db.scoped_report(span, now_ms(), true).unwrap();
                println!(
                    "{span} days: {} tasks ({} local, {} running), {} tokens",
                    r.tasks, r.external, r.summary.running, r.summary.tokens
                );
                for p in r.providers {
                    println!(
                        "{}: {} calls, {} completed, {} cancelled, {} errors, {} running, {} with usage",
                        p.name,
                        p.stats.calls,
                        p.stats.ok,
                        p.stats.cancelled,
                        p.stats.errors,
                        p.stats.running,
                        p.stats.measured
                    );
                }
            }
        }
    }
}
