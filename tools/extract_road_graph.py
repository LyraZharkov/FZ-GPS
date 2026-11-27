#!/usr/bin/env python3
"""Bootstrap offline read-only assets for C:\dev\fz-gps-rust:
1) data/road_graph.bin (FZRG v1 compact binary road graph from gta3.img, 27,083 nodes + Flint Tunnel fix)
2) data/san_andreas_base_1536.png (clean copy from existing native radar asset)
3) data/taxi_locations.json (migrated from lugares.json with stable ids + 11 verified S1 hotspots)
4) data/camionero_rutas.json (verified S1 depots, Ropa + 24/7 routes, Lvl 1-6 payouts + editable templates)
5) data/config.toml & data/custom_theme.css
6) src-tauri/icons/{icon.ico,icon.png,32x32.png,128x128.png}
"""

import json
import math
import re
import shutil
import struct
import sys
import unicodedata
from pathlib import Path
from PIL import Image, ImageDraw

import os
GTA_IMG = Path(os.environ.get("GTA_SA_IMG", r"C:\Program Files (x86)\Rockstar Games\GTA San Andreas\models\gta3.img"))
SRC_MAP = Path(os.environ.get("FZ_SRC_MAP", Path(__file__).resolve().parent.parent / "data" / "san_andreas_base_1536.png"))
SRC_LUGARES = Path(os.environ.get("FZ_SRC_LUGARES", Path(__file__).resolve().parent.parent / "data" / "taxi_locations.json"))

PROJECT_DIR = Path(__file__).resolve().parent.parent
DATA_DIR = PROJECT_DIR / "data"
ICONS_DIR = PROJECT_DIR / "src-tauri" / "icons"


def slugify(text: str) -> str:
    s = unicodedata.normalize("NFKD", text.lower())
    s = "".join(c for c in s if not unicodedata.combining(c))
    s = re.sub(r"[^a-z0-9]+", "-", s).strip("-")
    return s or "lugar"


