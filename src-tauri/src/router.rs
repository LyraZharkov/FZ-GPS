use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::time::Instant;

use crate::models::{GraphStats, RouteResult};

const GRID_DIM: usize = 60;
const WORLD_MIN: f32 = -3000.0;
const CELL_SIZE: f32 = 100.0;
const HEURISTIC_FACTOR: f32 = 0.85;

#[derive(Debug, Clone, Copy)]
pub struct RoadNode {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub area_id: u16,
    pub node_id: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct RoadEdge {
    pub target: u32,
    pub dist_m: f32,
    pub cost: f32,
}

pub struct RoadGraph {
    nodes: Vec<RoadNode>,
    offsets: Vec<u32>,
    edges: Vec<RoadEdge>,
    grid: Vec<Vec<u32>>,
}

#[derive(Debug, Clone, Copy)]
struct HeapEntry {
    f_score: f32,
    node: u32,
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node && self.f_score.to_bits() == other.f_score.to_bits()
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by f_score (reversed ordering for BinaryHeap)
        other
            .f_score
            .total_cmp(&self.f_score)
            .then_with(|| other.node.cmp(&self.node))
    }
}

#[inline]
fn cell_coord(val: f32) -> usize {
    let idx = ((val - WORLD_MIN) / CELL_SIZE).floor() as isize;
    idx.clamp(0, (GRID_DIM - 1) as isize) as usize
}

#[inline]
fn read_u16_le(bytes: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([bytes[off], bytes[off + 1]])
}

