//! Opt-in netgen cancellation latency matrix for master §26.
//! Measures cooperative cancellation for the two network-build entry points
//! that carry scale claims in the resource matrix:
//! `cooccurrence_network` (`netgen_keyword_cooccurrence_20k`, 20.000 papers,
//! five author keywords each from a vocabulary of 1.000) and
//! `bibliographic_coupling` (`netgen_bibliographic_coupling_5k`, 5.000 papers,
//! six cited references each from a pool of 1.500). Both corpora are
//! deterministic and identical to `resource_graph_matrix`. The coupling path
//! expands reference postings pairwise; head `6260225` extends the build with
//! document-granularity and bounded 8.192-step checkpoints in the
//! reference-list build, the inverted-index build, and the posting-pair
//! expansion loop (`build_pairwise` — the co-occurrence engine — already
//! checkpoints every 1.024 documents and every 1.024 pair steps). Correctness
//! means the job returns `NetgenError::Cancelled` and the token is left in
//! the cancelled state. Fixtures are synthetic; this matrix is observational
//! evidence on one runner, not a complete performance gate.
//! Each case runs with one warm-up and three measured runs per delay
//! (`1/5/20 ms`), yielding 18 samples / 6 cases. Timing is informational;
//! cancellation scheduling is not deterministic.

use bibsna_model::{CancellationToken, PaperRecord};
use bibsna_netgen::{
    bibliographic_coupling, cooccurrence_network, KeywordField, NetgenError, NetworkBuildConfig,
};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

#[derive(Clone, Copy)]
enum NetgenCase {
    KeywordCooccurrence20k,
    BibliographicCoupling5k,
}

impl NetgenCase {
    fn name(self) -> &'static str {
        match self {
            Self::KeywordCooccurrence20k => "netgen_keyword_cooccurrence_20k",
            Self::BibliographicCoupling5k => "netgen_bibliographic_coupling_5k",
        }
    }

    fn papers(self) -> usize {
        match self {
            Self::KeywordCooccurrence20k => 20_000,
            Self::BibliographicCoupling5k => 5_000,
        }
    }

    fn edges(self) -> usize {
        match self {
            // Informational: corpus size is what the operation consumes.
            Self::KeywordCooccurrence20k => 100_000,
            Self::BibliographicCoupling5k => 30_000,
        }
    }
}

/// Deterministic synthetic corpus for `cooccurrence_network` (identical to
/// `resource_graph_matrix`): 20.000 papers, five author keywords each from a
/// vocabulary of 1.000 terms (`term-{(i*137 + j*269) % 1000}`).
fn build_keyword_papers() -> Vec<PaperRecord> {
    const PAPERS: usize = 20_000;
    const VOCAB: u64 = 1_000;
    (0..PAPERS)
        .map(|index| {
            let mut keywords = std::collections::BTreeSet::new();
            for offset in 0..5u64 {
                keywords.insert(format!(
                    "term-{}",
                    (index as u64 * 137 + offset * 269) % VOCAB
                ));
            }
            PaperRecord {
                id: format!("paper-{index:05}"),
                title: Some(format!("Synthetic paper {index:05}")),
                authors: vec![{
                    let author_index = index % 997;
                    format!("Author {author_index:03}")
                }],
                author_keywords: keywords.into_iter().collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// Deterministic synthetic corpus for `bibliographic_coupling` (identical to
/// `resource_graph_matrix`): 5.000 papers, six cited references each drawn
/// from a pool of 1.500 distinct synthetic reference strings.
fn build_coupling_papers() -> Vec<PaperRecord> {
    const PAPERS: usize = 5_000;
    const POOL: u64 = 1_500;
    (0..PAPERS)
        .map(|index| {
            let references = (0..6u64)
                .map(|offset| {
                    format!(
                        "Synthetic Reference {}",
                        (index as u64 * 829 + offset * 191 + 37) % POOL
                    )
                })
                .collect();
            PaperRecord {
                id: format!("paper-{index:05}"),
                title: Some(format!("Synthetic coupled paper {index:05}")),
                authors: vec![{
                    let author_index = index % 991;
                    format!("Author {author_index:03}")
                }],
                references,
                cited_by_count: Some(((index % 23) as i64) + 1),
                ..Default::default()
            }
        })
        .collect()
}

/// Run one network build while another thread requests cancellation. The
/// timestamp is taken immediately before `cancel()`, so latency covers the
/// time until the cooperative job returns the structured Cancelled error.
fn run_once(
    case: NetgenCase,
    keyword_papers: &[PaperRecord],
    coupling_papers: &[PaperRecord],
    delay: Duration,
) -> Sample {
    let token = CancellationToken::new();
    let (sender, receiver) = mpsc::channel();
    let canceller_token = token.clone();
    let canceller = thread::spawn(move || {
        thread::sleep(delay);
        let cancelled_at = Instant::now();
        canceller_token.cancel();
        sender
            .send(cancelled_at)
            .expect("cancellation timestamp receiver must remain alive");
    });

    let config = NetworkBuildConfig::default();
    let started = Instant::now();
    let result = match case {
        NetgenCase::KeywordCooccurrence20k => {
            cooccurrence_network(keyword_papers, KeywordField::Author, &config, &token).map(|_| ())
        }
        NetgenCase::BibliographicCoupling5k => {
            bibliographic_coupling(coupling_papers, &config, &token).map(|_| ())
        }
    };
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert!(matches!(result, Err(NetgenError::Cancelled)));
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in netgen cancellation latency matrix for master §26.
#[test]
#[ignore = "netgen cancellation matrix: run explicitly with --ignored"]
fn scale_netgen_cancellation_latency() {
    let build_started = Instant::now();
    let keyword_papers = build_keyword_papers();
    let coupling_papers = build_coupling_papers();
    let build_elapsed = build_started.elapsed().as_secs_f64();

    let cases = [
        NetgenCase::KeywordCooccurrence20k,
        NetgenCase::BibliographicCoupling5k,
    ];
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(case, &keyword_papers, &coupling_papers, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(case, &keyword_papers, &coupling_papers, delay);
                samples.push(sample);
                eprintln!(
                    "scale_netgen_cancellation_latency: case={} papers={} edges={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name(),
                    case.papers(),
                    case.edges(),
                    delay_name,
                    repeat + 1,
                    WARMUP_RUNS,
                    MEASURED_RUNS,
                    sample.total_secs,
                    sample.cancel_latency_secs,
                );
            }

            let mut min_total = f64::INFINITY;
            let mut max_total = 0.0f64;
            let mut sum_total = 0.0f64;
            let mut min_cancel = f64::INFINITY;
            let mut max_cancel = 0.0f64;
            let mut sum_cancel = 0.0f64;
            for sample in &samples {
                min_total = min_total.min(sample.total_secs);
                max_total = max_total.max(sample.total_secs);
                sum_total += sample.total_secs;
                min_cancel = min_cancel.min(sample.cancel_latency_secs);
                max_cancel = max_cancel.max(sample.cancel_latency_secs);
                sum_cancel += sample.cancel_latency_secs;
            }
            let count = samples.len() as f64;
            eprintln!(
                "scale_netgen_cancellation_latency_summary: case={} papers={} edges={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} build_elapsed_secs={:.9} correctness=passed cancelled=true",
                case.name(),
                case.papers(),
                case.edges(),
                delay_name,
                samples.len(),
                WARMUP_RUNS,
                min_total,
                max_total,
                sum_total / count,
                min_cancel,
                max_cancel,
                sum_cancel / count,
                max_cancel - min_cancel,
                build_elapsed,
            );
        }
    }
}
