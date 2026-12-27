//! Deterministic circular/radial layouts, layout transforms, and presets.
//!
//! These layouts are closed-form geometric projections. They do not mutate the
//! source graph: in particular, radial alter–alter edges are returned as
//! display edges separately from `Graph::edges`.

use crate::error::{AlgoError, Result};
use crate::graph_idx::IndexedGraph;
use crate::layouts::Layout;
use bibsna_model::{
    emit_progress, AttrValue, CancellationToken, Graph, ProgressCallback, ProgressEvent,
};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::VecDeque;

const FULL_TURN: f64 = std::f64::consts::PI * 2.0;

fn invalid(message: impl Into<String>) -> AlgoError {
    AlgoError::InvalidParameter(message.into())
}

fn validate_geometric_weights(graph: &Graph) -> Result<()> {
    for edge in &graph.edges {
        if !edge.weight.is_finite() || edge.weight < 0.0 {
            return Err(AlgoError::InvalidWeight(format!(
                "geometric layouts require finite non-negative edge weights ({} -> {})",
                edge.source, edge.target
            )));
        }
    }
    Ok(())
}

fn closed_layout(positions: Vec<(f64, f64)>) -> Layout {
    Layout {
        positions,
        iterations_run: 0,
        energy: 0.0,
        converged: true,
    }
}

fn report(
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
    stage: &str,
    completed: usize,
    total: usize,
    message: &str,
) -> Result<()> {
    token.check()?;
    let fraction = if total == 0 {
        1.0
    } else {
        (completed as f64 / total as f64).clamp(0.0, 1.0)
    };
    emit_progress(
        progress,
        ProgressEvent::new("layout", stage, fraction, message)
            .with_counts(completed as u64, total as u64),
    );
    // A progress callback is allowed to request cancellation.
    token.check()?;
    Ok(())
}

fn validate_clusters(clusters: &Option<Vec<u32>>, n: usize, required: bool) -> Result<()> {
    match clusters {
        Some(values) if values.len() != n => Err(invalid(format!(
            "cluster assignments length {} does not match graph node count {n}",
            values.len()
        ))),
        None if required => Err(invalid("cluster-aware layout requires cluster assignments")),
        _ => Ok(()),
    }
}

/// Ordering key for circular layouts. Degree is descending incident degree;
/// label and attribute ties are resolved by stable node id and then index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CircularOrder {
    Index,
    Degree,
    Label,
    Attribute,
}

/// Parameters for a closed-form circular layout.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CircularParams {
    pub radius: f64,
    pub order: CircularOrder,
    /// Required only when `order = attribute`.
    pub attribute: Option<String>,
    pub group_by_cluster: bool,
    /// Cluster ids aligned with graph node order.
    pub clusters: Option<Vec<u32>>,
    pub start_angle: f64,
    pub clockwise: bool,
}

impl Default for CircularParams {
    fn default() -> Self {
        Self {
            radius: 1.0,
            order: CircularOrder::Index,
            attribute: None,
            group_by_cluster: false,
            clusters: None,
            start_angle: -std::f64::consts::FRAC_PI_2,
            clockwise: false,
        }
    }
}

fn attribute_rank(value: &AttrValue) -> u8 {
    match value {
        AttrValue::Number(_) => 0,
        AttrValue::Text(_) => 1,
        AttrValue::Bool(_) => 2,
    }
}

fn compare_attributes(left: Option<&AttrValue>, right: Option<&AttrValue>) -> Ordering {
    match (left, right) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(AttrValue::Number(a)), Some(AttrValue::Number(b))) => a.total_cmp(b),
        (Some(AttrValue::Text(a)), Some(AttrValue::Text(b))) => a.cmp(b),
        (Some(AttrValue::Bool(a)), Some(AttrValue::Bool(b))) => a.cmp(b),
        (Some(a), Some(b)) => attribute_rank(a)
            .cmp(&attribute_rank(b))
            .then_with(|| a.as_text().cmp(&b.as_text())),
    }
}

