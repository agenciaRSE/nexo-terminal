use crate::{
    agents::{Agents, Comparison, Event},
    analytics::{Report, Status, Store, now_ms},
    paths,
    projects::{self, Export},
    providers::Catalog,
    router::{Model, Plan, Recommendation, Request, recommend},
    terminal::{self, Packet, Terminals},
};
use serde::Serialize;
use std::{io::Write, sync::Arc};
use tauri::{
    Manager, State,
    ipc::{Channel, InvokeResponseBody},
};

struct Desktop {
    terminals: Arc<Terminals>,
    agents: Agents,
    store: Arc<Store>,
    persistent: bool,
}
#[derive(Serialize)]
struct Boot {
    shells: Vec<terminal::Shell>,
    home: String,
    models: Vec<Model>,
    persistent: bool,
    version: &'static str,
    arch: &'static str,
}

fn public(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
fn bootstrap(state: State<'_, Desktop>) -> Boot {
    Boot {
        shells: terminal::shells(),
        home: paths::home().to_string_lossy().into(),
        models: state.agents.models(),
        persistent: state.persistent,
        version: env!("CARGO_PKG_VERSION"),
        arch: std::env::consts::ARCH,
    }
}
#[tauri::command]
async fn refresh_models(state: State<'_, Desktop>) -> Result<Vec<Model>, String> {
    Ok(state.agents.refresh().await)
}

#[tauri::command]
async fn open_terminal(
    state: State<'_, Desktop>,
    id: u32,
    shell: String,
    cwd: Option<String>,
    cols: u16,
    rows: u16,
    stream: Channel,
) -> Result<(), String> {
    let pool = state.terminals.clone();
    tauri::async_runtime::spawn_blocking(move || {
        pool.open(id, &shell, cwd, cols, rows, move |packet| {
            let response = match packet {
                Packet::Bytes(bytes) => InvokeResponseBody::Raw(bytes),
                Packet::Exit(code) => InvokeResponseBody::Json(format!("{{\"exit\":{code}}}")),
            };
            stream.send(response).is_ok()
        })
        .map_err(public)
    })
    .await
    .map_err(public)?
}
#[tauri::command]
fn terminal_write(state: State<'_, Desktop>, id: u32, text: String) -> Result<(), String> {
    state.terminals.write(id, &text).map_err(public)
}
#[tauri::command]
async fn terminal_resize(
    state: State<'_, Desktop>,
    id: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let pool = state.terminals.clone();
    tauri::async_runtime::spawn_blocking(move || pool.resize(id, cols, rows).map_err(public))
        .await
        .map_err(public)?
}
#[tauri::command]
fn terminal_ack(state: State<'_, Desktop>, id: u32, bytes: usize) {
    state.terminals.ack(id, bytes)
}
#[tauri::command]
fn terminal_close(state: State<'_, Desktop>, id: u32) {
    state.terminals.close(id)
}

#[tauri::command]
fn offline_recommendation(request: Request) -> Result<Recommendation, String> {
    recommend(&request).map_err(public)
}
#[tauri::command]
async fn preview(state: State<'_, Desktop>, request: Request) -> Result<Plan, String> {
    state.agents.preview(&request).map_err(public)
}
#[tauri::command]
async fn ask(
    state: State<'_, Desktop>,
    id: u32,
    request: Request,
    expected: Vec<String>,
    events: Channel<Event>,
) -> Result<Status, String> {
    let result = state
        .agents
        .run(id, request, &expected, |event| {
            if events.send(event).is_err() {
                state.agents.cancel(id)
            }
        })
        .await
        .map_err(public)?;
    events.send(Event::End).map_err(public)?;
    Ok(result)
}
#[derive(Serialize)]
struct SessionEvent {
    id: u32,
    event: Event,
}

#[tauri::command]
async fn compare(
    state: State<'_, Desktop>,
    comparison: Comparison,
    events: Channel<SessionEvent>,
) -> Result<(), String> {
    state
        .agents
        .compare(comparison, |id, event| {
            if events.send(SessionEvent { id, event }).is_err() {
                state.agents.cancel(id);
            }
        })
        .await
        .map_err(public)
}

#[tauri::command]
async fn save_results(app: tauri::AppHandle, results: Export) -> Result<String, String> {
    let parent = app.path().download_dir().map_err(public)?;
    #[cfg(debug_assertions)]
    let parent = std::env::var_os("NEXO_QA_HOME")
        .map(|dir| std::path::PathBuf::from(dir).join("projects"))
        .unwrap_or(parent);
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&parent).map_err(public)?;
        projects::export(&parent, &results)
            .map(|dir| dir.to_string_lossy().into_owned())
            .map_err(public)
    })
    .await
    .map_err(public)?
}

#[tauri::command]
fn cancel(state: State<'_, Desktop>, id: u32) {
    state.agents.cancel(id)
}

#[tauri::command]
async fn report(state: State<'_, Desktop>, days: u32) -> Result<Report, String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.report(days, now_ms()).map_err(public))
        .await
        .map_err(public)?
}
#[tauri::command]
async fn rate_response(
    state: State<'_, Desktop>,
    task: i64,
    agent: crate::router::Agent,
    value: Option<bool>,
) -> Result<(), String> {
    state.agents.rate(task, agent, value).map_err(public)
}
#[tauri::command]
async fn clear_metrics(state: State<'_, Desktop>) -> Result<(), String> {
    state.agents.clear().map_err(public)
}
#[tauri::command]
async fn export_csv(
    app: tauri::AppHandle,
    state: State<'_, Desktop>,
    days: u32,
) -> Result<String, String> {
    let folder = app.path().download_dir().map_err(public)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let now = now_ms();
        let data = store.report(days, now).map_err(public)?;
        if data.models.is_empty() {
            return Err("No hay datos para exportar.".into());
        }
        let target = folder.join(format!("Nexo-modelos-{days}d-{now}.csv"));
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&target)
            .map_err(public)?;
        file.write_all(data.csv().as_bytes()).map_err(public)?;
        file.sync_all().map_err(public)?;
        Ok(target.to_string_lossy().into_owned())
    })
    .await
    .map_err(public)?
}
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let folder = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            let folder = std::env::var_os("NEXO_QA_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or(folder);
            let result = std::fs::create_dir_all(&folder)
                .map_err(anyhow::Error::from)
                .and_then(|_| Store::open(&folder.join("usage.sqlite3")));
            let persistent = result.is_ok();
            let store = Arc::new(result.or_else(|_| Store::memory())?);
            let agents = Agents::new(store.clone(), Catalog::installed());
            app.manage(Desktop {
                terminals: Arc::default(),
                agents,
                store,
                persistent,
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event
                && let Some(state) = window.try_state::<Desktop>()
            {
                state.agents.stop_all();
                state.terminals.close_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            refresh_models,
            open_terminal,
            terminal_write,
            terminal_resize,
            terminal_ack,
            terminal_close,
            offline_recommendation,
            preview,
            ask,
            compare,
            save_results,
            cancel,
            report,
            rate_response,
            clear_metrics,
            export_csv
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Nexo Terminal");
}
