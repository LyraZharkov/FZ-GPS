pub mod chatlog;
pub mod data_store;
pub mod models;
pub mod router;
pub mod search;

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use tauri::{Emitter, Manager};

use crate::chatlog::ChatlogMonitor;
use crate::data_store::{
    delete_taxi_location as store_delete_taxi, load_from_dir, load_road_graph_bytes,
    resolve_data_dir, save_taxi_location as store_save_taxi, start_hot_reload_watcher,
    update_taxi_location as store_update_taxi, DataSnapshot, HotReloadGuard,
    DEFAULT_ROAD_GRAPH_BYTES,
};
use crate::models::{
    BootstrapPayload, ChatEvent, ChatlogStatus, RouteResult, SaveTaxiInput, SearchHit,
    TaxiLocation, UpdateTaxiInput,
};
use crate::router::RoadGraph;
use crate::search::SearchIndex;

pub struct AppState {
    snapshot: RwLock<DataSnapshot>,
    search_index: RwLock<SearchIndex>,
    graph: Arc<RoadGraph>,
    chatlog: Arc<ChatlogMonitor>,
    always_on_top: AtomicBool,
    revision: AtomicU64,
    watcher: Mutex<Option<HotReloadGuard>>,
}

impl AppState {
    pub fn init() -> Arc<Self> {
        let data_dir = resolve_data_dir();
        let mut snap = load_from_dir(&data_dir, None);

        let (graph_bytes, graph_warn) = load_road_graph_bytes(&data_dir);
        if let Some(w) = graph_warn {
            snap.warnings.push(w);
        }
        let graph = match RoadGraph::from_bytes(&graph_bytes) {
            Ok(g) => g,
            Err(err) => {
                snap.warnings.push(format!(
                    "road_graph.bin invalido ({err}); se usa grafo embebido."
                ));
                RoadGraph::from_bytes(DEFAULT_ROAD_GRAPH_BYTES)
                    .expect("grafo embebido debe ser valido")
            }
        };

        let initial_top = snap.config.window.always_on_top;
        let chatlog = Arc::new(ChatlogMonitor::new(&snap.config.chatlog));
        let search_index = SearchIndex::build(&snap.taxi_locations);

        Arc::new(Self {
            snapshot: RwLock::new(snap),
            search_index: RwLock::new(search_index),
            graph: Arc::new(graph),
            chatlog,
            always_on_top: AtomicBool::new(initial_top),
            revision: AtomicU64::new(1),
            watcher: Mutex::new(None),
        })
    }

    pub fn data_dir(&self) -> PathBuf {
        self.snapshot.read().unwrap().data_dir.clone()
    }

    pub fn reload_from_disk(&self) -> DataSnapshot {
        let updated = {
            let guard = self.snapshot.read().unwrap();
            load_from_dir(&guard.data_dir, Some(&guard))
        };
        self.chatlog.update_config(&updated.config.chatlog);
        let new_index = SearchIndex::build(&updated.taxi_locations);
        {
            let mut guard = self.snapshot.write().unwrap();
            *guard = updated.clone();
        }
        {
            let mut idx_guard = self.search_index.write().unwrap();
            *idx_guard = new_index;
        }
        self.revision.fetch_add(1, Ordering::SeqCst);
        updated
    }

    pub fn start_watcher<F>(self: &Arc<Self>, on_reloaded: F)
    where
        F: Fn(&BootstrapPayload) + Send + Sync + 'static,
    {
        let data_dir = self.data_dir();
        let state_ref = Arc::clone(self);
        if let Ok(guard) = start_hot_reload_watcher(data_dir, move || {
            let _ = state_ref.reload_from_disk();
            let payload = state_ref.bootstrap();
            on_reloaded(&payload);
        }) {
            if let Ok(mut slot) = self.watcher.lock() {
                *slot = Some(guard);
            }
        }
    }

    pub fn set_chatlog_callback<F>(&self, cb: F)
    where
        F: Fn(ChatEvent) + Send + Sync + 'static,
    {
        self.chatlog.set_callback(cb);
    }

    pub fn bootstrap(&self) -> BootstrapPayload {
        let snap = self.snapshot.read().unwrap();
        let chatlog_status = self.chatlog.status();
        BootstrapPayload {
            revision: self.revision.load(Ordering::SeqCst),
            config: snap.config.clone(),
            taxi_locations: snap.taxi_locations.clone(),
            camionero: snap.camionero.clone(),
            custom_css: snap.custom_css.clone(),
            warnings: snap.warnings.clone(),
            data_dir: snap.data_dir.to_string_lossy().to_string(),
            chatlog_active: chatlog_status.enabled,
            chatlog_status,
            graph_stats: self.graph.stats(),
            always_on_top: self.always_on_top.load(Ordering::SeqCst),
        }
    }