fn compare_nodes(
    graph: &Graph,
    indexed: &IndexedGraph,
    left: usize,
    right: usize,
    params: &CircularParams,
) -> Ordering {
    match params.order {
        CircularOrder::Index => left.cmp(&right),
        CircularOrder::Degree => indexed
            .undirected_degree(right)
            .cmp(&indexed.undirected_degree(left))
            .then_with(|| graph.nodes[left].id.cmp(&graph.nodes[right].id))
            .then_with(|| left.cmp(&right)),
        CircularOrder::Label => graph.nodes[left]
            .label
            .cmp(&graph.nodes[right].label)
            .then_with(|| graph.nodes[left].id.cmp(&graph.nodes[right].id))
            .then_with(|| left.cmp(&right)),
        CircularOrder::Attribute => {
            let key = params.attribute.as_deref().unwrap_or_default();
            compare_attributes(
                graph.nodes[left].attributes.get(key),
                graph.nodes[right].attributes.get(key),
            )
            .then_with(|| graph.nodes[left].id.cmp(&graph.nodes[right].id))
            .then_with(|| left.cmp(&right))
        }
    }
}

fn validate_circular(graph: &Graph, params: &CircularParams) -> Result<()> {
    if !params.radius.is_finite() || params.radius <= 0.0 {
        return Err(invalid(
            "circular radius must be finite and greater than zero",
        ));
    }
    if !params.start_angle.is_finite() {
        return Err(invalid("circular start angle must be finite"));
    }
    validate_clusters(&params.clusters, graph.nodes.len(), params.group_by_cluster)?;
    if params.order == CircularOrder::Attribute {
        let key = params
            .attribute
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| invalid("attribute ordering requires a non-empty attribute key"))?;
        for node in &graph.nodes {
            if matches!(node.attributes.get(key), Some(AttrValue::Number(value)) if !value.is_finite())
            {
                return Err(invalid(format!(
                    "attribute '{key}' contains a non-finite number on node '{}'",
                    node.id
                )));
            }
        }
    } else if params.attribute.is_some() {
        return Err(invalid(
            "attribute key is only valid with attribute ordering",
        ));
    }
    Ok(())
}

/// Place every node on one circle. The source graph and its attributes are
/// never changed. A one-node graph is centered; an empty graph returns no
/// positions. `group_by_cluster` makes cluster the primary key, followed by
/// the selected ordering key.
pub fn circular_layout(
    graph: &Graph,
    params: &CircularParams,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Layout> {
    token.check()?;
    let indexed = IndexedGraph::build(graph)?;
    validate_geometric_weights(graph)?;
    validate_circular(graph, params)?;
    let n = indexed.n;
    if n == 0 {
        report(
            token,
            progress,
            "circular",
            0,
            0,
            "circular layout complete",
        )?;
        return Ok(closed_layout(Vec::new()));
    }
    if n == 1 {
        report(
            token,
            progress,
            "circular",
            1,
            1,
            "circular layout complete",
        )?;
        return Ok(closed_layout(vec![(0.0, 0.0)]));
    }

    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|left, right| {
        let cluster_order = match (&params.clusters, params.group_by_cluster) {
            (Some(clusters), true) => clusters[*left].cmp(&clusters[*right]),
            _ => Ordering::Equal,
        };
        cluster_order.then_with(|| compare_nodes(graph, &indexed, *left, *right, params))
    });
    token.check()?;

    let mut positions = vec![(0.0, 0.0); n];
    report(
        token,
        progress,
        "circular-position",
        0,
        n,
        "placing circular nodes",
    )?;
    let direction = if params.clockwise { -1.0 } else { 1.0 };
    for (rank, &node) in order.iter().enumerate() {
        token.check()?;
        let angle = params.start_angle + direction * FULL_TURN * rank as f64 / n as f64;
        positions[node] = (params.radius * angle.cos(), params.radius * angle.sin());
        report(
            token,
            progress,
            "circular-position",
            rank + 1,
            n,
            "placing circular nodes",
        )?;
    }
    Ok(closed_layout(positions))
}

/// Result of radial layout, including optional display-only alter–alter edges.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RadialLayoutOutcome {
    pub layout: Layout,
    /// Node-index pairs in angular order. These are not inserted into Graph.
    pub alter_alter_edges: Vec<(usize, usize)>,
}

/// Parameters for a breadth-first radial/ego layout.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RadialParams {
    /// Stable node id at the origin; `None` selects the first graph node.
    pub center_node: Option<String>,
    /// Maximum displayed hop distance. Nodes beyond it and disconnected nodes
    /// are retained on an overflow ring. `None` displays the whole component.
    pub max_hops: Option<usize>,
    /// Radius of the first (1-hop) ring; later rings add `ring_spacing`.
    pub inner_radius: f64,
    pub ring_spacing: f64,
    pub collision_aware: bool,
    /// Minimum center-to-center distance used when collision_aware is true.
    pub min_node_separation: f64,
    pub cluster_aware: bool,
    /// Cluster ids aligned with graph node order.
    pub clusters: Option<Vec<u32>>,
    pub include_alter_alter_edges: bool,
    pub start_angle: f64,
    pub clockwise: bool,
}

