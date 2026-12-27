//! `res-discovery` — Tier 1 discovery & impact (T1-01 .. T1-08).
//!
//! Pure, deterministic, offline algorithms over in-memory data. Retrieval from
//! OpenAlex is performed by the caller; this crate never performs I/O
//! (RES-HC-08, RES-HC-11). Every formula is covered by a hand-computed test.
//! Status per sub-feature is listed in `docs/research-audit.md` §4.

pub mod bubble;
pub mod derivative;
pub mod layout;
pub mod shortest;
pub mod svg;
pub mod tree;

use res_model::SeededRng;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use thiserror::Error;

/// Feature identifiers owned by this crate.
pub const MODULE_IDS: [&str; 8] = [
    "T1-01", "T1-02", "T1-03", "T1-04", "T1-05", "T1-06", "T1-07", "T1-08",
];

/// Errors for Tier 1 algorithms.
#[derive(Debug, Error, PartialEq)]
pub enum DiscoveryError {
    /// Input violates a documented precondition.
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

/// Result alias for this crate.
pub type DiscoveryResult<T> = Result<T, DiscoveryError>;

fn invalid<T>(message: impl Into<String>) -> DiscoveryResult<T> {
    Err(DiscoveryError::InvalidInput(message.into()))
}

/// Opaque local paper identifier.
pub type PaperId = String;
/// Ordered set of paper identifiers (ordering gives deterministic iteration).
pub type IdSet = BTreeSet<PaperId>;
/// Ordered adjacency: node → neighbours.
pub type Adjacency = BTreeMap<PaperId, IdSet>;

// ---------------------------------------------------------------------------
// T1-01 Seed-paper similarity
// ---------------------------------------------------------------------------

/// Salton cosine `|A∩B| / sqrt(|A|·|B|)`; `0.0` when either set is empty.
pub fn salton_cosine(a: &IdSet, b: &IdSet) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let shared = a.intersection(b).count() as f64;
    shared / ((a.len() as f64) * (b.len() as f64)).sqrt()
}

fn pair_cosine(map: &Adjacency, u: &str, v: &str) -> f64 {
    match (map.get(u), map.get(v)) {
        (Some(a), Some(b)) => salton_cosine(a, b),
        _ => 0.0,
    }
}

/// Bibliographic coupling `BC(u, v)` from the reference lists `R_u`.
pub fn bibliographic_coupling(references: &Adjacency, u: &str, v: &str) -> f64 {
    pair_cosine(references, u, v)
}

/// Co-citation `CC(u, v)` from the citing sets `C_u`.
pub fn co_citation(citers: &Adjacency, u: &str, v: &str) -> f64 {
    pair_cosine(citers, u, v)
}

/// Similarity metric selector (T1-01 `metric`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimilarityMetric {
    /// Mean co-citation with the seeds.
    CoCitation,
    /// Mean bibliographic coupling with the seeds.
    BibCoupling,
    /// `α·mean(BC) + (1−α)·mean(CC)`.
    CombinedSalton,
}

/// `Sim(u, S)` against the seed set `S`.
///
/// `alpha` must lie in `0..=1` and `seeds` must be non-empty.
pub fn seed_similarity(
    candidate: &str,
    seeds: &[&str],
    references: &Adjacency,
    citers: &Adjacency,
    metric: SimilarityMetric,
    alpha: f64,
) -> DiscoveryResult<f64> {
    if seeds.is_empty() {
        return invalid("seeds must not be empty");
    }
    if !(0.0..=1.0).contains(&alpha) {
        return invalid("alpha must be within 0..=1");
    }
    let n = seeds.len() as f64;
    let mean_bc = seeds
        .iter()
        .map(|s| bibliographic_coupling(references, candidate, s))
        .sum::<f64>()
        / n;
    let mean_cc = seeds
        .iter()
        .map(|s| co_citation(citers, candidate, s))
        .sum::<f64>()
        / n;
    Ok(match metric {
        SimilarityMetric::BibCoupling => mean_bc,
        SimilarityMetric::CoCitation => mean_cc,
        SimilarityMetric::CombinedSalton => alpha * mean_bc + (1.0 - alpha) * mean_cc,
    })
}

/// Keep the top `max_nodes` finite scores; ties break by identifier.
///
/// `max_nodes` must lie in `10..=150` (master prompt §7.1).
pub fn rank_candidates(
    scores: &[(PaperId, f64)],
    max_nodes: usize,
) -> DiscoveryResult<Vec<(PaperId, f64)>> {
    if !(10..=150).contains(&max_nodes) {
        return invalid("max_nodes must be within 10..=150");
    }
    let mut ranked: Vec<(PaperId, f64)> = scores
        .iter()
        .filter(|(_, score)| score.is_finite())
        .cloned()
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.truncate(max_nodes);
    Ok(ranked)
}

/// Normalise a DOI: trim, lowercase, strip a DOI-resolver prefix.
pub fn normalize_doi(raw: &str) -> DiscoveryResult<String> {
    let lower = raw.trim().to_ascii_lowercase();
    let stripped = lower
        .strip_prefix("https://doi.org/")
        .or_else(|| lower.strip_prefix("http://doi.org/"))
        .or_else(|| lower.strip_prefix("doi:"))
        .unwrap_or(lower.as_str());
    if !stripped.starts_with("10.")
        || !stripped.contains('/')
        || stripped.contains(char::is_whitespace)
    {
        return invalid("DOI must look like 10.xxxx/...");
    }
    Ok(stripped.to_string())
}

// ---------------------------------------------------------------------------
// T1-02 Prior works
// ---------------------------------------------------------------------------

/// One prior work ranked by in-seed usage, then global citations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorWork {
    /// Referenced paper identifier.
    pub id: PaperId,
    /// Number of seed-set papers that reference it.
    pub local_citations: usize,
    /// Global citation count supplied by the caller (0 when unknown).
    pub global_citations: u64,
}

