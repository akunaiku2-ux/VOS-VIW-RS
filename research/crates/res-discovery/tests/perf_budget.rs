//! Release-mode performance budget for the Tier 1 pipeline on synthetic data.
//! Run by `ci-research-audit.yml`: `cargo test --release -p res-discovery --test perf_budget -- --ignored`.
//! The budget is deliberately generous; it guards against accidental quadratic
//! blow-ups, not against small regressions.

use res_discovery::bubble::kmeans_cosine;
use res_discovery::{
    Adjacency, ImpactInput, PaperId, impact_profile, k_core, tfidf_vectors, tokenize,
};
use res_model::SeededRng;
use std::collections::BTreeMap;
use std::time::Instant;

const BUDGET_SECONDS: f64 = 30.0;

#[test]
#[ignore = "performance budget; run with --release in CI"]
fn tier1_pipeline_within_budget() {
    let start = Instant::now();

    // Synthetic undirected citation graph: 5 000 papers, about 4 links each.
    let mut rng = SeededRng::new(42);
    let n: usize = 5_000;
    let mut graph: Adjacency = BTreeMap::new();
    for i in 0..n {
        for _ in 0..4 {
            let j = (rng.next_u64() % n as u64) as usize;
            if j != i {
                let (a, b) = (format!("W{i}"), format!("W{j}"));
                graph.entry(a.clone()).or_default().insert(b.clone());
                graph.entry(b).or_default().insert(a);
            }
        }
    }
    let core = k_core(&graph, 3).expect("k-core");
    assert!(
        !core.is_empty(),
        "k-core should not be empty for this graph"
    );

    // 2 000 documents over a small vocabulary, clustered into 8 topics.
    let docs: Vec<(PaperId, Vec<String>)> = (0..2_000)
        .map(|i| {
            (
                format!("D{i}"),
                tokenize(&format!("term{} term{} topic{}", i % 37, i % 11, i % 5)),
            )
        })
        .collect();
    let vectors = tfidf_vectors(&docs);
    let labels = kmeans_cosine(&vectors, 8, 7).expect("k-means");
    assert_eq!(labels.len(), 2_000);

    // 20 000 papers through the impact profiler.
    let impact: Vec<ImpactInput> = (0..20_000)
        .map(|i| ImpactInput {
            year: 2000 + (i % 25) as i32,
            citations: (i * 7 % 500) as u64,
            authors: vec!["A. Author".into()],
        })
        .collect();
    let report = impact_profile(&impact, 2026).expect("impact profile");
    assert_eq!(report.total_papers, 20_000);

    let elapsed = start.elapsed().as_secs_f64();
    println!("tier1 pipeline elapsed: {elapsed:.3} s (budget {BUDGET_SECONDS} s)");
    assert!(elapsed < BUDGET_SECONDS, "budget exceeded: {elapsed:.3} s");
}