impl Default for RadialParams {
    fn default() -> Self {
        Self {
            center_node: None,
            max_hops: None,
            inner_radius: 1.0,
            ring_spacing: 1.0,
            collision_aware: false,
            min_node_separation: 0.0,
            cluster_aware: false,
            clusters: None,
            include_alter_alter_edges: false,
            start_angle: -std::f64::consts::FRAC_PI_2,
            clockwise: false,
        }
    }
}

fn validate_radial(graph: &Graph, params: &RadialParams) -> Result<()> {
    if !params.inner_radius.is_finite() || params.inner_radius <= 0.0 {
        return Err(invalid(
            "radial inner radius must be finite and greater than zero",
        ));
    }
    if !params.ring_spacing.is_finite() || params.ring_spacing <= 0.0 {
        return Err(invalid(
            "radial ring spacing must be finite and greater than zero",
        ));
    }
    if !params.start_angle.is_finite() {
        return Err(invalid("radial start angle must be finite"));
    }
    if !params.min_node_separation.is_finite() || params.min_node_separation < 0.0 {
        return Err(invalid(
            "minimum node separation must be finite and non-negative",
        ));
    }
    if params.collision_aware && params.min_node_separation <= 0.0 {
        return Err(invalid(
            "collision-aware radial layout requires positive minimum node separation",
        ));
    }
    validate_clusters(&params.clusters, graph.nodes.len(), params.cluster_aware)?;
    Ok(())
}