    pub fn map_image_bytes(&self) -> Result<Vec<u8>, String> {
        let path = self.data_dir().join("san_andreas_base_1536.png");
        fs::read(&path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))
    }

    pub fn search_taxi(
        &self,
        query: &str,
        categoria: Option<&str>,
        limit: Option<usize>,
    ) -> Vec<SearchHit> {
        let idx = self.search_index.read().unwrap();
        idx.search(query, categoria, limit.unwrap_or(20))
    }

    pub fn compute_route(
        &self,
        ox: f32,
        oy: f32,
        dx: f32,
        dy: f32,
        ficha_price: Option<u32>,
    ) -> RouteResult {
        let (default_ficha, tick_seconds) = {
            let snap = self.snapshot.read().unwrap();
            (snap.config.taxi.default_ficha, snap.config.taxi.tick_seconds)
        };
        let ficha = ficha_price.unwrap_or(default_ficha);
        self.graph
            .compute_route(ox, oy, dx, dy, ficha, tick_seconds)
    }

    pub fn save_taxi_location(&self, input: SaveTaxiInput) -> Result<TaxiLocation, String> {
        let (saved, new_index) = {
            let mut snap = self.snapshot.write().unwrap();
            let dir = snap.data_dir.clone();
            let loc = store_save_taxi(&dir, &mut snap.taxi_locations, input)?;
            let idx = SearchIndex::build(&snap.taxi_locations);
            (loc, idx)
        };
        {
            let mut idx_guard = self.search_index.write().unwrap();
            *idx_guard = new_index;
        }
        self.revision.fetch_add(1, Ordering::SeqCst);
        Ok(saved)
    }

    pub fn update_taxi_location(&self, input: UpdateTaxiInput) -> Result<TaxiLocation, String> {
        let (updated, new_index) = {
            let mut snap = self.snapshot.write().unwrap();
            let dir = snap.data_dir.clone();
            let loc = store_update_taxi(&dir, &mut snap.taxi_locations, input)?;
            let idx = SearchIndex::build(&snap.taxi_locations);
            (loc, idx)
        };
        {
            let mut idx_guard = self.search_index.write().unwrap();
            *idx_guard = new_index;
        }
        self.revision.fetch_add(1, Ordering::SeqCst);
        Ok(updated)
    }

    pub fn delete_taxi_location(&self, id: &str) -> Result<TaxiLocation, String> {
        let (removed, new_index) = {
            let mut snap = self.snapshot.write().unwrap();
            let dir = snap.data_dir.clone();
            let loc = store_delete_taxi(&dir, &mut snap.taxi_locations, id)?;
            let idx = SearchIndex::build(&snap.taxi_locations);
            (loc, idx)
        };
        {
            let mut idx_guard = self.search_index.write().unwrap();
            *idx_guard = new_index;
        }
        self.revision.fetch_add(1, Ordering::SeqCst);
        Ok(removed)
    }

    pub fn set_always_on_top_flag(&self, enabled: bool) -> bool {
        self.always_on_top.store(enabled, Ordering::SeqCst);
        enabled
    }

    pub fn set_chatlog_watch(&self, enabled: bool) -> ChatlogStatus {
        self.chatlog.set_enabled(enabled)
    }

    pub fn poll_chatlog_events(&self, since_id: Option<u64>) -> Vec<ChatEvent> {
        self.chatlog.events_since(since_id)
    }

    pub fn get_custom_css(&self) -> String {
        self.snapshot.read().unwrap().custom_css.clone()
    }

    pub fn open_data_folder(&self) -> Result<String, String> {
        let dir = self.data_dir();
        if !dir.exists() {
            fs::create_dir_all(&dir)
                .map_err(|e| format!("No se pudo crear carpeta {}: {e}", dir.display()))?;
        }
        #[cfg(windows)]
        {
            Command::new("explorer.exe")
                .arg(&dir)
                .spawn()
                .map_err(|e| format!("No se pudo abrir el explorador: {e}"))?;
        }
        Ok(dir.to_string_lossy().to_string())
    }
}

#[tauri::command]
fn get_bootstrap(state: tauri::State<'_, Arc<AppState>>) -> BootstrapPayload {
    state.bootstrap()
}

