//! Bibliometric network construction (master §12).
//!
//! Definitions per network type (unit, edge meaning, direction, weight,
//! self-loop and duplicate policies) are documented in `docs/algorithms.md`
//! and `docs/formats.md`. Counting methods:
//! - Full: each unordered pair inside one document counts 1.
//! - Fractional: each pair inside a document with k entities counts
//!   `1/(k-1)` (k ≥ 2), reducing the dominance of mega-authored documents.
//!
//! Weight normalization:
//! - Association Strength: `s_ij = c_ij / (C_i * C_j)`, C_x = total link
//!   weight of x (van Eck & Waltman 2009 operational form).
//! - Fractionalization: `s_ij = c_ij / sqrt(C_i * C_j)` (geometric-mean
//!   denominator; documented project definition).

use crate::error::{NetgenError, Result};
use crate::reference::{parse_reference, reference_key};
use bibsna_model::{AttrValue, CancellationToken, Graph, GraphBuilder, GraphEdge, PaperRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Counting method for pair contributions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountingMethod {
    Full,
    Fractional,
}

/// Edge-weight normalization applied after construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WeightNormalization {
    None,
    AssociationStrength,
    Fractionalization,
}

/// Which entity of a paper defines co-authorship nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoauthorshipEntity {
    Authors,
    Organizations,
    Countries,
}

/// Keyword field used for co-occurrence networks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeywordField {
    Author,
    Index,
    All,
}

/// Parameters of one network construction; stored on the result for
/// reproducibility (master §12.7).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NetworkBuildConfig {
    pub counting: CountingMethod,
    pub normalization: WeightNormalization,
    pub min_occurrences: usize,
    pub min_documents: usize,
    /// Minimum cited_by_count for paper-level nodes (citation/coupling).
    pub min_citations: i64,
    pub top_k_nodes: Option<usize>,
    pub largest_component_only: bool,
    pub remove_isolated_nodes: bool,
    pub seed: u64,
}

impl Default for NetworkBuildConfig {
    fn default() -> Self {
        Self {
            counting: CountingMethod::Full,
            normalization: WeightNormalization::None,
            min_occurrences: 1,
            min_documents: 1,
            min_citations: 0,
            top_k_nodes: None,
            largest_component_only: false,
            remove_isolated_nodes: false,
            seed: 42,
        }
    }
}

/// Built network plus the parameters and diagnostics that produced it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuiltNetwork {
    pub graph: Graph,
    pub parameters: NetworkBuildConfig,
    pub diagnostics: Vec<String>,
}

fn pair_weight(k: usize, counting: CountingMethod) -> f64 {
    match counting {
        CountingMethod::Full => 1.0,
        CountingMethod::Fractional => {
            if k >= 2 {
                1.0 / (k - 1) as f64
            } else {
                0.0
            }
        }
    }
}

