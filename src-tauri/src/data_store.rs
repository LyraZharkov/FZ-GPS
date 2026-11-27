use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use notify::{Config as NotifyConfig, Event, RecommendedWatcher, RecursiveMode, Watcher};

use crate::models::{AppConfig, CamioneroData, SaveTaxiInput, TaxiLocation, UpdateTaxiInput};
use crate::search::normalize_basic;

pub const DEFAULT_TAXI_JSON: &str = include_str!("../../data/taxi_locations.json");
pub const DEFAULT_CAMIONERO_JSON: &str = include_str!("../../data/camionero_rutas.json");
pub const DEFAULT_CONFIG_TOML: &str = include_str!("../../data/config.toml");
pub const DEFAULT_CUSTOM_CSS: &str = include_str!("../../data/custom_theme.css");
pub const DEFAULT_ROAD_GRAPH_BYTES: &[u8] = include_bytes!("../../data/road_graph.bin");

#[derive(Debug, Clone)]
pub struct DataSnapshot {
    pub data_dir: PathBuf,
    pub config: AppConfig,
    pub taxi_locations: Vec<TaxiLocation>,
    pub camionero: CamioneroData,
    pub custom_css: String,
    pub warnings: Vec<String>,
}

impl DataSnapshot {
    pub fn embedded_defaults(data_dir: PathBuf) -> Self {
        let config = toml::from_str::<AppConfig>(DEFAULT_CONFIG_TOML).unwrap_or_default();
        let taxi_locations =
            serde_json::from_str::<Vec<TaxiLocation>>(DEFAULT_TAXI_JSON).unwrap_or_default();
        let camionero = serde_json::from_str::<CamioneroData>(DEFAULT_CAMIONERO_JSON)
            .expect("embedded camionero_rutas.json debe ser valido");
        Self {
            data_dir,
            config,
            taxi_locations,
            camionero,
            custom_css: DEFAULT_CUSTOM_CSS.to_string(),
            warnings: Vec::new(),
        }
    }
}

fn looks_like_data_dir(dir: &Path) -> bool {
    dir.join("taxi_locations.json").is_file() || dir.join("road_graph.bin").is_file()
}

/// Resolves `./data` next to the executable first (portable distribution),
/// falling back cleanly to `./data`, `../data`, `../../data`, and exe ancestors.
pub fn resolve_data_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            candidates.push(exe_dir.join("data"));
            let mut ancestor = Some(exe_dir);
            for _ in 0..5 {
                if let Some(dir) = ancestor {
                    candidates.push(dir.join("data"));
                    ancestor = dir.parent();
                }
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("data"));
        if let Some(p1) = cwd.parent() {
            candidates.push(p1.join("data"));
            if let Some(p2) = p1.parent() {
                candidates.push(p2.join("data"));
            }
        }
    }

    for cand in &candidates {
        if looks_like_data_dir(cand) {
            return cand.clone();
        }
    }

    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("data"))
}

fn read_text_strip_bom(path: &Path) -> std::io::Result<String> {
    let raw = fs::read_to_string(path)?;
    Ok(raw.strip_prefix('\u{feff}').unwrap_or(&raw).to_string())
}