/// Aggregate the references of `seed_set` papers.
pub fn prior_works(
    references: &Adjacency,
    seed_set: &IdSet,
    global_citations: &BTreeMap<PaperId, u64>,
) -> Vec<PriorWork> {
    let mut local: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in seed_set {
        if let Some(refs) = references.get(seed) {
            for reference in refs {
                *local.entry(reference.as_str()).or_insert(0) += 1;
            }
        }
    }
    let mut out: Vec<PriorWork> = local
        .into_iter()
        .map(|(id, count)| PriorWork {
            id: id.to_string(),
            local_citations: count,
            global_citations: global_citations.get(id).copied().unwrap_or(0),
        })
        .collect();
    out.sort_by(|a, b| {
        b.local_citations
            .cmp(&a.local_citations)
            .then(b.global_citations.cmp(&a.global_citations))
            .then(a.id.cmp(&b.id))
    });
    out
}

// ---------------------------------------------------------------------------
// T1-03 Chronological timeline helpers
// ---------------------------------------------------------------------------

/// `log10(c+1) / log10(max+1)` in `0..=1`; `0.0` when `max == 0`.
pub fn normalized_log_citations(citations: u64, max_citations: u64) -> f64 {
    if max_citations == 0 {
        return 0.0;
    }
    ((citations as f64) + 1.0).log10() / ((max_citations as f64) + 1.0).log10()
}

/// Deterministic jitter in `[-amplitude, amplitude)` derived from `seed` and `id`.
///
/// Used to separate papers published in the same year (RES-HC-08).
pub fn deterministic_jitter(seed: u64, id: &str, amplitude: f64) -> DiscoveryResult<f64> {
    if !amplitude.is_finite() || amplitude < 0.0 {
        return invalid("amplitude must be finite and >= 0");
    }
    // FNV-1a over the identifier bytes, then mixed with the explicit seed.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in id.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut rng = SeededRng::new(seed ^ hash);
    Ok((rng.next_unit_f64() * 2.0 - 1.0) * amplitude)
}

// ---------------------------------------------------------------------------
// T1-04 Bridge papers & shortest citation paths
// ---------------------------------------------------------------------------

/// Bridge score `sqrt(Sim(u,A)·Sim(u,B))`; high only when both are high.
pub fn bridge_score(sim_a: f64, sim_b: f64) -> DiscoveryResult<f64> {
    if !(sim_a.is_finite() && sim_b.is_finite() && sim_a >= 0.0 && sim_b >= 0.0) {
        return invalid("similarities must be finite and >= 0");
    }
    Ok((sim_a * sim_b).sqrt())
}

/// Rank papers present in both similarity maps by bridge score (descending).
pub fn bridge_ranking(
    sim_a: &BTreeMap<PaperId, f64>,
    sim_b: &BTreeMap<PaperId, f64>,
) -> DiscoveryResult<Vec<(PaperId, f64)>> {
    let mut out = Vec::new();
    for (id, a) in sim_a {
        if let Some(b) = sim_b.get(id) {
            let score = bridge_score(*a, *b)?;
            if score > 0.0 {
                out.push((id.clone(), score));
            }
        }
    }
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    Ok(out)
}

/// Make an undirected view: every edge `u→v` also yields `v→u`.
pub fn symmetric_closure(adj: &Adjacency) -> Adjacency {
    let mut out = adj.clone();
    for (u, neighbours) in adj {
        for v in neighbours {
            out.entry(v.clone()).or_default().insert(u.clone());
        }
    }
    out
}