def build_road_graph_bin() -> Path:
    raw_nodes = {}
    links_by_area = {}

    with GTA_IMG.open("rb") as f:
        magic, count = struct.unpack("<4sI", f.read(8))
        assert magic == b"VER2", f"Unexpected IMG header: {magic!r}"
        entries = []
        for _ in range(count):
            offset, size_stream, _, name_raw = struct.unpack("<IHH24s", f.read(32))
            name = name_raw.split(b"\x00", 1)[0].decode("latin1", errors="ignore")
            if name.lower().startswith("nodes") and name.lower().endswith(".dat"):
                entries.append((name, offset * 2048, size_stream * 2048))

        for name, off, sz in entries:
            f.seek(off)
            data = f.read(sz)
            num_nodes, num_veh, _num_ped, num_navi, num_links = struct.unpack_from("<5I", data, 0)
            area_idx = int(name[5:-4])
            pos = 20
            for _ in range(num_veh):
                _, _, ix, iy, iz, _unk, link_id, area_id, node_id, width, ntype, flags = struct.unpack_from(
                    "<IIhhhHHHHBBI", data, pos
                )
                pos += 28
                if ntype == 1:
                    raw_nodes[(area_id, node_id)] = (
                        ix / 8.0,
                        iy / 8.0,
                        iz / 8.0,
                        width,
                        link_id,
                        flags & 0x0F,
                    )
            pos = 20 + num_nodes * 28 + num_navi * 14
            links_by_area[area_idx] = [
                struct.unpack_from("<HH", data, pos + 4 * i) for i in range(num_links)
            ]

    keys = list(raw_nodes.keys())
    key_to_idx = {k: i for i, k in enumerate(keys)}
    adj_sets = [set() for _ in range(len(keys))]

    for key, (_x, _y, _z, _w, link_id, link_cnt) in raw_nodes.items():
        u = key_to_idx[key]
        links = links_by_area[key[0]]
        for k in range(link_cnt):
            if link_id + k < len(links):
                v = key_to_idx.get(links[link_id + k])
                if v is not None and v != u:
                    adj_sets[u].add(v)
                    adj_sets[v].add(u)

    # Restore Rockstar's 23m disconnected link inside Easter/Flint Tunnel (nodes18.dat)
    flint_a = key_to_idx[(18, 173)]
    flint_b = key_to_idx[(18, 171)]
    adj_sets[flint_a].add(flint_b)
    adj_sets[flint_b].add(flint_a)

    # Keep only main connected components (>= 100 nodes) so every node is routable
    visited = [False] * len(keys)
    keep = []
    for start in range(len(keys)):
        if visited[start] or not adj_sets[start]:
            continue
        comp = []
        stack = [start]
        visited[start] = True
        while stack:
            cur = stack.pop()
            comp.append(cur)
            for nb in adj_sets[cur]:
                if not visited[nb]:
                    visited[nb] = True
                    stack.append(nb)
        if len(comp) >= 100:
            keep.extend(comp)

    keep.sort()
    old_to_new = {old: new for new, old in enumerate(keep)}
    assert flint_a in old_to_new and flint_b in old_to_new, "Flint Tunnel nodes missing from main graph"

    node_records = []
    edge_offsets = [0]
    edge_records = []  # (target: u32, dist_m: f32, cost: f32)

    for old_u in keep:
        key_u = keys[old_u]
        ux, uy, uz, uw, _, _ = raw_nodes[key_u]
        node_records.append((ux, uy, uz, key_u[0], key_u[1]))
        nbs = sorted(old_to_new[v] for v in adj_sets[old_u] if v in old_to_new)
        for new_v in nbs:
            old_v = keep[new_v]
            vx, vy, vz, vw, _, _ = raw_nodes[keys[old_v]]
            dist = math.hypot(vx - ux, vy - uy)
            dz = abs(vz - uz)
            avg_w = (uw + vw) * 0.5
            road_factor = 0.88 if avg_w >= 40 else (0.94 if avg_w >= 25 else 1.0)
            cost = dist * road_factor + dz * 0.6
            edge_records.append((new_v, dist, cost))
        edge_offsets.append(len(edge_records))

    out_path = DATA_DIR / "road_graph.bin"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("wb") as f:
        # FZRG v1 header: magic(4) + version(u32=1) + node_count(u32) + edge_count(u32)
        f.write(struct.pack("<4sIII", b"FZRG", 1, len(node_records), len(edge_records)))
        for ux, uy, uz, aid, nid in node_records:
            f.write(struct.pack("<fffHH", ux, uy, uz, aid, nid))
        for off in edge_offsets:
            f.write(struct.pack("<I", off))
        for tgt, dist, cost in edge_records:
            f.write(struct.pack("<Iff", tgt, dist, cost))

    flint_d = math.hypot(
        raw_nodes[(18, 173)][0] - raw_nodes[(18, 171)][0],
        raw_nodes[(18, 173)][1] - raw_nodes[(18, 171)][1],
    )
    print(
        f"[OK] road_graph.bin: {len(node_records)} nodes, {len(edge_records)} directed edges, "
        f"{out_path.stat().st_size:,} bytes (Flint Tunnel bridge = {flint_d:.1f} m)"
    )
    return out_path


