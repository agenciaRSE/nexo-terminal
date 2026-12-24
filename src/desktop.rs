use crate::{
    agents::{Agents, Comparison, Event},
    analytics::{Report, Status, Store, now_ms},
    journal::{Fault, Journal},
    library::{Entry, Library, Loaded, Task, Version},
    orders::{Order, Orders},
    outbox::{Delivery, Outbox},
    paths,
    preview::{self, Previews},
    projects::ProjectFile,
    providers::Catalog,
    router::{Model, Plan, Recommendation, Request, recommend},
    session::{Saved, Sessions},
    terminal::{self, Packet, Terminals},
};
use serde::Serialize;
use std::{
    collections::HashMap,
    io::Write,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{
    Manager, State,
    ipc::{Channel, InvokeResponseBody, Response},
};

struct Desktop {
    terminals: Arc<Terminals>,
    outboxes: Mutex<HashMap<u32, Arc<Outbox>>>,
    agents: Agents,
    store: Arc<Store>,
    persistent: bool,
    sessions: Arc<Sessions>,
    orders: Arc<Orders>,
    journal: Arc<Journal>,
    library: Arc<Library>,
    previews: Previews,
    started: AtomicBool,
    #[cfg(windows)]
    updates: std::path::PathBuf,
    /// Only in the first window. A second one would open exactly on top.
    #[cfg(windows)]
    place: Option<Arc<crate::window_place::Keeper>>,
    #[cfg(windows)]
    bridge: Arc<crate::bridge::Bridge>,
    #[cfg(windows)]
    worker: crate::live::Worker,
    #[cfg(windows)]
    history: Arc<std::sync::Mutex<crate::live::History>>,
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

impl Desktop {
    fn outbox(&self, id: u32) -> Result<Arc<Outbox>, String> {
        let outboxes = self.outboxes.lock().unwrap();
        outboxes.get(&id).cloned().ok_or("Sesión cerrada.".into())
    }
}

pub(crate) fn public(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[tauri::command]
fn bootstrap(state: State<'_, Desktop>) -> Boot {
    // The page starts with no tabs. After a reload, its former sessions have no
    // reader and would keep the ids that the new tabs are about to use.
    state.terminals.close_all();
    state.outboxes.lock().unwrap().clear();
    if state.started.swap(true, Ordering::Relaxed) {
        state.journal.write("recarga", "");
    }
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
fn log_fault(state: State<'_, Desktop>, kind: Fault, detail: String) {
    state.journal.fault(kind, &detail);
}
#[cfg(windows)]
#[tauri::command]
async fn pending_version() -> Option<String> {
    tauri::async_runtime::spawn_blocking(crate::update::pending)
        .await
        .ok()?
}
#[cfg(windows)]
#[tauri::command]
async fn check_update(state: State<'_, Desktop>) -> Result<Option<String>, String> {
    let (folder, journal) = (state.updates.clone(), state.journal.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let before = crate::update::pending();
        let result = crate::updater::check(&folder);
        match &result {
            Ok(Some(version)) if before.as_ref() != Some(version) => {
                journal.write("actualizacion", version)
            }
            Err(e) => journal.write("actualizacion-fallida", &format!("{e:#}")),
            _ => {}
        }
        result.map_err(public)
    })
    .await
    .map_err(public)?
}
#[cfg(windows)]
#[tauri::command]
fn open_new_version(state: State<'_, Desktop>) -> Result<(), String> {
    crate::update::relaunch().map_err(public)?;
    state.journal.write("reinicio", "");
    Ok(())
}

#[cfg(windows)]
#[tauri::command]
async fn bridge_agents(state: State<'_, Desktop>) -> Result<Vec<crate::bridge::Agent>, String> {
    let bridge = state.bridge.clone();
    tauri::async_runtime::spawn_blocking(move || bridge.agents())
        .await
        .map_err(public)
}
#[cfg(windows)]
#[tauri::command]
async fn set_bridge(
    state: State<'_, Desktop>,
    providers: Vec<crate::router::Provider>,
    on: bool,
) -> Result<Vec<crate::bridge::Agent>, String> {
    let bridge = state.bridge.clone();
    tauri::async_runtime::spawn_blocking(move || bridge.set(&providers, on))
        .await
        .map_err(public)
}

#[tauri::command]
async fn saved_sessions(state: State<'_, Desktop>) -> Result<Option<Saved>, String> {
    // Checking a folder on a disconnected network drive may take a while.
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || sessions.load())
        .await
        .map_err(public)
}
// Synchronous, so two consecutive lists can never be written out of order.
#[tauri::command]
fn save_sessions(state: State<'_, Desktop>, saved: Saved) -> Result<(), String> {
    state.sessions.save(&saved).map_err(public)
}

#[tauri::command]
fn take_orders(window: tauri::WebviewWindow, state: State<'_, Desktop>, room: usize) -> Vec<Order> {
    let (orders, new) = state.orders.take(room);
    if new {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    orders
}
#[tauri::command]
fn order_opened(state: State<'_, Desktop>, id: String) {
    state.orders.opened(&id);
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
    let outbox = Arc::new(Outbox::default());
    {
        // The page never reuses an id, so a second request is the same one again.
        let mut outboxes = state.outboxes.lock().unwrap();
        if outboxes.contains_key(&id) {
            // Dropping this copy would tell the page that the channel in use
            // has ended. It happens once per page at most.
            std::mem::forget(stream);
            return Ok(());
        }
        outboxes.insert(id, outbox.clone());
    }
    let pool = state.terminals.clone();
    let opened = tauri::async_runtime::spawn_blocking(move || {
        pool.open(id, &shell, cwd, cols, rows, move |packet| {
            let response = match packet {
                Packet::Bytes(bytes) => match outbox.deliver(bytes) {
                    Delivery::Direct(bytes) => InvokeResponseBody::Raw(bytes),
                    Delivery::Held { at, size } => {
                        InvokeResponseBody::Json(format!("{{\"at\":{at},\"size\":{size}}}"))
                    }
                },
                Packet::Exit(code) => InvokeResponseBody::Json(format!("{{\"exit\":{code}}}")),
            };
            stream.send(response).is_ok()
        })
        .map_err(public)
    })
    .await
    .map_err(public)
    .flatten();
    if opened.is_err() {
        state.outboxes.lock().unwrap().remove(&id);
    }
    opened
}
#[tauri::command]
fn terminal_read(state: State<'_, Desktop>, id: u32, at: u64) -> Result<Response, String> {
    let bytes = state.outbox(id)?.read(at);
    bytes
        .map(Response::new)
        .ok_or("El bloque ya no está disponible.".into())
}
#[tauri::command]
fn terminal_write(
    state: State<'_, Desktop>,
    id: u32,
    turn: u64,
    text: String,
) -> Result<(), String> {
    state
        .outbox(id)?
        .once(turn, || state.terminals.write(id, &text).map_err(public))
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
fn terminal_ack(state: State<'_, Desktop>, id: u32, total: u64) {
    if let Ok(outbox) = state.outbox(id) {
        state.terminals.ack(id, outbox.painted(total))
    }
}
#[tauri::command]
fn terminal_close(state: State<'_, Desktop>, id: u32) {
    state.terminals.close(id);
    state.outboxes.lock().unwrap().remove(&id);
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
    let mut last = None;
    let result = state
        .agents
        .run(id, request, &expected, |event| {
            if let Event::Start { step, .. } = &event {
                last = Some((step.agent, step.model.provider));
            }
            if events.send(event).is_err() {
                state.agents.cancel(id)
            }
        })
        .await
        .map_err(public)?;
    // A second opinion still belongs to the same consultation.
    if let Some((role, provider)) = last {
        crate::notify::integrated(None, id, role, provider, result);
    }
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
    retry_slot: Option<u32>,
    events: Channel<SessionEvent>,
) -> Result<(), String> {
    let models = state.agents.models();
    let labels = comparison
        .sessions
        .iter()
        .enumerate()
        .filter_map(|(index, s)| {
            let slot = if comparison.retry {
                retry_slot.unwrap_or(0).min(7)
            } else {
                index as u32
            };
            let model = models.iter().find(|m| m.key == s.model)?;
            Some((s.id, slot, s.agent, model.provider))
        })
        .collect::<Vec<_>>();
    state
        .agents
        .compare(comparison, |id, event| {
            if let Event::Finish { status, .. } = &event
                && let Some(&(_, slot, role, provider)) = labels.iter().find(|s| s.0 == id)
            {
                crate::notify::integrated(Some(slot), id, role, provider, *status);
            }
            if events.send(SessionEvent { id, event }).is_err() {
                state.agents.cancel(id);
            }
        })
        .await
        .map_err(public)
}

// Every write names its comparison and session, so a repeated request leaves
// the same files behind.
async fn with_library<T: Send + 'static>(
    state: State<'_, Desktop>,
    work: impl FnOnce(&Library) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    let library = state.library.clone();
    tauri::async_runtime::spawn_blocking(move || work(&library).map_err(public))
        .await
        .map_err(public)?
}
#[tauri::command]
async fn save_comparison(
    state: State<'_, Desktop>,
    id: String,
    task: Task,
) -> Result<String, String> {
    with_library(state, move |library| library.begin(&id, &task)).await
}
#[tauri::command]
async fn save_version(
    state: State<'_, Desktop>,
    id: String,
    slot: usize,
    version: Version,
) -> Result<(), String> {
    with_library(state, move |library| library.put(&id, slot, &version)).await
}
#[tauri::command]
async fn list_comparisons(state: State<'_, Desktop>) -> Result<Vec<Entry>, String> {
    with_library(state, Library::list).await
}
#[tauri::command]
async fn load_comparison(state: State<'_, Desktop>, id: String) -> Result<Loaded, String> {
    with_library(state, move |library| library.load(&id)).await
}
#[tauri::command]
async fn delete_comparison(state: State<'_, Desktop>, id: String) -> Result<(), String> {
    with_library(state, move |library| library.delete(&id)).await
}
#[tauri::command]
async fn saved_folder(
    state: State<'_, Desktop>,
    id: String,
    slot: usize,
) -> Result<String, String> {
    with_library(state, move |library| {
        let path = library.locate(&id, Some(slot), None)?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}
#[cfg(windows)]
#[tauri::command]
async fn open_saved(
    window: tauri::Window,
    state: State<'_, Desktop>,
    id: String,
    slot: Option<usize>,
    page: Option<String>,
) -> Result<(), String> {
    let path = with_library(state, move |library| {
        library.locate(&id, slot, page.as_deref())
    })
    .await?;
    crate::terminal_links::open_path(&window, &path).map_err(public)
}
#[tauri::command]
fn set_preview(
    state: State<'_, Desktop>,
    slot: usize,
    files: Vec<ProjectFile>,
) -> Result<(), String> {
    state.previews.set(slot, files).map_err(public)
}

#[tauri::command]
fn cancel(state: State<'_, Desktop>, id: u32) {
    state.agents.cancel(id)
}

#[tauri::command]
async fn report(
    state: State<'_, Desktop>,
    days: u32,
    device: Option<bool>,
) -> Result<Report, String> {
    let store = state.store.clone();
    let include = device.unwrap_or(true);
    #[cfg(windows)]
    let history = state.history.clone();
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(windows)]
        if include {
            history
                .lock()
                .map_err(|_| "No se pudo leer el historial local.")?
                .sync(&store);
        }
        store.scoped_report(days, now_ms(), include).map_err(public)
    })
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
    device: Option<bool>,
) -> Result<String, String> {
    let folder = app.path().download_dir().map_err(public)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let now = now_ms();
        let data = store
            .scoped_report(days, now, device.unwrap_or(true))
            .map_err(public)?;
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
    #[cfg(windows)]
    {
        if crate::folder_picker::serve() || crate::updater::self_test() {
            return;
        }
        crate::update::wait_for_previous();
        crate::updater::clean();
    }
    tauri::Builder::default()
        .register_uri_scheme_protocol(preview::SCHEME, |context, request| {
            match context.app_handle().try_state::<Desktop>() {
                Some(state) => state.previews.answer(request.uri()),
                None => preview::missing(),
            }
        })
        .setup(|app| {
            let folder = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            let folder = std::env::var_os("NEXO_QA_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or(folder);
            let journal = Arc::new(Journal::new(folder.join("nexo.log")));
            let result = std::fs::create_dir_all(&folder)
                .map_err(anyhow::Error::from)
                .and_then(|_| Store::open(&folder.join("usage.sqlite3")));
            journal.write("inicio", std::env::consts::ARCH);
            // The message may quote user text. The place is enough to find it.
            let previous = std::panic::take_hook();
            let record = journal.clone();
            std::panic::set_hook(Box::new(move |info| {
                if let Some(place) = info.location() {
                    record.write("fallo-motor", &format!("{}:{}", place.file(), place.line()));
                }
                previous(info);
            }));
            let persistent = result.is_ok();
            let store = Arc::new(result.or_else(|_| Store::memory())?);
            #[cfg(windows)]
            {
                app.manage(crate::alerts::Alerts::default());
                app.manage(crate::folder_picker::Picker::default());
                app.manage(crate::new_project::Created::default());
            }
            let agents = Agents::new(store.clone(), Catalog::installed());
            let terminals: Arc<Terminals> = Arc::default();
            #[cfg(windows)]
            let worker = {
                use tauri::Emitter;
                let handle = app.handle().clone();
                crate::live::Worker::start(terminals.clone(), store.clone(), move |event| {
                    let _ = handle.emit("terminal-usage", event);
                })
            };
            #[cfg(windows)]
            let bridge = {
                let bridge = Arc::new(crate::bridge::Bridge::system());
                let (worker, journal) = (bridge.clone(), journal.clone());
                std::thread::spawn(move || {
                    if let Err(e) = worker.refresh() {
                        journal.write("puente-sin-actualizar", &format!("{e:#}"));
                    }
                });
                bridge
            };
            let library = app.path().document_dir().unwrap_or(folder.clone());
            #[cfg(debug_assertions)]
            let library = std::env::var_os("NEXO_QA_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or(library);
            let library = Arc::new(Library::new(library.join("Nexo").join("Comparaciones")));
            let orders = Arc::new(Orders::open(&folder));
            {
                use tauri::Emitter;
                let (handle, orders) = (app.handle().clone(), orders.clone());
                std::thread::spawn(move || {
                    loop {
                        std::thread::sleep(std::time::Duration::from_millis(700));
                        if orders.waiting() {
                            let _ = handle.emit("orders", ());
                        }
                    }
                });
            }
            let sessions = Arc::new(Sessions::open(&folder));
            let window = app.get_webview_window("main");
            #[cfg(windows)]
            let place = window.clone().filter(|_| sessions.owned()).map(|window| {
                let place = Arc::new(crate::window_place::Keeper::open(&folder));
                place.restore(&window);
                crate::window_place::watch(place.clone(), window);
                place
            });
            app.manage(Desktop {
                #[cfg(windows)]
                place,
                orders,
                terminals,
                outboxes: Mutex::default(),
                journal,
                library,
                previews: Previews::default(),
                started: AtomicBool::new(false),
                #[cfg(windows)]
                updates: folder.join("updates"),
                sessions,
                #[cfg(windows)]
                bridge,
                #[cfg(windows)]
                worker,
                #[cfg(windows)]
                history: Arc::default(),
                agents,
                store,
                persistent,
            });
            if let Some(window) = window {
                window.show()?;
                let _ = window.set_focus();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(windows)]
            if let tauri::WindowEvent::CloseRequested { .. } = event
                && let Some(state) = window.try_state::<Desktop>()
                && let (Some(place), Ok(handle)) = (&state.place, window.hwnd())
            {
                place.update(handle, true);
            }
            if let tauri::WindowEvent::Destroyed = event
                && let Some(state) = window.try_state::<Desktop>()
            {
                state.agents.stop_all();
                state.terminals.close_all();
                state.journal.write("cierre", "");
                #[cfg(windows)]
                {
                    state.worker.stop();
                    crate::alerts::clear(&window.state::<crate::alerts::Alerts>());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            refresh_models,
            #[cfg(windows)]
            crate::folder_picker::pick_folder,
            #[cfg(windows)]
            crate::folder_picker::cancel_folder,
            #[cfg(windows)]
            crate::folder_picker::folder_exists,
            #[cfg(windows)]
            crate::new_project::create_project,
            #[cfg(windows)]
            crate::terminal_links::open_terminal_link,
            #[cfg(windows)]
            crate::alerts::agent_alert,
            #[cfg(windows)]
            crate::alerts::dismiss_alert,
            log_fault,
            #[cfg(windows)]
            pending_version,
            #[cfg(windows)]
            open_new_version,
            #[cfg(windows)]
            check_update,
            #[cfg(windows)]
            crate::launch::agent_clis,
            #[cfg(windows)]
            bridge_agents,
            #[cfg(windows)]
            set_bridge,
            saved_sessions,
            save_sessions,
            take_orders,
            order_opened,
            open_terminal,
            terminal_read,
            terminal_write,
            terminal_resize,
            terminal_ack,
            terminal_close,
            offline_recommendation,
            preview,
            ask,
            compare,
            save_comparison,
            save_version,
            list_comparisons,
            load_comparison,
            delete_comparison,
            saved_folder,
            #[cfg(windows)]
            open_saved,
            set_preview,
            cancel,
            report,
            rate_response,
            clear_metrics,
            export_csv
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar Nexo Terminal");
}
