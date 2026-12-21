use nexo_terminal::analytics::*;
use nexo_terminal::router::*;

const NOW: i64 = 1_780_000_000_000;
const DAY: i64 = 86_400_000;

fn event(task: i64, ms: u64, status: Status) -> Measurement {
    Measurement {
        task,
        started: NOW - 10_000,
        agent: Agent::Code,
        provider: Provider::Codex,
        model: "actual-1".into(),
        key: "codex:family".into(),
        duration: ms,
        status,
        usage: Usage {
            input: Some(70),
            output: Some(30),
            cached: Some(40),
            usd: None,
        },
    }
}
#[test]
fn separates_tasks_calls_errors_unknown_cost_and_cancelled_steps() {
    let db = Store::memory().unwrap();
    db.record(&event(4, 100, Status::Ok)).unwrap();
    db.record(&event(4, 200, Status::Ok)).unwrap();
    let mut fail = event(5, 350, Status::Error);
    fail.usage = Usage::default();
    db.record(&fail).unwrap();
    let mut cancel = event(6, 999, Status::Cancelled);
    cancel.usage = Usage::default();
    db.record(&cancel).unwrap();
    let r = db.report(7, NOW).unwrap();
    assert_eq!(r.tasks, 3);
    assert_eq!(
        (
            r.summary.calls,
            r.summary.ok,
            r.summary.errors,
            r.summary.cancelled
        ),
        (4, 2, 1, 1)
    );
    assert_eq!(r.summary.tokens, 200);
    assert_eq!(r.summary.measured, 2);
    assert_eq!(r.summary.billed, 0);
    assert_eq!(r.summary.mean_ms, 150);
    assert_eq!(r.summary.p95_ms, 200);
    assert_eq!(r.models[0].name, "actual-1");
    assert_eq!(r.days.len(), 7);
    assert_eq!(r.days.last().unwrap().stats.calls, 4);
    assert_eq!(r.recent[0].status, Status::Cancelled);
    let h = db.history(NOW).unwrap();
    assert_eq!(h[0].key, "codex:family");
    assert_eq!((h[0].avg_ms, h[0].count, h[0].errors), (150, 3, 1));
}

#[test]
fn report_has_a_local_calendar_window_and_stable_order() {
    let db = Store::memory().unwrap();
    for i in [0, 1, 6, 7, 30, 31, 90] {
        let mut sample = event(i, 120, Status::Ok);
        sample.started = NOW - i * DAY;
        if i == 6 {
            sample.model = "model:local".into();
            sample.provider = Provider::Ollama;
            sample.agent = Agent::Plan;
            sample.usage.usd = Some(0.0025);
        }
        db.record(&sample).unwrap()
    }
    let report = db.report(7, NOW).unwrap();
    assert_eq!(report.models.len(), 2);
    assert_eq!(report.models[0].stats.calls, 2);
    assert_eq!(report.providers.len(), 2);
    assert_eq!(report.agents.len(), 2);
    assert_eq!(report.summary.usd, 0.0025);
    assert_eq!(report.summary.billed, 1);
    assert_eq!(report.days.first().unwrap().stats.calls, 1);
    assert_eq!(db.report(30, NOW).unwrap().tasks, 4);
    assert_eq!(db.report(90, NOW).unwrap().tasks, 6);
    assert!(db.report(0, NOW).is_err());
    assert!(db.report(99999, NOW).is_err());
}
#[test]
fn export_contains_no_formulas_and_distinguishes_unknown_usage() {
    let db = Store::memory().unwrap();
    let mut sample = event(7, 56, Status::Ok);
    sample.model = "=una-formula".into();
    sample.usage = Usage::default();
    db.record(&sample).unwrap();
    let csv = db.report(7, NOW).unwrap().csv();
    assert!(csv.contains("Modelo"));
    assert!(csv.contains("'=una-formula"));
    assert!(!csv.contains("0,000000"));
}

#[test]
fn csv_preserves_unknown_cache_and_timing_instead_of_reporting_zero() {
    let store = Store::memory().unwrap();
    let mut m = event(8, 500, Status::Ok);
    m.usage.cached = None;
    store.record(&m).unwrap();
    m.model = "failed-model".into();
    m.task = 9;
    m.status = Status::Error;
    m.usage = Usage::default();
    store.record(&m).unwrap();
    let csv = store.report(7, NOW).unwrap().csv();
    let data = csv.lines().nth(1).unwrap().split(';').collect::<Vec<_>>();
    assert_eq!(data[13], "");
    let err = csv.lines().nth(2).unwrap().split(';').collect::<Vec<_>>();
    assert_eq!(&err[8..10], &["", ""]);
    assert_eq!(data.len(), csv.lines().next().unwrap().split(';').count());
}