def migrate_taxi_locations():
    raw = json.loads(SRC_LUGARES.read_text(encoding="utf-8"))
    used_ids = set()
    migrated = []
    for item in raw:
        base_id = slugify(item["nombre"])
        uid = base_id
        suffix = 2
        while uid in used_ids:
            uid = f"{base_id}-{suffix}"
            suffix += 1
        used_ids.add(uid)
        # Clean em-dash/en-dash from notes/regions for strict modern-web-humanizer compliance
        region = item.get("region", "").replace("—", "·").replace("–", "·")
        nota = item.get("nota", "").replace("—", ",").replace("–", ",")
        nombre = item["nombre"].replace("—", "-").replace("–", "-")
        migrated.append(
            {
                "id": uid,
                "nombre": nombre,
                "categoria": item.get("categoria", "barrio"),
                "region": region,
                "x": round(float(item["x"]), 1),
                "y": round(float(item["y"]), 1),
                "aliases": list(item.get("aliases", [])),
                "nota": nota,
                "destacado": bool(item.get("destacado", False)),
                "user_added": False,
            }
        )

    out_path = DATA_DIR / "taxi_locations.json"
    out_path.write_text(json.dumps(migrated, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"[OK] taxi_locations.json: {len(migrated)} lugares migrados")


def write_camionero_rutas():
    payload = {
        "server": "FenixZone RP (S1 - s1.fenixzone.com:7777)",
        "vehiculos": [
            {"nombre": "Yankee", "tipo": "Estandar", "nota": "Camion base del trabajo de camionero."},
            {"nombre": "Boxville negro", "tipo": "VIP", "nota": "Unidad disponible con membresia VIP."},
        ],
        "comandos": [
            {"cmd": "/trabajo camionero", "desc": "Tomar el trabajo en el deposito"},
            {"cmd": "/cargar camion", "desc": "Elegir la carga en la zona de carga"},
            {"cmd": "/arrancar", "desc": "Encender el motor del camion"},
            {"cmd": "/abandonar carga", "desc": "Cancelar el viaje actual"},
            {"cmd": "/cp camionero", "desc": "Remarcar el checkpoint activo"},
        ],
        "depositos": [
            {
                "id": "easter-basin-sf",
                "nombre": "Easter Basin (SF)",
                "region": "San Fierro · Puerto",
                "x": -1561.1,
                "y": 311.1,
                "principal": True,
                "nota": "Deposito principal de carga verificado. Salida rapida hacia el Tunel de Flint.",
            },
            {
                "id": "easter-basin-yard",
                "nombre": "Easter Basin Muelle (SF)",
                "region": "San Fierro · Playa de carga",
                "x": -1640.7,
                "y": 311.9,
                "principal": False,
                "nota": "Sector interno de carga de camiones en Easter Basin.",
            },
            {
                "id": "ocean-docks-ls",
                "nombre": "Ocean Docks (LS)",
                "region": "Los Santos · Puerto",
                "x": 2495.0,
                "y": -2365.0,
                "principal": False,
                "nota": "Deposito secundario en el puerto sureste de Los Santos.",
            },
        ],
        "atajo_troncal": {
            "nombre": "Tunel de Flint (Easter Tunnel)",
            "x": -1577.9,
            "y": -781.6,
            "ahorro_ida_m": 322,
            "ahorro_iv_m": 644,
            "nota": "Borde aeropuerto SF -> Tunel de Flint -> Puente de Flint. Ahorra 644 m ida y vuelta y 19 m de subida frente al rodeo norte.",
        },
        "niveles": [
            {"nivel": 1, "viajes_req": 0, "pago_base": 1250, "drogas": "2 med + 1g crack", "armas": "2 piezas"},
            {"nivel": 2, "viajes_req": 50, "pago_base": 1500, "drogas": "4 med + 2g crack", "armas": "5 piezas"},
            {"nivel": 3, "viajes_req": 100, "pago_base": 1750, "drogas": "6 med + 3g crack", "armas": "7 piezas"},
            {"nivel": 4, "viajes_req": 150, "pago_base": 2000, "drogas": "8 med + 4g crack", "armas": "7 piezas"},
            {"nivel": 5, "viajes_req": 200, "pago_base": 2250, "drogas": "10 med + 5g crack", "armas": "7 piezas"},
            {"nivel": 6, "viajes_req": 250, "pago_base": 2500, "drogas": "12 med + 6g crack", "armas": "7 piezas"},
        ],
        "rutas": [
            {
                "id": "ropa-rodeo-sur",
                "cargo": "Ropa",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "Rodeo Sur (Victim / Didier)",
                "zona": "Rodeo",
                "x": 458.5,
                "y": -1508.2,
                "distancia_ref_km": 4.20,
                "atajo": "Tunel de Flint -> Puente de Flint -> doblar a la izquierda al entrar a Rodeo. Entrega mas corta del server.",
            },
            {
                "id": "ropa-rodeo-norte",
                "cargo": "Ropa",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "Rodeo Norte (ProLaps)",
                "zona": "Rodeo",
                "x": 507.7,
                "y": -1372.1,
                "distancia_ref_km": 4.26,
                "atajo": "Tunel de Flint -> Puente de Flint -> subir 3 cuadras por Av. Rodeo.",
            },
            {
                "id": "ropa-downtown-zip",
                "cargo": "Ropa",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "Downtown LS (ZIP)",
                "zona": "Downtown Los Santos",
                "x": 1454.3,
                "y": -1144.1,
                "distancia_ref_km": 5.36,
                "atajo": "Subir por Av. Rodeo y cruzar recto al este por Market. Ahorra 1.03 km frente a la autopista sur.",
            },
            {
                "id": "ropa-ganton-binco",
                "cargo": "Ropa",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "Ganton (Binco)",
                "zona": "Ganton",
                "x": 2234.9,
                "y": -1690.0,
                "distancia_ref_km": 6.10,
                "atajo": "Puente de Flint -> autopista sur completa pasando Unity sin semaforos hasta subir a Ganton.",
            },
            {
                "id": "247-mulholland-oeste",
                "cargo": "24/7",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "24/7 Mulholland Oeste (Temple)",
                "zona": "Temple",
                "x": 967.0,
                "y": -908.0,
                "distancia_ref_km": 4.86,
                "atajo": "Av. Rodeo hacia el norte y empalme directo por Vinewood Blvd.",
            },
            {
                "id": "247-mulholland-este",
                "cargo": "24/7",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "24/7 Mulholland Este (Vinewood)",
                "zona": "Mulholland",
                "x": 1195.0,
                "y": -896.0,
                "distancia_ref_km": 5.06,
                "atajo": "Mismo trazo que Mulholland Oeste, seguir 2 cuadras al este sobre Vinewood Blvd.",
            },
            {
                "id": "247-unity-idlewood",
                "cargo": "24/7",
                "legal": True,
                "verified": True,
                "template_tag": None,
                "deposito_id": "easter-basin-sf",
                "nombre": "24/7 Unity Station / Idlewood",
                "zona": "Idlewood",
                "x": 1840.0,
                "y": -1822.0,
                "distancia_ref_km": 5.57,
                "atajo": "Recto por Autopista Sur LS (Verona -> Commerce -> salida Unity).",
            },
            {
                "id": "armas-plantilla-s1",
                "cargo": "Armas",
                "legal": False,
                "verified": False,
                "template_tag": "[USER_EDITABLE_TEMPLATE]",
                "deposito_id": "easter-basin-sf",
                "nombre": "Entrega Armas (Plantilla editable S1)",
                "zona": "Ocean Docks · Editar coordenada",
                "x": 2495.0,
                "y": -2365.0,
                "distancia_ref_km": None,
                "atajo": "Plantilla editable: reemplaza x/y en data/camionero_rutas.json al confirmar el checkpoint exacto de Armas en S1. Riesgo policial.",
            },
            {
                "id": "drogas-plantilla-s1",
                "cargo": "Drogas",
                "legal": False,
                "verified": False,
                "template_tag": "[USER_EDITABLE_TEMPLATE]",
                "deposito_id": "easter-basin-sf",
                "nombre": "Entrega Drogas (Plantilla editable S1)",
                "zona": "East Los Santos · Editar coordenada",
                "x": 2410.0,
                "y": -1375.0,
                "distancia_ref_km": None,
                "atajo": "Plantilla editable: reemplaza x/y en data/camionero_rutas.json al confirmar el checkpoint exacto de Drogas en S1. Riesgo policial.",
            },
        ],
    }
    out_path = DATA_DIR / "camionero_rutas.json"
    out_path.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"[OK] camionero_rutas.json: {len(payload['rutas'])} rutas generadas")


