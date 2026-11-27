use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::models::{ChatEvent, ChatlogConfig, ChatlogStatus};
use crate::search::normalize_basic;

const MAX_EVENTS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedEvent {
    pub timestamp: String,
    pub kind: String,
    pub cargo: Option<String>,
    pub zona: Option<String>,
    pub amount: Option<u32>,
    pub matched_keyword: Option<String>,
    pub raw_line: String,
}

/// Expands common Windows environment variables like `%USERPROFILE%`.
pub fn expand_env_path(raw: &str) -> PathBuf {
    let mut out = raw.to_string();
    for var in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "HOME"] {
        let needle = format!("%{var}%");
        if out.contains(&needle) {
            if let Ok(val) = std::env::var(var) {
                out = out.replace(&needle, &val);
            }
        }
    }
    PathBuf::from(out)
}

/// Opens a file strictly read-only with full Windows shared access
/// (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`) so SA-MP is never blocked.
pub fn open_shared_readonly(path: &Path) -> std::io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.share_mode(0x0000_0001 | 0x0000_0002 | 0x0000_0004);
    }
    opts.open(path)
}

/// Decodes UTF-8 or falls back cleanly to Windows-1252 byte-by-byte (used by SA-MP chatlog.txt).
pub fn decode_samp_bytes(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x00..=0x7F => b as char,
            0x80 => '\u{20AC}',
            0x82 => '\u{201A}',
            0x83 => '\u{0192}',
            0x84 => '\u{201E}',
            0x85 => '\u{2026}',
            0x86 => '\u{2020}',
            0x87 => '\u{2021}',
            0x88 => '\u{02C6}',
            0x89 => '\u{2030}',
            0x8A => '\u{0160}',
            0x8B => '\u{2039}',
            0x8C => '\u{0152}',
            0x8E => '\u{017D}',
            0x91 => '\u{2018}',
            0x92 => '\u{2019}',
            0x93 => '\u{201C}',
            0x94 => '\u{201D}',
            0x95 => '\u{2022}',
            0x96 => '\u{2013}',
            0x97 => '\u{2014}',
            0x98 => '\u{02DC}',
            0x99 => '\u{2122}',
            0x9A => '\u{0161}',
            0x9B => '\u{203A}',
            0x9C => '\u{0153}',
            0x9E => '\u{017E}',
            0x9F => '\u{0178}',
            0x81 | 0x8D | 0x8F | 0x90 | 0x9D => '\u{FFFD}',
            0xA0..=0xFF => char::from(b),
        };
        out.push(ch);
    }
    out
}

/// Strips optional `[HH:MM:SS]` prefix and all `{RRGGBB}` SA-MP color tags.
pub fn strip_samp_formatting(line: &str) -> (String, String) {
    let trimmed = line.trim();
    let (timestamp, rest) = if trimmed.starts_with('[') {
        if let Some(close) = trimmed.find(']') {
            let candidate = &trimmed[1..close];
            if candidate.len() == 8
                && candidate.as_bytes()[2] == b':'
                && candidate.as_bytes()[5] == b':'
            {
                (candidate.to_string(), trimmed[close + 1..].trim_start())
            } else {
                (String::new(), trimmed)
            }
        } else {
            (String::new(), trimmed)
        }
    } else {
        (String::new(), trimmed)
    };

    let bytes = rest.as_bytes();
    let mut clean = String::with_capacity(rest.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' && i + 7 < bytes.len() && bytes[i + 7] == b'}' {
            let hex = &bytes[i + 1..i + 7];
            if hex.iter().all(|c| c.is_ascii_hexdigit()) {
                i += 8;
                continue;
            }
        }
        let ch = rest[i..].chars().next().unwrap();
        clean.push(ch);
        i += ch.len_utf8();
    }

    (timestamp, clean.trim().to_string())
}

fn extract_after_ci<'a>(text: &'a str, needle: &str) -> Option<&'a str> {
    let lower_text = text.to_lowercase();
    let lower_needle = needle.to_lowercase();
    let pos = lower_text.find(&lower_needle)?;
    // Safe fallback if byte offsets match ASCII/UTF-8 lowercase lengths
    let end = pos + lower_needle.len();
    if text.is_char_boundary(end) {
        Some(text[end..].trim())
    } else {
        None
    }
}

fn extract_dollar_amount(text: &str) -> Option<u32> {
    let dollar_pos = text.find('$')?;
    let after = &text[dollar_pos + 1..];
    let mut digits = String::new();
    for ch in after.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if ch == ',' || ch == '.' {
            continue;
        } else if !digits.is_empty() {
            break;
        }
    }
    digits.parse::<u32>().ok()
}