/// Loads all external files from `dir` without ever panicking.
/// If any external JSON/TOML file is corrupt, preserves the previous valid snapshot (or embedded
/// defaults) and appends a clear Spanish warning message.
pub fn load_from_dir(dir: &Path, previous: Option<&DataSnapshot>) -> DataSnapshot {
    let mut snap = match previous {
        Some(prev) => {
            let mut cloned = prev.clone();
            cloned.data_dir = dir.to_path_buf();
            cloned.warnings.clear();
            cloned
        }
        None => DataSnapshot::embedded_defaults(dir.to_path_buf()),
    };

    // 1. config.toml
    let cfg_path = dir.join("config.toml");
    if cfg_path.is_file() {
        match read_text_strip_bom(&cfg_path) {
            Ok(content) => match toml::from_str::<AppConfig>(&content) {
                Ok(parsed) => snap.config = parsed,
                Err(err) => snap.warnings.push(format!(
                    "config.toml invalido (se mantiene configuracion valida): {err}"
                )),
            },
            Err(err) => snap
                .warnings
                .push(format!("No se pudo leer config.toml: {err}")),
        }
    }

    // 2. taxi_locations.json
    let taxi_path = dir.join("taxi_locations.json");
    if taxi_path.is_file() {
        match read_text_strip_bom(&taxi_path) {
            Ok(content) => match serde_json::from_str::<Vec<TaxiLocation>>(&content) {
                Ok(parsed) if !parsed.is_empty() => snap.taxi_locations = parsed,
                Ok(_) => snap.warnings.push(
                    "taxi_locations.json esta vacio (se mantiene el catalogo valido anterior)."
                        .to_string(),
                ),
                Err(err) => snap.warnings.push(format!(
                    "taxi_locations.json invalido (se mantiene el catalogo valido): {err}"
                )),
            },
            Err(err) => snap
                .warnings
                .push(format!("No se pudo leer taxi_locations.json: {err}")),
        }
    }

    // 3. camionero_rutas.json
    let cam_path = dir.join("camionero_rutas.json");
    if cam_path.is_file() {
        match read_text_strip_bom(&cam_path) {
            Ok(content) => match serde_json::from_str::<CamioneroData>(&content) {
                Ok(parsed) => snap.camionero = parsed,
                Err(err) => snap.warnings.push(format!(
                    "camionero_rutas.json invalido (se mantienen rutas validas): {err}"
                )),
            },
            Err(err) => snap
                .warnings
                .push(format!("No se pudo leer camionero_rutas.json: {err}")),
        }
    }

    // 4. custom_theme.css
    let css_path = dir.join("custom_theme.css");
    if css_path.is_file() {
        match read_text_strip_bom(&css_path) {
            Ok(content) => snap.custom_css = content,
            Err(err) => snap
                .warnings
                .push(format!("No se pudo leer custom_theme.css: {err}")),
        }
    }

    snap
}

/// Loads `road_graph.bin` from `dir`, falling back to the embedded binary on missing/corrupt file.
pub fn load_road_graph_bytes(dir: &Path) -> (Vec<u8>, Option<String>) {
    let path = dir.join("road_graph.bin");
    if path.is_file() {
        match fs::read(&path) {
            Ok(bytes) if bytes.len() >= 16 && &bytes[0..4] == b"FZRG" => return (bytes, None),
            Ok(_) => {
                return (
                    DEFAULT_ROAD_GRAPH_BYTES.to_vec(),
                    Some("road_graph.bin externo invalido; se usa grafo embebido.".to_string()),
                );
            }
            Err(err) => {
                return (
                    DEFAULT_ROAD_GRAPH_BYTES.to_vec(),
                    Some(format!(
                        "No se pudo leer road_graph.bin externo ({err}); se usa grafo embebido."
                    )),
                );
            }
        }
    }
    (DEFAULT_ROAD_GRAPH_BYTES.to_vec(), None)
}

fn slugify(name: &str) -> String {
    let norm = normalize_basic(name);
    let slug: String = norm
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "lugar".to_string()
    } else {
        slug
    }
}

fn write_locations_atomic(dir: &Path, locations: &[TaxiLocation]) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("No se pudo crear carpeta de datos {}: {e}", dir.display()))?;

    let target = dir.join("taxi_locations.json");
    let tmp = dir.join(format!(".taxi_locations.json.tmp.{}", std::process::id()));
    let json = serde_json::to_string_pretty(locations)
        .map_err(|e| format!("Error al serializar taxi_locations.json: {e}"))?;

    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Error al escribir archivo temporal: {e}"))?;

    if let Err(first_err) = fs::rename(&tmp, &target) {
        thread::sleep(Duration::from_millis(40));
        if let Err(second_err) = fs::rename(&tmp, &target) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "No se pudo reemplazar taxi_locations.json ({first_err} / {second_err})"
            ));
        }
    }
    Ok(())
}