/// Generic pairwise co-occurrence builder over per-document entity lists.
fn build_pairwise(
    documents: &[Vec<String>],
    config: &NetworkBuildConfig,
    directed: bool,
    node_label: impl Fn(&str) -> String,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    token.check()?;
    let mut occurrences: BTreeMap<String, usize> = BTreeMap::new();
    let mut pair_weights: BTreeMap<(String, String), f64> = BTreeMap::new();
    let mut pair_steps = 0usize;
    for (idx, entities) in documents.iter().enumerate() {
        if idx % 1024 == 0 {
            token.check()?;
        }
        // Dedup entities within a document, preserving first-seen order.
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut uniq: Vec<String> = Vec::new();
        for e in entities {
            let t = e.trim();
            if !t.is_empty() && seen.insert(t) {
                uniq.push(t.to_string());
            }
        }
        for e in &uniq {
            *occurrences.entry(e.clone()).or_default() += 1;
        }
        let k = uniq.len();
        if k < 2 {
            continue;
        }
        let w = pair_weight(k, config.counting);
        for i in 0..k {
            for j in (i + 1)..k {
                let key = if uniq[i] <= uniq[j] {
                    (uniq[i].clone(), uniq[j].clone())
                } else {
                    (uniq[j].clone(), uniq[i].clone())
                };
                *pair_weights.entry(key).or_default() += w;
                pair_steps += 1;
                if pair_steps == 1024 {
                    token.check()?;
                    pair_steps = 0;
                }
            }
        }
    }
    token.check()?;

    let min_occ = config.min_occurrences.max(config.min_documents);
    let mut kept: Vec<(String, usize)> = occurrences
        .into_iter()
        .filter(|(_, n)| *n >= min_occ)
        .collect();
    // Deterministic node ranking: occurrences desc, then entity asc.
    kept.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    if let Some(top_k) = config.top_k_nodes {
        kept.truncate(top_k);
    }
    let kept_set: BTreeSet<String> = kept.iter().map(|(e, _)| e.clone()).collect();
    let occ_map: BTreeMap<String, usize> = kept.iter().cloned().collect();

    let mut diagnostics = Vec::new();
    let mut builder = GraphBuilder::new(directed);
    for (entity, _occ) in &kept {
        builder.add_node(entity.clone(), node_label(entity));
    }
    let mut raw_edges: Vec<GraphEdge> = Vec::new();
    for ((a, b), w) in &pair_weights {
        if kept_set.contains(a) && kept_set.contains(b) && *w > 0.0 {
            raw_edges.push(GraphEdge::new(a.clone(), b.clone(), *w));
        }
    }
    let edges = normalize_edge_weights(raw_edges, config.normalization);

    let mut graph = builder.build();
    // Attach occurrence attributes.
    for node in &mut graph.nodes {
        if let Some(occ) = occ_map.get(&node.id) {
            node.attributes
                .insert("occurrences".to_string(), AttrValue::Number(*occ as f64));
        }
    }
    graph.edges = edges;
    apply_graph_filters(&mut graph, config, &mut diagnostics);
    graph.validate()?;
    token.check()?;
    Ok(BuiltNetwork {
        graph,
        parameters: config.clone(),
        diagnostics,
    })
}

/// Normalize edge weights in place semantics (Association Strength /
/// Fractionalization over undirected strengths; directed uses in+out sums).
pub fn normalize_edge_weights(
    edges: Vec<GraphEdge>,
    normalization: WeightNormalization,
) -> Vec<GraphEdge> {
    if normalization == WeightNormalization::None {
        return edges;
    }
    let mut strength: BTreeMap<String, f64> = BTreeMap::new();
    for e in &edges {
        *strength.entry(e.source.clone()).or_default() += e.weight.abs();
        *strength.entry(e.target.clone()).or_default() += e.weight.abs();
    }
    edges
        .into_iter()
        .map(|mut e| {
            let ci = strength.get(&e.source).copied().unwrap_or(0.0);
            let cj = strength.get(&e.target).copied().unwrap_or(0.0);
            e.weight = match normalization {
                WeightNormalization::None => e.weight,
                WeightNormalization::AssociationStrength => {
                    if ci > 0.0 && cj > 0.0 {
                        e.weight / (ci * cj)
                    } else {
                        0.0
                    }
                }
                WeightNormalization::Fractionalization => {
                    let denom = (ci * cj).sqrt();
                    if denom > 0.0 {
                        e.weight / denom
                    } else {
                        0.0
                    }
                }
            };
            e
        })
        .collect()
}