/// Lay out weak-component hop rings around a selected node. Directed edges are
/// traversed in both directions for ego exploration; self-loops do not create
/// new hops. Disconnected and max-hop-truncated nodes are not discarded.
///
/// With collision awareness, each ring radius is increased just enough for
/// equally spaced nodes to satisfy `min_node_separation`; outer rings are
/// pushed outward when necessary to preserve ring order. The original graph
/// is never modified. Optional alter–alter edges connect consecutive nodes on
/// the true 1-hop ring and are returned separately as display edges.
pub fn radial_layout(
    graph: &Graph,
    params: &RadialParams,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<RadialLayoutOutcome> {
    token.check()?;
    let indexed = IndexedGraph::build(graph)?;
    validate_geometric_weights(graph)?;
    validate_radial(graph, params)?;
    let n = indexed.n;
    if n == 0 {
        if params.center_node.is_some() {
            return Err(invalid(
                "radial center node does not exist in an empty graph",
            ));
        }
        report(token, progress, "radial", 0, 0, "radial layout complete")?;
        return Ok(RadialLayoutOutcome {
            layout: closed_layout(Vec::new()),
            alter_alter_edges: Vec::new(),
        });
    }
    let center = match params.center_node.as_deref() {
        Some(id) => graph
            .nodes
            .iter()
            .position(|node| node.id == id)
            .ok_or_else(|| invalid(format!("radial center node '{id}' does not exist")))?,
        None => 0,
    };
    // More than n-1 hops cannot distinguish any additional ring in a graph
    // with n nodes. Capping also keeps radius arithmetic bounded.
    let max_hops = params.max_hops.map(|value| value.min(n - 1));

    let mut distances = vec![None; n];
    let mut discovery = vec![usize::MAX; n];
    let mut queue = VecDeque::new();
    distances[center] = Some(0);
    discovery[center] = 0;
    queue.push_back(center);
    let mut discovered = 1usize;
    let mut processed = 0usize;
    report(
        token,
        progress,
        "radial-bfs",
        0,
        n,
        "traversing radial rings",
    )?;
    while let Some(node) = queue.pop_front() {
        token.check()?;
        let depth = distances[node].unwrap_or(0);
        let can_expand = max_hops.map(|limit| depth < limit).unwrap_or(true);
        if can_expand {
            for &(next, _) in &indexed.und_adj[node] {
                if distances[next].is_none() {
                    distances[next] = Some(depth + 1);
                    discovery[next] = discovered;
                    discovered += 1;
                    queue.push_back(next);
                }
            }
        }
        processed += 1;
        report(
            token,
            progress,
            "radial-bfs",
            processed,
            n,
            "traversing radial rings",
        )?;
    }
    // A bounded BFS deliberately leaves overflow and disconnected nodes
    // unprocessed. Keep the fraction and counts honest; the positioning
    // stage below accounts for every node and reaches completion.
    report(
        token,
        progress,
        "radial-bfs",
        processed,
        n,
        "radial traversal complete",
    )?;

    let max_distance = distances.iter().flatten().copied().max().unwrap_or(0);
    let overflow_ring = match max_hops {
        Some(limit) => limit + 1,
        None => max_distance.saturating_add(1),
    };
    let mut rings: Vec<Vec<usize>> = vec![Vec::new(); overflow_ring + 1];
    rings[0].push(center);
    for (node, distance) in distances.iter().copied().enumerate() {
        if node == center {
            continue;
        }
        let ring = match distance {
            Some(depth) if max_hops.map(|limit| depth <= limit).unwrap_or(true) => depth,
            _ => overflow_ring,
        };
        rings[ring].push(node);
    }
    for ring in rings.iter_mut().skip(1) {
        ring.sort_by(|left, right| {
            let cluster_order = match (&params.clusters, params.cluster_aware) {
                (Some(clusters), true) => clusters[*left].cmp(&clusters[*right]),
                _ => Ordering::Equal,
            };
            cluster_order
                .then_with(|| discovery[*left].cmp(&discovery[*right]))
                .then_with(|| left.cmp(right))
        });
    }

    let mut positions = vec![(0.0, 0.0); n];
    let mut alter_alter_edges = Vec::new();
    let mut previous_radius = 0.0f64;
    report(
        token,
        progress,
        "radial-position",
        0,
        n,
        "placing radial nodes",
    )?;
    let direction = if params.clockwise { -1.0 } else { 1.0 };
    let mut placed = 1usize; // the center
    for (ring_index, ring) in rings.iter().enumerate().skip(1) {
        if ring.is_empty() {
            continue;
        }
        let requested = params.inner_radius + (ring_index - 1) as f64 * params.ring_spacing;
        let mut radius = requested;
        if params.collision_aware && ring.len() > 1 {
            let denominator = 2.0 * (std::f64::consts::PI / ring.len() as f64).sin();
            let required = params.min_node_separation / denominator;
            if !required.is_finite() {
                return Err(invalid("collision-aware radial radius is not finite"));
            }
            radius = radius.max(required);
        }
        if ring_index > 1 {
            radius = radius.max(previous_radius + params.ring_spacing);
        }
        if !radius.is_finite() || radius <= 0.0 {
            return Err(invalid("radial ring radius is not finite"));
        }
        previous_radius = radius;
        for (rank, &node) in ring.iter().enumerate() {
            token.check()?;
            let angle =
                params.start_angle + direction * FULL_TURN * rank as f64 / ring.len() as f64;
            positions[node] = (radius * angle.cos(), radius * angle.sin());
            placed += 1;
            report(
                token,
                progress,
                "radial-position",
                placed,
                n,
                "placing radial nodes",
            )?;
        }
        if params.include_alter_alter_edges && ring_index == 1 {
            let alters: Vec<usize> = ring
                .iter()
                .copied()
                .filter(|node| distances[*node] == Some(1))
                .collect();
            for pair in alters.windows(2) {
                alter_alter_edges.push((pair[0], pair[1]));
            }
            if alters.len() > 2 {
                alter_alter_edges.push((alters[alters.len() - 1], alters[0]));
            }
        }
    }
    debug_assert_eq!(placed, n);
    report(
        token,
        progress,
        "radial-position",
        placed,
        n,
        "radial positioning complete",
    )?;
    Ok(RadialLayoutOutcome {
        layout: closed_layout(positions),
        alter_alter_edges,
    })
}

/// Axis-aligned target rectangle for [`normalize_bounds`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LayoutBounds {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
    pub max_y: f64,
}

impl LayoutBounds {
    fn validate(self) -> Result<()> {
        if !self.min_x.is_finite()
            || !self.max_x.is_finite()
            || !self.min_y.is_finite()
            || !self.max_y.is_finite()
            || self.min_x >= self.max_x
            || self.min_y >= self.max_y
            || !(self.max_x - self.min_x).is_finite()
            || !(self.max_y - self.min_y).is_finite()
        {
            return Err(invalid(
                "normalization bounds must be finite with min < max and a finite span",
            ));
        }
        Ok(())
    }
}

fn validate_positions(positions: &[(f64, f64)]) -> Result<()> {
    if positions
        .iter()
        .any(|(x, y)| !x.is_finite() || !y.is_finite())
    {
        return Err(invalid(
            "layout positions must contain only finite coordinates",
        ));
    }
    Ok(())
}

