//! Antigravity CLI stores protobuf metadata in SQLite. A user step (14) can
//! have many model responses (15). gen_metadata repeats their token counters:
//! only use it to identify models. Never select step_payload or the FTS text.
use super::*;
use prost::Message;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq, Message)]
struct Stamp {
    #[prost(int64, tag = "1")]
    seconds: i64,
    #[prost(int32, tag = "2")]
    nanos: i32,
}
impl Stamp {
    fn millis(self) -> Option<i64> {
        if !(0..1_000_000_000).contains(&self.nanos) {
            return None;
        }
        self.seconds
            .checked_mul(1000)?
            .checked_add(i64::from(self.nanos) / 1_000_000)
    }
}
#[derive(Clone, PartialEq, Message)]
struct Counts {
    #[prost(uint32, tag = "1")]
    model: u32,
    #[prost(uint64, tag = "2")]
    input: u64,
    #[prost(uint64, tag = "3")]
    output: u64,
    #[prost(uint64, tag = "4")]
    written: u64,
    #[prost(uint64, tag = "5")]
    cached: u64,
}
#[derive(Clone, PartialEq, Message)]
struct GenerationIndex {
    #[prost(uint32, tag = "3")]
    idx: u32,
}
#[derive(Clone, PartialEq, Message)]
struct Step {
    #[prost(message, optional, tag = "1")]
    start: Option<Stamp>,
    #[prost(message, optional, tag = "8")]
    end: Option<Stamp>,
    #[prost(message, optional, tag = "9")]
    counts: Option<Counts>,
    #[prost(uint32, tag = "11")]
    model: u32,
    #[prost(message, optional, tag = "20")]
    generation: Option<GenerationIndex>,
}
#[derive(Clone, PartialEq, Message)]
struct ModelInfo {
    #[prost(uint32, tag = "3")]
    id: u32,
    #[prost(string, tag = "19")]
    name: String,
}
#[derive(Clone, PartialEq, Message)]
struct Generation {
    #[prost(message, optional, tag = "1")]
    info: Option<ModelInfo>,
}

fn models(db: &Connection) -> BTreeMap<u32, ModelInfo> {
    let mut names = BTreeMap::new();
    if let Ok(mut query)=db.prepare("SELECT idx,data FROM gen_metadata WHERE length(data)<=262144 ORDER BY idx DESC LIMIT 50000")
        && let Ok(mut rows)=query.query([]){
        while let Ok(Some(row))=rows.next(){
            if let (Ok(idx),Ok(data))=(row.get::<_,u32>(0),row.get_ref(1))
                && let Ok(bytes)=data.as_blob()
                && let Ok(Generation{info:Some(info)})=Generation::decode(bytes)
                && valid(&info.name){
                names.insert(idx,info);
            }
        }
    }
    names
}