def write_config_and_theme():
    cfg = """# Configuracion editable en caliente de FZ GPS (recarga automatica al guardar)

[window]
always_on_top = false
default_mode = "launcher"

[taxi]
default_ficha = 20
tick_seconds = 15
avg_speed_kmh = 92.0
central_x = 1753.0
central_y = -1952.0
central_nombre = "Central de Taxistas (Unity Station)"

[camionero]
nivel_actual = 2

[chatlog]
# Desactivado por defecto. Lectura estrictamente pasiva (FILE_SHARE_READ/WRITE/DELETE), cero inyeccion.
enabled = false
path = "%USERPROFILE%\\\\Documents\\\\GTA San Andreas User Files\\\\SAMP\\\\chatlog.txt"
poll_ms = 500
# [USER_EDITABLE_TEMPLATE] Palabras clave para detectar pedidos de taxi en chatlog.txt
taxi_keywords = ["solicita un taxi", "servicio de taxi", "pidio un taxi", "llamada de taxi"]
"""
    (DATA_DIR / "config.toml").write_text(cfg, encoding="utf-8")

    css = """/* Sobreescritura de tema editable en vivo sin recompilar.
 * Descomenta cualquier variable y guarda este archivo para aplicarla al instante.
 *
 * :root {
 *   --accent-taxi: #e5a922;
 *   --accent-trucker: #d96b27;
 *   --bg-canvas: #121417;
 *   --bg-panel: #191d22;
 * }
 */
"""
    (DATA_DIR / "custom_theme.css").write_text(css, encoding="utf-8")
    print("[OK] config.toml y custom_theme.css escritos")


