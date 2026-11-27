use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TaxiLocation {
    pub id: String,
    pub nombre: String,
    pub categoria: String,
    pub region: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub nota: String,
    #[serde(default)]
    pub destacado: bool,
    #[serde(default)]
    pub user_added: bool,
    #[serde(default)]
    pub icono: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroVehiculo {
    pub nombre: String,
    pub tipo: String,
    pub nota: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroComando {
    pub cmd: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroDeposito {
    pub id: String,
    pub nombre: String,
    pub region: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub principal: bool,
    #[serde(default)]
    pub nota: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AtajoTroncal {
    pub nombre: String,
    pub x: f32,
    pub y: f32,
    pub ahorro_ida_m: u32,
    pub ahorro_iv_m: u32,
    pub nota: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroNivel {
    pub nivel: u32,
    pub viajes_req: u32,
    pub pago_base: u32,
    pub drogas: String,
    pub armas: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroRuta {
    pub id: String,
    pub cargo: String,
    pub legal: bool,
    pub verified: bool,
    #[serde(default)]
    pub template_tag: Option<String>,
    pub deposito_id: String,
    pub nombre: String,
    pub zona: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub distancia_ref_km: Option<f32>,
    #[serde(default)]
    pub atajo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransportistaBase {
    pub id: String,
    pub nombre: String,
    pub region: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub nota: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransportistaNivel {
    pub nivel: u32,
    pub viajes_req: u32,
    pub pago_base: u32,
    pub bonus_vip: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransportistaRuta {
    pub id: String,
    pub categoria: String,
    pub carga: String,
    pub nombre: String,
    pub origen_nombre: String,
    pub origen_x: f32,
    pub origen_y: f32,
    pub destino_nombre: String,
    pub destino_x: f32,
    pub destino_y: f32,
    #[serde(default)]
    pub tiempo_ref: String,
    #[serde(default)]
    pub conviene: String,
    pub verified: bool,
    #[serde(default)]
    pub atajo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransportistaData {
    pub requisito: String,
    pub vehiculo: String,
    pub cadencia_llamadas: String,
    pub bases: Vec<TransportistaBase>,
    pub comandos: Vec<CamioneroComando>,
    pub niveles: Vec<TransportistaNivel>,
    pub rutas: Vec<TransportistaRuta>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CamioneroData {
    pub server: String,
    pub vehiculos: Vec<CamioneroVehiculo>,
    pub comandos: Vec<CamioneroComando>,
    pub depositos: Vec<CamioneroDeposito>,
    pub atajo_troncal: AtajoTroncal,
    pub niveles: Vec<CamioneroNivel>,
    pub rutas: Vec<CamioneroRuta>,
    #[serde(default)]
    pub transportista: Option<TransportistaData>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WindowConfig {
    pub always_on_top: bool,
    pub default_mode: String,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            always_on_top: false,
            default_mode: "launcher".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct TaxiConfig {
    pub default_ficha: u32,
    pub tick_seconds: u32,
    pub avg_speed_kmh: f32,
    pub central_x: f32,
    pub central_y: f32,
    pub central_nombre: String,
}

impl Default for TaxiConfig {
    fn default() -> Self {
        Self {
            default_ficha: 20,
            tick_seconds: 15,
            avg_speed_kmh: 92.0,
            central_x: 1753.0,
            central_y: -1952.0,
            central_nombre: "Central de Taxistas (Unity Station)".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CamioneroConfig {
    pub nivel_actual: u32,
}

impl Default for CamioneroConfig {
    fn default() -> Self {
        Self { nivel_actual: 2 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ChatlogConfig {
    pub enabled: bool,
    pub path: String,
    pub poll_ms: u64,
    pub taxi_keywords: Vec<String>,
}

impl Default for ChatlogConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            path: "%USERPROFILE%\\Documents\\GTA San Andreas User Files\\SAMP\\chatlog.txt"
                .to_string(),
            poll_ms: 500,
            taxi_keywords: vec![
                "solicita un taxi".to_string(),
                "servicio de taxi".to_string(),
                "pidio un taxi".to_string(),
                "llamada de taxi".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct AppConfig {
    pub window: WindowConfig,
    pub taxi: TaxiConfig,
    pub camionero: CamioneroConfig,
    pub chatlog: ChatlogConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveTaxiInput {
    pub nombre: String,
    pub categoria: String,
    pub region: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub nota: String,
    #[serde(default)]
    pub icono: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTaxiInput {
    pub id: String,
    pub nombre: String,
    pub categoria: String,
    pub region: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub nota: String,
    #[serde(default)]
    pub destacado: Option<bool>,
    #[serde(default)]
    pub icono: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub location: TaxiLocation,
    pub score: f32,
    pub matched_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteResult {
    pub ok: bool,
    pub fallback_direct: bool,
    pub distancia_m: f32,
    pub distancia_km: f32,
    pub tiempo_s: u32,
    pub ficha_price: u32,
    pub ficha_estimada: u32,
    pub ticks: u32,
    pub nodes_visited: usize,
    pub compute_ms: f32,
    pub points: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatEvent {
    pub id: u64,
    pub timestamp: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub cargo: Option<String>,
    pub zona: Option<String>,
    pub zone: Option<String>,
    pub amount: Option<u32>,
    pub matched_keyword: Option<String>,
    pub raw_line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatlogStatus {
    pub enabled: bool,
    pub path: String,
    pub resolved_path: String,
    pub file_exists: bool,
    pub poll_ms: u64,
    pub event_count: usize,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphStats {
    pub node_count: usize,
    pub edge_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootstrapPayload {
    pub revision: u64,
    pub config: AppConfig,
    pub taxi_locations: Vec<TaxiLocation>,
    pub camionero: CamioneroData,
    pub custom_css: String,
    pub warnings: Vec<String>,
    pub data_dir: String,
    pub chatlog_active: bool,
    pub chatlog_status: ChatlogStatus,
    pub graph_stats: GraphStats,
    pub always_on_top: bool,
}