/// Apply the documented filter order: largest-component-only and
/// remove-isolated run after occurrence/top-k filtering, which already
/// happened during construction.
fn apply_graph_filters(
    graph: &mut Graph,
    config: &NetworkBuildConfig,
    diagnostics: &mut Vec<String>,
) {
    if config.largest_component_only && graph.nodes.len() > 1 {
        let keep = largest_component_nodes(graph);
        let before = graph.nodes.len();
        graph.nodes.retain(|n| keep.contains(&n.id));
        graph
            .edges
            .retain(|e| keep.contains(&e.source) && keep.contains(&e.target));
        diagnostics.push(format!(
            "largest_component_only: kept {} of {before} nodes",
            graph.nodes.len()
        ));
    }
    if config.remove_isolated_nodes {
        let connected: BTreeSet<String> = graph
            .edges
            .iter()
            .flat_map(|e| [e.source.clone(), e.target.clone()])
            .collect();
        let before = graph.nodes.len();
        graph.nodes.retain(|n| connected.contains(&n.id));
        diagnostics.push(format!(
            "remove_isolated_nodes: dropped {} isolated nodes",
            before - graph.nodes.len()
        ));
    }
}

fn largest_component_nodes(graph: &Graph) -> BTreeSet<String> {
    let mut adjacency: HashMap<String, Vec<String>> = HashMap::new();
    for e in &graph.edges {
        adjacency
            .entry(e.source.clone())
            .or_default()
            .push(e.target.clone());
        adjacency
            .entry(e.target.clone())
            .or_default()
            .push(e.source.clone());
    }
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut best: Vec<String> = Vec::new();
    for node in &graph.nodes {
        if visited.contains(&node.id) {
            continue;
        }
        let mut stack = vec![node.id.clone()];
        let mut component = Vec::new();
        while let Some(current) = stack.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            component.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for n in neighbors {
                    if !visited.contains(n) {
                        stack.push(n.clone());
                    }
                }
            }
        }
        if component.len() > best.len() {
            best = component;
        }
    }
    best.into_iter().collect()
}

fn entities_of(paper: &PaperRecord, entity: CoauthorshipEntity) -> Vec<String> {
    match entity {
        CoauthorshipEntity::Authors => paper.authors.clone(),
        CoauthorshipEntity::Organizations => paper.affiliations.clone(),
        CoauthorshipEntity::Countries => paper.countries.clone(),
    }
}

/// Co-authorship network (authors, organizations, or countries).
pub fn coauthorship_network(
    papers: &[PaperRecord],
    entity: CoauthorshipEntity,
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    let docs: Vec<Vec<String>> = papers.iter().map(|p| entities_of(p, entity)).collect();
    build_pairwise(&docs, config, false, |e| e.to_string(), token)
}

fn keywords_of(paper: &PaperRecord, field: KeywordField) -> Vec<String> {
    match field {
        KeywordField::Author => paper.author_keywords.clone(),
        KeywordField::Index => paper.index_keywords.clone(),
        KeywordField::All => {
            let mut v = paper.author_keywords.clone();
            v.extend(paper.index_keywords.iter().cloned());
            v
        }
    }
}

/// Keyword co-occurrence network.
pub fn cooccurrence_network(
    papers: &[PaperRecord],
    field: KeywordField,
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    let docs: Vec<Vec<String>> = papers.iter().map(|p| keywords_of(p, field)).collect();
    build_pairwise(&docs, config, false, |e| e.to_string(), token)
}

/// Co-occurrence network over externally extracted terms (one term list per
/// paper, aligned by index). Length mismatches are a caller error.
pub fn term_cooccurrence_network(
    terms_per_paper: &[Vec<String>],
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    build_pairwise(terms_per_paper, config, false, |e| e.to_string(), token)
}

fn normalized_ref_keys(paper: &PaperRecord) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in &paper.references {
        let key = reference_key(&parse_reference(raw));
        if seen.insert(key.clone()) {
            out.push(key);
        }
    }
    out
}

