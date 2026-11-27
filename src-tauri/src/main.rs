#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use fz_gps_lib::models::{SaveTaxiInput, UpdateTaxiInput};
use fz_gps_lib::{run_tauri_app, AppState};

fn parse_preview_port() -> Option<u16> {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1usize;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--preview-http" {
            let port = args
                .get(i + 1)
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(8080);
            return Some(port);
        }
        if let Some(rest) = arg.strip_prefix("--preview-http=") {
            let port = rest.parse::<u16>().unwrap_or(8080);
            return Some(port);
        }
        i += 1;
    }
    None
}

fn resolve_frontend_dir() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("frontend"));
            let mut ancestor = Some(dir);
            for _ in 0..5 {
                if let Some(a) = ancestor {
                    candidates.push(a.join("frontend"));
                    ancestor = a.parent();
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("frontend"));
        if let Some(p1) = cwd.parent() {
            candidates.push(p1.join("frontend"));
            if let Some(p2) = p1.parent() {
                candidates.push(p2.join("frontend"));
            }
        }
    }
    for cand in &candidates {
        if cand.join("index.html").is_file() {
            return cand.clone();
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("frontend"))
}

fn content_type_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn send_http(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn send_json<T: serde::Serialize>(stream: &mut TcpStream, status: &str, value: &T) {
    match serde_json::to_vec(value) {
        Ok(bytes) => send_http(stream, status, "application/json; charset=utf-8", &bytes),
        Err(err) => send_http(
            stream,
            "500 Internal Server Error",
            "application/json; charset=utf-8",
            format!("{{\"error\":\"{err}\"}}").as_bytes(),
        ),
    }
}

#[derive(Deserialize, Default)]
struct SearchTaxiReq {
    #[serde(default)]
    query: String,
    #[serde(default)]
    categoria: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct ComputeRouteReq {
    ox: f32,
    oy: f32,
    dx: f32,
    dy: f32,
    #[serde(default, alias = "fichaPrice")]
    ficha_price: Option<u32>,
}

#[derive(Deserialize)]
struct SaveTaxiReq {
    nombre: String,
    categoria: String,
    region: String,
    x: f32,
    y: f32,
    #[serde(default)]
    aliases: Option<Vec<String>>,
    #[serde(default)]
    nota: Option<String>,
    #[serde(default)]
    icono: Option<String>,
}

#[derive(Deserialize)]
struct UpdateTaxiReq {
    id: String,
    nombre: String,
    categoria: String,
    region: String,
    x: f32,
    y: f32,
    #[serde(default)]
    aliases: Option<Vec<String>>,
    #[serde(default)]
    nota: Option<String>,
    #[serde(default)]
    destacado: Option<bool>,
    #[serde(default)]
    icono: Option<String>,
}

#[derive(Deserialize)]
struct DeleteTaxiReq {
    id: String,
}

#[derive(Deserialize)]
struct ToggleReq {
    enabled: bool,
}

#[derive(Deserialize, Default)]
struct PollChatReq {
    #[serde(default, alias = "sinceId")]
    since_id: Option<u64>,
}

fn read_http_request(stream: &mut TcpStream) -> Option<(String, String, Vec<u8>)> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end;

    loop {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 65_536 {
            return None;
        }
    }

    let head_str = std::str::from_utf8(&buf[..header_end]).ok()?;
    let mut lines = head_str.lines();
    let req_line = lines.next()?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next()?.to_string();
    let raw_target = parts.next()?;
    let path = raw_target.split('?').next().unwrap_or("/").to_string();

    let mut content_len = 0usize;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse::<usize>().unwrap_or(0);
            }
        }
    }

    if content_len > 2 * 1024 * 1024 {
        return None;
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_len {
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_len);
    Some((method, path, body))
}