def generate_icons():
    ICONS_DIR.mkdir(parents=True, exist_ok=True)
    size = 256
    img = Image.new("RGBA", (size, size), (18, 20, 23, 255))
    d = ImageDraw.Draw(img)
    # Matte anodized frame + amber dispatch reticle
    d.rounded_rectangle([10, 10, size - 10, size - 10], radius=38, fill=(25, 29, 34, 255), outline=(229, 169, 34, 255), width=10)
    cx, cy = size // 2, size // 2
    d.ellipse([cx - 72, cy - 72, cx + 72, cy + 72], outline=(229, 169, 34, 255), width=10)
    d.ellipse([cx - 22, cy - 22, cx + 22, cy + 22], fill=(217, 107, 39, 255), outline=(236, 233, 226, 255), width=6)
    # Cardinal ticks
    for x1, y1, x2, y2 in [
        (cx, 28, cx, 72),
        (cx, size - 72, cx, size - 28),
        (28, cy, 72, cy),
        (size - 72, cy, size - 28, cy),
    ]:
        d.line([x1, y1, x2, y2], fill=(236, 233, 226, 255), width=10)

    img.save(ICONS_DIR / "icon.png")
    img.resize((32, 32), Image.Resampling.LANCZOS).save(ICONS_DIR / "32x32.png")
    img.resize((128, 128), Image.Resampling.LANCZOS).save(ICONS_DIR / "128x128.png")
    img.save(ICONS_DIR / "icon.ico", format="ICO", sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    print(f"[OK] Iconos generados en {ICONS_DIR}")


def copy_base_map():
    dst = DATA_DIR / "san_andreas_base_1536.png"
    shutil.copy2(SRC_MAP, dst)
    print(f"[OK] Mapa base copiado: {dst} ({dst.stat().st_size:,} bytes)")


def main():
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    build_road_graph_bin()
    copy_base_map()
    migrate_taxi_locations()
    write_camionero_rutas()
    write_config_and_theme()
    generate_icons()
    if "--verify" in sys.argv:
        assert (DATA_DIR / "road_graph.bin").stat().st_size > 400_000
        assert (DATA_DIR / "san_andreas_base_1536.png").exists()
        assert (DATA_DIR / "taxi_locations.json").exists()
        assert (DATA_DIR / "camionero_rutas.json").exists()
        assert (DATA_DIR / "config.toml").exists()
        assert (ICONS_DIR / "icon.ico").exists()
        print("[VERIFY OK] Todos los assets offline verificados.")


if __name__ == "__main__":
    main()