/// Pure chatlog line parser for FenixZone RP (S1) Camionero + configurable Taxi keywords.
pub fn parse_chat_line(raw_line: &str, taxi_keywords: &[String]) -> Option<ParsedEvent> {
    let (timestamp, clean) = strip_samp_formatting(raw_line);
    if clean.is_empty() {
        return None;
    }
    let norm = normalize_basic(&clean);

    // 1. Camionero cargo loaded
    if norm.contains("el camion fue cargado con exito") && norm.contains("contenido") {
        let mut cargo = None;
        let mut zona = None;
        if let Some(after_contenido) = extract_after_ci(&clean, "Contenido:") {
            if let Some((c_part, z_part)) = after_contenido.split_once('|') {
                let c_trim = c_part.trim();
                if !c_trim.is_empty() {
                    cargo = Some(c_trim.to_string());
                }
                if let Some(z_val) = extract_after_ci(z_part, "Zona de entrega:") {
                    let z_trim = z_val.trim().trim_end_matches('.');
                    if !z_trim.is_empty() {
                        zona = Some(z_trim.to_string());
                    }
                }
            } else {
                let c_trim = after_contenido.trim().trim_end_matches('.');
                if !c_trim.is_empty() {
                    cargo = Some(c_trim.to_string());
                }
            }
        }
        return Some(ParsedEvent {
            timestamp,
            kind: "camionero_cargo".to_string(),
            cargo,
            zona,
            amount: None,
            matched_keyword: None,
            raw_line: clean,
        });
    }

    // 2. Camionero unloaded, return to depot
    if norm.contains("regresa el camion al deposito para recibir el pago") {
        return Some(ParsedEvent {
            timestamp,
            kind: "camionero_unload".to_string(),
            cargo: None,
            zona: None,
            amount: None,
            matched_keyword: None,
            raw_line: clean,
        });
    }

    // 3. Camionero skill up
    if norm.contains("habilidad de camionero aumentada") {
        return Some(ParsedEvent {
            timestamp,
            kind: "camionero_skill".to_string(),
            cargo: None,
            zona: None,
            amount: None,
            matched_keyword: None,
            raw_line: clean,
        });
    }

    // 4. Camionero payout
    if norm.contains("excelente entrega") && norm.contains("tus ganancias son") {
        let amount = extract_dollar_amount(&clean);
        return Some(ParsedEvent {
            timestamp,
            kind: "camionero_payout".to_string(),
            cargo: None,
            zona: None,
            amount,
            matched_keyword: None,
            raw_line: clean,
        });
    }

    // 5. Configurable Taxi call keywords
    for kw in taxi_keywords {
        let kw_norm = normalize_basic(kw);
        if !kw_norm.is_empty() && norm.contains(&kw_norm) {
            return Some(ParsedEvent {
                timestamp,
                kind: "taxi_call".to_string(),
                cargo: None,
                zona: None,
                amount: None,
                matched_keyword: Some(kw.clone()),
                raw_line: clean,
            });
        }
    }

    None
}

type EventCallback = Arc<dyn Fn(ChatEvent) + Send + Sync>;

struct MonitorInner {
    enabled: bool,
    path: String,
    poll_ms: u64,
    taxi_keywords: Vec<String>,
    events: VecDeque<ChatEvent>,
    next_id: u64,
    last_error: Option<String>,
    stop_flag: Option<Arc<AtomicBool>>,
    worker: Option<JoinHandle<()>>,
    callback: Option<EventCallback>,
}

pub struct ChatlogMonitor {
    inner: Arc<Mutex<MonitorInner>>,
}

impl ChatlogMonitor {
    pub fn new(config: &ChatlogConfig) -> Self {
        let monitor = Self {
            inner: Arc::new(Mutex::new(MonitorInner {
                enabled: false,
                path: config.path.clone(),
                poll_ms: config.poll_ms.max(150),
                taxi_keywords: config.taxi_keywords.clone(),
                events: VecDeque::with_capacity(MAX_EVENTS),
                next_id: 1,
                last_error: None,
                stop_flag: None,
                worker: None,
                callback: None,
            })),
        };
        if config.enabled {
            monitor.set_enabled(true);
        }
        monitor
    }

    pub fn set_callback<F>(&self, cb: F)
    where
        F: Fn(ChatEvent) + Send + Sync + 'static,
    {
        if let Ok(mut guard) = self.inner.lock() {
            guard.callback = Some(Arc::new(cb));
        }
    }

    pub fn update_config(&self, config: &ChatlogConfig) {
        let mut restart = false;
        if let Ok(mut guard) = self.inner.lock() {
            let path_changed = guard.path != config.path;
            guard.path = config.path.clone();
            guard.poll_ms = config.poll_ms.max(150);
            guard.taxi_keywords = config.taxi_keywords.clone();
            if guard.enabled && path_changed {
                restart = true;
            }
        }
        if restart {
            self.set_enabled(false);
            self.set_enabled(true);
        }
    }