fn transform_positions(
    positions: &[(f64, f64)],
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
    mut transform: impl FnMut(f64, f64) -> Result<(f64, f64)>,
) -> Result<Vec<(f64, f64)>> {
    validate_positions(positions)?;
    token.check()?;
    let mut output = Vec::with_capacity(positions.len());
    report(
        token,
        progress,
        "transform",
        0,
        positions.len(),
        "transforming layout",
    )?;
    for (index, &(x, y)) in positions.iter().enumerate() {
        token.check()?;
        let transformed = transform(x, y)?;
        if !transformed.0.is_finite() || !transformed.1.is_finite() {
            return Err(invalid("layout transform produced a non-finite coordinate"));
        }
        output.push(transformed);
        report(
            token,
            progress,
            "transform",
            index + 1,
            positions.len(),
            "transforming layout",
        )?;
    }
    Ok(output)
}

/// Rotate positions counter-clockwise around the origin by `degrees`.
pub fn rotate(positions: &[(f64, f64)], degrees: f64) -> Result<Vec<(f64, f64)>> {
    rotate_cancellable(positions, degrees, &CancellationToken::new(), &None)
}

/// Cancellable/progress-reporting variant of [`rotate`].
pub fn rotate_cancellable(
    positions: &[(f64, f64)],
    degrees: f64,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Vec<(f64, f64)>> {
    if !degrees.is_finite() {
        return Err(invalid("rotation angle must be finite"));
    }
    let radians = degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    transform_positions(positions, token, progress, |x, y| {
        Ok((x * cos - y * sin, x * sin + y * cos))
    })
}

/// Mirror horizontally: negate x coordinates (reflection across the y-axis).
pub fn flip_x(positions: &[(f64, f64)]) -> Result<Vec<(f64, f64)>> {
    flip_x_cancellable(positions, &CancellationToken::new(), &None)
}

/// Cancellable/progress-reporting variant of [`flip_x`].
pub fn flip_x_cancellable(
    positions: &[(f64, f64)],
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Vec<(f64, f64)>> {
    transform_positions(positions, token, progress, |x, y| Ok((-x, y)))
}

/// Mirror vertically: negate y coordinates (reflection across the x-axis).
pub fn flip_y(positions: &[(f64, f64)]) -> Result<Vec<(f64, f64)>> {
    flip_y_cancellable(positions, &CancellationToken::new(), &None)
}

/// Cancellable/progress-reporting variant of [`flip_y`].
pub fn flip_y_cancellable(
    positions: &[(f64, f64)],
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Vec<(f64, f64)>> {
    transform_positions(positions, token, progress, |x, y| Ok((x, -y)))
}

fn normalize_axis(
    values: impl Iterator<Item = f64>,
    target_min: f64,
    target_max: f64,
) -> Result<Vec<f64>> {
    let values: Vec<f64> = values.collect();
    if values.is_empty() {
        return Ok(Vec::new());
    }
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = max - min;
    if !span.is_finite() {
        return Err(invalid("layout coordinate span is not finite"));
    }
    if span == 0.0 {
        let center = target_min + (target_max - target_min) / 2.0;
        return Ok(vec![center; values.len()]);
    }
    let target_span = target_max - target_min;
    values
        .into_iter()
        .map(|value| {
            let normalized = (value - min) / span;
            let result = target_min + normalized * target_span;
            if result.is_finite() {
                Ok(result)
            } else {
                Err(invalid("normalization produced a non-finite coordinate"))
            }
        })
        .collect()
}

/// Normalize each axis independently into `bounds`. Constant axes are centered;
/// empty input remains empty. This changes positions only, never graph data.
pub fn normalize_bounds(positions: &[(f64, f64)], bounds: LayoutBounds) -> Result<Vec<(f64, f64)>> {
    normalize_bounds_cancellable(positions, bounds, &CancellationToken::new(), &None)
}

/// Cancellable/progress-reporting variant of [`normalize_bounds`].
pub fn normalize_bounds_cancellable(
    positions: &[(f64, f64)],
    bounds: LayoutBounds,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<Vec<(f64, f64)>> {
    bounds.validate()?;
    validate_positions(positions)?;
    token.check()?;
    let xs = normalize_axis(
        positions.iter().map(|position| position.0),
        bounds.min_x,
        bounds.max_x,
    )?;
    let ys = normalize_axis(
        positions.iter().map(|position| position.1),
        bounds.min_y,
        bounds.max_y,
    )?;
    let mut output = Vec::with_capacity(positions.len());
    report(
        token,
        progress,
        "normalize",
        0,
        positions.len(),
        "normalizing layout",
    )?;
    for (index, (&x, &y)) in xs.iter().zip(ys.iter()).enumerate() {
        token.check()?;
        output.push((x, y));
        report(
            token,
            progress,
            "normalize",
            index + 1,
            positions.len(),
            "normalizing layout",
        )?;
    }
    Ok(output)
}

/// Layout choices available to the explainable auto-selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutPreset {
    Vos,
    ForceAtlas2,
    FruchtermanReingold,
    Radial,
    Circular,
}

impl LayoutPreset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vos => "vos",
            Self::ForceAtlas2 => "force_atlas2",
            Self::FruchtermanReingold => "fruchterman_reingold",
            Self::Radial => "radial",
            Self::Circular => "circular",
        }
    }
}