/// Up to `max_paths` shortest (unweighted) paths from `from` to `to`.
///
/// Traverses `adj` as given: pass [`symmetric_closure`] for undirected search.
/// `max_paths` must lie in `1..=5` (master prompt §7.4). Returns an empty list
/// when no path exists. Output order is deterministic.
pub fn shortest_paths(
    adj: &Adjacency,
    from: &str,
    to: &str,
    max_paths: usize,
) -> DiscoveryResult<Vec<Vec<PaperId>>> {
    if !(1..=5).contains(&max_paths) {
        return invalid("max_paths must be within 1..=5");
    }
    if from == to {
        return Ok(vec![vec![from.to_string()]]);
    }
    let mut dist: BTreeMap<&str, usize> = BTreeMap::new();
    let mut preds: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    dist.insert(from, 0);
    let mut queue: VecDeque<&str> = VecDeque::from([from]);
    while let Some(u) = queue.pop_front() {
        let Some(&du) = dist.get(u) else { continue };
        let Some(neighbours) = adj.get(u) else {
            continue;
        };
        for v in neighbours {
            let v = v.as_str();
            match dist.get(v).copied() {
                None => {
                    dist.insert(v, du + 1);
                    preds.entry(v).or_default().push(u);
                    queue.push_back(v);
                }
                Some(dv) if dv == du + 1 => preds.entry(v).or_default().push(u),
                _ => {}
            }
        }
    }
    if !dist.contains_key(to) {
        return Ok(Vec::new());
    }

    // Iterative backtracking over the predecessor DAG (no recursion).
    let mut out: Vec<Vec<PaperId>> = Vec::new();
    let mut path: Vec<&str> = vec![to];
    let mut next_index: Vec<usize> = vec![0];
    while out.len() < max_paths {
        let Some(&node) = path.last() else { break };
        if node == from {
            out.push(path.iter().rev().map(|s| (*s).to_string()).collect());
            path.pop();
            next_index.pop();
            continue;
        }
        let candidate = match (preds.get(node), next_index.last()) {
            (Some(list), Some(&i)) if i < list.len() => Some(list[i]),
            _ => None,
        };
        match candidate {
            Some(pred) => {
                if let Some(last) = next_index.last_mut() {
                    *last += 1;
                }
                path.push(pred);
                next_index.push(0);
            }
            None => {
                path.pop();
                next_index.pop();
                if path.is_empty() {
                    break;
                }
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// T1-05 Direct citation DAG & core publications
// ---------------------------------------------------------------------------

/// Citation DAG plus audit counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationDag {
    /// Acyclic `citing → cited` adjacency.
    pub edges: Adjacency,
    /// Self-citation edges ignored on input.
    pub self_loops_removed: usize,
    /// Edges removed as chronology anomalies or to break residual cycles.
    pub cycle_broken_count: usize,
}

const WHITE: u8 = 0;
const GRAY: u8 = 1;
const BLACK: u8 = 2;

/// Build the direct citation DAG from `(citing, cited)` pairs.
///
/// 1. Self-loops are dropped and counted.
/// 2. An edge whose cited paper is dated *after* the citing paper is a date
///    anomaly and is dropped (counted in `cycle_broken_count`).
/// 3. Any remaining cycle is broken deterministically: DFS in sorted order
///    removes each back edge (counted in `cycle_broken_count`).
pub fn build_citation_dag(
    edges: &[(PaperId, PaperId)],
    years: &BTreeMap<PaperId, i32>,
) -> CitationDag {
    let mut adj: Adjacency = BTreeMap::new();
    let mut self_loops_removed = 0usize;
    let mut cycle_broken_count = 0usize;
    for (citing, cited) in edges {
        if citing == cited {
            self_loops_removed += 1;
            continue;
        }
        if let (Some(y_citing), Some(y_cited)) = (years.get(citing), years.get(cited))
            && y_cited > y_citing
        {
            cycle_broken_count += 1;
            continue;
        }
        adj.entry(citing.clone()).or_default().insert(cited.clone());
        adj.entry(cited.clone()).or_default();
    }

    let nodes: Vec<PaperId> = adj.keys().cloned().collect();
    let mut color: BTreeMap<PaperId, u8> = nodes.iter().map(|n| (n.clone(), WHITE)).collect();
    for start in &nodes {
        if color.get(start).copied() != Some(WHITE) {
            continue;
        }
        color.insert(start.clone(), GRAY);
        let mut stack: Vec<(PaperId, Vec<PaperId>, usize)> =
            vec![(start.clone(), children(&adj, start), 0)];
        while let Some(top) = stack.len().checked_sub(1) {
            let (node, child_index, has_child) = {
                let frame = &stack[top];
                (frame.0.clone(), frame.2, frame.2 < frame.1.len())
            };
            if !has_child {
                color.insert(node, BLACK);
                stack.pop();
                continue;
            }
            stack[top].2 += 1;
            let child = stack[top].1[child_index].clone();
            match color.get(&child).copied().unwrap_or(BLACK) {
                GRAY => {
                    if let Some(set) = adj.get_mut(&node) {
                        set.remove(&child);
                    }
                    cycle_broken_count += 1;
                }
                WHITE => {
                    color.insert(child.clone(), GRAY);
                    let kids = children(&adj, &child);
                    stack.push((child, kids, 0));
                }
                _ => {}
            }
        }
    }

    CitationDag {
        edges: adj,
        self_loops_removed,
        cycle_broken_count,
    }
}

fn children(adj: &Adjacency, node: &str) -> Vec<PaperId> {
    adj.get(node)
        .map(|set| set.iter().cloned().collect())
        .unwrap_or_default()
}

/// Core publications: the `k`-core of an undirected graph (iterative peeling).
///
/// `k` must be at least 1. Nodes whose degree within the surviving subgraph
/// falls below `k` are removed until none remain.
pub fn k_core(undirected: &Adjacency, k: usize) -> DiscoveryResult<IdSet> {
    if k == 0 {
        return invalid("k must be >= 1");
    }
    let mut alive: IdSet = undirected.keys().cloned().collect();
    let mut degree: BTreeMap<&str, usize> = undirected
        .iter()
        .map(|(node, nb)| {
            let d = nb
                .iter()
                .filter(|v| undirected.contains_key(v.as_str()))
                .count();
            (node.as_str(), d)
        })
        .collect();
    let mut queue: VecDeque<&str> = degree
        .iter()
        .filter(|(_, d)| **d < k)
        .map(|(node, _)| *node)
        .collect();
    while let Some(u) = queue.pop_front() {
        if !alive.remove(u) {
            continue;
        }
        if let Some(neighbours) = undirected.get(u) {
            for v in neighbours {
                let v = v.as_str();
                if !alive.contains(v) {
                    continue;
                }
                if let Some(d) = degree.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d < k {
                        queue.push_back(v);
                    }
                }
            }
        }
    }
    Ok(alive)
}

/// Nodes within `hop` steps of `paper` (including `paper`), for interactive expansion.
pub fn expand_neighbors(adj: &Adjacency, paper: &str, hop: usize) -> IdSet {
    let mut seen: IdSet = IdSet::from([paper.to_string()]);
    let mut frontier: Vec<String> = vec![paper.to_string()];
    for _ in 0..hop {
        let mut next = Vec::new();
        for node in &frontier {
            if let Some(neighbours) = adj.get(node) {
                for v in neighbours {
                    if seen.insert(v.clone()) {
                        next.push(v.clone());
                    }
                }
            }
        }
        if next.is_empty() {
            break;
        }
        frontier = next;
    }
    seen
}

// ---------------------------------------------------------------------------
// T1-06 Topic vectors (TF-IDF + cosine); clustering & circle packing: M1 partial
// ---------------------------------------------------------------------------

/// Sparse term-weight vector.
pub type SparseVector = BTreeMap<String, f64>;

/// Lowercase alphanumeric tokens with at least two characters.
pub fn tokenize(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|token| token.chars().count() >= 2)
        .map(str::to_lowercase)
        .collect()
}

/// L2-normalised TF-IDF vectors with smooth idf `ln((1+N)/(1+df)) + 1`.
pub fn tfidf_vectors(docs: &[(PaperId, Vec<String>)]) -> BTreeMap<PaperId, SparseVector> {
    let n = docs.len() as f64;
    let mut df: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, tokens) in docs {
        let unique: BTreeSet<&str> = tokens.iter().map(String::as_str).collect();
        for term in unique {
            *df.entry(term).or_insert(0) += 1;
        }
    }
    let mut out = BTreeMap::new();
    for (id, tokens) in docs {
        let mut tf: BTreeMap<&str, usize> = BTreeMap::new();
        for token in tokens {
            *tf.entry(token.as_str()).or_insert(0) += 1;
        }
        let mut vector: SparseVector = tf
            .iter()
            .map(|(term, count)| {
                let docs_with_term = df.get(term).copied().unwrap_or(1) as f64;
                let idf = ((1.0 + n) / (1.0 + docs_with_term)).ln() + 1.0;
                ((*term).to_string(), (*count as f64) * idf)
            })
            .collect();
        let norm = vector.values().map(|w| w * w).sum::<f64>().sqrt();
        if norm > 0.0 {
            for weight in vector.values_mut() {
                *weight /= norm;
            }
        }
        out.insert(id.clone(), vector);
    }
    out
}