    pub fn set_enabled(&self, enabled: bool) -> ChatlogStatus {
        let old_worker = {
            let mut guard = self.inner.lock().unwrap();
            if !enabled {
                guard.enabled = false;
                if let Some(flag) = guard.stop_flag.take() {
                    flag.store(true, Ordering::SeqCst);
                }
                guard.worker.take()
            } else if guard.enabled {
                None
            } else {
                guard.enabled = true;
                guard.last_error = None;
                let stop = Arc::new(AtomicBool::new(false));
                guard.stop_flag = Some(Arc::clone(&stop));
                let inner_ref = Arc::clone(&self.inner);
                let handle = thread::spawn(move || poll_loop(inner_ref, stop));
                guard.worker = Some(handle);
                None
            }
        };

        if let Some(handle) = old_worker {
            let _ = handle.join();
        }
        self.status()
    }

    pub fn status(&self) -> ChatlogStatus {
        let guard = self.inner.lock().unwrap();
        let resolved = expand_env_path(&guard.path);
        ChatlogStatus {
            enabled: guard.enabled,
            path: guard.path.clone(),
            resolved_path: resolved.to_string_lossy().to_string(),
            file_exists: resolved.exists(),
            poll_ms: guard.poll_ms,
            event_count: guard.events.len(),
            last_error: guard.last_error.clone(),
        }
    }

    pub fn events_since(&self, since_id: Option<u64>) -> Vec<ChatEvent> {
        let guard = self.inner.lock().unwrap();
        let threshold = since_id.unwrap_or(0);
        guard
            .events
            .iter()
            .filter(|ev| ev.id > threshold)
            .cloned()
            .collect()
    }
}

impl Drop for ChatlogMonitor {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(flag) = guard.stop_flag.take() {
                flag.store(true, Ordering::SeqCst);
            }
        }
    }
}

fn poll_loop(inner: Arc<Mutex<MonitorInner>>, stop: Arc<AtomicBool>) {
    let mut offset: u64 = 0;
    let mut initialized = false;
    let mut pending_bytes: Vec<u8> = Vec::new();

    while !stop.load(Ordering::SeqCst) {
        let (path_str, poll_ms, keywords) = {
            let guard = inner.lock().unwrap();
            (
                guard.path.clone(),
                guard.poll_ms.max(150),
                guard.taxi_keywords.clone(),
            )
        };

        let resolved = expand_env_path(&path_str);
        match open_shared_readonly(&resolved) {
            Ok(mut file) => {
                if let Ok(meta) = file.metadata() {
                    let len = meta.len();
                    if !initialized {
                        offset = len;
                        initialized = true;
                    } else if len < offset {
                        // Chatlog truncated or rotated by SA-MP
                        offset = 0;
                        pending_bytes.clear();
                    }

                    if len > offset && file.seek(SeekFrom::Start(offset)).is_ok() {
                        let mut buf = Vec::new();
                        if let Ok(read_n) = file.read_to_end(&mut buf) {
                            offset += read_n as u64;
                            pending_bytes.extend_from_slice(&buf);
                            process_pending_lines(&inner, &mut pending_bytes, &keywords);
                        }
                    }

                    if let Ok(mut guard) = inner.lock() {
                        guard.last_error = None;
                    }
                }
            }
            Err(err) => {
                initialized = false;
                if let Ok(mut guard) = inner.lock() {
                    guard.last_error = Some(format!("No se pudo abrir chatlog.txt: {err}"));
                }
            }
        }

        thread::sleep(Duration::from_millis(poll_ms));
    }
}