#[test]
fn user_ratings_are_per_step_editable_and_cleared_with_activity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rated.db");
    {
        let db = Store::open(&path).unwrap();
        db.record(&event(28, 220, Status::Ok)).unwrap();
        let mut second = event(28, 500, Status::Ok);
        second.agent = Agent::Review;
        db.record(&second).unwrap();
        db.record(&event(29, 15, Status::Cancelled)).unwrap();
        assert!(db.rate(29, Agent::Code, Some(true)).is_err());
        assert!(db.rate(900, Agent::Code, Some(true)).is_err());
        db.rate(28, Agent::Code, Some(false)).unwrap();
        db.rate(28, Agent::Code, Some(true)).unwrap();
        db.rate(28, Agent::Review, Some(false)).unwrap();
    }
    let db = Store::open(&path).unwrap();
    let r = db.report(7, NOW).unwrap();
    assert_eq!((r.summary.rated, r.summary.helpful), (2, 1));
    assert_eq!(r.models[0].stats.rated, 2);
    assert_eq!(r.summary.tokens, 300);
    let history = db.history(NOW).unwrap();
    let code = history.iter().find(|h| h.agent == Agent::Code).unwrap();
    assert_eq!((code.rated, code.helpful), (1, 1));
    db.rate(28, Agent::Review, None).unwrap();
    let r = db.report(7, NOW).unwrap();
    assert_eq!((r.summary.rated, r.summary.helpful), (1, 1));
    assert!(r.csv().contains("Valoraciones;Útiles"));
    db.clear().unwrap();
    assert!(db.rate(28, Agent::Code, Some(true)).is_err());
    let con = rusqlite::Connection::open(path).unwrap();
    assert_eq!(
        con.query_row("SELECT count(*) FROM feedback", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn survives_a_restart_and_erases_history() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("metrics.db");
    Store::open(&path)
        .unwrap()
        .record(&event(4, 200, Status::Ok))
        .unwrap();
    let db = Store::open(&path).unwrap();
    assert_eq!(db.report(7, NOW).unwrap().summary.calls, 1);
    db.clear().unwrap();
    assert_eq!(db.report(7, NOW).unwrap().summary.calls, 0);
    assert!(db.history(NOW).unwrap().is_empty());
    let con = rusqlite::Connection::open(path).unwrap();
    let schema: String = con
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name='runs'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        ![
            "prompt",
            "command",
            "answer",
            "context",
            "conversation",
            "cwd"
        ]
        .iter()
        .any(|key| schema.contains(key))
    );
}

#[test]
fn live_snapshots_replace_one_another_without_polluting_history_or_losing_reviews() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("live.db");
    let db = Store::open(&path).unwrap();
    let mut m = event(55, 0, Status::Running);
    m.key = String::new();
    m.usage = Usage::default();
    db.record(&m).unwrap();
    assert!(db.clear().is_err());
    let r = db.report(7, NOW).unwrap();
    assert_eq!(
        (
            r.tasks,
            r.summary.calls,
            r.summary.running,
            r.summary.ok,
            r.summary.measured
        ),
        (1, 1, 1, 0, 0)
    );
    assert_eq!(r.recent[0].duration, 10000);
    assert_eq!(Store::open(&path).unwrap().report(7, NOW).unwrap().tasks, 0);
    for n in [12, 12, 30] {
        m.usage = Usage {
            input: Some(50),
            output: Some(n),
            cached: Some(30),
            usd: None,
        };
        db.record(&m).unwrap();
    }
    let r = db.report(7, NOW).unwrap();
    assert_eq!(
        (
            r.summary.tokens,
            r.summary.cached,
            r.summary.mean_ms,
            r.summary.p95_ms
        ),
        (80, 30, 0, 0)
    );
    assert_eq!(r.summary.calls, 1);
    assert!(db.history(NOW).unwrap().is_empty());
    assert!(r.csv().contains("En curso"));
    m.duration = 14000;
    m.status = Status::Ok;
    db.record(&m).unwrap();
    assert!(db.history(NOW).unwrap().is_empty());
    db.record(&event(56, 200, Status::Ok)).unwrap();
    let mut review = event(56, 0, Status::Running);
    review.agent = Agent::Review;
    db.record(&review).unwrap();
    let r = db.report(7, NOW).unwrap();
    assert_eq!(
        (r.tasks, r.summary.calls, r.summary.running, r.summary.ok),
        (2, 3, 1, 2)
    );
    assert_eq!(r.summary.mean_ms, 7100);
    drop(db);
    let r = Store::open(&path).unwrap().report(7, NOW).unwrap();
    assert_eq!(
        (r.tasks, r.summary.calls, r.summary.running, r.summary.ok),
        (2, 2, 0, 2)
    );
}
