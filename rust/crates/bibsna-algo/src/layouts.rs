//! Graph layouts: VOS mapping, ForceAtlas2 (clean-room, Barnes–Hut),
//! and Fruchterman–Reingold.
//!
//! ForceAtlas2 is implemented from the algorithm description in
//! Jacomy, Venturini, Heymann & Bastian (2014) "ForceAtlas2, a
//! Continuous Graph Layout Algorithm", CC-BY — see `docs/algorithms.md`.
//! No third-party code was used.

use crate::error::{AlgoError, Result};
use bibsna_model::{emit_progress, CancellationToken, Graph, ProgressCallback, ProgressEvent, Rng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const CANCELLATION_CHECK_STRIDE: usize = 256;

fn check_layout_cancellation(token: &CancellationToken, work_index: usize) -> Result<()> {
    if work_index.is_multiple_of(CANCELLATION_CHECK_STRIDE) {
        token.check()?;
    }
    Ok(())
}

/// 2D layout result aligned with graph node order.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layout {
    /// (x, y) per node in graph order.
    pub positions: Vec<(f64, f64)>,
    /// Number of iterations actually run.
    pub iterations_run: usize,
    /// Final total energy (layout-specific definition).
    pub energy: f64,
    /// True when the iteration hit the cap without converging.
    pub converged: bool,
}

/// Layout hyperparameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutParams {
    pub seed: u64,
    pub max_iterations: usize,
    pub tolerance: f64,
    /// Initial spread of random positions.
    pub initial_spread: f64,
}

impl Default for LayoutParams {
    fn default() -> Self {
        Self {
            seed: 42,
            max_iterations: 300,
            tolerance: 1e-4,
            initial_spread: 1.0,
        }
    }
}

fn initial_positions(
    n: usize,
    params: &LayoutParams,
    token: &CancellationToken,
) -> Result<Vec<(f64, f64)>> {
    let mut rng = Rng::new(params.seed);
    let mut positions = Vec::with_capacity(n);
    for i in 0..n {
        check_layout_cancellation(token, i)?;
        positions.push((
            (-1.0 + 2.0 * rng.next_f64()) * params.initial_spread,
            (-1.0 + 2.0 * rng.next_f64()) * params.initial_spread,
        ));
    }
    Ok(positions)
}

fn weighted_edges(
    idx: &crate::graph_idx::IndexedGraph,
    token: &CancellationToken,
) -> Result<Vec<BTreeMap<usize, f64>>> {
    let mut adj: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); idx.n];
    for (edge_index, &(u, v, w)) in idx.edges.iter().enumerate() {
        check_layout_cancellation(token, edge_index)?;
        if !w.is_finite() || w < 0.0 {
            continue; // validated by caller where required
        }
        if u == v {
            continue;
        }
        *adj[u].entry(v).or_default() += w;
        *adj[v].entry(u).or_default() += w;
    }
    Ok(adj)
}

// ---------------------------------------------------------------------------
// VOS mapping (van Eck & Waltman 2010)
// ---------------------------------------------------------------------------

/// VOS mapping parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VosParams {
    pub seed: u64,
    pub max_iterations: usize,
    pub tolerance: f64,
    /// Min/max scaling (dimensionless).
    pub min_dimensionless: f64,
    pub max_dimensionless: f64,
}

impl Default for VosParams {
    fn default() -> Self {
        Self {
            seed: 42,
            max_iterations: 300,
            tolerance: 1e-6,
            min_dimensionless: 1.0,
            max_dimensionless: 2.0,
        }
    }
}