fn state(path: &Path, id: &str) -> (bool, bool) {
    let Some(base) = path.parent().and_then(Path::parent) else {
        return (false, false);
    };
    let summary = base.join("conversation_summaries.db");
    if !regular(&summary) {
        return (false, false);
    }
    database(&summary)
        .ok()
        .and_then(|db| {
            db.query_row(
                "SELECT coalesce(nesting_depth,0)>0 OR coalesce(parent_conversation_id,'')<>''
        OR instr(lower(coalesce(workspace_uris,'')),'nexo-agent-')>0,
        status='CASCADE_RUN_STATUS_RUNNING' OR not_fully_idle=1
        FROM conversation_summaries WHERE conversation_id=?",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok()
        })
        .unwrap_or_default()
}

// The session title may be written or renamed after the last turn, without
// touching its steps database. Do not select preview or infer a match by cwd.
pub(super) fn title(path: &Path) -> Option<String> {
    let id = path.file_stem()?.to_str().filter(|id| uuid(id))?;
    let summary = path.parent()?.parent()?.join("conversation_summaries.db");
    if !regular(&summary) {
        return None;
    }
    let db = database(&summary).ok()?;
    db.query_row(
        "SELECT substr(title,1,1024) FROM conversation_summaries
         WHERE conversation_id=? AND coalesce(nesting_depth,0)=0
         AND coalesce(parent_conversation_id,'')=''
         AND instr(lower(coalesce(workspace_uris,'')),'nexo-agent-')=0",
        [id],
        |r| r.get(0),
    )
    .ok()
}

pub(super) fn turns(path: &Path, since: i64) -> Result<Vec<Measurement>> {
    let id = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let (ignored, running) = state(path, id);
    if !uuid(id) || ignored {
        return Ok(vec![]);
    }
    let db = database(path)?;
    if exists(&db, "parent_references")
        && db.query_row("SELECT EXISTS(SELECT 1 FROM parent_references)", [], |r| {
            r.get::<_, bool>(0)
        })?
    {
        return Ok(vec![]);
    }
    let names = models(&db);
    let mut q = db.prepare(
        "SELECT step_type,status,metadata FROM steps
        WHERE step_type IN(14,15) AND length(metadata)<=1048576 ORDER BY idx LIMIT 100000",
    )?;
    let mut rows = q.query([])?;
    let mut result = Vec::new();
    let mut active: Option<Measurement> = None;
    while let Some(row) = rows.next()? {
        let kind = row.get::<_, i64>(0)?;
        if kind == 14
            && let Some(prev) = active.take()
        {
            result.push(prev)
        }
        let Ok(raw) = row.get_ref(2)?.as_blob() else {
            continue;
        };
        let Ok(step) = Step::decode(raw) else {
            continue;
        };
        let start = step.start.and_then(Stamp::millis);
        if kind == 14 {
            if let Some(at) = start.filter(|t| *t >= since) {
                active = Some(turn(Provider::Antigravity, id, at));
            }
            continue;
        }
        let Some(m) = active.as_mut() else { continue };
        let idx = step.generation.map_or(0, |g| g.idx);
        let id = step.counts.as_ref().map_or(step.model, |t| t.model);
        if let Some(info) = names
            .get(&idx)
            .filter(|i| i.id == id)
            .or_else(|| names.values().find(|i| i.id == id))
        {
            model(m, &info.name);
        }
        if let Some(t) = step.counts {
            add_usage(
                m,
                Usage {
                    input: Some(t.input.saturating_add(t.cached).saturating_add(t.written)),
                    output: Some(t.output),
                    cached: Some(t.cached),
                    usd: None,
                },
            );
        }
        let status = match row.get::<_, i64>(1)? {
            3 => Status::Ok,
            6 => Status::Cancelled,
            7 => Status::Error,
            _ => Status::Running,
        };
        finish(
            m,
            step.end
                .and_then(Stamp::millis)
                .or(start)
                .unwrap_or(m.started),
            status,
        );
    }
    if running && let Some(m) = &mut active {
        m.status = Status::Running
    }
    result.extend(active);
    Ok(result)
}

#[test]
fn each_prompt_counts_once_with_cached_input_and_without_a_phantom_active_turn() {
    let temp = tempfile::tempdir().unwrap();
    let id = "11111111-2222-3333-4444-555555555555";
    let path = temp.path().join(format!("{id}.db"));
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE steps(idx INTEGER,step_type INTEGER,status INTEGER,metadata BLOB);
        CREATE TABLE gen_metadata(idx INTEGER,data BLOB);",
    )
    .unwrap();
    let start = now_ms() / 1000 - 60;
    let timestamp = |delta| {
        Some(Stamp {
            seconds: start + delta,
            nanos: 0,
        })
    };
    for (n, kind) in [(0, 14), (1, 15), (2, 15), (3, 14), (4, 14), (5, 15)] {
        let step = Step {
            start: timestamp(n),
            end: timestamp(n + 1),
            counts: (kind == 15).then_some(Counts {
                model: 10,
                input: 20,
                output: 4,
                cached: 100,
                written: 0,
            }),
            ..Default::default()
        };
        db.execute(
            "INSERT INTO steps VALUES(?,?,3,?)",
            (n, kind, step.encode_to_vec()),
        )
        .unwrap();
    }
    let generation = Generation {
        info: Some(ModelInfo {
            id: 10,
            name: "gemini-test".into(),
        }),
    };
    db.execute(
        "INSERT INTO gen_metadata VALUES(0,?)",
        [generation.encode_to_vec()],
    )
    .unwrap();
    let store = Store::memory().unwrap();
    let mut scan = Archives::default();
    for _ in 0..2 {
        scan.refresh(&store, vec![(Kind::Agy, path.clone())]);
        let r = store.scoped_report(7, now_ms(), true).unwrap();
        assert_eq!(
            (
                r.tasks,
                r.summary.tokens,
                r.summary.cached,
                r.summary.running
            ),
            (2, 372, 300, 0)
        );
        assert_eq!(r.models[0].name, "gemini-test");
        assert_eq!(r.summary.mean_ms, 2500);
    }
    db.execute_batch(
        "CREATE TABLE parent_references(idx INTEGER); INSERT INTO parent_references VALUES(1);",
    )
    .unwrap();
    assert!(turns(&path, 0).unwrap().is_empty());
}