fn safe_join(root: &Path, rel_url: &str) -> Option<PathBuf> {
    let trimmed = rel_url.trim_start_matches('/');
    let rel_path = Path::new(trimmed);
    let mut out = root.to_path_buf();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

fn handle_api(stream: &mut TcpStream, cmd: &str, body: &[u8], state: &Arc<AppState>) {
    match cmd {
        "get_bootstrap" => {
            let payload = state.bootstrap();
            send_json(stream, "200 OK", &payload);
        }
        "get_map_image" => match state.map_image_bytes() {
            Ok(bytes) => send_http(stream, "200 OK", "image/png", &bytes),
            Err(err) => send_json(
                stream,
                "404 Not Found",
                &serde_json::json!({ "error": err }),
            ),
        },
        "search_taxi" => {
            let req: SearchTaxiReq = if body.is_empty() {
                SearchTaxiReq::default()
            } else {
                match serde_json::from_slice(body) {
                    Ok(r) => r,
                    Err(err) => {
                        send_json(
                            stream,
                            "400 Bad Request",
                            &serde_json::json!({ "error": err.to_string() }),
                        );
                        return;
                    }
                }
            };
            let hits = state.search_taxi(&req.query, req.categoria.as_deref(), req.limit);
            send_json(stream, "200 OK", &hits);
        }
        "compute_route" => match serde_json::from_slice::<ComputeRouteReq>(body) {
            Ok(req) => {
                let res = state.compute_route(req.ox, req.oy, req.dx, req.dy, req.ficha_price);
                send_json(stream, "200 OK", &res);
            }
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "save_taxi_location" => match serde_json::from_slice::<SaveTaxiReq>(body) {
            Ok(req) => match state.save_taxi_location(SaveTaxiInput {
                nombre: req.nombre,
                categoria: req.categoria,
                region: req.region,
                x: req.x,
                y: req.y,
                aliases: req.aliases.unwrap_or_default(),
                nota: req.nota.unwrap_or_default(),
                icono: req.icono,
            }) {
                Ok(loc) => send_json(stream, "200 OK", &loc),
                Err(err) => send_json(
                    stream,
                    "400 Bad Request",
                    &serde_json::json!({ "error": err }),
                ),
            },
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "update_taxi_location" => match serde_json::from_slice::<UpdateTaxiReq>(body) {
            Ok(req) => match state.update_taxi_location(UpdateTaxiInput {
                id: req.id,
                nombre: req.nombre,
                categoria: req.categoria,
                region: req.region,
                x: req.x,
                y: req.y,
                aliases: req.aliases.unwrap_or_default(),
                nota: req.nota.unwrap_or_default(),
                destacado: req.destacado,
                icono: req.icono,
            }) {
                Ok(loc) => send_json(stream, "200 OK", &loc),
                Err(err) => send_json(
                    stream,
                    "400 Bad Request",
                    &serde_json::json!({ "error": err }),
                ),
            },
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "delete_taxi_location" => match serde_json::from_slice::<DeleteTaxiReq>(body) {
            Ok(req) => match state.delete_taxi_location(&req.id) {
                Ok(loc) => send_json(stream, "200 OK", &loc),
                Err(err) => send_json(
                    stream,
                    "400 Bad Request",
                    &serde_json::json!({ "error": err }),
                ),
            },
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "toggle_always_on_top" => match serde_json::from_slice::<ToggleReq>(body) {
            Ok(req) => {
                let val = state.set_always_on_top_flag(req.enabled);
                send_json(stream, "200 OK", &val);
            }
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "set_chatlog_watch" => match serde_json::from_slice::<ToggleReq>(body) {
            Ok(req) => {
                let status = state.set_chatlog_watch(req.enabled);
                send_json(stream, "200 OK", &status);
            }
            Err(err) => send_json(
                stream,
                "400 Bad Request",
                &serde_json::json!({ "error": err.to_string() }),
            ),
        },
        "poll_chatlog_events" => {
            let req: PollChatReq = if body.is_empty() {
                PollChatReq::default()
            } else {
                serde_json::from_slice(body).unwrap_or_default()
            };
            let events = state.poll_chatlog_events(req.since_id);
            send_json(stream, "200 OK", &events);
        }
        "get_custom_css" => {
            let css = state.get_custom_css();
            send_json(stream, "200 OK", &css);
        }
        "open_data_folder" => match state.open_data_folder() {
            Ok(dir) => send_json(stream, "200 OK", &dir),
            Err(err) => send_json(
                stream,
                "500 Internal Server Error",
                &serde_json::json!({ "error": err }),
            ),
        },
        _ => send_json(
            stream,
            "404 Not Found",
            &serde_json::json!({ "error": format!("Comando desconocido: {cmd}") }),
        ),
    }
}

fn handle_client(mut stream: TcpStream, frontend_dir: &Path, state: &Arc<AppState>) {
    let Some((method, path, body)) = read_http_request(&mut stream) else {
        return;
    };

    if method == "OPTIONS" {
        send_http(&mut stream, "204 No Content", "text/plain", b"");
        return;
    }

    if let Some(cmd) = path.strip_prefix("/api/") {
        handle_api(&mut stream, cmd, &body, state);
        return;
    }

    if method == "GET" && path == "/data/san_andreas_base_1536.png" {
        match state.map_image_bytes() {
            Ok(bytes) => send_http(&mut stream, "200 OK", "image/png", &bytes),
            Err(err) => send_http(
                &mut stream,
                "404 Not Found",
                "text/plain; charset=utf-8",
                err.as_bytes(),
            ),
        }
        return;
    }

    if method == "GET" {
        let rel = if path == "/" { "/index.html" } else { &path };
        if let Some(file_path) = safe_join(frontend_dir, rel) {
            if file_path.is_file() {
                if let Ok(bytes) = fs::read(&file_path) {
                    send_http(&mut stream, "200 OK", content_type_for(&file_path), &bytes);
                    return;
                }
            }
        }
    }

    send_http(
        &mut stream,
        "404 Not Found",
        "text/plain; charset=utf-8",
        b"Not Found",
    );
}

fn run_preview_http(port: u16) {
    let state = AppState::init();
    state.start_watcher(|_| {});
    let frontend_dir = Arc::new(resolve_frontend_dir());
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr)
        .unwrap_or_else(|e| panic!("No se pudo abrir servidor preview en {addr}: {e}"));

    for conn in listener.incoming().flatten() {
        let st = Arc::clone(&state);
        let fe = Arc::clone(&frontend_dir);
        thread::spawn(move || {
            handle_client(conn, &fe, &st);
        });
    }
}

fn main() {
    if let Some(port) = parse_preview_port() {
        run_preview_http(port);
        return;
    }

    let context = tauri::generate_context!();
    run_tauri_app(context);
}