#[inline]
fn read_u32_le(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

#[inline]
fn read_f32_le(bytes: &[u8], off: usize) -> f32 {
    f32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

/// Estimates /ficha payout and tick count from travel time in seconds.
/// FenixZone S1 /ficha range is $2..=$50 per tick (default 15s).
pub fn estimar_ficha(tiempo_s: u32, ficha_price: u32, tick_seconds: u32) -> (u32, u32) {
    let clamped_ficha = ficha_price.clamp(2, 50);
    let tick = tick_seconds.max(1);
    let ticks = if tiempo_s == 0 {
        0
    } else {
        tiempo_s.div_ceil(tick)
    };
    (ticks.saturating_mul(clamped_ficha), ticks)
}

/// Computes realistic GTA SA / FenixZone travel time in seconds from road distance in meters.
pub fn estimar_tiempo_s(distancia_m: f32) -> u32 {
    if !distancia_m.is_finite() || distancia_m < 1.0 {
        return 0;
    }
    let speed_ms = if distancia_m < 2200.0 {
        25.5
    } else if distancia_m < 4500.0 {
        29.5
    } else {
        33.0
    };
    (distancia_m / speed_ms).round().max(1.0) as u32
}

impl RoadGraph {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 16 {
            return Err("road_graph.bin demasiado corto (< 16 bytes)".to_string());
        }
        if &bytes[0..4] != b"FZRG" {
            return Err("Encabezado invalido en road_graph.bin (se esperaba FZRG)".to_string());
        }
        let version = read_u32_le(bytes, 4);
        if version != 1 {
            return Err(format!("Version FZRG no soportada: {version}"));
        }
        let node_count = read_u32_le(bytes, 8) as usize;
        let edge_count = read_u32_le(bytes, 12) as usize;

        let nodes_bytes = node_count
            .checked_mul(16)
            .ok_or_else(|| "Desborde de node_count en road_graph.bin".to_string())?;
        let offsets_bytes = (node_count + 1)
            .checked_mul(4)
            .ok_or_else(|| "Desborde de offsets en road_graph.bin".to_string())?;
        let edges_bytes = edge_count
            .checked_mul(12)
            .ok_or_else(|| "Desborde de edge_count en road_graph.bin".to_string())?;
        let total_expected = 16usize
            .checked_add(nodes_bytes)
            .and_then(|v| v.checked_add(offsets_bytes))
            .and_then(|v| v.checked_add(edges_bytes))
            .ok_or_else(|| "Tamano total desbordado en road_graph.bin".to_string())?;

        if bytes.len() < total_expected {
            return Err(format!(
                "road_graph.bin truncado: {} bytes (esperados {})",
                bytes.len(),
                total_expected
            ));
        }

        let mut pos = 16usize;
        let mut nodes = Vec::with_capacity(node_count);
        let mut grid = vec![Vec::<u32>::new(); GRID_DIM * GRID_DIM];

        for idx in 0..node_count {
            let x = read_f32_le(bytes, pos);
            let y = read_f32_le(bytes, pos + 4);
            let z = read_f32_le(bytes, pos + 8);
            let area_id = read_u16_le(bytes, pos + 12);
            let node_id = read_u16_le(bytes, pos + 14);
            pos += 16;

            nodes.push(RoadNode {
                x,
                y,
                z,
                area_id,
                node_id,
            });
            let cx = cell_coord(x);
            let cy = cell_coord(y);
            grid[cy * GRID_DIM + cx].push(idx as u32);
        }

        let mut offsets = Vec::with_capacity(node_count + 1);
        let mut prev_off = 0u32;
        for idx in 0..=node_count {
            let off = read_u32_le(bytes, pos);
            pos += 4;
            if idx == 0 && off != 0 {
                return Err(format!("Offset inicial invalido en road_graph.bin: {off}"));
            }
            if off < prev_off || (off as usize) > edge_count {
                return Err(format!(
                    "Offsets no monotonicos o fuera de rango en road_graph.bin: idx={idx}, off={off}, prev={prev_off}, edges={edge_count}"
                ));
            }
            prev_off = off;
            offsets.push(off);
        }

        let mut edges = Vec::with_capacity(edge_count);
        for _ in 0..edge_count {
            let target = read_u32_le(bytes, pos);
            let dist_m = read_f32_le(bytes, pos + 4);
            let cost = read_f32_le(bytes, pos + 8);
            pos += 12;

            if (target as usize) >= node_count {
                return Err(format!(
                    "Arista apunta a nodo fuera de rango: {target} >= {node_count}"
                ));
            }
            edges.push(RoadEdge {
                target,
                dist_m,
                cost,
            });
        }

        Ok(Self {
            nodes,
            offsets,
            edges,
            grid,
        })
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn stats(&self) -> GraphStats {
        GraphStats {
            node_count: self.nodes.len(),
            edge_count: self.edges.len(),
        }
    }

    pub fn node(&self, idx: usize) -> Option<&RoadNode> {
        self.nodes.get(idx)
    }

    pub fn neighbors(&self, idx: usize) -> &[RoadEdge] {
        if idx + 1 >= self.offsets.len() {
            return &[];
        }
        let start = self.offsets[idx] as usize;
        let end = self.offsets[idx + 1] as usize;
        &self.edges[start..end]
    }

    pub fn find_node_by_key(&self, area_id: u16, node_id: u16) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| n.area_id == area_id && n.node_id == node_id)
    }

    pub fn edge_distance(&self, u: usize, v: usize) -> Option<f32> {
        let target = v as u32;
        self.neighbors(u)
            .iter()
            .find(|e| e.target == target)
            .map(|e| e.dist_m)
    }

    /// O(1) average exact nearest-node lookup using the 60x60 uniform spatial grid.
    pub fn nearest_node(&self, x: f32, y: f32) -> Option<(usize, f32)> {
        if self.nodes.is_empty() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let cx = cell_coord(x) as isize;
        let cy = cell_coord(y) as isize;
        let max_dim = GRID_DIM as isize;

        let mut best_idx: Option<usize> = None;
        let mut best_d2 = f32::INFINITY;

        for r in 0..=(GRID_DIM as isize) {
            if best_idx.is_some() {
                let min_possible = ((r - 1).max(0) as f32) * CELL_SIZE;
                if min_possible * min_possible > best_d2 {
                    break;
                }
            }

            let y_min = (cy - r).max(0);
            let y_max = (cy + r).min(max_dim - 1);
            let x_min = (cx - r).max(0);
            let x_max = (cx + r).min(max_dim - 1);

            for gy in y_min..=y_max {
                for gx in x_min..=x_max {
                    if r > 0 && gy > cy - r && gy < cy + r && gx > cx - r && gx < cx + r {
                        continue;
                    }
                    let bucket = &self.grid[(gy as usize) * GRID_DIM + (gx as usize)];
                    for &node_idx in bucket {
                        let n = &self.nodes[node_idx as usize];
                        let dx = n.x - x;
                        let dy = n.y - y;
                        let d2 = dx * dx + dy * dy;
                        if d2 < best_d2 {
                            best_d2 = d2;
                            best_idx = Some(node_idx as usize);
                        }
                    }
                }
            }
        }

        best_idx.map(|idx| (idx, best_d2.sqrt()))
    }

    pub fn compute_route(
        &self,
        ox: f32,
        oy: f32,
        dx: f32,
        dy: f32,
        ficha_price: u32,
        tick_seconds: u32,
    ) -> RouteResult {
        let t0 = Instant::now();
        let clamped_ficha = ficha_price.clamp(2, 50);

        let fallback = |visited: usize| -> RouteResult {
            let dist = (dx - ox).hypot(dy - oy);
            let tiempo_s = estimar_tiempo_s(dist);
            let (ficha_estimada, ticks) = estimar_ficha(tiempo_s, clamped_ficha, tick_seconds);
            RouteResult {
                ok: true,
                fallback_direct: true,
                distancia_m: (dist * 10.0).round() / 10.0,
                distancia_km: ((dist / 1000.0) * 100.0).round() / 100.0,
                tiempo_s,
                ficha_price: clamped_ficha,
                ficha_estimada,
                ticks,
                nodes_visited: visited,
                compute_ms: t0.elapsed().as_secs_f32() * 1000.0,
                points: vec![[ox, oy], [dx, dy]],
            }
        };

        let Some((start, snap_start)) = self.nearest_node(ox, oy) else {
            return fallback(0);
        };
        let Some((goal, snap_goal)) = self.nearest_node(dx, dy) else {
            return fallback(0);
        };

        if start == goal {
            let direct = (dx - ox).hypot(dy - oy);
            let tiempo_s = estimar_tiempo_s(direct);
            let (ficha_estimada, ticks) = estimar_ficha(tiempo_s, clamped_ficha, tick_seconds);
            return RouteResult {
                ok: true,
                fallback_direct: false,
                distancia_m: (direct * 10.0).round() / 10.0,
                distancia_km: ((direct / 1000.0) * 100.0).round() / 100.0,
                tiempo_s,
                ficha_price: clamped_ficha,
                ficha_estimada,
                ticks,
                nodes_visited: 1,
                compute_ms: t0.elapsed().as_secs_f32() * 1000.0,
                points: vec![[ox, oy], [dx, dy]],
            };
        }

        let n = self.nodes.len();
        let gx = self.nodes[goal].x;
        let gy = self.nodes[goal].y;

        let mut g_score = vec![f32::INFINITY; n];
        let mut came_from = vec![u32::MAX; n];
        let mut closed = vec![false; n];
        let mut heap = BinaryHeap::with_capacity(512);

        g_score[start] = 0.0;
        let h0 = (self.nodes[start].x - gx).hypot(self.nodes[start].y - gy) * HEURISTIC_FACTOR;
        heap.push(HeapEntry {
            f_score: h0,
            node: start as u32,
        });

        let mut visited = 0usize;
        let mut found = false;

        while let Some(HeapEntry { node: u_u32, .. }) = heap.pop() {
            let u = u_u32 as usize;
            if closed[u] {
                continue;
            }
            closed[u] = true;
            visited += 1;

            if u == goal {
                found = true;
                break;
            }

            let cur_g = g_score[u];
            let edge_start = self.offsets[u] as usize;
            let edge_end = self.offsets[u + 1] as usize;
            for edge in &self.edges[edge_start..edge_end] {
                let v = edge.target as usize;
                if closed[v] {
                    continue;
                }
                let tentative = cur_g + edge.cost;
                if tentative < g_score[v] {
                    g_score[v] = tentative;
                    came_from[v] = u_u32;
                    let vn = &self.nodes[v];
                    let h = (vn.x - gx).hypot(vn.y - gy) * HEURISTIC_FACTOR;
                    heap.push(HeapEntry {
                        f_score: tentative + h,
                        node: edge.target,
                    });
                }
            }
        }

        if !found {
            return fallback(visited);
        }

        let mut rev_nodes = Vec::with_capacity(128);
        let mut cur = goal;
        rev_nodes.push(cur);
        while cur != start {
            let prev = came_from[cur];
            if prev == u32::MAX {
                return fallback(visited);
            }
            cur = prev as usize;
            rev_nodes.push(cur);
        }
        rev_nodes.reverse();

        let mut road_dist_m = 0.0f32;
        for pair in rev_nodes.windows(2) {
            let u = pair[0];
            let v = pair[1];
            let seg = self.edge_distance(u, v).unwrap_or_else(|| {
                let nu = &self.nodes[u];
                let nv = &self.nodes[v];
                (nv.x - nu.x).hypot(nv.y - nu.y)
            });
            road_dist_m += seg;
        }

        let total_dist_m = road_dist_m;
        let tiempo_s = estimar_tiempo_s(total_dist_m);
        let (ficha_estimada, ticks) = estimar_ficha(tiempo_s, clamped_ficha, tick_seconds);

        let mut path = Vec::with_capacity(rev_nodes.len() + 2);
        if snap_start > 5.0 {
            path.push([ox, oy]);
        }
        for idx in &rev_nodes {
            let nd = &self.nodes[*idx];
            path.push([nd.x, nd.y]);
        }
        if snap_goal > 5.0 {
            path.push([dx, dy]);
        }

        RouteResult {
            ok: true,
            fallback_direct: false,
            distancia_m: (total_dist_m * 10.0).round() / 10.0,
            distancia_km: ((total_dist_m / 1000.0) * 100.0).round() / 100.0,
            tiempo_s,
            ficha_price: clamped_ficha,
            ficha_estimada,
            ticks,
            nodes_visited: visited,
            compute_ms: t0.elapsed().as_secs_f32() * 1000.0,
            points: path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_store::DEFAULT_ROAD_GRAPH_BYTES;

    #[test]
    fn loads_fzrg_graph_and_verifies_flint_tunnel() {
        let graph = RoadGraph::from_bytes(DEFAULT_ROAD_GRAPH_BYTES)
            .expect("road_graph.bin debe parsear correctamente");
        assert_eq!(graph.node_count(), 27_083);
        assert_eq!(graph.edge_count(), 55_786);

        let a = graph
            .find_node_by_key(18, 173)
            .expect("Nodo Flint Tunnel (18, 173) ausente");
        let b = graph
            .find_node_by_key(18, 171)
            .expect("Nodo Flint Tunnel (18, 171) ausente");

        let d_ab = graph
            .edge_distance(a, b)
            .expect("Enlace (18, 173) -> (18, 171) ausente");
        let d_ba = graph
            .edge_distance(b, a)
            .expect("Enlace (18, 171) -> (18, 173) ausente");
        assert!(
            (20.0..=28.0).contains(&d_ab),
            "Distancia Flint Tunnel inesperada: {d_ab} m"
        );
        assert!((d_ab - d_ba).abs() < 0.01);
    }

    #[test]
    fn routes_easter_basin_to_rodeo_and_ganton_accurately() {
        let graph = RoadGraph::from_bytes(DEFAULT_ROAD_GRAPH_BYTES).unwrap();

        // Easter Basin (-1561.1, 311.1) -> Rodeo Sur (458.5, -1508.2)
        let r_rodeo = graph.compute_route(-1561.1, 311.1, 458.5, -1508.2, 20, 15);
        assert!(r_rodeo.ok && !r_rodeo.fallback_direct);
        assert!(
            (3.9..=4.6).contains(&r_rodeo.distancia_km),
            "Distancia Easter Basin -> Rodeo Sur fuera de rango: {} km",
            r_rodeo.distancia_km
        );
        assert!(r_rodeo.points.len() > 20);

        // Easter Basin (-1561.1, 311.1) -> Ganton (2234.9, -1690.0)
        let r_ganton = graph.compute_route(-1561.1, 311.1, 2234.9, -1690.0, 20, 15);
        assert!(r_ganton.ok && !r_ganton.fallback_direct);
        assert!(
            (5.7..=6.5).contains(&r_ganton.distancia_km),
            "Distancia Easter Basin -> Ganton fuera de rango: {} km",
            r_ganton.distancia_km
        );
        assert!(r_ganton.points.len() > 30);
    }

    #[test]
    fn computes_ficha_estimates_correctly() {
        assert_eq!(estimar_ficha(0, 20, 15), (0, 0));
        assert_eq!(estimar_ficha(15, 20, 15), (20, 1));
        assert_eq!(estimar_ficha(16, 20, 15), (40, 2));
        assert_eq!(estimar_ficha(150, 25, 15), (250, 10));
        // Clamps out-of-range /ficha to 2..=50
        assert_eq!(estimar_ficha(30, 1, 15), (4, 2));
        assert_eq!(estimar_ficha(30, 99, 15), (100, 2));
    }

    #[test]
    fn rejects_non_monotonic_or_oob_offsets() {
        // 2 nodes, 1 edge, corrupt non-monotonic offsets [0, 1, 0]
        let mut buf = Vec::new();
        buf.extend_from_slice(b"FZRG");
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&2u32.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes());
        for i in 0..2u16 {
            buf.extend_from_slice(&0.0f32.to_le_bytes());
            buf.extend_from_slice(&0.0f32.to_le_bytes());
            buf.extend_from_slice(&0.0f32.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&i.to_le_bytes());
        }
        for off in [0u32, 1u32, 0u32] {
            buf.extend_from_slice(&off.to_le_bytes());
        }
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(&10.0f32.to_le_bytes());
        buf.extend_from_slice(&10.0f32.to_le_bytes());

        assert!(RoadGraph::from_bytes(&buf).is_err());
    }
}