/// Adds a user location with unique slug id, `user_added = true`, `destacado = true`,
/// and atomically writes `taxi_locations.json` via temporary file + rename.
pub fn save_taxi_location(
    dir: &Path,
    locations: &mut Vec<TaxiLocation>,
    input: SaveTaxiInput,
) -> Result<TaxiLocation, String> {
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err("El nombre del lugar no puede estar vacio.".to_string());
    }
    if !input.x.is_finite() || !input.y.is_finite() {
        return Err("Coordenadas invalidas (X/Y deben ser numeros finitos).".to_string());
    }
    if input.x.abs() > 3500.0 || input.y.abs() > 3500.0 {
        return Err("Coordenadas fuera del rango de San Andreas (-3500 a 3500).".to_string());
    }

    let base_id = slugify(&nombre);
    let mut uid = base_id.clone();
    let mut suffix = 2u32;
    while locations.iter().any(|l| l.id == uid) {
        uid = format!("{base_id}-{suffix}");
        suffix += 1;
    }

    let categoria = if input.categoria.trim().is_empty() {
        "rol".to_string()
    } else {
        input.categoria.trim().to_lowercase()
    };
    let region = if input.region.trim().is_empty() {
        "San Andreas".to_string()
    } else {
        input.region.trim().to_string()
    };

    let mut aliases: Vec<String> = input
        .aliases
        .into_iter()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect();
    let lower_name = nombre.to_lowercase();
    if !aliases.iter().any(|a| a.eq_ignore_ascii_case(&lower_name)) {
        aliases.insert(0, lower_name);
    }

    let icono = input
        .icono
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());

    let loc = TaxiLocation {
        id: uid,
        nombre,
        categoria,
        region,
        x: (input.x * 10.0).round() / 10.0,
        y: (input.y * 10.0).round() / 10.0,
        aliases,
        nota: input.nota.trim().to_string(),
        destacado: true,
        user_added: true,
        icono,
    };

    let mut updated = locations.clone();
    updated.push(loc.clone());
    write_locations_atomic(dir, &updated)?;

    locations.push(loc.clone());
    Ok(loc)
}

/// Updates an existing Taxi location by `id` and atomically writes `taxi_locations.json`.
pub fn update_taxi_location(
    dir: &Path,
    locations: &mut [TaxiLocation],
    input: UpdateTaxiInput,
) -> Result<TaxiLocation, String> {
    let target_id = input.id.trim();
    if target_id.is_empty() {
        return Err("Falta el ID del punto a editar.".to_string());
    }
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err("El nombre del lugar no puede estar vacio.".to_string());
    }
    if !input.x.is_finite() || !input.y.is_finite() {
        return Err("Coordenadas invalidas (X/Y deben ser numeros finitos).".to_string());
    }
    if input.x.abs() > 3500.0 || input.y.abs() > 3500.0 {
        return Err("Coordenadas fuera del rango de San Andreas (-3500 a 3500).".to_string());
    }

    let pos = locations
        .iter()
        .position(|l| l.id == target_id)
        .ok_or_else(|| format!("No se encontro ningun punto con ID '{target_id}'."))?;

    let categoria = if input.categoria.trim().is_empty() {
        locations[pos].categoria.clone()
    } else {
        input.categoria.trim().to_lowercase()
    };
    let region = if input.region.trim().is_empty() {
        "San Andreas".to_string()
    } else {
        input.region.trim().to_string()
    };

    let aliases: Vec<String> = input
        .aliases
        .into_iter()
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect();

    let icono = match input.icono {
        Some(raw) => {
            let clean = raw.trim().to_lowercase();
            if clean.is_empty() {
                None
            } else {
                Some(clean)
            }
        }
        None => locations[pos].icono.clone(),
    };

    let updated_loc = TaxiLocation {
        id: locations[pos].id.clone(),
        nombre,
        categoria,
        region,
        x: (input.x * 10.0).round() / 10.0,
        y: (input.y * 10.0).round() / 10.0,
        aliases,
        nota: input.nota.trim().to_string(),
        destacado: input.destacado.unwrap_or(locations[pos].destacado),
        user_added: locations[pos].user_added,
        icono,
    };

    let mut next_vec = locations.to_vec();
    next_vec[pos] = updated_loc.clone();
    write_locations_atomic(dir, &next_vec)?;

    locations[pos] = updated_loc.clone();
    Ok(updated_loc)
}

