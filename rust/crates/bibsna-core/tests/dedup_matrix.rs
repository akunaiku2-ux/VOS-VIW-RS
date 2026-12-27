use bibsna_core::{BibSnaEngine, DedupOutcome};
use bibsna_ingest::DedupConfig;
use bibsna_model::{CancellationToken, PaperRecord};
use std::time::Instant;

const PAIR_COUNT: usize = 10_000;
const UNIQUE_COUNT: usize = 20_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

struct Case {
    name: &'static str,
    input: Vec<PaperRecord>,
    expected_papers: usize,
    expected_audit: usize,
    expected_strategy: Option<&'static str>,
}

fn paper(id: String, title: String, author: String, doi: Option<String>) -> PaperRecord {
    let mut record = PaperRecord::new(id);
    record.title = Some(title);
    record.publication_year = Some(2020);
    record.authors = vec![author];
    record.doi = doi;
    record
}

fn build_unique() -> Vec<PaperRecord> {
    (0..UNIQUE_COUNT)
        .map(|index| {
            paper(
                format!("unique-{index}"),
                format!("Unique benchmark paper {index}"),
                format!("Benchmark Author{index}"),
                Some(format!("10.1000/unique-{index}")),
            )
        })
        .collect()
}

fn build_doi_pairs() -> Vec<PaperRecord> {
    let mut records = Vec::with_capacity(PAIR_COUNT * 2);
    for index in 0..PAIR_COUNT {
        let title = format!("Benchmark paper {index}");
        let author = format!("Benchmark Author{index}");
        let doi = Some(format!("10.1000/doi-{index}"));
        records.push(paper(
            format!("doi-a-{index}"),
            title.clone(),
            author.clone(),
            doi.clone(),
        ));
        records.push(paper(format!("doi-b-{index}"), title, author, doi));
    }
    records
}

fn build_title_year_pairs() -> Vec<PaperRecord> {
    let mut records = Vec::with_capacity(PAIR_COUNT * 2);
    for index in 0..PAIR_COUNT {
        let title = format!("Title year benchmark {index}");
        let author = format!("Benchmark Author{index}");
        records.push(paper(
            format!("title-a-{index}"),
            title.clone(),
            author.clone(),
            None,
        ));
        records.push(paper(format!("title-b-{index}"), title, author, None));
    }
    records
}

fn build_fuzzy_title_pairs() -> Vec<PaperRecord> {
    let mut records = Vec::with_capacity(PAIR_COUNT * 2);
    for index in 0..PAIR_COUNT {
        let title_a = format!("Benchmark paper {index} for graph learning");
        let title_b = format!("Benchmark paper {index} for graph learnin");
        let author = format!("Benchmark Author{index}");
        records.push(paper(
            format!("fuzzy-a-{index}"),
            title_a,
            author.clone(),
            None,
        ));
        records.push(paper(format!("fuzzy-b-{index}"), title_b, author, None));
    }
    records
}

fn build_cases() -> Vec<Case> {
    vec![
        Case {
            name: "unique",
            input: build_unique(),
            expected_papers: UNIQUE_COUNT,
            expected_audit: 0,
            expected_strategy: None,
        },
        Case {
            name: "exact_doi",
            input: build_doi_pairs(),
            expected_papers: PAIR_COUNT,
            expected_audit: PAIR_COUNT,
            expected_strategy: Some("exact-doi"),
        },
        Case {
            name: "title_year",
            input: build_title_year_pairs(),
            expected_papers: PAIR_COUNT,
            expected_audit: PAIR_COUNT,
            expected_strategy: Some("exact-title-year"),
        },
        Case {
            name: "fuzzy_title",
            input: build_fuzzy_title_pairs(),
            expected_papers: PAIR_COUNT,
            expected_audit: PAIR_COUNT,
            expected_strategy: Some("fuzzy-title-jaro-winkler"),
        },
    ]
}

fn validate_outcome(case: &Case, outcome: &DedupOutcome) {
    assert_eq!(
        outcome.papers.len(),
        case.expected_papers,
        "{} output paper count",
        case.name
    );
    assert_eq!(
        outcome.audit.len(),
        case.expected_audit,
        "{} audit entry count",
        case.name
    );
    if let Some(expected_strategy) = case.expected_strategy {
        assert!(
            outcome
                .audit
                .iter()
                .all(|entry| entry.strategy == expected_strategy),
            "{} audit strategy must be {expected_strategy}",
            case.name
        );
    }
}

fn run_once(engine: &BibSnaEngine, case: &Case) -> (DedupOutcome, f64) {
    // Clone the consumed input before starting the facade-only timing region.
    let input = case.input.clone();
    let config = DedupConfig::default();
    let token = CancellationToken::new();
    let started = Instant::now();
    let outcome = engine
        .deduplicate_papers(input, &config, &token, &None)
        .unwrap_or_else(|error| panic!("{} deduplication must succeed: {error}", case.name));
    let elapsed = started.elapsed().as_secs_f64();
    validate_outcome(case, &outcome);
    (outcome, elapsed)
}

fn fingerprint(outcome: &DedupOutcome) -> String {
    let papers = serde_json::to_string(&outcome.papers).expect("paper serialization must succeed");
    let audit = serde_json::to_string(&outcome.audit).expect("audit serialization must succeed");
    format!("{papers}\n{audit}")
}

/// Opt-in deduplication matrix for master §26. Each case contains 20,000
/// records. Input cloning, fixture construction, validation, and serialization
/// are outside the timed region; only the public facade deduplication call is
/// timed. The unique case is a negative control for false-positive merges.
#[test]
#[ignore = "scale deduplication matrix: run explicitly with --ignored"]
fn scale_dedup_matrix() {
    let engine = BibSnaEngine::new();
    let cases = build_cases();

    for case in &cases {
        let mut reference = None;
        for _ in 0..WARMUP_RUNS {
            let (outcome, _) = run_once(&engine, case);
            let current = fingerprint(&outcome);
            if let Some(expected) = &reference {
                assert_eq!(&current, expected, "{} warm-up determinism", case.name);
            } else {
                reference = Some(current);
            }
        }
        let reference = reference.expect("at least one warm-up run is required");

        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let (outcome, elapsed) = run_once(&engine, case);
            assert_eq!(
                fingerprint(&outcome),
                reference,
                "{} measured determinism",
                case.name
            );
            samples.push(elapsed);
            eprintln!(
                "scale_dedup_matrix: case={} input_records={} output_records={} audit_entries={} repeat={} warmup_runs={} measured_runs={} elapsed_secs={:.9} correctness=passed determinism=passed",
                case.name,
                case.input.len(),
                outcome.papers.len(),
                outcome.audit.len(),
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                elapsed,
            );
        }

        let mut min = f64::INFINITY;
        let mut max = 0.0f64;
        let mut sum = 0.0f64;
        for sample in &samples {
            min = min.min(*sample);
            max = max.max(*sample);
            sum += *sample;
        }
        let count = samples.len() as f64;
        let mean = sum / count;
        let variance = samples
            .iter()
            .map(|sample| (sample - mean).powi(2))
            .sum::<f64>()
            / count;
        eprintln!(
            "scale_dedup_matrix_summary: case={} input_records={} output_records={} audit_entries={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} stddev_secs={:.9} mean_input_records_per_sec={:.3} deterministic=true correctness=passed",
            case.name,
            case.input.len(),
            case.expected_papers,
            case.expected_audit,
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            max - min,
            variance.sqrt(),
            case.input.len() as f64 / mean,
        );
    }
}