/// Bibliographic coupling: two papers are linked by shared cited references.
/// Full counting weights the shared count; fractional counting weights each
/// shared reference by `2 / (|R_a| + |R_b|)` (harmonic reference-list size
/// normalization, documented project definition).
pub fn bibliographic_coupling(
    papers: &[PaperRecord],
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    let mut diagnostics = Vec::new();
    let eligible: Vec<usize> = papers
        .iter()
        .enumerate()
        .filter(|(_, p)| p.cited_by_count.unwrap_or(0) >= config.min_citations)
        .map(|(i, _)| i)
        .collect();
    let mut ref_lists: Vec<Vec<String>> = Vec::with_capacity(eligible.len());
    for (pos, &i) in eligible.iter().enumerate() {
        if pos % 1_024 == 0 {
            token.check()?;
        }
        ref_lists.push(normalized_ref_keys(&papers[i]));
    }

    // Inverted index reference -> eligible positions.
    let mut postings: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut posting_steps = 0usize;
    for (pos, refs) in ref_lists.iter().enumerate() {
        if pos % 1_024 == 0 {
            token.check()?;
        }
        for r in refs {
            postings.entry(r.clone()).or_default().push(pos);
            posting_steps += 1;
            if posting_steps == 8_192 {
                token.check()?;
                posting_steps = 0;
            }
        }
    }
    let mut pair_shared: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut pair_steps = 0usize;
    for posting in postings.values() {
        if posting.len() < 2 {
            continue;
        }
        token.check()?;
        for x in 0..posting.len() {
            for y in (x + 1)..posting.len() {
                *pair_shared.entry((posting[x], posting[y])).or_default() += 1;
                pair_steps += 1;
                if pair_steps == 8_192 {
                    token.check()?;
                    pair_steps = 0;
                }
            }
        }
    }

    let mut builder = GraphBuilder::new(false);
    for &paper_idx in &eligible {
        token.check()?;
        let paper = &papers[paper_idx];
        let label = paper
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| paper.id.clone());
        builder.add_node(paper.id.clone(), label);
    }
    let mut raw_edges = Vec::new();
    for ((a, b), shared) in &pair_shared {
        let ra = ref_lists[*a].len() as f64;
        let rb = ref_lists[*b].len() as f64;
        let weight = match config.counting {
            CountingMethod::Full => *shared as f64,
            CountingMethod::Fractional => {
                if ra + rb > 0.0 {
                    (*shared as f64) * 2.0 / (ra + rb)
                } else {
                    0.0
                }
            }
        };
        raw_edges.push(GraphEdge::new(
            papers[eligible[*a]].id.clone(),
            papers[eligible[*b]].id.clone(),
            weight,
        ));
    }
    let edges = normalize_edge_weights(raw_edges, config.normalization);
    let mut graph = builder.build();
    // Occurrence attribute = cited reference count of the paper.
    let ref_count: BTreeMap<String, f64> = eligible
        .iter()
        .zip(ref_lists.iter())
        .map(|(&pi, refs)| (papers[pi].id.clone(), refs.len() as f64))
        .collect();
    for node in &mut graph.nodes {
        if let Some(n) = ref_count.get(&node.id) {
            node.attributes
                .insert("reference_count".to_string(), AttrValue::Number(*n));
        }
    }
    graph.edges = edges;
    apply_graph_filters(&mut graph, config, &mut diagnostics);
    graph.validate()?;
    Ok(BuiltNetwork {
        graph,
        parameters: config.clone(),
        diagnostics,
    })
}

/// Which cited-reference aspect defines co-citation nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CocitationAspect {
    References,
    Sources,
    Authors,
}

fn cocitation_keys(paper: &PaperRecord, aspect: CocitationAspect) -> (Vec<String>, Vec<String>) {
    // Returns (keys, labels aligned by key order of first appearance).
    let mut keys = Vec::new();
    let mut labels = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in &paper.references {
        let parsed = parse_reference(raw);
        let (key, label) = match aspect {
            CocitationAspect::References => {
                let k = reference_key(&parsed);
                let l = raw.chars().take(80).collect::<String>();
                (k, l)
            }
            CocitationAspect::Sources => match &parsed.source {
                Some(s) => (format!("source:{}", s.to_lowercase()), s.clone()),
                None => continue,
            },
            CocitationAspect::Authors => match &parsed.first_author_surname {
                Some(s) => (format!("author:{s}"), s.clone()),
                None => continue,
            },
        };
        if seen.insert(key.clone()) {
            keys.push(key);
            labels.push(label);
        }
    }
    (keys, labels)
}