/// Cosine between two L2-normalised sparse vectors (their dot product).
pub fn cosine_sparse(a: &SparseVector, b: &SparseVector) -> f64 {
    let (small, large) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    small
        .iter()
        .filter_map(|(term, w)| large.get(term).map(|v| w * v))
        .sum()
}

/// Bubble radius `scale·sqrt(doc_count)` (area proportional to documents).
pub fn bubble_radius(doc_count: usize, scale: f64) -> DiscoveryResult<f64> {
    if !scale.is_finite() || scale <= 0.0 {
        return invalid("scale must be finite and > 0");
    }
    Ok(scale * (doc_count as f64).sqrt())
}

// ---------------------------------------------------------------------------
// T1-07 Impact profiler
// ---------------------------------------------------------------------------

/// One paper as input to the impact profiler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactInput {
    /// Publication year.
    pub year: i32,
    /// Citation count at the reference date.
    pub citations: u64,
    /// Author display names (empty allowed; treated as one author for normalisation).
    pub authors: Vec<String>,
}

/// Metrics computed by [`impact_profile`].
#[derive(Debug, Clone, PartialEq)]
pub struct ImpactReport {
    /// Number of papers.
    pub total_papers: usize,
    /// Sum of citations.
    pub total_citations: u64,
    /// Years covered: `max(1, now − first + 1)`.
    pub span_years: u32,
    /// Hirsch h-index.
    pub h_index: usize,
    /// Egghe g-index.
    pub g_index: usize,
    /// m-index: `h / span`.
    pub m_index: f64,
    /// Zhang e-index: `sqrt(Σ_{i≤h} c_i − h²)`.
    pub e_index: f64,
    /// h-index of author-normalised citations `⌊c_i / a_i⌋`.
    pub hi_norm: usize,
    /// `hI,norm / span`.
    pub hi_annual: f64,
    /// Age-weighted citation rate (Jin 2007).
    pub awcr: f64,
    /// `sqrt(AWCR)`.
    pub aw_index: f64,
    /// `total_citations / total_papers`.
    pub citations_per_paper: f64,
    /// `total_citations / span`.
    pub citations_per_year: f64,
    /// Mean author count per paper (empty lists count as one).
    pub authors_per_paper: f64,
    /// `total_papers / distinct author names`.
    pub papers_per_author: f64,
    /// Papers with exactly one author.
    pub single_author_papers: usize,
}

/// h-index of citation counts sorted in descending order.
pub fn h_index_sorted(desc: &[u64]) -> usize {
    desc.iter()
        .enumerate()
        .take_while(|(i, c)| **c > (*i as u64))
        .count()
}

/// g-index of citation counts sorted in descending order.
pub fn g_index_sorted(desc: &[u64]) -> usize {
    let mut sum = 0u64;
    let mut g = 0usize;
    for (i, c) in desc.iter().enumerate() {
        sum = sum.saturating_add(*c);
        let rank = (i as u64) + 1;
        if sum >= rank.saturating_mul(rank) {
            g = i + 1;
        }
    }
    g
}

/// Compute the Tier 1 impact profile for a publication list at `now_year`.
pub fn impact_profile(papers: &[ImpactInput], now_year: i32) -> DiscoveryResult<ImpactReport> {
    if papers.is_empty() {
        return invalid("papers must not be empty");
    }
    if papers.iter().any(|p| p.year > now_year) {
        return invalid("a paper year is later than now_year");
    }
    let first_year = papers.iter().map(|p| p.year).min().unwrap_or(now_year);
    let span = (now_year - first_year + 1).max(1);
    let span_f = f64::from(span);

    let mut desc: Vec<u64> = papers.iter().map(|p| p.citations).collect();
    desc.sort_unstable_by_key(|v| std::cmp::Reverse(*v));
    let h = h_index_sorted(&desc);
    let g = g_index_sorted(&desc);
    let top_h_sum: u64 = desc.iter().take(h).sum();
    let e_raw = top_h_sum as f64 - (h as f64) * (h as f64);
    let e_index = e_raw.max(0.0).sqrt();

    let mut normalised: Vec<u64> = papers
        .iter()
        .map(|p| p.citations / (p.authors.len().max(1) as u64))
        .collect();
    normalised.sort_unstable_by_key(|v| std::cmp::Reverse(*v));
    let hi_norm = h_index_sorted(&normalised);

    let awcr: f64 = papers
        .iter()
        .map(|p| {
            let age = (now_year - p.year + 1).max(1);
            p.citations as f64 / f64::from(age)
        })
        .sum();

    let total_papers = papers.len();
    let total_citations: u64 = papers.iter().map(|p| p.citations).sum();
    let author_slots: usize = papers.iter().map(|p| p.authors.len().max(1)).sum();
    let distinct_authors: BTreeSet<&str> = papers
        .iter()
        .flat_map(|p| p.authors.iter().map(String::as_str))
        .collect();
    let single_author_papers = papers.iter().filter(|p| p.authors.len() == 1).count();
    let papers_f = total_papers as f64;

    Ok(ImpactReport {
        total_papers,
        total_citations,
        span_years: span as u32,
        h_index: h,
        g_index: g,
        m_index: h as f64 / span_f,
        e_index,
        hi_norm,
        hi_annual: hi_norm as f64 / span_f,
        awcr,
        aw_index: awcr.sqrt(),
        citations_per_paper: total_citations as f64 / papers_f,
        citations_per_year: total_citations as f64 / span_f,
        authors_per_paper: author_slots as f64 / papers_f,
        papers_per_author: if distinct_authors.is_empty() {
            0.0
        } else {
            papers_f / distinct_authors.len() as f64
        },
        single_author_papers,
    })
}