/// Removes an existing Taxi location by `id` and atomically writes `taxi_locations.json`.
pub fn delete_taxi_location(
    dir: &Path,
    locations: &mut Vec<TaxiLocation>,
    id: &str,
) -> Result<TaxiLocation, String> {
    let target_id = id.trim();
    if target_id.is_empty() {
        return Err("Falta el ID del punto a eliminar.".to_string());
    }

    let pos = locations
        .iter()
        .position(|l| l.id == target_id)
        .ok_or_else(|| format!("No se encontro ningun punto con ID '{target_id}'."))?;

    let mut next_vec = locations.clone();
    let removed = next_vec.remove(pos);
    write_locations_atomic(dir, &next_vec)?;

    locations.remove(pos);
    Ok(removed)
}

pub struct HotReloadGuard {
    _watcher: RecommendedWatcher,
    stop_flag: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for HotReloadGuard {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn is_watched_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    matches!(
        name.to_ascii_lowercase().as_str(),
        "config.toml" | "taxi_locations.json" | "camionero_rutas.json" | "custom_theme.css"
    )
}

/// Watches `data_dir` for changes to external config/data files with a 150ms debounce.
pub fn start_hot_reload_watcher<F>(data_dir: PathBuf, on_change: F) -> Result<HotReloadGuard, String>
where
    F: Fn() + Send + 'static,
{
    if !data_dir.exists() {
        return Err(format!(
            "Carpeta de datos inexistente para hot-reload: {}",
            data_dir.display()
        ));
    }

    let (tx, rx) = mpsc::channel::<()>();
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_worker = Arc::clone(&stop_flag);

    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            if let Ok(event) = res {
                if event.paths.iter().any(|p| is_watched_file(p)) {
                    let _ = tx.send(());
                }
            }
        },
        NotifyConfig::default(),
    )
    .map_err(|e| format!("No se pudo inicializar watcher de hot-reload: {e}"))?;

    watcher
        .watch(&data_dir, RecursiveMode::NonRecursive)
        .map_err(|e| format!("No se pudo vigilar {}: {e}", data_dir.display()))?;

    let worker = thread::spawn(move || {
        let debounce = Duration::from_millis(150);
        let mut pending_since: Option<Instant> = None;

        while !stop_worker.load(Ordering::SeqCst) {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(()) => {
                    pending_since = Some(Instant::now());
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(t) = pending_since {
                        if t.elapsed() >= debounce {
                            pending_since = None;
                            on_change();
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    Ok(HotReloadGuard {
        _watcher: watcher,
        stop_flag,
        worker: Some(worker),
    })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    fn unique_temp_dir(tag: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "fz_gps_test_{}_{}_{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn loads_external_project_data_cleanly() {
        let data_dir = resolve_data_dir();
        let snap = load_from_dir(&data_dir, None);
        assert!(
            snap.warnings.is_empty(),
            "Warnings inesperados: {:?}",
            snap.warnings
        );
        assert!(snap.taxi_locations.len() >= 217);
        assert!(snap.camionero.rutas.len() >= 9);
        let transp = snap
            .camionero
            .transportista
            .as_ref()
            .expect("debe cargar datos de Transportista S1");
        assert_eq!(transp.bases.len(), 5);
        assert_eq!(transp.niveles.len(), 6);
        assert_eq!(transp.niveles[0].pago_base, 2150);
        assert_eq!(transp.niveles[5].pago_base, 2900);
        assert_eq!(transp.rutas.len(), 7);
        assert!(!snap.config.chatlog.enabled);
    }

    #[test]
    fn falls_back_without_panic_on_corrupt_json_and_toml() {
        let dir = unique_temp_dir("corrupt");
        fs::write(dir.join("config.toml"), "[[[corrupt toml =").unwrap();
        fs::write(dir.join("taxi_locations.json"), "{ not valid json").unwrap();
        fs::write(dir.join("camionero_rutas.json"), "[broken").unwrap();

        let prev = DataSnapshot::embedded_defaults(dir.clone());
        let snap = load_from_dir(&dir, Some(&prev));

        assert_eq!(snap.warnings.len(), 3);
        assert_eq!(snap.taxi_locations.len(), prev.taxi_locations.len());
        assert_eq!(snap.camionero.rutas.len(), prev.camionero.rutas.len());
        assert_eq!(snap.config.taxi.default_ficha, prev.config.taxi.default_ficha);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_new_taxi_location_atomically() {
        let dir = unique_temp_dir("save");
        let mut locs =
            serde_json::from_str::<Vec<TaxiLocation>>(DEFAULT_TAXI_JSON).unwrap();
        let initial_len = locs.len();

        let added = save_taxi_location(
            &dir,
            &mut locs,
            SaveTaxiInput {
                nombre: "Taller Norte S1".to_string(),
                categoria: "trabajo".to_string(),
                region: "Los Santos".to_string(),
                x: 1024.25,
                y: -1020.75,
                aliases: vec!["taller norte".to_string()],
                nota: "Punto de prueba".to_string(),
                icono: Some("taller".to_string()),
            },
        )
        .expect("debe guardar sin error");

        assert_eq!(added.id, "taller-norte-s1");
        assert!(added.user_added);
        assert!(added.destacado);
        assert_eq!(added.icono.as_deref(), Some("taller"));
        assert_eq!(locs.len(), initial_len + 1);

        let reloaded = load_from_dir(&dir, None);
        assert!(reloaded.warnings.is_empty());
        assert!(reloaded.taxi_locations.iter().any(|l| l.id == "taller-norte-s1"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hot_reload_watcher_detects_file_modification() {
        let dir = unique_temp_dir("watch");
        fs::write(dir.join("custom_theme.css"), "/* v1 */\n").unwrap();

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_cb = Arc::clone(&hits);
        let _guard = start_hot_reload_watcher(dir.clone(), move || {
            hits_cb.fetch_add(1, Ordering::SeqCst);
        })
        .expect("watcher debe iniciar");

        thread::sleep(Duration::from_millis(120));
        fs::write(dir.join("custom_theme.css"), ":root { --accent-taxi: #f0b429; }\n").unwrap();

        let start = Instant::now();
        while hits.load(Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(3) {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(
            hits.load(Ordering::SeqCst) >= 1,
            "El watcher de hot-reload no disparo callback tras modificar custom_theme.css"
        );

        drop(_guard);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn updates_and_deletes_taxi_location_atomically() {
        let dir = unique_temp_dir("edit_del");
        let mut locs =
            serde_json::from_str::<Vec<TaxiLocation>>(DEFAULT_TAXI_JSON).unwrap();
        let initial_len = locs.len();

        let saved = save_taxi_location(
            &dir,
            &mut locs,
            SaveTaxiInput {
                nombre: "Parada Temporal".to_string(),
                categoria: "rol".to_string(),
                region: "Los Santos".to_string(),
                x: 1500.0,
                y: -1500.0,
                aliases: vec!["temp".to_string()],
                nota: "Nota v1".to_string(),
                icono: Some("taller".to_string()),
            },
        )
        .expect("save debe funcionar");

        let edited = update_taxi_location(
            &dir,
            &mut locs,
            UpdateTaxiInput {
                id: saved.id.clone(),
                nombre: "Parada Editada".to_string(),
                categoria: "trabajo".to_string(),
                region: "Los Santos · Centro".to_string(),
                x: 1510.4,
                y: -1490.2,
                aliases: vec!["editada".to_string(), "taller".to_string()],
                nota: "Nota v2".to_string(),
                destacado: Some(true),
                icono: Some("mecanico".to_string()),
            },
        )
        .expect("update debe funcionar");

        assert_eq!(edited.id, saved.id);
        assert_eq!(edited.nombre, "Parada Editada");
        assert_eq!(edited.categoria, "trabajo");
        assert_eq!(edited.icono.as_deref(), Some("mecanico"));

        let reloaded = load_from_dir(&dir, None);
        let found = reloaded
            .taxi_locations
            .iter()
            .find(|l| l.id == saved.id)
            .expect("punto editado debe persistir");
        assert_eq!(found.nombre, "Parada Editada");
        assert_eq!(found.nota, "Nota v2");
        assert_eq!(found.icono.as_deref(), Some("mecanico"));

        let removed = delete_taxi_location(&dir, &mut locs, &saved.id).expect("delete debe funcionar");
        assert_eq!(removed.id, saved.id);
        assert_eq!(locs.len(), initial_len);

        let reloaded_after = load_from_dir(&dir, None);
        assert!(!reloaded_after.taxi_locations.iter().any(|l| l.id == saved.id));
        assert!(delete_taxi_location(&dir, &mut locs, "id-inexistente").is_err());

        let _ = fs::remove_dir_all(&dir);
    }
}