/// Co-citation network (by cited references, cited sources, or cited authors).
pub fn cocitation_network(
    papers: &[PaperRecord],
    aspect: CocitationAspect,
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    let mut all_labels: BTreeMap<String, String> = BTreeMap::new();
    let mut docs: Vec<Vec<String>> = Vec::with_capacity(papers.len());
    for paper in papers {
        let (keys, labels) = cocitation_keys(paper, aspect);
        for (k, l) in keys.iter().zip(labels.iter()) {
            all_labels.entry(k.clone()).or_insert_with(|| l.clone());
        }
        docs.push(keys);
    }
    let mut built = build_pairwise(
        &docs,
        config,
        false,
        |k| all_labels.get(k).cloned().unwrap_or_else(|| k.to_string()),
        token,
    )?;
    built
        .diagnostics
        .push(format!("co-citation aspect: {aspect:?}"));
    Ok(built)
}

/// Extract a corpus-internal identifier from a raw reference string:
/// DOI (normalized), otherwise None. OpenAlex/PMID substrings are also
/// honored when present.
fn reference_target_id(raw: &str, parsed: &crate::reference::ParsedReference) -> Option<String> {
    if let Some(doi) = &parsed.doi {
        return Some(format!("doi:{doi}"));
    }
    for token in raw.split(|c: char| c.is_whitespace() || c == ';' || c == ',') {
        let t = token.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']'));
        if t.starts_with("10.") {
            if let Some(d) = bibsna_model::text::normalize_doi(t) {
                return Some(format!("doi:{d}"));
            }
        }
    }
    None
}

/// Citation network among corpus papers (directed). A paper links to another
/// corpus paper when one of its raw references carries the target's DOI.
/// Weight counts matching references (duplicates between the same ordered
/// pair accumulate). Self-citations are kept as self-loops (policy stated
/// in diagnostics) so callers can filter them explicitly.
pub fn citation_network(
    papers: &[PaperRecord],
    config: &NetworkBuildConfig,
    token: &CancellationToken,
) -> Result<BuiltNetwork> {
    let mut diagnostics = Vec::new();
    let mut by_key: HashMap<String, usize> = HashMap::new();
    for (i, p) in papers.iter().enumerate() {
        if let Some(doi) = &p.doi {
            by_key.entry(format!("doi:{doi}")).or_insert(i);
        }
        if let Some(oa) = &p.openalex_id {
            by_key.entry(format!("openalex:{oa}")).or_insert(i);
        }
        if let Some(pmid) = &p.pmid {
            by_key.entry(format!("pmid:{pmid}")).or_insert(i);
        }
    }
    let mut builder = GraphBuilder::new(true);
    for (i, p) in papers.iter().enumerate() {
        if i % 1024 == 0 {
            token.check()?;
        }
        if p.cited_by_count.unwrap_or(0) < config.min_citations {
            continue;
        }
        let label = p
            .title
            .clone()
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| p.id.clone());
        builder.add_node(p.id.clone(), label);
    }
    let eligible_ids: BTreeSet<String> = papers
        .iter()
        .filter(|p| p.cited_by_count.unwrap_or(0) >= config.min_citations)
        .map(|p| p.id.clone())
        .collect();

    let mut counts: BTreeMap<(String, String), f64> = BTreeMap::new();
    for p in papers {
        if !eligible_ids.contains(&p.id) {
            continue;
        }
        for raw in &p.references {
            let parsed = parse_reference(raw);
            let mut target: Option<usize> = None;
            if let Some(key) = reference_target_id(raw, &parsed) {
                target = by_key.get(&key).copied();
            }
            if target.is_none() {
                // Deterministic fallback: OpenAlex id substring in raw text.
                for (ti, cand) in papers.iter().enumerate() {
                    if let Some(oa) = &cand.openalex_id {
                        if raw.contains(oa.as_str()) {
                            target = Some(ti);
                            break;
                        }
                    }
                }
            }
            if let Some(ti) = target {
                let target_id = papers[ti].id.clone();
                if papers[ti].cited_by_count.unwrap_or(0) >= config.min_citations {
                    *counts.entry((p.id.clone(), target_id)).or_default() += 1.0;
                }
            }
        }
    }
    let mut raw_edges: Vec<GraphEdge> = counts
        .into_iter()
        .map(|((s, t), w)| GraphEdge::new(s, t, w))
        .collect();
    let self_loops = raw_edges.iter().filter(|e| e.is_self_loop()).count();
    if self_loops > 0 {
        diagnostics.push(format!(
            "citation network retains {self_loops} self-loop(s) by policy"
        ));
    }
    raw_edges = normalize_edge_weights(raw_edges, config.normalization);
    let mut graph = builder.build();
    for node in &mut graph.nodes {
        if let Some(p) = papers.iter().find(|p| p.id == node.id) {
            if let Some(c) = p.cited_by_count {
                node.attributes
                    .insert("citations".to_string(), AttrValue::Number(c as f64));
            }
        }
    }
    graph.edges = raw_edges;
    apply_graph_filters(&mut graph, config, &mut diagnostics);
    if let Err(e) = graph.validate() {
        return Err(NetgenError::InvalidInput(e.to_string()));
    }
    Ok(BuiltNetwork {
        graph,
        parameters: config.clone(),
        diagnostics,
    })
}

