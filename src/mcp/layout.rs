use std::collections::{HashMap, VecDeque};

use egui::Pos2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutMode {
    Layered,
    Horizontal,
    Vertical,
    Grid,
    Manual,
}

impl LayoutMode {
    pub fn parse(s: Option<&str>) -> Self {
        match s.unwrap_or("layered").to_lowercase().as_str() {
            "horizontal" | "row" => Self::Horizontal,
            "vertical" | "column" => Self::Vertical,
            "grid" => Self::Grid,
            "manual" | "none" => Self::Manual,
            _ => Self::Layered,
        }
    }
}

pub struct LayoutNodeInput {
    pub ref_id: String,
    pub manual_pos: Option<Pos2>,
}

/// Computes clean, non-overlapping world-space center coordinates for a batch of nodes.
/// Respects explicit `manual_pos` when provided.
pub fn compute_layout(
    nodes: &[LayoutNodeInput],
    edges: &[(String, String)],
    mode: LayoutMode,
    origin: Pos2,
    spacing_x: f32,
    spacing_y: f32,
) -> HashMap<String, Pos2> {
    let mut positions: HashMap<String, Pos2> = HashMap::new();
    let n = nodes.len();
    if n == 0 {
        return positions;
    }

    let sx = spacing_x.max(120.0);
    let sy = spacing_y.max(110.0);

    match mode {
        LayoutMode::Manual => {
            for (idx, node) in nodes.iter().enumerate() {
                let pos = node
                    .manual_pos
                    .unwrap_or_else(|| Pos2::new(origin.x + (idx as f32) * sx, origin.y));
                positions.insert(node.ref_id.clone(), pos);
            }
        }
        LayoutMode::Horizontal => {
            for (idx, node) in nodes.iter().enumerate() {
                let pos = node
                    .manual_pos
                    .unwrap_or_else(|| Pos2::new(origin.x + (idx as f32) * sx, origin.y));
                positions.insert(node.ref_id.clone(), pos);
            }
        }
        LayoutMode::Vertical => {
            for (idx, node) in nodes.iter().enumerate() {
                let pos = node
                    .manual_pos
                    .unwrap_or_else(|| Pos2::new(origin.x, origin.y + (idx as f32) * sy));
                positions.insert(node.ref_id.clone(), pos);
            }
        }
        LayoutMode::Grid => {
            let cols = (n as f32).sqrt().ceil() as usize;
            let cols = cols.max(1);
            for (idx, node) in nodes.iter().enumerate() {
                let col = idx % cols;
                let row = idx / cols;
                let pos = node.manual_pos.unwrap_or_else(|| {
                    Pos2::new(origin.x + col as f32 * sx, origin.y + row as f32 * sy)
                });
                positions.insert(node.ref_id.clone(), pos);
            }
        }
        LayoutMode::Layered => {
            // Topological longest-path layering (left-to-right columns) with cycle safety
            let index_of: HashMap<&str, usize> = nodes
                .iter()
                .enumerate()
                .map(|(i, nd)| (nd.ref_id.as_str(), i))
                .collect();
            let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
            let mut in_deg: Vec<usize> = vec![0; n];

            for (u_id, v_id) in edges {
                if let (Some(&u), Some(&v)) =
                    (index_of.get(u_id.as_str()), index_of.get(v_id.as_str()))
                {
                    if u != v {
                        adj[u].push(v);
                        in_deg[v] += 1;
                    }
                }
            }

            let mut layer: Vec<usize> = vec![0; n];
            let mut queue: VecDeque<usize> = VecDeque::new();
            for (i, &deg) in in_deg.iter().enumerate() {
                if deg == 0 {
                    queue.push_back(i);
                }
            }

            let mut visited = vec![false; n];
            while let Some(u) = queue.pop_front() {
                visited[u] = true;
                for &v in &adj[u] {
                    layer[v] = layer[v].max(layer[u] + 1);
                    if in_deg[v] > 0 {
                        in_deg[v] -= 1;
                        if in_deg[v] == 0 {
                            queue.push_back(v);
                        }
                    }
                }
            }

            // Place any cyclic / disconnected remaining nodes cleanly
            let max_layer = layer.iter().copied().max().unwrap_or(0);
            for i in 0..n {
                if !visited[i] && layer[i] == 0 && !adj[i].is_empty() {
                    layer[i] = max_layer.min(i);
                }
            }

            // Group nodes by column (layer) and center vertically per column
            let mut columns: HashMap<usize, Vec<usize>> = HashMap::new();
            for (i, &l) in layer.iter().enumerate() {
                columns.entry(l).or_default().push(i);
            }

            let mut col_keys: Vec<usize> = columns.keys().copied().collect();
            col_keys.sort_unstable();

            for col_idx in col_keys {
                let members = &columns[&col_idx];
                let col_h = (members.len().saturating_sub(1) as f32) * sy;
                let top_y = origin.y - col_h * 0.5;
                for (row_idx, &node_i) in members.iter().enumerate() {
                    let nd = &nodes[node_i];
                    let pos = nd.manual_pos.unwrap_or_else(|| {
                        Pos2::new(
                            origin.x + col_idx as f32 * sx,
                            top_y + row_idx as f32 * sy,
                        )
                    });
                    positions.insert(nd.ref_id.clone(), pos);
                }
            }
        }
    }

    positions
}