fn process_pending_lines(
    inner: &Arc<Mutex<MonitorInner>>,
    pending: &mut Vec<u8>,
    keywords: &[String],
) {
    while let Some(nl_pos) = pending.iter().position(|&b| b == b'\n') {
        let line_bytes: Vec<u8> = pending.drain(..=nl_pos).collect();
        let decoded = decode_samp_bytes(&line_bytes);
        if let Some(parsed) = parse_chat_line(&decoded, keywords) {
            let (event, cb) = {
                let mut guard = inner.lock().unwrap();
                let id = guard.next_id;
                guard.next_id += 1;
                let (title, detail) = match parsed.kind.as_str() {
                    "camionero_cargo" => (
                        format!(
                            "Carga lista: {}",
                            parsed.cargo.as_deref().unwrap_or("Camion")
                        ),
                        parsed
                            .zona
                            .as_ref()
                            .map(|z| format!("Zona de entrega: {z}"))
                            .unwrap_or_else(|| parsed.raw_line.clone()),
                    ),
                    "camionero_unload" => (
                        "Descarga completada".to_string(),
                        "Regresa el camion al deposito para cobrar.".to_string(),
                    ),
                    "camionero_skill" => (
                        "Habilidad de camionero +1".to_string(),
                        parsed.raw_line.clone(),
                    ),
                    "camionero_payout" => (
                        "Entrega cobrada".to_string(),
                        parsed
                            .amount
                            .map(|a| format!("Ganancia registrada: ${a}"))
                            .unwrap_or_else(|| parsed.raw_line.clone()),
                    ),
                    "taxi_call" => (
                        "Llamada de taxi detectada".to_string(),
                        parsed.raw_line.clone(),
                    ),
                    _ => ("Evento chatlog".to_string(), parsed.raw_line.clone()),
                };
                let ev = ChatEvent {
                    id,
                    timestamp: parsed.timestamp,
                    kind: parsed.kind,
                    title,
                    detail,
                    cargo: parsed.cargo,
                    zone: parsed.zona.clone(),
                    zona: parsed.zona,
                    amount: parsed.amount,
                    matched_keyword: parsed.matched_keyword,
                    raw_line: parsed.raw_line,
                };
                if guard.events.len() >= MAX_EVENTS {
                    guard.events.pop_front();
                }
                guard.events.push_back(ev.clone());
                (ev, guard.callback.clone())
            };
            if let Some(callback) = cb {
                callback(event);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::AppConfig;

    #[test]
    fn chatlog_is_disabled_by_default() {
        let cfg = AppConfig::default();
        assert!(!cfg.chatlog.enabled);
        let monitor = ChatlogMonitor::new(&cfg.chatlog);
        assert!(!monitor.status().enabled);
    }

    #[test]
    fn strips_color_tags_and_decodes_windows_1252() {
        // "El camión fue cargado con éxito. Contenido: Ropa | Zona de entrega: Rodeo" in Windows-1252
        let raw_cp1252 = b"[14:22:05] {33CCFF}El cami\xf3n fue cargado con \xe9xito. {FFFFFF}Contenido: Ropa | Zona de entrega: Rodeo";
        let decoded = decode_samp_bytes(raw_cp1252);
        assert!(decoded.contains("camión"));
        assert!(decoded.contains("éxito"));

        let (ts, clean) = strip_samp_formatting(&decoded);
        assert_eq!(ts, "14:22:05");
        assert!(!clean.contains("{33CCFF}"));
        assert!(!clean.contains("{FFFFFF}"));
        assert_eq!(
            clean,
            "El camión fue cargado con éxito. Contenido: Ropa | Zona de entrega: Rodeo"
        );
    }

    #[test]
    fn parses_all_four_camionero_events_and_taxi_keyword() {
        let keywords = vec![
            "solicita un taxi".to_string(),
            "servicio de taxi".to_string(),
        ];

        // 1. Cargo loaded (Windows-1252 bytes)
        let line1 = decode_samp_bytes(
            b"[18:01:10] {00FF00}El cami\xf3n fue cargado con \xe9xito. Contenido: Ropa | Zona de entrega: Rodeo",
        );
        let ev1 = parse_chat_line(&line1, &keywords).expect("debe parsear camionero_cargo");
        assert_eq!(ev1.kind, "camionero_cargo");
        assert_eq!(ev1.timestamp, "18:01:10");
        assert_eq!(ev1.cargo.as_deref(), Some("Ropa"));
        assert_eq!(ev1.zona.as_deref(), Some("Rodeo"));

        // 2. Unloaded
        let line2 = "[18:04:12] {FFFF00}Bien hecho, ahora regresa el camión al depósito para recibir el pago.";
        let ev2 = parse_chat_line(line2, &keywords).expect("debe parsear camionero_unload");
        assert_eq!(ev2.kind, "camionero_unload");

        // 3. Skill up
        let line3 = "[18:06:01] {AABBCC}Habilidad de camionero aumentada +1 punto.";
        let ev3 = parse_chat_line(line3, &keywords).expect("debe parsear camionero_skill");
        assert_eq!(ev3.kind, "camionero_skill");

        // 4. Payout
        let line4 = decode_samp_bytes(
            b"[18:06:02] {33AA33}\xa1Excelente entrega! Tus ganancias son: $1,500",
        );
        let ev4 = parse_chat_line(&line4, &keywords).expect("debe parsear camionero_payout");
        assert_eq!(ev4.kind, "camionero_payout");
        assert_eq!(ev4.amount, Some(1500));

        // 5. Configurable Taxi call
        let line5 = "[18:10:44] {FFCC00}[Central] Carlos_Mendez solicita un taxi en Hospital All Saints.";
        let ev5 = parse_chat_line(line5, &keywords).expect("debe parsear taxi_call");
        assert_eq!(ev5.kind, "taxi_call");
        assert_eq!(ev5.matched_keyword.as_deref(), Some("solicita un taxi"));

        // Irrelevant line returns None
        assert!(parse_chat_line("[18:11:00] Hola mundo", &keywords).is_none());
    }
}
