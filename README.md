# FZ-GPS

Mapa interactivo y navegador GPS externo para **FenixZone RP (Servidor 1)** en **GTA San Andreas / SA-MP**. Construido con **Rust**, **Tauri v2** y HTML/CSS/JS puro, pensado para jugadores nuevos de **Taxista**, **Camionero** y **Transportista (DFT-30)** que necesitan buscar destinos tolerando errores de escritura y trazar rutas calle por calle al instante.

---

## Seguridad y compatibilidad con el Anticheat

FZ-GPS es una aplicacion de escritorio **100% externa** al juego:

- No instala archivos `.asi`, `.cs`, `.sf`, `.lua` ni mods dentro de la carpeta de GTA San Andreas.
- No realiza inyeccion DLL ni lectura o escritura de memoria (`ReadProcessMemory` / `WriteProcessMemory`) sobre `gta_sa.exe`.
- Opcionalmente puede leer en modo pasivo (`chatlog.txt` de SA-MP), funcion **desactivada por defecto** que el usuario activa o apaga desde la barra superior.

---

## Funciones principales (v1.2.0)

### 1. Modo Taxista `[Tecla 1]`

- **Buscador tolerante a errores en espanol:** encuentra destinos entre **253 ubicaciones, trabajos, locales y barrios** de todo San Andreas incluso con errores de tipeo (por ejemplo: `labadero de ganto`, `jim ganto`, `mongomeri`, `hpc`, `bluberi`).
- **Trazado vial A* offline:** calcula la ruta mas corta calle por calle sobre una red de **27.083 nodos vehiculares** del mapa nativo (`road_graph.bin`), con distancia en km y tiempo estimado de llegada (ETA).
- **Calculadora de tarifa `/ficha`:** estima el costo del viaje segun valor de `/ficha` (`$2` a `$50`).
- **Flujo `Estoy aca` / `Llegue`:** marca tu posicion en cualquier calle con clic derecho o mueve tu destino actual al origen con un clic al bajar al pasajero.
- **Iconos oficiales de mapa S1:** incluye 14 tipos de iconos vectoriales (hospitales, trabajos, camionero, mecanico, concesionarias, pizzerias, comisarias, bancos, tiendas de ropa, Pay 'n' Spray, gimnasio, capilla, bandas/fabricas y semaforos) en 56 puntos destacados, mas leyenda integrada en `Comandos`.
- **Gestion de puntos propios:** permite guardar nuevos puntos con clic derecho en el mapa, editarlos o borrarlos desde la aplicacion (guardado atomico en `./data/taxi_locations.json`).

### 2. Modo Camionero `[Tecla 2]`

- **Base Easter Basin (San Fierro):** acceso directo al deposito principal y al patio de carga, destacando el atajo troncal del **Tunel de Flint** (`-644 m` ida y vuelta frente al rodeo norte).
- **Las 11 rutas reales de FenixZone S1:**
  - **Ropa (4):** Rodeo Sur, Rodeo Norte, Downtown ZIP y Ganton Binco.
  - **24/7 (3):** Mulholland Oeste, Temple Este e Idlewood / Unity.
  - **Armas / Armero (2):** Ocean Docks Fabrica 1 y Ocean Docks Fabrica 2 (Willowfield).
  - **Drogas (2):** Centro de Reciclaje (East LS) y Ocean Docks Fabrica Este.
- **Tabla de pagos S1 (Nivel 1 a 6)** con pagos base (`$1.250` a `$2.500`), recompensas ilegales y contador de viajes de sesion.

### 3. Submodo Transportista (DFT-30) `[Dentro de Modo 2]`

- **5 puntos clave S1:** Sede Transportista (Aeropuerto LV), Wang Cars (SF, compra del DFT-30), Carga Cantera (Hunter Quarry), Carga Montgomery (Sprunk) y Carga Whitewood (LV).
- **7 recorridos verificados con filtro `Corto` / `Medio` / `Largo`:** Cantera -> Market, Cantera -> Doherty, Montgomery -> Whitewood, Whitewood -> Easter Basin, Cantera -> Angel Pine, Sobell Rail Yards -> Ocean Docks y Cantera -> Esplanade North.
- **Tabla de pagos Transportista S1 (Nivel 1 a 6)** con bonificacion **VIP** opcional (`$2.150` a `$2.900` base + `$50` a `$300` VIP), referencia del ciclo de llamadas cada 5 minutos y comandos copiables.

---

## Descarga y uso rapido (Windows 10 / 11 x64)

1. Descarga **`FZ-GPS-v1.2-Windows-x64.zip`** desde la seccion [Releases](https://github.com/Shyrunee/FZ-GPS/releases).
2. Descomprimi **toda** la carpeta en un directorio a eleccion (deja `fz-gps.exe` junto a `WebView2Loader.dll` y la carpeta `data/`).
3. Ejecuta **`fz-gps.exe`**.
4. Si aparece la ventana de Windows SmartScreen ("Windows protegio su PC"), es habitual en binarios comunitarios sin firma comercial: hace clic en **"Mas informacion"** y luego en **"Ejecutar de todas formas"**.

No requiere instalar Python, Rust ni dependencias externas en Windows 10/11 (WebView2 ya viene integrado o se instala automaticamente en Windows).

---

## Personalizacion en vivo (`./data/`)

Todos los datos viven fuera del binario en la carpeta `data/` y cuentan con recarga automatica en vivo al guardar cambios:

- `data/taxi_locations.json`: catalogo de lugares, coordenadas, apodos (`aliases`) e iconos.
- `data/camionero_rutas.json`: depositos, rutas, niveles y pagos de Camionero y Transportista.
- `data/config.toml`: configuracion general (modo inicial, ventana siempre encima, `/ficha` por defecto y ruta de `chatlog.txt`).
- `data/custom_theme.css`: sobreescritura opcional de variables de color CSS.
- `data/road_graph.bin` y `data/san_andreas_base_1536.png`: grafo vial offline (`FZRG`) y mapa base.

---

## Compilar desde el codigo fuente

Requisitos en Windows 10/11 (64 bits):

- Toolchain de **Rust** (`cargo` / `rustc`)
- **WebView2 Runtime** (incluido en Windows 11 y Windows 10 actualizado)

El frontend no usa empaquetadores JS ni `node_modules` (HTML/CSS/JS nativo servido directo por Tauri v2).

```powershell
cd src-tauri
cargo test
cargo build --release
```

Tambien incluye un servidor local de vista previa para probar la interfaz desde cualquier navegador sin abrir la ventana nativa:

```powershell
cargo run -- --preview-http 8080
```

---

## Licencia

Distribuido bajo licencia **MIT**. Ver [LICENSE](LICENSE).

Copyright (c) 2026 Lyra Zharkov