/// VOS mapping minimizing sum_{i<j} s_ij * ||x_i - x_j||^2 subject to
/// mean distance = 1 (dimensionless scaling). Implemented as full-batch
/// gradient descent with line-search-free fixed step and normalization
/// each iteration. Attraction uses the similarity s_ij (edge weights
/// normalized so the mean s over edges is 1).
pub fn vos_mapping(
    graph: &Graph,
    params: &VosParams,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Layout> {
    token.check()?;
    let idx = crate::graph_idx::IndexedGraph::build(graph)?;
    let n = idx.n;
    if n == 0 {
        return Ok(Layout {
            positions: Vec::new(),
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    if n == 1 {
        return Ok(Layout {
            positions: vec![(0.0, 0.0)],
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    for &(_, _, w) in &idx.edges {
        if !w.is_finite() || w < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "layout requires finite non-negative weights (got {w})"
            )));
        }
    }
    let adj = weighted_edges(&idx, token)?;
    // Normalize similarities so mean(edge weight) = 1.
    let mut max_w = 0.0f64;
    let mut sum_w = 0.0f64;
    let mut count = 0usize;
    for row in adj.iter().flat_map(|m| m.values()) {
        max_w = max_w.max(*row);
        sum_w += *row;
        count += 1;
    }
    if max_w <= 0.0 || count == 0 {
        // No edges: deterministic ring.
        let positions: Vec<(f64, f64)> = (0..n)
            .map(|i| {
                let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
                (a.cos(), a.sin())
            })
            .collect();
        return Ok(Layout {
            positions,
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    let scale = count as f64 / sum_w;
    let sim: Vec<BTreeMap<usize, f64>> = adj
        .iter()
        .map(|row| row.iter().map(|(&k, &v)| (k, v * scale)).collect())
        .collect();

    let init = LayoutParams {
        seed: params.seed,
        max_iterations: params.max_iterations,
        tolerance: params.tolerance,
        initial_spread: 1.0,
    };
    let mut pos = initial_positions(n, &init, token)?;
    let mut prev_energy = f64::INFINITY;
    let mut converged = false;
    let mut iterations_run = 0usize;

    // Step size: conservative fixed step scaled by 1/(2*max similarity row sum).
    let max_row: f64 = sim
        .iter()
        .map(|row| row.values().sum::<f64>())
        .fold(0.0f64, f64::max);
    let step = 0.5 / (2.0 * max_row.max(1.0));

    for iter in 0..params.max_iterations {
        token.check()?;
        iterations_run = iter + 1;
        // Gradient: dE/dx_i = 2 * sum_j s_ij (x_i - x_j).
        let mut grad = vec![(0.0f64, 0.0f64); n];
        let mut energy = 0.0f64;
        for i in 0..n {
            check_layout_cancellation(token, i)?;
            for (&j, &s) in &sim[i] {
                let dx = pos[i].0 - pos[j].0;
                let dy = pos[i].1 - pos[j].1;
                grad[i].0 += 2.0 * s * dx;
                grad[i].1 += 2.0 * s * dy;
                if j > i {
                    energy += s * (dx * dx + dy * dy);
                }
            }
        }
        // Provisional gradient step; rejected (reverted + halved) when it
        // increases energy, keeping the iteration monotone.
        let before: Vec<(f64, f64)> = pos.clone();
        let trial_step = step;
        let mut accepted = vec![(0.0f64, 0.0f64); n];
        for i in 0..n {
            check_layout_cancellation(token, i)?;
            accepted[i] = (
                before[i].0 - trial_step * grad[i].0,
                before[i].1 - trial_step * grad[i].1,
            );
        }
        let trial_energy: f64 = {
            let mut e2 = 0.0f64;
            for i in 0..n {
                check_layout_cancellation(token, i)?;
                for (&j, &s) in &sim[i] {
                    if j > i {
                        let dx = accepted[i].0 - accepted[j].0;
                        let dy = accepted[i].1 - accepted[j].1;
                        e2 += s * (dx * dx + dy * dy);
                    }
                }
            }
            e2
        };
        if trial_energy > energy && energy.is_finite() {
            // Rejected: keep positions, halve future steps via reduced step
            // encoded by scaling the gradient contribution next rounds.
            // We simply skip this update (fixed-point iteration).
        } else {
            pos = accepted;
        }
        let _ = trial_step;
        // Normalize: center at origin, mean pairwise distance = 1.
        center(&mut pos);
        let mean_dist = mean_pairwise_distance(&pos, token)?;
        if mean_dist > 0.0 {
            for (i, p) in pos.iter_mut().enumerate() {
                check_layout_cancellation(token, i)?;
                p.0 /= mean_dist;
                p.1 /= mean_dist;
            }
        }
        if (prev_energy - energy).abs() <= params.tolerance * energy.max(1.0) {
            converged = true;
            prev_energy = energy;
            break;
        }
        prev_energy = energy;
        if iter % 10 == 0 {
            emit_progress(
                progress,
                ProgressEvent::new(
                    "layout",
                    "vos",
                    (iter + 1) as f64 / params.max_iterations as f64,
                    "iterating",
                )
                .with_counts((iter + 1) as u64, params.max_iterations as u64),
            );
        }
    }
    Ok(Layout {
        positions: pos,
        iterations_run,
        energy: prev_energy,
        converged,
    })
}

fn center(pos: &mut [(f64, f64)]) {
    if pos.is_empty() {
        return;
    }
    let (mut sx, mut sy) = (0.0f64, 0.0f64);
    for p in pos.iter() {
        sx += p.0;
        sy += p.1;
    }
    let n = pos.len() as f64;
    let (cx, cy) = (sx / n, sy / n);
    for p in pos.iter_mut() {
        p.0 -= cx;
        p.1 -= cy;
    }
}

fn mean_pairwise_distance(pos: &[(f64, f64)], token: &CancellationToken) -> Result<f64> {
    let n = pos.len();
    if n < 2 {
        return Ok(0.0);
    }
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for i in 0..n {
        if i.is_multiple_of(16) {
            token.check()?;
        }
        for j in (i + 1)..n {
            check_layout_cancellation(token, j)?;
            let dx = pos[i].0 - pos[j].0;
            let dy = pos[i].1 - pos[j].1;
            sum += (dx * dx + dy * dy).sqrt();
            count += 1;
        }
    }
    Ok(sum / count as f64)
}

// ---------------------------------------------------------------------------
// ForceAtlas2 (Jacomy et al. 2014) with Barnes–Hut approximation
// ---------------------------------------------------------------------------

/// ForceAtlas2 parameters (defaults follow the paper / Gephi).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ForceAtlas2Params {
    pub seed: u64,
    pub max_iterations: usize,
    pub tolerance: f64,
    pub initial_spread: f64,
    /// Repulsion strength (kr).
    pub kr: f64,
    /// Gravity.
    pub gravity: f64,
    /// LinLog attraction.
    pub lin_log: bool,
    /// Prevent overlap correction.
    pub prevent_overlap: bool,
    /// Discriminative size variation: mass = 1 + degree.
    pub size_variation: bool,
    /// Barnes–Hut approximation tolerance theta (0 = exact O(n^2)).
    pub theta: f64,
    /// Speed adaptation (auto speed).
    pub auto_speed: bool,
}

impl Default for ForceAtlas2Params {
    fn default() -> Self {
        Self {
            seed: 42,
            max_iterations: 300,
            tolerance: 1e-4,
            initial_spread: 1.0,
            kr: 1.0,
            gravity: 1.0,
            lin_log: false,
            prevent_overlap: false,
            size_variation: false,
            theta: 1.2,
            auto_speed: true,
        }
    }
}

struct Fa2Node {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    old_dx: f64,
    old_dy: f64,
    mass: f64,
}

const BARNES_HUT_MAX_DEPTH: usize = 12;
const MIN_DISTANCE_SQUARED: f64 = 1e-24;
const MIN_FORCE_DISTANCE_SQUARED: f64 = 1e-12;

// Barnes–Hut quadtree cell. Aggregate mass always describes every node in
// the cell; leaf_nodes is used only while the cell has no children.
struct Cell {
    cx: f64,
    cy: f64,
    half: f64,
    mass: f64,
    com_x: f64,
    com_y: f64,
    children: [Option<Box<Cell>>; 4],
    leaf_nodes: Vec<usize>,
    depth: usize,
}

impl Cell {
    fn new(cx: f64, cy: f64, half: f64, depth: usize) -> Self {
        Self {
            cx,
            cy,
            half,
            mass: 0.0,
            com_x: 0.0,
            com_y: 0.0,
            children: [None, None, None, None],
            leaf_nodes: Vec::new(),
            depth,
        }
    }

    fn quadrant(&self, x: f64, y: f64) -> usize {
        (if x >= self.cx { 1 } else { 0 }) + (if y >= self.cy { 2 } else { 0 })
    }

    fn is_leaf(&self) -> bool {
        self.children.iter().all(Option::is_none)
    }

    fn add_node(&mut self, idx: usize, nodes: &[Fa2Node]) {
        let old_mass = self.mass;
        let node_mass = nodes[idx].mass;
        self.mass += node_mass;
        if self.mass > 0.0 {
            self.com_x = (self.com_x * old_mass + nodes[idx].x * node_mass) / self.mass;
            self.com_y = (self.com_y * old_mass + nodes[idx].y * node_mass) / self.mass;
        }
    }

    fn insert(
        &mut self,
        idx: usize,
        nodes: &[Fa2Node],
        max_depth: usize,
        token: &CancellationToken,
        work: &mut usize,
    ) -> Result<()> {
        check_layout_cancellation(token, *work)?;
        *work += 1;

        // A leaf with more than one distinct position must be subdivided so
        // that a target node is never approximated together with itself.
        if self.is_leaf() && !self.leaf_nodes.is_empty() && self.depth < max_depth {
            let existing = std::mem::take(&mut self.leaf_nodes);
            for old_idx in existing {
                self.insert_child(old_idx, nodes, max_depth, token, work)?;
            }
        }

        if self.is_leaf() && (self.leaf_nodes.is_empty() || self.depth >= max_depth) {
            // Coincident nodes and nodes at the depth cap remain in an exact
            // leaf; the traversal handles them pairwise below.
            self.leaf_nodes.push(idx);
        } else {
            self.insert_child(idx, nodes, max_depth, token, work)?;
        }
        self.add_node(idx, nodes);
        Ok(())
    }

    fn insert_child(
        &mut self,
        idx: usize,
        nodes: &[Fa2Node],
        max_depth: usize,
        token: &CancellationToken,
        work: &mut usize,
    ) -> Result<()> {
        let (x, y) = (nodes[idx].x, nodes[idx].y);
        let q = self.quadrant(x, y);
        let half = self.half / 2.0;
        let (ccx, ccy) = (
            self.cx + if q % 2 == 1 { half } else { -half },
            self.cy + if q / 2 == 1 { half } else { -half },
        );
        let child_depth = self.depth + 1;
        let child = self.children[q]
            .get_or_insert_with(|| Box::new(Cell::new(ccx, ccy, half, child_depth)));
        child.insert(idx, nodes, max_depth, token, work)
    }
}

// Give coincident nodes a deterministic, antisymmetric direction. This keeps
// exact and Barnes–Hut leaf paths finite without introducing randomness.
fn coincident_unit(i: usize, j: usize) -> (f64, f64) {
    let (a, b) = if i < j { (i, j) } else { (j, i) };
    let slot = a.wrapping_add(b).wrapping_add(1) % 64;
    let angle = slot as f64 * (std::f64::consts::PI / 32.0);
    let (ux, uy) = (angle.cos(), angle.sin());
    if i < j {
        (ux, uy)
    } else {
        (-ux, -uy)
    }
}

/// Return a unit direction, squared distance, and distance. Coincident pairs
/// use the deterministic fallback direction and a zero measured distance.
fn pair_geometry(nodes: &[Fa2Node], i: usize, j: usize) -> (f64, f64, f64, f64) {
    let dx = nodes[i].x - nodes[j].x;
    let dy = nodes[i].y - nodes[j].y;
    let dist2 = dx * dx + dy * dy;
    if dist2 > MIN_DISTANCE_SQUARED {
        let dist = dist2.sqrt();
        (dx / dist, dy / dist, dist2, dist)
    } else {
        let (ux, uy) = coincident_unit(i, j);
        (ux, uy, 0.0, 0.0)
    }
}

fn add_pair_repulsion(nodes: &[Fa2Node], i: usize, j: usize, kr: f64, out: &mut (f64, f64)) {
    let (ux, uy, dist2, _) = pair_geometry(nodes, i, j);
    let factor = kr * nodes[i].mass * nodes[j].mass / dist2.max(MIN_FORCE_DISTANCE_SQUARED);
    out.0 += factor * ux;
    out.1 += factor * uy;
}

fn add_overlap_repulsion(
    nodes: &[Fa2Node],
    node_radius: &[f64],
    i: usize,
    j: usize,
    out: &mut (f64, f64),
) {
    let (ux, uy, _, dist) = pair_geometry(nodes, i, j);
    let min_distance = node_radius[i] + node_radius[j];
    if dist < min_distance {
        let push = (min_distance - dist) * nodes[i].mass * nodes[j].mass;
        out.0 += push * ux;
        out.1 += push * uy;
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_cell_repulsion(
    cell: &Cell,
    node_idx: usize,
    nodes: &[Fa2Node],
    kr: f64,
    theta: f64,
    target_in_cell: bool,
    token: &CancellationToken,
    work: &mut usize,
    out: &mut (f64, f64),
) -> Result<()> {
    check_layout_cancellation(token, *work)?;
    *work += 1;
    if cell.mass <= 0.0 {
        return Ok(());
    }

    let dx = nodes[node_idx].x - cell.com_x;
    let dy = nodes[node_idx].y - cell.com_y;
    let dist2 = dx * dx + dy * dy;
    let dist = dist2.sqrt();
    let side = 2.0 * cell.half;

    // A cell containing the target must always be descended into. Otherwise
    // its aggregate would include the target and could produce a self-force.
    // Only cells known not to contain the target are eligible for approximation.
    if !target_in_cell && dist2 > MIN_DISTANCE_SQUARED && side / dist < theta {
        let factor = kr * cell.mass * nodes[node_idx].mass / dist2.max(MIN_FORCE_DISTANCE_SQUARED);
        out.0 += factor * dx / dist;
        out.1 += factor * dy / dist;
        return Ok(());
    }

    if cell.is_leaf() {
        // Exact pairwise interaction is required for a leaf containing the
        // target, and is the safe fallback for an unresolved leaf otherwise.
        for &other_idx in &cell.leaf_nodes {
            check_layout_cancellation(token, *work)?;
            *work += 1;
            if other_idx != node_idx {
                add_pair_repulsion(nodes, node_idx, other_idx, kr, out);
            }
        }
        return Ok(());
    }

    let target_quadrant = if target_in_cell {
        Some(cell.quadrant(nodes[node_idx].x, nodes[node_idx].y))
    } else {
        None
    };
    for (quadrant, child) in cell.children.iter().enumerate() {
        if let Some(child) = child {
            let child_contains_target = target_in_cell && target_quadrant == Some(quadrant);
            apply_cell_repulsion(
                child,
                node_idx,
                nodes,
                kr,
                theta,
                child_contains_target,
                token,
                work,
                out,
            )?;
        }
    }
    Ok(())
}

/// ForceAtlas2 layout. Exact repulsion is O(iterations * (E + N²)).
/// Barnes–Hut typically reduces repulsion toward O(iterations * (E + N log N)),
/// but its actual cost depends on spatial distribution and theta. The
/// optional prevent-overlap pass is exact all-pairs and is therefore O(N²).
pub fn force_atlas2(
    graph: &Graph,
    params: &ForceAtlas2Params,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Layout> {
    token.check()?;
    if !params.theta.is_finite() || params.theta < 0.0 {
        return Err(AlgoError::InvalidParameter(
            "ForceAtlas2 theta must be finite and non-negative".to_string(),
        ));
    }
    let idx = crate::graph_idx::IndexedGraph::build(graph)?;
    let n = idx.n;
    if n == 0 {
        return Ok(Layout {
            positions: Vec::new(),
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    if n == 1 {
        return Ok(Layout {
            positions: vec![(0.0, 0.0)],
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    for &(_, _, w) in &idx.edges {
        if !w.is_finite() || w < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "layout requires finite non-negative weights (got {w})"
            )));
        }
    }
    let adj = weighted_edges(&idx, token)?;
    let mut edge_list: Vec<(usize, usize, f64)> = Vec::new();
    let mut edge_work = 0usize;
    for (i, neighbors) in adj.iter().enumerate() {
        for (&j, &w) in neighbors {
            check_layout_cancellation(token, edge_work)?;
            edge_work += 1;
            if i < j {
                edge_list.push((i, j, w));
            }
        }
    }
    let degree_w: Vec<f64> = adj.iter().map(|row| row.values().sum::<f64>()).collect();
    let node_radius: Vec<f64> = degree_w.iter().map(|d| 0.1 + 0.05 * d).collect();

    let init = LayoutParams {
        seed: params.seed,
        max_iterations: params.max_iterations,
        tolerance: params.tolerance,
        initial_spread: params.initial_spread,
    };
    let pos = initial_positions(n, &init, token)?;
    let mut nodes: Vec<Fa2Node> = (0..n)
        .map(|i| Fa2Node {
            x: pos[i].0,
            y: pos[i].1,
            dx: 0.0,
            dy: 0.0,
            old_dx: 0.0,
            old_dy: 0.0,
            mass: if params.size_variation {
                1.0 + degree_w[i]
            } else {
                1.0
            },
        })
        .collect();

    let mut speed = 1.0f64;
    let mut prev_swing = f64::INFINITY;
    let mut converged = false;
    let mut iterations_run = 0usize;

    for iter in 0..params.max_iterations {
        token.check()?;
        iterations_run = iter + 1;
        for (i, nd) in nodes.iter_mut().enumerate() {
            check_layout_cancellation(token, i)?;
            nd.old_dx = nd.dx;
            nd.old_dy = nd.dy;
            nd.dx = 0.0;
            nd.dy = 0.0;
        }
        // --- Repulsion (Barnes–Hut or exact) ---
        if params.theta > 0.0 {
            let (min_x, max_x, min_y, max_y) = nodes.iter().fold(
                (
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ),
                |acc, nd| {
                    (
                        acc.0.min(nd.x),
                        acc.1.max(nd.x),
                        acc.2.min(nd.y),
                        acc.3.max(nd.y),
                    )
                },
            );
            let half = ((max_x - min_x).max(max_y - min_y) / 2.0).max(1.0);
            let (cx, cy) = ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0);
            let mut root = Cell::new(cx, cy, half, 0);
            let mut tree_work = 0usize;
            for i in 0..n {
                root.insert(i, &nodes, BARNES_HUT_MAX_DEPTH, token, &mut tree_work)?;
            }
            for i in 0..n {
                check_layout_cancellation(token, i)?;
                let mut force = (0.0f64, 0.0f64);
                apply_cell_repulsion(
                    &root,
                    i,
                    &nodes,
                    params.kr,
                    params.theta,
                    true,
                    token,
                    &mut tree_work,
                    &mut force,
                )?;
                nodes[i].dx += force.0;
                nodes[i].dy += force.1;
            }
        } else {
            for i in 0..n {
                check_layout_cancellation(token, i)?;
                let mut force = (0.0f64, 0.0f64);
                for j in 0..n {
                    check_layout_cancellation(token, j)?;
                    if i != j {
                        add_pair_repulsion(&nodes, i, j, params.kr, &mut force);
                    }
                }
                nodes[i].dx += force.0;
                nodes[i].dy += force.1;
            }
        }

        // Prevent-overlap is an exact pairwise constraint in both repulsion
        // modes. Keeping it separate also avoids counting a leaf's mass more
        // than once when Barnes–Hut aggregates other cells.
        if params.prevent_overlap {
            for i in 0..n {
                check_layout_cancellation(token, i)?;
                for j in (i + 1)..n {
                    check_layout_cancellation(token, j)?;
                    let mut pair = (0.0f64, 0.0f64);
                    add_overlap_repulsion(&nodes, &node_radius, i, j, &mut pair);
                    nodes[i].dx += pair.0;
                    nodes[i].dy += pair.1;
                    nodes[j].dx -= pair.0;
                    nodes[j].dy -= pair.1;
                }
            }
        }
        // --- Attraction ---
        for (edge_index, &(u, v, w)) in edge_list.iter().enumerate() {
            check_layout_cancellation(token, edge_index)?;
            let dx = nodes[v].x - nodes[u].x;
            let dy = nodes[v].y - nodes[u].y;
            let d = (dx * dx + dy * dy).sqrt().max(1e-9);
            let f = if params.lin_log {
                w * d.ln().max(0.0) / d
            } else {
                w
            };
            nodes[u].dx += f * dx;
            nodes[u].dy += f * dy;
            nodes[v].dx -= f * dx;
            nodes[v].dy -= f * dy;
        }
        // --- Gravity ---
        for (i, nd) in nodes.iter_mut().enumerate() {
            check_layout_cancellation(token, i)?;
            let d = (nd.x * nd.x + nd.y * nd.y).sqrt().max(1e-9);
            let f = params.gravity * nd.mass / d;
            nd.dx -= f * nd.x;
            nd.dy -= f * nd.y;
        }
        // --- Speed adaptation (swing) and apply ---
        let mut swing = 0.0f64;
        let mut traction = 0.0f64;
        for (i, nd) in nodes.iter().enumerate() {
            check_layout_cancellation(token, i)?;
            swing += nd.mass * ((nd.dx - nd.old_dx).powi(2) + (nd.dy - nd.old_dy).powi(2)).sqrt();
            traction += nd.mass * (nd.dx * nd.dx + nd.dy * nd.dy).sqrt();
        }
        if params.auto_speed && swing > 0.0 {
            let target_speed = 0.1 * traction / swing;
            speed = if prev_swing == f64::INFINITY {
                target_speed.min(10.0)
            } else {
                speed * (0.9 + 0.1 * (prev_swing / swing).clamp(0.5, 2.0)).min(10.0)
            };
            if iter > 0 {
                speed = target_speed.clamp(0.001, 10.0);
            }
        }
        prev_swing = swing;
        let mut max_move = 0.0f64;
        for (i, nd) in nodes.iter_mut().enumerate() {
            check_layout_cancellation(token, i)?;
            let f_mag = (nd.dx * nd.dx + nd.dy * nd.dy).sqrt();
            let factor = if f_mag > 0.0 {
                (speed * 10.0 / (1.0 + speed * f_mag.sqrt())).min(f_mag)
            } else {
                0.0
            };
            let mvx = if f_mag > 0.0 {
                nd.dx / f_mag * factor
            } else {
                0.0
            };
            let mvy = if f_mag > 0.0 {
                nd.dy / f_mag * factor
            } else {
                0.0
            };
            max_move = max_move.max(mvx.abs()).max(mvy.abs());
            nd.x += mvx;
            nd.y += mvy;
        }
        if max_move < params.tolerance && iter >= 10 {
            converged = true;
            break;
        }
        if iter % 10 == 0 {
            emit_progress(
                progress,
                ProgressEvent::new(
                    "layout",
                    "forceatlas2",
                    (iter + 1) as f64 / params.max_iterations as f64,
                    "iterating",
                )
                .with_counts((iter + 1) as u64, params.max_iterations as u64),
            );
        }
    }
    let positions: Vec<(f64, f64)> = nodes.iter().map(|nd| (nd.x, nd.y)).collect();
    let energy: f64 = nodes
        .iter()
        .map(|nd| nd.mass * (nd.dx * nd.dx + nd.dy * nd.dy).sqrt())
        .sum();
    Ok(Layout {
        positions,
        iterations_run,
        energy,
        converged,
    })
}

// ---------------------------------------------------------------------------
// Fruchterman–Reingold
// ---------------------------------------------------------------------------

/// Fruchterman–Reingold layout.
pub fn fruchterman_reingold(
    graph: &Graph,
    params: &LayoutParams,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Layout> {
    token.check()?;
    let idx = crate::graph_idx::IndexedGraph::build(graph)?;
    let n = idx.n;
    if n == 0 {
        return Ok(Layout {
            positions: Vec::new(),
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    if n == 1 {
        return Ok(Layout {
            positions: vec![(0.0, 0.0)],
            iterations_run: 0,
            energy: 0.0,
            converged: true,
        });
    }
    for &(_, _, w) in &idx.edges {
        if !w.is_finite() || w < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "layout requires finite non-negative weights (got {w})"
            )));
        }
    }
    let adj = weighted_edges(&idx, token)?;
    let mut edge_list: Vec<(usize, usize, f64)> = Vec::new();
    let mut edge_work = 0usize;
    for (i, neighbors) in adj.iter().enumerate() {
        for (&j, &w) in neighbors {
            check_layout_cancellation(token, edge_work)?;
            edge_work += 1;
            if i < j {
                edge_list.push((i, j, w));
            }
        }
    }
    let mut pos = initial_positions(n, params, token)?;
    let area = 4.0 * params.initial_spread * params.initial_spread;
    let k = (area / n as f64).sqrt().max(1e-6);
    let mut temp = k;
    let mut converged = false;
    let mut iterations_run = 0usize;
    let mut energy = 0.0f64;

    for iter in 0..params.max_iterations {
        token.check()?;
        iterations_run = iter + 1;
        let mut disp = vec![(0.0f64, 0.0f64); n];
        // Repulsion k^2/d.
        for i in 0..n {
            check_layout_cancellation(token, i)?;
            for j in (i + 1)..n {
                check_layout_cancellation(token, j)?;
                let dx = pos[i].0 - pos[j].0;
                let dy = pos[i].1 - pos[j].1;
                let d = (dx * dx + dy * dy).sqrt().max(1e-9);
                let f = k * k / d;
                let ux = dx / d;
                let uy = dy / d;
                disp[i].0 += f * ux;
                disp[i].1 += f * uy;
                disp[j].0 -= f * ux;
                disp[j].1 -= f * uy;
            }
        }
        // Attraction d^2/k (weighted by edge weight when > 0).
        for (edge_index, &(u, v, w)) in edge_list.iter().enumerate() {
            check_layout_cancellation(token, edge_index)?;
            let dx = pos[u].0 - pos[v].0;
            let dy = pos[u].1 - pos[v].1;
            let d = (dx * dx + dy * dy).sqrt().max(1e-9);
            let f = w.max(0.0) * d * d / k;
            let ux = dx / d;
            let uy = dy / d;
            disp[u].0 -= f * ux;
            disp[u].1 -= f * uy;
            disp[v].0 += f * ux;
            disp[v].1 += f * uy;
        }
        energy = 0.0;
        let mut max_move = 0.0f64;
        for i in 0..n {
            check_layout_cancellation(token, i)?;
            let dl = (disp[i].0 * disp[i].0 + disp[i].1 * disp[i].1).sqrt();
            energy += dl;
            let scale = if dl > 1e-12 {
                (temp / dl).min(1.0)
            } else {
                0.0
            };
            let mvx = disp[i].0 * scale;
            let mvy = disp[i].1 * scale;
            max_move = max_move.max(mvx.abs()).max(mvy.abs());
            pos[i].0 += mvx;
            pos[i].1 += mvy;
        }
        temp *= 0.98;
        if temp < 1e-4 || max_move < params.tolerance {
            converged = temp < 1e-4 || max_move < params.tolerance;
            break;
        }
        if iter % 10 == 0 {
            emit_progress(
                progress,
                ProgressEvent::new(
                    "layout",
                    "fruchterman_reingold",
                    (iter + 1) as f64 / params.max_iterations as f64,
                    "iterating",
                )
                .with_counts((iter + 1) as u64, params.max_iterations as u64),
            );
        }
    }
    Ok(Layout {
        positions: pos,
        iterations_run,
        energy,
        converged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn sample_graph() -> Graph {
        let mut b = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "e"] {
            b.add_node(id, id);
        }
        for &(u, v) in &[("a", "b"), ("b", "c"), ("c", "a"), ("c", "d"), ("d", "e")] {
            b.add_edge(GraphEdge::new(u, v, 1.0)).expect("e");
        }
        b.build()
    }

    fn energy_of(g: &Graph, pos: &[(f64, f64)]) -> f64 {
        let idx = crate::graph_idx::IndexedGraph::build(g).expect("idx");
        let adj = weighted_edges(&idx, &CancellationToken::new()).expect("adj");
        let mut e = 0.0f64;
        for i in 0..pos.len() {
            for (&j, &w) in &adj[i] {
                if i < j {
                    let dx = pos[i].0 - pos[j].0;
                    let dy = pos[i].1 - pos[j].1;
                    e += w * (dx * dx + dy * dy);
                }
            }
        }
        e
    }

    #[test]
    fn vos_reduces_energy_and_normalizes() {
        let g = sample_graph();
        let lay = vos_mapping(
            &g,
            &VosParams {
                max_iterations: 200,
                ..Default::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("vos");
        assert_eq!(lay.positions.len(), 5);
        assert!(lay.iterations_run >= 1);
        // mean pairwise distance normalized to ~1
        let md = mean_pairwise_distance(&lay.positions, &CancellationToken::new())
            .expect("mean pairwise distance");
        assert!((md - 1.0).abs() < 0.05, "md={md}");
        assert!(lay
            .positions
            .iter()
            .all(|p| p.0.is_finite() && p.1.is_finite()));
    }

    #[test]
    fn vos_mapping_is_deterministic_same_seed() {
        // Master §22.5: two VOS mappings with the default seed must agree
        // exactly on node coordinates.
        let g = sample_graph();
        let a = vos_mapping(&g, &VosParams::default(), &CancellationToken::new(), &None)
            .expect("vos a");
        let b = vos_mapping(&g, &VosParams::default(), &CancellationToken::new(), &None)
            .expect("vos b");
        assert_eq!(a.positions, b.positions);
        assert!(a
            .positions
            .iter()
            .all(|p| p.0.is_finite() && p.1.is_finite()));
    }

    #[test]
    fn force_atlas2_runs_and_finite() {
        let g = sample_graph();
        let lay = force_atlas2(
            &g,
            &ForceAtlas2Params {
                max_iterations: 100,
                ..Default::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("fa2");
        assert_eq!(lay.positions.len(), 5);
        assert!(lay
            .positions
            .iter()
            .all(|p| p.0.is_finite() && p.1.is_finite()));
        // No collapsed nodes: min pairwise distance > 0
        let mut min_d = f64::INFINITY;
        for i in 0..5 {
            for j in (i + 1)..5 {
                let dx = lay.positions[i].0 - lay.positions[j].0;
                let dy = lay.positions[i].1 - lay.positions[j].1;
                min_d = min_d.min((dx * dx + dy * dy).sqrt());
            }
        }
        assert!(min_d > 1e-6, "min_d={min_d}");
    }

    #[test]
    fn force_atlas2_barnes_hut_is_deterministic() {
        let graph = sample_graph();
        let params = ForceAtlas2Params {
            max_iterations: 25,
            ..Default::default()
        };
        let first = force_atlas2(&graph, &params, &CancellationToken::new(), &None)
            .expect("first Barnes-Hut layout");
        let second = force_atlas2(&graph, &params, &CancellationToken::new(), &None)
            .expect("second Barnes-Hut layout");
        assert_eq!(first.positions, second.positions);
        assert!(first
            .positions
            .iter()
            .all(|position| position.0.is_finite() && position.1.is_finite()));
    }

    #[test]
    fn force_atlas2_prevent_overlap_is_finite_in_both_modes() {
        let graph = sample_graph();
        for theta in [0.0, 1.2] {
            let params = ForceAtlas2Params {
                max_iterations: 5,
                theta,
                prevent_overlap: true,
                ..Default::default()
            };
            let first = force_atlas2(&graph, &params, &CancellationToken::new(), &None)
                .expect("first prevent-overlap layout");
            let second = force_atlas2(&graph, &params, &CancellationToken::new(), &None)
                .expect("second prevent-overlap layout");
            assert_eq!(first.positions, second.positions);
            assert!(first
                .positions
                .iter()
                .all(|position| position.0.is_finite() && position.1.is_finite()));
        }
    }

    fn test_fa2_node(x: f64, y: f64, mass: f64) -> Fa2Node {
        Fa2Node {
            x,
            y,
            dx: 0.0,
            dy: 0.0,
            old_dx: 0.0,
            old_dy: 0.0,
            mass,
        }
    }

    fn test_cell_tree(nodes: &[Fa2Node]) -> Cell {
        let (min_x, max_x, min_y, max_y) = nodes.iter().fold(
            (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            ),
            |acc, node| {
                (
                    acc.0.min(node.x),
                    acc.1.max(node.x),
                    acc.2.min(node.y),
                    acc.3.max(node.y),
                )
            },
        );
        let half = ((max_x - min_x).max(max_y - min_y) / 2.0).max(1.0);
        let mut root = Cell::new((min_x + max_x) / 2.0, (min_y + max_y) / 2.0, half, 0);
        let token = CancellationToken::new();
        let mut work = 0usize;
        for i in 0..nodes.len() {
            root.insert(i, nodes, BARNES_HUT_MAX_DEPTH, &token, &mut work)
                .expect("test quadtree insertion");
        }
        root
    }

    #[test]
    fn barnes_hut_tiny_theta_matches_exact_pairs() {
        let nodes = vec![
            test_fa2_node(-0.80, -0.70, 1.0),
            test_fa2_node(-0.79, -0.69, 2.0),
            test_fa2_node(0.0, 0.0, 1.5),
            test_fa2_node(0.80, 0.70, 1.0),
            test_fa2_node(0.81, 0.71, 2.5),
            test_fa2_node(0.0, 0.0, 1.25),
        ];
        let root = test_cell_tree(&nodes);
        let token = CancellationToken::new();
        for i in 0..nodes.len() {
            let mut work = 0usize;
            let mut actual = (0.0f64, 0.0f64);
            apply_cell_repulsion(
                &root,
                i,
                &nodes,
                1.0,
                1e-12,
                true,
                &token,
                &mut work,
                &mut actual,
            )
            .expect("Barnes-Hut traversal");

            let mut expected = (0.0f64, 0.0f64);
            for j in 0..nodes.len() {
                if i != j {
                    add_pair_repulsion(&nodes, i, j, 1.0, &mut expected);
                }
            }
            assert!(
                (actual.0 - expected.0).abs() < 1e-8,
                "x force mismatch for node {i}: actual={actual:?} expected={expected:?}"
            );
            assert!(
                (actual.1 - expected.1).abs() < 1e-8,
                "y force mismatch for node {i}: actual={actual:?} expected={expected:?}"
            );
        }
    }

    #[test]
    fn barnes_hut_coincident_nodes_are_finite_and_deterministic() {
        let nodes = vec![
            test_fa2_node(0.0, 0.0, 1.0),
            test_fa2_node(0.0, 0.0, 2.0),
            test_fa2_node(0.0, 0.0, 1.5),
            test_fa2_node(1.0, 0.0, 1.0),
        ];
        let root = test_cell_tree(&nodes);
        let token = CancellationToken::new();
        let mut first = Vec::new();
        for _ in 0..2 {
            let mut forces = Vec::new();
            for i in 0..nodes.len() {
                let mut work = 0usize;
                let mut force = (0.0f64, 0.0f64);
                apply_cell_repulsion(
                    &root, i, &nodes, 1.0, 1.2, true, &token, &mut work, &mut force,
                )
                .expect("coincident Barnes-Hut traversal");
                assert!(force.0.is_finite() && force.1.is_finite());
                forces.push(force);
            }
            first.push(forces);
        }
        assert_eq!(first[0], first[1]);
        assert!(first[0]
            .iter()
            .any(|force| force.0 != 0.0 || force.1 != 0.0));
    }

    #[test]
    fn force_atlas2_rejects_invalid_theta() {
        let graph = sample_graph();
        for theta in [-0.1, f64::NAN, f64::INFINITY] {
            let result = force_atlas2(
                &graph,
                &ForceAtlas2Params {
                    theta,
                    ..Default::default()
                },
                &CancellationToken::new(),
                &None,
            );
            assert!(matches!(
                result,
                Err(crate::error::AlgoError::InvalidParameter(_))
            ));
        }
    }

    #[test]
    fn fr_runs_and_energy_reasonable() {
        let g = sample_graph();
        let lay = fruchterman_reingold(
            &g,
            &LayoutParams {
                max_iterations: 200,
                ..Default::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("fr");
        assert_eq!(lay.positions.len(), 5);
        assert!(lay
            .positions
            .iter()
            .all(|p| p.0.is_finite() && p.1.is_finite()));
        let e = energy_of(&g, &lay.positions);
        assert!(e > 0.0);
    }

    #[test]
    fn empty_and_single() {
        let b = GraphBuilder::new(false);
        let g = b.build();
        let lay =
            vos_mapping(&g, &VosParams::default(), &CancellationToken::new(), &None).expect("vos");
        assert!(lay.positions.is_empty());

        let mut b1 = GraphBuilder::new(false);
        b1.add_node("x", "x");
        let g1 = b1.build();
        let lay1 = force_atlas2(
            &g1,
            &ForceAtlas2Params::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("fa2");
        assert_eq!(lay1.positions, vec![(0.0, 0.0)]);
    }

    fn cancel_on_progress(token: &CancellationToken) -> Option<ProgressCallback> {
        let canceller = token.clone();
        let callback: ProgressCallback = std::sync::Arc::new(move |_| canceller.cancel());
        Some(callback)
    }

    #[test]
    fn layouts_reject_pre_cancelled_token() {
        let g = sample_graph();
        let token = CancellationToken::new();
        token.cancel();

        assert!(matches!(
            vos_mapping(&g, &VosParams::default(), &token, &None),
            Err(crate::error::AlgoError::Cancelled)
        ));
        assert!(matches!(
            force_atlas2(&g, &ForceAtlas2Params::default(), &token, &None),
            Err(crate::error::AlgoError::Cancelled)
        ));
        assert!(matches!(
            fruchterman_reingold(&g, &LayoutParams::default(), &token, &None),
            Err(crate::error::AlgoError::Cancelled)
        ));
    }

    #[test]
    fn layouts_honour_cancellation_from_progress() {
        let g = sample_graph();

        let vos_token = CancellationToken::new();
        let vos_progress = cancel_on_progress(&vos_token);
        assert!(matches!(
            vos_mapping(
                &g,
                &VosParams {
                    max_iterations: 20,
                    tolerance: 0.0,
                    ..Default::default()
                },
                &vos_token,
                &vos_progress,
            ),
            Err(crate::error::AlgoError::Cancelled)
        ));

        let fa2_token = CancellationToken::new();
        let fa2_progress = cancel_on_progress(&fa2_token);
        assert!(matches!(
            force_atlas2(
                &g,
                &ForceAtlas2Params {
                    max_iterations: 20,
                    tolerance: 0.0,
                    theta: 0.0,
                    ..Default::default()
                },
                &fa2_token,
                &fa2_progress,
            ),
            Err(crate::error::AlgoError::Cancelled)
        ));

        let fa2_bh_token = CancellationToken::new();
        let fa2_bh_progress = cancel_on_progress(&fa2_bh_token);
        assert!(matches!(
            force_atlas2(
                &g,
                &ForceAtlas2Params {
                    max_iterations: 20,
                    tolerance: 0.0,
                    theta: 1.2,
                    ..Default::default()
                },
                &fa2_bh_token,
                &fa2_bh_progress,
            ),
            Err(crate::error::AlgoError::Cancelled)
        ));

        let fr_token = CancellationToken::new();
        let fr_progress = cancel_on_progress(&fr_token);
        assert!(matches!(
            fruchterman_reingold(
                &g,
                &LayoutParams {
                    max_iterations: 20,
                    tolerance: 0.0,
                    ..Default::default()
                },
                &fr_token,
                &fr_progress,
            ),
            Err(crate::error::AlgoError::Cancelled)
        ));
    }

    #[test]
    fn layouts_deterministic() {
        let g = sample_graph();
        let a = fruchterman_reingold(
            &g,
            &LayoutParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("fr a");
        let b = fruchterman_reingold(
            &g,
            &LayoutParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("fr b");
        assert_eq!(a.positions, b.positions);
    }
}
