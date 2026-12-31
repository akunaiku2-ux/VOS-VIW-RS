//! Representative-load benchmarks (§31.1.9), std-only harness (no criterion).
//! Run: `cargo bench -p res-discovery --bench representative`
//! Prints median/min/max wall time per case; the CI `performance` job runs
//! this in release mode and the numbers are recorded in
//! `docs/benchmarks/representative.md`.

use res_discovery::bubble::kmeans_cosine;
use res_discovery::svg::{BubbleCluster, BubbleDoc, bubble_map_svg};
use res_discovery::{
    Adjacency, ImpactInput, PaperId, impact_profile, k_core, tfidf_vectors, tokenize,
};
use res_model::SeededRng;
use std::collections::BTreeMap;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iterations: u32, mut work: F) {
    work(); // warmup
    let mut samples: Vec<f64> = Vec::with_capacity(iterations as usize);
    for _ in 0..iterations {
        let start = Instant::now();
        work();
        samples.push(start.elapsed().as_secs_f64() * 1e3);
    }
    samples.sort_by(f64::total_cmp);
    let median = samples[samples.len() / 2];
    println!(
        "BENCH {name}: median {median:.2} ms (min {:.2} ms, max {:.2} ms, n={iterations})",
        samples[0],
        samples[samples.len() - 1]
    );
}

fn main() {
    if let Err(err) = run() {
        eprintln!("benchmark failed: {err}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    // 5 000-node undirected graph, ~4 links per node; k-core (k = 3).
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
    bench("k_core_5000", 5, || {
        let core = k_core(&graph, 3);
        let _ = std::hint::black_box(core.map(|c| c.len()));
    });

    // 2 000 documents: tokenize + TF-IDF, then cosine k-means (k = 8).
    let docs: Vec<(PaperId, Vec<String>)> = (0..2_000)
        .map(|i| {
            (
                format!("D{i}"),
                tokenize(&format!("term{} term{} topic{}", i % 37, i % 11, i % 5)),
            )
        })
        .collect();
    bench("tfidf_2000_docs", 5, || {
        let vectors = tfidf_vectors(&docs);
        let _ = std::hint::black_box(vectors.len());
    });
    let vectors = tfidf_vectors(&docs);
    bench("kmeans_cosine_2000_k8", 5, || {
        let labels = kmeans_cosine(&vectors, 8, 7);
        let _ = std::hint::black_box(labels.map(|l| l.len()));
    });

    // 20 000 papers through the impact profiler.
    let impact: Vec<ImpactInput> = (0..20_000)
        .map(|i| ImpactInput {
            year: 2000 + (i % 25),
            citations: (i * 7 % 500) as u64,
            authors: vec!["A. Author".into()],
        })
        .collect();
    bench("impact_profile_20000", 10, || {
        let report = impact_profile(&impact, 2026);
        let _ = std::hint::black_box(report.map(|r| r.total_papers));
    });

    // Bubble map SVG: 12 clusters x 10 documents.
    let clusters: Vec<BubbleCluster> = (0..12)
        .map(|c| BubbleCluster {
            keywords: vec![format!("topic{c}"), format!("cluster{c}")],
            docs: (0..10)
                .map(|d| BubbleDoc {
                    title: format!("Document {c}-{d} on topic {c}"),
                    oa_url: Some(format!("https://example.org/doc{c}_{d}")),
                })
                .collect(),
        })
        .collect();
    bench("bubble_map_svg_120_docs", 20, || {
        let svg = bubble_map_svg(&clusters, "Topics");
        let _ = std::hint::black_box(svg.map(|s| s.len()));
    });

    Ok(())
}
