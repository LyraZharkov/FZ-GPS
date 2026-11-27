# FZ-GPS

Buenas. Armé este programita para usar en **FenixZone RP (Servidor 1)** mientras jugaba y me perdía por todo San Andreas.

Cuando recién arrancás de Taxista te suben pasajeros que tiran apodos raros o escriben apurados en el chat (`labadero de ganto`, `jim ganto`, `mongomeri`, `hpc`, `bluberi`), y si no conocés el mapa te quedás re colgado mirando el radar chico. Después fui subiendo a Camionero y sumé también las rutas y pagos de Camionero y Transportista (DFT-30) para tener todo a mano en el segundo monitor o en una ventana fijada encima del juego.

## Cero drama con el Anticheat

Esto corre **100% afuera del GTA San Andreas**. No mete ningún `.asi`, `.lua` ni CLEO adentro de la carpeta del juego, y tampoco toca la memoria de `gta_sa.exe`. Es literalmente un mapa interactivo aparte en Windows.

Trae un botón opcional de `Chatlog` para leer de costado el `chatlog.txt` de SA-MP, pero viene apagado de fábrica; si no lo querés usar, ni lo tocás.

## Qué trae (v1.2.0)

### Taxista (`Tecla 1`)

- Si el pasajero te tira un lugar mal escrito o con apodo, el buscador lo encuentra al toque entre los **253 lugares** cargados (hospitales, trabajos, pueblos y barrios).
- Hace el recorrido calle por calle offline sobre **27.083 nodos** del mapa original, así te muestra la ruta más corta en kilómetros y el tiempo aproximado.
- Trae calculadora rápida de `/ficha` (`$2` a `$50`) para saber más o menos cuánto vas a cobrar antes de arrancar.
- Con clic derecho en cualquier calle ponés `Estoy aca`, y cuando llegás tocás `Llegue` para pasar ese destino a tu origen y seguir de largo con el próximo viaje.
- Tiene **14 tipos de íconos** del mapa de S1 dibujados en **56 puntos clave** (hospitales, comisarías, bancos, pizzerías, tiendas de ropa, Pay 'n' Spray, gimnasio y demás), más la leyenda adentro del botón `Comandos`.
- Si ves un lugar que falta o querés corregir algo, podés guardar puntos nuevos desde el mismo mapa, editarlos o borrarlos cuando quieras (se guardan directo en `./data/taxi_locations.json`).

### Camionero (`Tecla 2`)

- Sale desde **Easter Basin (San Fierro)** y te marca en verde el atajo del **Túnel de Flint**, que te ahorra **644 metros** entre ida y vuelta frente al camino largo del norte.
- Están cargadas las **11 entregas reales de S1**: 4 de Ropa (Rodeo Sur, Rodeo Norte, Downtown ZIP y Ganton Binco), 3 de 24/7 (Mulholland Oeste, Temple Este e Idlewood/Unity), 2 de Armas en Ocean Docks y 2 de Drogas (East LS y Ocean Docks Este).
- Incluye la tabla de pagos de Nivel 1 a Nivel 6 (`$1.250` a `$2.500` más medicamentos, crack y piezas) y un contador para llevar la cuenta de la sesión.

### Transportista DFT-30 (adentro de Camionero)

- Cambiás con un clic arriba entre `Camionero (SF)` y `Transportista (DFT-30)`.
- Marca los **5 puntos clave** (la sede en el Aeropuerto de Las Venturas, Wang Cars en SF para comprar el DFT-30, Cantera, Montgomery y Whitewood).
- Trae **7 recorridos verificados** filtrados por `Corto`, `Medio` o `Largo` (desde Cantera hacia Market, Doherty, Angel Pine o Esplanade North, además de Montgomery a Whitewood, Whitewood a Easter Basin y Sobell Rail Yards a Ocean Docks).
- Muestra la tabla de pagos de Nivel 1 a 6 (`$2.150` a `$2.900`) con casilla **VIP** opcional (`+$50` a `+$300`), un recordatorio del ciclo de llamadas cada 5 minutos y los comandos útiles para copiar de un clic.

## Cómo bajarlo y usarlo

1. Bajate **`FZ-GPS-v1.2-Windows-x64.zip`** desde la parte de [Releases](https://github.com/LyraZharkov/FZ-GPS/releases).
2. Descomprimí **toda la carpeta** en cualquier lado (no saques el `.exe` solo; dejalo junto a `WebView2Loader.dll` y la carpeta `data/`).
3. Abrí **`fz-gps.exe`**.
4. Si Windows te frena con el cartel azul de SmartScreen ("Windows protegió su PC"), pasa porque es un exe chico sin firma paga de Microsoft: tocás **Más información** y después **Ejecutar de todas formas**.

Anda en Windows 10 y Windows 11 de 64 bits sin instalar Python, Rust ni nada raro.

## Editar lugares o colores sin saber programar

Todo el contenido editable está suelto adentro de la carpeta `data/` y se recarga en vivo ni bien guardás el archivo, sin reiniciar la app:

- `data/taxi_locations.json` guarda los lugares de Taxi, apodos e íconos.
- `data/camionero_rutas.json` tiene las rutas, pagos y puntos de Camionero y Transportista.
- `data/config.toml` maneja si arranca siempre encima (`Encima`), el valor inicial de `/ficha` y si querés activar el `chatlog.txt`.
- `data/custom_theme.css` te deja pisar los colores si querés darle tu toque personal.

## Si lo querés compilar vos

El código usa Rust con Tauri v2 y HTML/CSS/JS común (no hace falta `npm` ni `node_modules`). Con Rust y WebView2 instalados en Windows:

```powershell
cd src-tauri
cargo test
cargo build --release
```

También podés probar solo la interfaz en cualquier navegador corriendo `cargo run -- --preview-http 8080`.

## Licencia

Uso libre bajo [licencia MIT](LICENSE). Copyright (c) 2026 Lyra Zharkov.