// ---------------------------------------------------------------------------
// Bipartite projection (master §12.6)
// ---------------------------------------------------------------------------

/// One weighted bipartite link (left entity × right entity).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BipartiteEdge {
    pub left: String,
    pub right: String,
    pub weight: f64,
}

/// Projection similarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionMode {
    Raw,
    Jaccard,
    Cosine,
}

/// Project a bipartite graph onto its left-mode entities using a fresh token.
///
/// This legacy entry point retains its original signature and projection
/// semantics. New callers that need cooperative cancellation should use
/// [`bipartite_projection_cancellable`].
pub fn bipartite_projection(edges: &[BipartiteEdge], mode: ProjectionMode) -> Result<Graph> {
    bipartite_projection_cancellable(edges, mode, &CancellationToken::new())
}

/// Project a bipartite graph onto its left-mode entities with cooperative
/// cancellation during aggregation and pairwise similarity computation.
pub fn bipartite_projection_cancellable(
    edges: &[BipartiteEdge],
    mode: ProjectionMode,
    token: &CancellationToken,
) -> Result<Graph> {
    token.check()?;
    let mut by_left: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    for (index, e) in edges.iter().enumerate() {
        if index % 1024 == 0 {
            token.check()?;
        }
        if !e.weight.is_finite() {
            return Err(NetgenError::InvalidInput(
                "non-finite bipartite edge weight".to_string(),
            ));
        }
        *by_left
            .entry(e.left.clone())
            .or_default()
            .entry(e.right.clone())
            .or_default() += e.weight;
    }
    let mut lefts = Vec::with_capacity(by_left.len());
    for (index, left) in by_left.keys().enumerate() {
        if index % 1024 == 0 {
            token.check()?;
        }
        lefts.push(left.clone());
    }
    let mut builder = GraphBuilder::new(false);
    for (index, left) in lefts.iter().enumerate() {
        if index % 1024 == 0 {
            token.check()?;
        }
        builder.add_node(left.clone(), left.clone());
    }
    let mut graph = builder.build();
    for (index, node) in graph.nodes.iter_mut().enumerate() {
        if index % 1024 == 0 {
            token.check()?;
        }
        if let Some(map) = by_left.get(&node.id) {
            node.attributes.insert(
                "bipartite_degree".to_string(),
                AttrValue::Number(map.len() as f64),
            );
        }
    }
    for i in 0..lefts.len() {
        token.check()?;
        for (offset, j) in ((i + 1)..lefts.len()).enumerate() {
            if offset % 256 == 0 {
                token.check()?;
            }
            let (a, b) = (&lefts[i], &lefts[j]);
            let ma = &by_left[a];
            let mb = &by_left[b];
            let weight = match mode {
                ProjectionMode::Raw => {
                    let mut sum = 0.0;
                    for (step, (k, va)) in ma.iter().enumerate() {
                        if step % 1024 == 0 {
                            token.check()?;
                        }
                        if let Some(vb) = mb.get(k) {
                            sum += va * vb;
                        }
                    }
                    sum
                }
                ProjectionMode::Jaccard => {
                    let mut inter = 0usize;
                    for (step, k) in ma.keys().enumerate() {
                        if step % 1024 == 0 {
                            token.check()?;
                        }
                        if mb.contains_key(k) {
                            inter += 1;
                        }
                    }
                    // Both maps have unique keys, so their union size follows
                    // directly from the intersection without another allocation.
                    let union = ma.len() + mb.len() - inter;
                    if union > 0 {
                        inter as f64 / union as f64
                    } else {
                        0.0
                    }
                }
                ProjectionMode::Cosine => {
                    let mut dot = 0.0;
                    let mut squared_norm_a = 0.0;
                    for (step, (k, va)) in ma.iter().enumerate() {
                        if step % 1024 == 0 {
                            token.check()?;
                        }
                        squared_norm_a += va * va;
                        if let Some(vb) = mb.get(k) {
                            dot += va * vb;
                        }
                    }
                    let mut squared_norm_b = 0.0;
                    for (step, vb) in mb.values().enumerate() {
                        if step % 1024 == 0 {
                            token.check()?;
                        }
                        squared_norm_b += vb * vb;
                    }
                    let norm_a = squared_norm_a.sqrt();
                    let norm_b = squared_norm_b.sqrt();
                    if norm_a > 0.0 && norm_b > 0.0 {
                        dot / (norm_a * norm_b)
                    } else {
                        0.0
                    }
                }
            };
            if weight > 0.0 {
                graph
                    .edges
                    .push(GraphEdge::new(a.clone(), b.clone(), weight));
            }
        }
    }
    token.check()?;
    graph.validate()?;
    token.check()?;
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(id: &str) -> PaperRecord {
        let mut p = PaperRecord::new(id);
        p.source_database = "test".to_string();
        p
    }

    #[test]
    fn coauthorship_full_vs_fractional() {
        let mut p1 = paper("p1");
        p1.authors = vec!["A".into(), "B".into(), "C".into()];
        let mut p2 = paper("p2");
        p2.authors = vec!["A".into(), "B".into()];
        let papers = vec![p1, p2];
        let full = coauthorship_network(
            &papers,
            CoauthorshipEntity::Authors,
            &NetworkBuildConfig::default(),
            &CancellationToken::new(),
        )
        .expect("full");
        let frac_cfg = NetworkBuildConfig {
            counting: CountingMethod::Fractional,
            ..NetworkBuildConfig::default()
        };
        let frac = coauthorship_network(
            &papers,
            CoauthorshipEntity::Authors,
            &frac_cfg,
            &CancellationToken::new(),
        )
        .expect("frac");
        let w_ab = |g: &Graph| {
            g.edges
                .iter()
                .find(|e| {
                    (e.source == "A" && e.target == "B") || (e.source == "B" && e.target == "A")
                })
                .map(|e| e.weight)
                .unwrap_or(0.0)
        };
        // A-B pair: full = p1(1) + p2(1) = 2; fractional = 1/2 + 1/1 = 1.5
        assert_eq!(w_ab(&full.graph), 2.0);
        assert_eq!(w_ab(&frac.graph), 1.5);
    }

    #[test]
    fn association_strength_triangle() {
        let mut p1 = paper("p1");
        p1.author_keywords = vec!["a".into(), "b".into(), "c".into()];
        let cfg = NetworkBuildConfig {
            normalization: WeightNormalization::AssociationStrength,
            ..NetworkBuildConfig::default()
        };
        let net =
            cooccurrence_network(&[p1], KeywordField::Author, &cfg, &CancellationToken::new())
                .expect("net");
        // Each C_i = 2 -> s = 1/(2*2) = 0.25
        assert_eq!(net.graph.edges.len(), 3);
        assert!(net
            .graph
            .edges
            .iter()
            .all(|e| (e.weight - 0.25).abs() < 1e-12));
    }

    #[test]
    fn coupling_and_cocitation() {
        let mut a = paper("a");
        a.references = vec![
            "Smith 2020 doi:10.1000/R1".into(),
            "Doe 2019 doi:10.1000/R2".into(),
        ];
        let mut b = paper("b");
        b.references = vec![
            "Smith 2020 doi:10.1000/R1".into(),
            "Roe 2018 doi:10.1000/R3".into(),
        ];
        let papers = vec![a, b];
        let coupling = bibliographic_coupling(
            &papers,
            &NetworkBuildConfig::default(),
            &CancellationToken::new(),
        )
        .expect("coupling");
        assert_eq!(coupling.graph.edges.len(), 1);
        assert_eq!(coupling.graph.edges[0].weight, 1.0);

        let cocit = cocitation_network(
            &papers,
            CocitationAspect::References,
            &NetworkBuildConfig::default(),
            &CancellationToken::new(),
        )
        .expect("cocit");
        assert_eq!(cocit.graph.nodes.len(), 3);
        // pairs: (R1,R2) from a, (R1,R3) from b
        assert_eq!(cocit.graph.edges.len(), 2);
    }

    #[test]
    fn citation_network_doi_matching() {
        let mut target = paper("target");
        target.doi = Some("10.1000/t".to_string());
        target.title = Some("Target Work".into());
        let mut citing = paper("citing");
        citing.references = vec!["Someone 2021 doi: https://doi.org/10.1000/T".into()];
        let net = citation_network(
            &[target, citing],
            &NetworkBuildConfig::default(),
            &CancellationToken::new(),
        )
        .expect("citation");
        assert!(net.graph.directed);
        assert_eq!(net.graph.edges.len(), 1);
        assert_eq!(net.graph.edges[0].source, "citing");
        assert_eq!(net.graph.edges[0].target, "target");
    }

    #[test]
    fn bipartite_projection_modes() {
        let edges = vec![
            BipartiteEdge {
                left: "a".into(),
                right: "x".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "a".into(),
                right: "y".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "b".into(),
                right: "x".into(),
                weight: 1.0,
            },
            BipartiteEdge {
                left: "b".into(),
                right: "z".into(),
                weight: 1.0,
            },
        ];
        let jac = bipartite_projection(&edges, ProjectionMode::Jaccard).expect("jac");
        assert_eq!(jac.edges.len(), 1);
        assert!((jac.edges[0].weight - 1.0 / 3.0).abs() < 1e-12);
        let cos = bipartite_projection(&edges, ProjectionMode::Cosine).expect("cos");
        assert!((cos.edges[0].weight - 0.5).abs() < 1e-12);
        let raw = bipartite_projection(&edges, ProjectionMode::Raw).expect("raw");
        assert_eq!(raw.edges[0].weight, 1.0);
    }

    #[test]
    fn bipartite_projection_cancellation_precedes_empty_input() {
        let token = CancellationToken::new();
        token.cancel();
        let result = bipartite_projection_cancellable(&[], ProjectionMode::Raw, &token);
        assert!(matches!(result, Err(NetgenError::Cancelled)));

        let graph = bipartite_projection_cancellable(
            &[],
            ProjectionMode::Jaccard,
            &CancellationToken::new(),
        )
        .expect("empty projection");
        assert!(graph.nodes.is_empty());
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn pairwise_network_checks_cancellation_for_empty_input() {
        let token = CancellationToken::new();
        token.cancel();
        let result = term_cooccurrence_network(&[], &NetworkBuildConfig::default(), &token);
        assert!(matches!(result, Err(NetgenError::Cancelled)));
    }
}