#[tauri::command]
fn get_map_image(state: tauri::State<'_, Arc<AppState>>) -> Result<tauri::ipc::Response, String> {
    let bytes = state.map_image_bytes()?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command(rename_all = "snake_case")]
fn search_taxi(
    state: tauri::State<'_, Arc<AppState>>,
    query: String,
    categoria: Option<String>,
    limit: Option<usize>,
) -> Vec<SearchHit> {
    state.search_taxi(&query, categoria.as_deref(), limit)
}

#[tauri::command(rename_all = "snake_case")]
fn compute_route(
    state: tauri::State<'_, Arc<AppState>>,
    ox: f32,
    oy: f32,
    dx: f32,
    dy: f32,
    ficha_price: Option<u32>,
) -> RouteResult {
    state.compute_route(ox, oy, dx, dy, ficha_price)
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "snake_case")]
fn save_taxi_location(
    state: tauri::State<'_, Arc<AppState>>,
    nombre: String,
    categoria: String,
    region: String,
    x: f32,
    y: f32,
    aliases: Option<Vec<String>>,
    nota: Option<String>,
    icono: Option<String>,
) -> Result<TaxiLocation, String> {
    state.save_taxi_location(SaveTaxiInput {
        nombre,
        categoria,
        region,
        x,
        y,
        aliases: aliases.unwrap_or_default(),
        nota: nota.unwrap_or_default(),
        icono,
    })
}

#[allow(clippy::too_many_arguments)]
#[tauri::command(rename_all = "snake_case")]
fn update_taxi_location(
    state: tauri::State<'_, Arc<AppState>>,
    id: String,
    nombre: String,
    categoria: String,
    region: String,
    x: f32,
    y: f32,
    aliases: Option<Vec<String>>,
    nota: Option<String>,
    destacado: Option<bool>,
    icono: Option<String>,
) -> Result<TaxiLocation, String> {
    state.update_taxi_location(UpdateTaxiInput {
        id,
        nombre,
        categoria,
        region,
        x,
        y,
        aliases: aliases.unwrap_or_default(),
        nota: nota.unwrap_or_default(),
        destacado,
        icono,
    })
}

#[tauri::command(rename_all = "snake_case")]
fn delete_taxi_location(
    state: tauri::State<'_, Arc<AppState>>,
    id: String,
) -> Result<TaxiLocation, String> {
    state.delete_taxi_location(&id)
}

#[tauri::command(rename_all = "snake_case")]
fn toggle_always_on_top(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<AppState>>,
    enabled: bool,
) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("main") {
        win.set_always_on_top(enabled)
            .map_err(|e| format!("No se pudo cambiar modo siempre visible: {e}"))?;
    }
    Ok(state.set_always_on_top_flag(enabled))
}

#[tauri::command(rename_all = "snake_case")]
fn set_chatlog_watch(
    state: tauri::State<'_, Arc<AppState>>,
    enabled: bool,
) -> ChatlogStatus {
    state.set_chatlog_watch(enabled)
}

#[tauri::command(rename_all = "snake_case")]
fn poll_chatlog_events(
    state: tauri::State<'_, Arc<AppState>>,
    since_id: Option<u64>,
) -> Vec<ChatEvent> {
    state.poll_chatlog_events(since_id)
}

#[tauri::command]
fn get_custom_css(state: tauri::State<'_, Arc<AppState>>) -> String {
    state.get_custom_css()
}

#[tauri::command]
fn open_data_folder(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    state.open_data_folder()
}

pub fn run_tauri_app(context: tauri::Context<tauri::Wry>) {
    let state = AppState::init();
    let state_setup = Arc::clone(&state);

    tauri::Builder::default()
        .manage(state)
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(size) = event {
                let _ = window.emit("window-resized", (size.width, size.height));
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            if let Some(win) = app.get_webview_window("main") {
                let top = state_setup.bootstrap().always_on_top;
                let _ = win.set_always_on_top(top);
            }

            let handle_reload = handle.clone();
            state_setup.start_watcher(move |payload| {
                let _ = handle_reload.emit("data-reloaded", payload);
            });

            let handle_chat = handle;
            state_setup.set_chatlog_callback(move |ev| {
                let _ = handle_chat.emit("chatlog-event", ev);
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            get_map_image,
            search_taxi,
            compute_route,
            save_taxi_location,
            update_taxi_location,
            delete_taxi_location,
            toggle_always_on_top,
            set_chatlog_watch,
            poll_chatlog_events,
            get_custom_css,
            open_data_folder
        ])
        .run(context)
        .expect("error al iniciar FZ GPS");
}