/// Context for an explainable, overridable layout preset selection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoSelectContext {
    pub bibliometric_mapping: bool,
    pub ego_exploration: bool,
    pub comparative_display: bool,
    /// Node counts below this value use Fruchterman–Reingold when no
    /// explicit use-case flag applies. This is a preset, not a hard limit.
    pub small_graph_threshold: usize,
    /// Seed used by the engine when auto-selecting an iterative layout.
    pub seed: u64,
}

impl Default for AutoSelectContext {
    fn default() -> Self {
        Self {
            bibliometric_mapping: false,
            ego_exploration: false,
            comparative_display: false,
            small_graph_threshold: 2_000,
            seed: 42,
        }
    }
}

/// Explainable preset selection. The caller may override `preset`; no option
/// claims that one layout is universally best.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutSelection {
    pub preset: LayoutPreset,
    pub reason: String,
    pub override_allowed: bool,
}

/// Select a preset from explicit intent first, then graph size. Priority is
/// ego exploration, bibliometric mapping, comparative display, small graph,
/// and general SNA respectively.
pub fn auto_select_layout(node_count: usize, context: &AutoSelectContext) -> LayoutSelection {
    let (preset, reason) = if context.ego_exploration {
        (
            LayoutPreset::Radial,
            "ego exploration requested; radial hop rings expose the selected node neighborhood",
        )
    } else if context.bibliometric_mapping {
        (
            LayoutPreset::Vos,
            "bibliometric mapping requested; VOS is the default mapping preset",
        )
    } else if context.comparative_display {
        (
            LayoutPreset::Circular,
            "comparative display requested; circular ordering supports grouped comparison",
        )
    } else if node_count < context.small_graph_threshold {
        (
            LayoutPreset::FruchtermanReingold,
            "small graph preset; Fruchterman–Reingold is suitable for small-to-medium graphs",
        )
    } else {
        (
            LayoutPreset::ForceAtlas2,
            "general SNA preset; ForceAtlas2 is the default for larger graphs",
        )
    };
    LayoutSelection {
        preset,
        reason: reason.to_string(),
        override_allowed: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};
    use std::sync::{Arc, Mutex};

    fn graph() -> Graph {
        let mut builder = GraphBuilder::new(false);
        for id in ["a", "b", "c", "d", "x"] {
            builder.add_node(id, id.to_uppercase());
        }
        for (source, target) in [("a", "b"), ("a", "c"), ("c", "d")] {
            builder
                .add_edge(GraphEdge::new(source, target, 1.0))
                .expect("edge");
        }
        builder.build()
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn circular_index_geometry_and_determinism() {
        let graph = graph();
        let params = CircularParams {
            radius: 2.0,
            start_angle: 0.0,
            ..Default::default()
        };
        let first =
            circular_layout(&graph, &params, &CancellationToken::new(), &None).expect("circular");
        let second = circular_layout(&graph, &params, &CancellationToken::new(), &None)
            .expect("circular repeat");
        assert_eq!(first.positions, second.positions);
        close(first.positions[0].0, 2.0);
        close(first.positions[0].1, 0.0);
        close(first.positions[1].0.hypot(first.positions[1].1), 2.0);
        close(
            first.positions[1].1.atan2(first.positions[1].0),
            FULL_TURN / 5.0,
        );
        assert!(first
            .positions
            .iter()
            .all(|(x, y)| x.is_finite() && y.is_finite()));
    }

    #[test]
    fn circular_ordering_and_cluster_grouping_are_deterministic() {
        let mut graph = graph();
        graph.nodes[0]
            .attributes
            .insert("score".to_string(), AttrValue::Number(2.0));
        graph.nodes[1]
            .attributes
            .insert("score".to_string(), AttrValue::Number(1.0));
        let params = CircularParams {
            order: CircularOrder::Attribute,
            attribute: Some("score".to_string()),
            group_by_cluster: true,
            clusters: Some(vec![1, 0, 0, 1, 0]),
            ..Default::default()
        };
        let result = circular_layout(&graph, &params, &CancellationToken::new(), &None)
            .expect("attribute circular");
        assert_eq!(result.positions.len(), graph.nodes.len());
        let repeat = circular_layout(&graph, &params, &CancellationToken::new(), &None)
            .expect("attribute circular repeat");
        assert_eq!(result.positions, repeat.positions);
    }

    #[test]
    fn radial_retains_disconnected_nodes_and_separates_display_edges() {
        let graph = graph();
        let original_edges = graph.edges.clone();
        let params = RadialParams {
            center_node: Some("a".to_string()),
            include_alter_alter_edges: true,
            ..Default::default()
        };
        let result =
            radial_layout(&graph, &params, &CancellationToken::new(), &None).expect("radial");
        assert_eq!(result.layout.positions.len(), 5);
        close(result.layout.positions[0].0, 0.0);
        close(result.layout.positions[0].1, 0.0);
        close(
            result.layout.positions[1]
                .0
                .hypot(result.layout.positions[1].1),
            1.0,
        );
        close(
            result.layout.positions[3]
                .0
                .hypot(result.layout.positions[3].1),
            2.0,
        );
        close(
            result.layout.positions[4]
                .0
                .hypot(result.layout.positions[4].1),
            3.0,
        );
        assert_eq!(result.alter_alter_edges, vec![(1, 2)]);
        assert_eq!(graph.edges.len(), original_edges.len());
        assert_eq!(graph.edges[0].source, original_edges[0].source);
    }

    #[test]
    fn radial_collision_spacing_and_max_hops_are_explicit() {
        let graph = graph();
        let result = radial_layout(
            &graph,
            &RadialParams {
                center_node: Some("a".to_string()),
                max_hops: Some(1),
                collision_aware: true,
                min_node_separation: 10.0,
                ..Default::default()
            },
            &CancellationToken::new(),
            &None,
        )
        .expect("collision radial");
        let ring_one_radius = result.layout.positions[1]
            .0
            .hypot(result.layout.positions[1].1);
        assert!(ring_one_radius >= 5.0);
        let ring_two_radius = result.layout.positions[3]
            .0
            .hypot(result.layout.positions[3].1);
        assert!(ring_two_radius >= ring_one_radius + 1.0);
        close(
            ring_two_radius,
            result.layout.positions[4]
                .0
                .hypot(result.layout.positions[4].1),
        );
    }

    #[test]
    fn radial_progress_counts_processed_nodes_without_false_completion() {
        let graph = graph();
        let events = Arc::new(Mutex::new(Vec::new()));
        let callback: ProgressCallback = {
            let events = Arc::clone(&events);
            Arc::new(move |event| {
                events.lock().expect("progress event lock").push(event);
            })
        };
        radial_layout(
            &graph,
            &RadialParams {
                center_node: Some("a".to_string()),
                max_hops: Some(1),
                ..Default::default()
            },
            &CancellationToken::new(),
            &Some(callback),
        )
        .expect("bounded radial layout");

        let events = events.lock().expect("progress event lock");
        let bfs: Vec<_> = events
            .iter()
            .filter(|event| event.stage == "radial-bfs")
            .collect();
        assert!(!bfs.is_empty());
        assert!(bfs
            .windows(2)
            .all(|pair| pair[0].fraction <= pair[1].fraction));
        let bfs_end = bfs.last().expect("BFS completion event");
        assert_eq!(bfs_end.processed, Some(3));
        assert_eq!(bfs_end.total, Some(5));
        close(bfs_end.fraction, 3.0 / 5.0);

        let positioning_end = events
            .iter()
            .rev()
            .find(|event| event.stage == "radial-position")
            .expect("positioning completion event");
        assert_eq!(positioning_end.processed, Some(5));
        assert_eq!(positioning_end.total, Some(5));
        close(positioning_end.fraction, 1.0);
    }

    #[test]
    fn progress_callback_cancellation_is_an_algorithm_error() {
        let graph = graph();
        let token = CancellationToken::new();
        let callback_token = token.clone();
        let callback: ProgressCallback = Arc::new(move |_| callback_token.cancel());
        let result = circular_layout(&graph, &CircularParams::default(), &token, &Some(callback));
        assert!(matches!(result, Err(AlgoError::Cancelled)));
    }

    #[test]
    fn transforms_have_analytic_oracles() {
        let positions = vec![(1.0, 0.0), (0.0, 2.0), (3.0, 3.0)];
        let rotated = rotate(&positions, 90.0).expect("rotate");
        close(rotated[0].0, 0.0);
        close(rotated[0].1, 1.0);
        close(rotated[1].0, -2.0);
        close(rotated[1].1, 0.0);
        assert_eq!(flip_x(&positions).expect("flip x")[0], (-1.0, 0.0));
        assert_eq!(flip_y(&positions).expect("flip y")[1], (0.0, -2.0));
        let normalized = normalize_bounds(
            &positions,
            LayoutBounds {
                min_x: -1.0,
                max_x: 1.0,
                min_y: 10.0,
                max_y: 20.0,
            },
        )
        .expect("normalize");
        close(normalized[0].0, -1.0 / 3.0);
        close(normalized[0].1, 10.0);
        close(normalized[1].0, -1.0);
        close(normalized[2].0, 1.0);
        close(normalized[2].1, 20.0);

        let constant = normalize_bounds(
            &[(2.0, 2.0)],
            LayoutBounds {
                min_x: -1.0,
                max_x: 1.0,
                min_y: 10.0,
                max_y: 20.0,
            },
        )
        .expect("constant-axis normalization");
        close(constant[0].0, 0.0);
        close(constant[0].1, 15.0);

        let extreme = LayoutBounds {
            min_x: -f64::MAX,
            max_x: f64::MAX,
            min_y: -1.0,
            max_y: 1.0,
        };
        assert!(normalize_bounds(&[(0.0, 0.0)], extreme).is_err());
    }

    #[test]
    fn auto_select_is_explainable_and_overridable() {
        let context = AutoSelectContext::default();
        let small = auto_select_layout(10, &context);
        assert_eq!(small.preset, LayoutPreset::FruchtermanReingold);
        assert!(small.override_allowed);
        assert!(!small.reason.is_empty());
        let large = auto_select_layout(3_000, &context);
        assert_eq!(large.preset, LayoutPreset::ForceAtlas2);
        let ego = auto_select_layout(
            1000,
            &AutoSelectContext {
                ego_exploration: true,
                ..Default::default()
            },
        );
        assert_eq!(ego.preset, LayoutPreset::Radial);
    }

    #[test]
    fn geometric_layouts_reject_invalid_input_and_cancellation() {
        let graph = graph();
        let token = CancellationToken::new();
        token.cancel();
        assert!(matches!(
            circular_layout(&graph, &CircularParams::default(), &token, &None),
            Err(AlgoError::Cancelled)
        ));
        assert!(matches!(
            radial_layout(&graph, &RadialParams::default(), &token, &None),
            Err(AlgoError::Cancelled)
        ));
        let invalid = CircularParams {
            radius: f64::NAN,
            ..Default::default()
        };
        assert!(circular_layout(&graph, &invalid, &CancellationToken::new(), &None).is_err());
        let invalid = RadialParams {
            collision_aware: true,
            min_node_separation: 0.0,
            ..Default::default()
        };
        assert!(radial_layout(&graph, &invalid, &CancellationToken::new(), &None).is_err());

        let mut negative = graph();
        negative.edges[0].weight = -1.0;
        assert!(matches!(
            circular_layout(
                &negative,
                &CircularParams::default(),
                &CancellationToken::new(),
                &None,
            ),
            Err(AlgoError::InvalidWeight(_))
        ));
        assert!(matches!(
            radial_layout(
                &negative,
                &RadialParams::default(),
                &CancellationToken::new(),
                &None,
            ),
            Err(AlgoError::InvalidWeight(_))
        ));
    }

    #[test]
    fn empty_and_single_node_geometric_layouts() {
        let empty = Graph::new(false);
        let circular = circular_layout(
            &empty,
            &CircularParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("empty circular");
        assert!(circular.positions.is_empty());
        let radial = radial_layout(
            &empty,
            &RadialParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("empty radial");
        assert!(radial.layout.positions.is_empty());

        let mut builder = GraphBuilder::new(false);
        builder.add_node("only", "Only");
        let single = builder.build();
        let circular = circular_layout(
            &single,
            &CircularParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("single circular");
        assert_eq!(circular.positions, vec![(0.0, 0.0)]);
        let radial = radial_layout(
            &single,
            &RadialParams::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("single radial");
        assert_eq!(radial.layout.positions, vec![(0.0, 0.0)]);
    }
}