// ---------------------------------------------------------------------------
// T1-08 Watch updates (local diff only; fetching is performed by the caller)
// ---------------------------------------------------------------------------

/// Items in `fetched` that are not in `known`; unique and sorted.
pub fn new_watch_items(known: &IdSet, fetched: &[PaperId]) -> Vec<PaperId> {
    fetched
        .iter()
        .filter(|id| !known.contains(id.as_str()))
        .cloned()
        .collect::<BTreeSet<PaperId>>()
        .into_iter()
        .collect()
}

/// Events emitted by Tier 1 operations for the application layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResearchEvent {
    /// A watch check stored items that were not known before.
    NewAlertsDetected {
        /// Watch that produced the alerts.
        watch_id: String,
        /// Number of newly stored items.
        new_items: usize,
    },
}

/// Event for a completed watch check, or `None` when nothing new was stored.
pub fn watch_event(watch_id: &str, new_items: usize) -> Option<ResearchEvent> {
    (new_items > 0).then(|| ResearchEvent::NewAlertsDetected {
        watch_id: watch_id.to_string(),
        new_items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-6;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < EPS
    }

    fn set(items: &[&str]) -> IdSet {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn adj(pairs: &[(&str, &str)]) -> Adjacency {
        let mut out: Adjacency = BTreeMap::new();
        for (u, v) in pairs {
            out.entry(u.to_string()).or_default().insert(v.to_string());
        }
        out
    }

    #[test]
    fn salton_matches_manual_value() {
        // |{a,b}| / sqrt(4 * 2) = 2 / sqrt(8)
        let a = set(&["a", "b", "c", "d"]);
        let b = set(&["a", "b"]);
        assert!(close(salton_cosine(&a, &b), 2.0 / 8f64.sqrt()));
        assert!(close(salton_cosine(&a, &a), 1.0));
        assert!(close(salton_cosine(&a, &IdSet::new()), 0.0));
    }

    #[test]
    fn combined_similarity_matches_formula() {
        let refs = adj(&[
            ("u", "a"),
            ("u", "b"),
            ("u", "c"),
            ("u", "d"),
            ("s1", "a"),
            ("s1", "b"),
            ("s2", "c"),
        ]);
        let citers = adj(&[("a", "u"), ("a", "x"), ("b", "u"), ("s1", "x")]);
        // mean BC over {s1,s2}: (2/sqrt(8) + 1/sqrt(4)) / 2
        let mean_bc = (2.0 / 8f64.sqrt() + 0.5) / 2.0;
        // CC(u,s1): C_u={a,b}, C_s1={x} -> 0 ; CC(u,s2): C_s2 missing -> 0
        let combined = seed_similarity(
            "u",
            &["s1", "s2"],
            &refs,
            &citers,
            SimilarityMetric::CombinedSalton,
            0.5,
        )
        .expect("sim");
        assert!(close(combined, 0.5 * mean_bc));
        let bc_only = seed_similarity(
            "u",
            &["s1", "s2"],
            &refs,
            &citers,
            SimilarityMetric::BibCoupling,
            0.5,
        )
        .expect("sim");
        assert!(close(bc_only, mean_bc));
    }

    #[test]
    fn seed_similarity_rejects_bad_input() {
        let empty = Adjacency::new();
        assert!(
            seed_similarity("u", &[], &empty, &empty, SimilarityMetric::BibCoupling, 0.5).is_err()
        );
        assert!(
            seed_similarity(
                "u",
                &["s"],
                &empty,
                &empty,
                SimilarityMetric::BibCoupling,
                1.5
            )
            .is_err()
        );
    }

    #[test]
    fn rank_candidates_is_deterministic_and_bounded() {
        let scores: Vec<(PaperId, f64)> = (0..30)
            .map(|i| (format!("p{i:02}"), (i % 5) as f64))
            .collect();
        assert!(rank_candidates(&scores, 9).is_err());
        let ranked = rank_candidates(&scores, 10).expect("rank");
        assert_eq!(ranked.len(), 10);
        assert_eq!(ranked[0].1, 4.0);
        assert_eq!(ranked[0].0, "p04");
        assert_eq!(ranked, rank_candidates(&scores, 10).expect("rank"));
    }

    #[test]
    fn doi_normalisation() {
        assert_eq!(
            normalize_doi("  https://doi.org/10.1000/ABC-1 ").expect("doi"),
            "10.1000/abc-1"
        );
        assert!(normalize_doi("not a doi").is_err());
        assert!(normalize_doi("10.1000/a b").is_err());
    }

    #[test]
    fn prior_works_counts_seed_references() {
        let refs = adj(&[("s1", "a"), ("s1", "b"), ("s2", "a"), ("s2", "c")]);
        let seeds = set(&["s1", "s2"]);
        let global: BTreeMap<PaperId, u64> =
            BTreeMap::from([("a".to_string(), 7), ("b".to_string(), 50)]);
        let ranked = prior_works(&refs, &seeds, &global);
        assert_eq!(ranked[0].id, "a");
        assert_eq!(ranked[0].local_citations, 2);
        assert_eq!(ranked[1].id, "b"); // tie on local=1 broken by global citations
        assert_eq!(ranked[2].id, "c");
    }

    #[test]
    fn normalised_log_citations_bounds() {
        assert!(close(normalized_log_citations(9, 99), 0.5));
        assert!(close(normalized_log_citations(99, 99), 1.0));
        assert!(close(normalized_log_citations(0, 0), 0.0));
    }

    #[test]
    fn jitter_is_deterministic_and_bounded() {
        let a = deterministic_jitter(42, "W1", 0.3).expect("jitter");
        assert_eq!(a, deterministic_jitter(42, "W1", 0.3).expect("jitter"));
        assert!(a.abs() <= 0.3);
        assert_ne!(a, deterministic_jitter(43, "W1", 0.3).expect("jitter"));
        assert!(deterministic_jitter(1, "x", f64::NAN).is_err());
    }

    #[test]
    fn bridge_is_geometric_mean() {
        assert!(close(bridge_score(0.8, 0.2).expect("bridge"), 0.4));
        assert!(close(bridge_score(0.9, 0.0).expect("bridge"), 0.0));
        assert!(bridge_score(-0.1, 0.5).is_err());
        let a = BTreeMap::from([("x".to_string(), 0.8), ("y".to_string(), 0.9)]);
        let b = BTreeMap::from([("x".to_string(), 0.2)]);
        let ranking = bridge_ranking(&a, &b).expect("ranking");
        assert_eq!(ranking.len(), 1);
        assert_eq!(ranking[0].0, "x");
    }

    #[test]
    fn shortest_paths_finds_all_shortest_routes() {
        // diamond a-b-d and a-c-d, plus a longer detour a-e-f-d
        let undirected = symmetric_closure(&adj(&[
            ("a", "b"),
            ("b", "d"),
            ("a", "c"),
            ("c", "d"),
            ("a", "e"),
            ("e", "f"),
            ("f", "d"),
        ]));
        let paths = shortest_paths(&undirected, "a", "d", 5).expect("paths");
        assert_eq!(paths.len(), 2);
        assert!(paths.contains(&vec!["a".into(), "b".into(), "d".into()]));
        assert!(paths.contains(&vec!["a".into(), "c".into(), "d".into()]));
        assert_eq!(
            shortest_paths(&undirected, "a", "d", 1)
                .expect("paths")
                .len(),
            1
        );
        assert!(
            shortest_paths(&undirected, "a", "zz", 3)
                .expect("paths")
                .is_empty()
        );
        assert!(shortest_paths(&undirected, "a", "d", 6).is_err());
    }

    #[test]
    fn citation_dag_removes_self_loops_and_cycles() {
        // b and c share a year, so no chronology anomaly fires and the
        // b<->c cycle must be broken by the DFS back-edge rule.
        let years = BTreeMap::from([
            ("a".to_string(), 2020),
            ("b".to_string(), 2021),
            ("c".to_string(), 2021),
        ]);
        // a->a self loop; b->a ok; c->b and b->c form the cycle.
        let edges = vec![
            ("a".to_string(), "a".to_string()),
            ("b".to_string(), "a".to_string()),
            ("c".to_string(), "b".to_string()),
            ("b".to_string(), "c".to_string()),
        ];
        let dag = build_citation_dag(&edges, &years);
        assert_eq!(dag.self_loops_removed, 1);
        assert_eq!(dag.cycle_broken_count, 1);
        assert!(dag.edges["b"].contains("a"));
        assert!(dag.edges["b"].contains("c"));
        assert!(!dag.edges["c"].contains("b"));
    }

    #[test]
    fn citation_dag_drops_chronology_anomalies() {
        let years = BTreeMap::from([("old".to_string(), 2000), ("new".to_string(), 2024)]);
        // old cites new: impossible chronology
        let dag = build_citation_dag(&[("old".to_string(), "new".to_string())], &years);
        assert_eq!(dag.cycle_broken_count, 1);
        assert!(dag.edges.get("old").is_none_or(|s| s.is_empty()));
    }

    #[test]
    fn k_core_peels_pendant_nodes() {
        // triangle a,b,c with pendant d attached to a
        let g = symmetric_closure(&adj(&[("a", "b"), ("b", "c"), ("c", "a"), ("a", "d")]));
        assert_eq!(k_core(&g, 2).expect("core"), set(&["a", "b", "c"]));
        assert_eq!(k_core(&g, 1).expect("core").len(), 4);
        assert!(k_core(&g, 3).expect("core").is_empty());
        assert!(k_core(&g, 0).is_err());
    }

    #[test]
    fn expand_neighbors_respects_hops() {
        let g = symmetric_closure(&adj(&[("a", "b"), ("b", "c"), ("c", "d")]));
        assert_eq!(expand_neighbors(&g, "a", 1), set(&["a", "b"]));
        assert_eq!(expand_neighbors(&g, "a", 2), set(&["a", "b", "c"]));
        assert_eq!(expand_neighbors(&g, "a", 0), set(&["a"]));
    }

    #[test]
    fn tfidf_cosine_identical_and_disjoint() {
        let docs = vec![
            ("d1".to_string(), tokenize("Solar energy storage")),
            ("d2".to_string(), tokenize("solar energy storage")),
            ("d3".to_string(), tokenize("medieval poetry")),
        ];
        let vectors = tfidf_vectors(&docs);
        assert!(close(cosine_sparse(&vectors["d1"], &vectors["d2"]), 1.0));
        assert!(close(cosine_sparse(&vectors["d1"], &vectors["d3"]), 0.0));
        assert!(close(bubble_radius(4, 2.0).expect("radius"), 4.0));
        assert!(bubble_radius(4, 0.0).is_err());
    }

    fn sample_papers() -> Vec<ImpactInput> {
        [10u64, 8, 5, 4, 3]
            .iter()
            .enumerate()
            .map(|(i, c)| ImpactInput {
                year: 2020 + (i as i32 % 2),
                citations: *c,
                authors: vec![format!("author{i}")],
            })
            .collect()
    }

    #[test]
    fn h_and_g_match_manual_computation() {
        // [10,8,5,4,3]: h=4 ; cumulative 10,18,23,27,30 vs 1,4,9,16,25 -> g=5
        let desc = [10u64, 8, 5, 4, 3];
        assert_eq!(h_index_sorted(&desc), 4);
        assert_eq!(g_index_sorted(&desc), 5);
        let report = impact_profile(&sample_papers(), 2024).expect("impact");
        assert_eq!(report.h_index, 4);
        assert_eq!(report.g_index, 5);
        assert!(close(report.e_index, 11f64.sqrt()));
        assert_eq!(report.span_years, 5);
        assert!(close(report.m_index, 4.0 / 5.0));
    }

    #[test]
    fn awcr_and_normalised_h_index() {
        let papers = vec![
            ImpactInput {
                year: 2020,
                citations: 10,
                authors: vec!["A".into()],
            },
            ImpactInput {
                year: 2020,
                citations: 8,
                authors: vec!["A".into(), "B".into()],
            },
            ImpactInput {
                year: 2020,
                citations: 5,
                authors: vec!["A".into(), "B".into(), "C".into(), "D".into()],
            },
        ];
        let report = impact_profile(&papers, 2024).expect("impact");
        // normalised: 10, 4, 1 -> h = 2
        assert_eq!(report.hi_norm, 2);
        assert!(close(report.hi_annual, 2.0 / 5.0));
        // AWCR: (10+8+5)/5 = 4.6 ; AW = sqrt(4.6)
        assert!(close(report.awcr, 23.0 / 5.0));
        assert!(close(report.aw_index, (23.0f64 / 5.0).sqrt()));
        assert_eq!(report.single_author_papers, 1);
        assert!(close(report.authors_per_paper, (1.0 + 2.0 + 4.0) / 3.0));
        assert!(close(report.papers_per_author, 3.0 / 4.0));
    }

    #[test]
    fn impact_rejects_bad_input() {
        assert!(impact_profile(&[], 2024).is_err());
        let future = vec![ImpactInput {
            year: 2030,
            citations: 1,
            authors: vec![],
        }];
        assert!(impact_profile(&future, 2024).is_err());
    }

    #[test]
    fn new_watch_items_is_unique_and_sorted() {
        let known = set(&["W1"]);
        let fetched = vec![
            "W3".to_string(),
            "W1".to_string(),
            "W2".to_string(),
            "W2".to_string(),
        ];
        assert_eq!(
            new_watch_items(&known, &fetched),
            vec!["W2".to_string(), "W3".to_string()]
        );
    }
}

#[cfg(test)]
mod event_tests {
    use super::*;

    #[test]
    fn watch_event_is_emitted_only_for_new_items() {
        assert_eq!(watch_event("w1", 0), None);
        assert_eq!(
            watch_event("w1", 2),
            Some(ResearchEvent::NewAlertsDetected {
                watch_id: "w1".into(),
                new_items: 2,
            })
        );
    }
}

#[cfg(test)]
mod property_tests {
    //! §31.3/§31.4 deterministic property and metamorphic tests: seeded
    //! pseudo-random cases assert invariants that must hold for every input
    //! (ranges, symmetry, determinism) and relations that must survive
    //! input permutation, positive scaling, renames and irrelevant
    //! additions. No external crates; the generator is a fixed-seed
    //! xorshift64*, so every run reproduces the same cases (§31.7).
    use super::*;
    use crate::bubble::kmeans_cosine;
    use std::collections::BTreeSet;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            if n == 0 { 0 } else { self.next() % n }
        }
        fn unit(&mut self) -> f64 {
            (self.next() >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn normalised(v: &SparseVector) -> SparseVector {
        let norm = v.values().map(|w| w * w).sum::<f64>().sqrt();
        if norm == 0.0 {
            return v.clone();
        }
        v.iter().map(|(t, w)| (t.clone(), w / norm)).collect()
    }

    fn random_vector(rng: &mut Rng, terms: usize, signed: bool) -> SparseVector {
        let mut v = SparseVector::new();
        for i in 0..terms {
            if rng.below(3) != 0 {
                let magnitude = rng.unit() * 2.0;
                let value = if signed && rng.below(2) == 0 {
                    -magnitude
                } else {
                    magnitude
                };
                v.insert(format!("t{i}"), value);
            }
        }
        if v.is_empty() {
            v.insert("t0".into(), 1.0);
        }
        v
    }

    #[test]
    fn cosine_sparse_range_symmetry_and_scale_invariance() {
        let mut rng = Rng(0x5EED_0001);
        for _ in 0..300 {
            let a = normalised(&random_vector(&mut rng, 12, true));
            let b = normalised(&random_vector(&mut rng, 12, true));
            let cos = cosine_sparse(&a, &b);
            assert!(
                cos.is_finite() && (-1.0 - 1e-9..=1.0 + 1e-9).contains(&cos),
                "cos={cos}"
            );
            assert!((cos - cosine_sparse(&b, &a)).abs() < 1e-12, "symmetry");
            let scaled_a: SparseVector = a.iter().map(|(t, w)| (t.clone(), w * 3.7)).collect();
            let scaled_b: SparseVector = b.iter().map(|(t, w)| (t.clone(), w * 0.013)).collect();
            let rescaled = cosine_sparse(&normalised(&scaled_a), &normalised(&scaled_b));
            assert!(
                (cos - rescaled).abs() < 1e-9,
                "scale invariance: {cos} vs {rescaled}"
            );
            assert!(
                (cosine_sparse(&a, &a) - 1.0).abs() < 1e-9,
                "self cosine is 1"
            );
        }
    }

    #[test]
    fn salton_range_symmetry_and_identity() {
        let mut rng = Rng(0x5EED_0002);
        let universe: Vec<String> = (0..30).map(|i| format!("p{i}")).collect();
        let random_set = |rng: &mut Rng| -> IdSet {
            let mut set = IdSet::new();
            for name in &universe {
                if rng.below(3) == 0 {
                    set.insert(name.clone());
                }
            }
            set
        };
        for _ in 0..300 {
            let a = random_set(&mut rng);
            let b = random_set(&mut rng);
            let s = salton_cosine(&a, &b);
            assert!((0.0..=1.0).contains(&s), "salton={s}");
            assert!((s - salton_cosine(&b, &a)).abs() < 1e-12, "symmetry");
            if !a.is_empty() {
                assert!(
                    (salton_cosine(&a, &a) - 1.0).abs() < 1e-12,
                    "self salton is 1"
                );
            }
            assert_eq!(salton_cosine(&a, &IdSet::new()), 0.0);
        }
    }

    #[test]
    fn rank_candidates_permutation_and_scale_invariance() {
        let mut rng = Rng(0x5EED_0003);
        // Quantised scores engineer many exact ties.
        let scores: Vec<(PaperId, f64)> = (0..40)
            .map(|i| (format!("p{i:02}"), rng.below(5) as f64))
            .collect();
        let baseline = rank_candidates(&scores, 10).expect("rank baseline");
        assert_eq!(baseline.len(), 10);
        for w in baseline.windows(2) {
            assert!(
                w[0].1 > w[1].1 || (w[0].1 == w[1].1 && w[0].0 < w[1].0),
                "ordering (score desc, id asc): {w:?}"
            );
        }
        // §31.4: input order must not change a deterministic ranking.
        let mut permuted = scores.clone();
        permuted.reverse();
        for i in (1..permuted.len()).rev() {
            let j = rng.below((i + 1) as u64) as usize;
            permuted.swap(i, j);
        }
        assert_eq!(
            rank_candidates(&permuted, 10).expect("rank permuted"),
            baseline
        );
        // §31.4: scaling all scores by a positive factor keeps the ranking.
        let scaled: Vec<(PaperId, f64)> =
            scores.iter().map(|(id, s)| (id.clone(), s * 2.5)).collect();
        let scaled_ranked = rank_candidates(&scaled, 10).expect("rank scaled");
        let ids: Vec<&str> = scaled_ranked.iter().map(|(id, _)| id.as_str()).collect();
        let base_ids: Vec<&str> = baseline.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, base_ids);
    }

    #[test]
    fn seed_similarity_unrelated_addition_and_rename_invariance() {
        let references: Adjacency = [
            ("s1", vec!["r1", "r2", "r3"]),
            ("s2", vec!["r2", "r4"]),
            ("c1", vec!["r1", "r2", "r4"]),
            ("c2", vec!["r5"]),
        ]
        .iter()
        .map(|(id, refs)| {
            (
                id.to_string(),
                refs.iter().map(|r| r.to_string()).collect::<IdSet>(),
            )
        })
        .collect();
        let citers: Adjacency = [
            ("r1", vec!["s1", "c1"]),
            ("r2", vec!["s1", "s2", "c1"]),
            ("r3", vec!["s1"]),
            ("r4", vec!["s2", "c1"]),
            ("r5", vec!["c2"]),
        ]
        .iter()
        .map(|(id, cs)| {
            (
                id.to_string(),
                cs.iter().map(|c| c.to_string()).collect::<IdSet>(),
            )
        })
        .collect();
        let seeds = ["s1", "s2"];
        let before = seed_similarity(
            "c1",
            &seeds,
            &references,
            &citers,
            SimilarityMetric::CombinedSalton,
            0.4,
        )
        .expect("similarity");
        // §31.4: adding a fully unrelated paper changes no seed similarity.
        let mut references2 = references.clone();
        references2.insert("zzz".into(), BTreeSet::from(["unrelated".to_string()]));
        let mut citers2 = citers.clone();
        citers2.insert("unrelated".into(), BTreeSet::from(["zzz".to_string()]));
        let after = seed_similarity(
            "c1",
            &seeds,
            &references2,
            &citers2,
            SimilarityMetric::CombinedSalton,
            0.4,
        )
        .expect("similarity after addition");
        assert_eq!(before, after);
        // §31.4: a consistent rename of identifiers changes nothing.
        let rename = |set: &IdSet| -> IdSet { set.iter().map(|id| format!("x-{id}")).collect() };
        let references3: Adjacency = references
            .iter()
            .map(|(id, refs)| (format!("x-{id}"), rename(refs)))
            .collect();
        let citers3: Adjacency = citers
            .iter()
            .map(|(id, cs)| (format!("x-{id}"), rename(cs)))
            .collect();
        let renamed = seed_similarity(
            "x-c1",
            &["x-s1", "x-s2"],
            &references3,
            &citers3,
            SimilarityMetric::CombinedSalton,
            0.4,
        )
        .expect("renamed similarity");
        assert!((before - renamed).abs() < 1e-12, "rename invariance");
    }

    #[test]
    fn kmeans_partition_is_deterministic_with_nonnegative_inertia() {
        let mut rng = Rng(0x5EED_0004);
        let words = ["alpha", "beta", "gamma", "delta", "omega", "sigma"];
        let docs: Vec<(PaperId, Vec<String>)> = (0..12)
            .map(|d| {
                let tokens: Vec<String> = (0..9)
                    .map(|_| words[rng.below(words.len() as u64) as usize].to_string())
                    .collect();
                (format!("doc{d}"), tokens)
            })
            .collect();
        let vectors = tfidf_vectors(&docs);
        let labels = kmeans_cosine(&vectors, 3, 7).expect("kmeans");
        assert_eq!(
            labels.len(),
            vectors.len(),
            "every document is labelled once"
        );
        assert!(
            labels.values().all(|label| *label < 3),
            "labels within range"
        );
        assert_eq!(
            labels,
            kmeans_cosine(&vectors, 3, 7).expect("kmeans rerun"),
            "deterministic"
        );
        assert!(
            kmeans_cosine(&vectors, 1, 7)
                .expect("k=1")
                .values()
                .all(|label| *label == 0)
        );
        // §31.3 inertia: sum of (1 - cosine to own centroid) is never negative.
        let mut inertia = 0.0;
        for a in 0..3usize {
            let members: Vec<&SparseVector> = labels
                .iter()
                .filter(|(_, label)| **label == a)
                .map(|(id, _)| &vectors[id])
                .collect();
            if members.is_empty() {
                continue;
            }
            let mut centroid = SparseVector::new();
            for member in &members {
                for (term, w) in member.iter() {
                    *centroid.entry(term.clone()).or_insert(0.0) += w;
                }
            }
            let centroid = normalised(&centroid);
            for member in &members {
                inertia += 1.0 - cosine_sparse(member, &centroid);
            }
        }
        assert!(inertia >= -1e-6, "inertia must be non-negative: {inertia}");
    }
}
