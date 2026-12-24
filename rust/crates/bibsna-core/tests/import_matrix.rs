use bibsna_core::{BibSnaEngine, ImportOutcome, PaperImportFormat};
use bibsna_model::CancellationToken;
use std::time::Instant;

const RECORD_COUNT: usize = 20_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

fn build_ris() -> String {
    let mut content = String::with_capacity(RECORD_COUNT * 160);
    for index in 0..RECORD_COUNT {
        content.push_str(&format!(
            "TY  - JOUR\nTI  - Benchmark paper {index}\nAU  - Author {index}\nPY  - 2020\nDO  - 10.1000/benchmark-{index}\nER  - \n"
        ));
    }
    content
}

fn validate_outcome(outcome: &ImportOutcome) {
    assert_eq!(outcome.papers.len(), RECORD_COUNT);
    assert_eq!(outcome.report.rows_read, RECORD_COUNT);
    assert_eq!(outcome.report.records_valid, RECORD_COUNT);
    assert_eq!(outcome.report.records_rejected, 0);
    assert_eq!(
        outcome
            .papers
            .first()
            .and_then(|paper| paper.doi.as_deref()),
        Some("10.1000/benchmark-0")
    );
    let expected_last = format!("10.1000/benchmark-{}", RECORD_COUNT - 1);
    assert_eq!(
        outcome.papers.last().and_then(|paper| paper.doi.as_deref()),
        Some(expected_last.as_str())
    );
}

fn import_once(engine: &BibSnaEngine, content: &str) -> (ImportOutcome, f64) {
    let token = CancellationToken::new();
    let started = Instant::now();
    let outcome = engine
        .import_papers(content, PaperImportFormat::Ris, "", &token, &None)
        .expect("RIS import must succeed");
    let elapsed = started.elapsed().as_secs_f64();
    validate_outcome(&outcome);
    (outcome, elapsed)
}

fn fingerprint(outcome: &ImportOutcome) -> String {
    serde_json::to_string(&outcome.papers).expect("paper serialization must succeed")
}

/// Opt-in large-import matrix for master §26. Fixture generation, validation,
/// and serialization are outside the timed region; only facade import is timed.
#[test]
#[ignore = "scale RIS import matrix: run explicitly with --ignored"]
fn scale_import_matrix() {
    let engine = BibSnaEngine::new();
    let content = build_ris();

    let mut reference = None;
    for _ in 0..WARMUP_RUNS {
        let (outcome, _) = import_once(&engine, &content);
        let current = fingerprint(&outcome);
        if let Some(expected) = &reference {
            assert_eq!(&current, expected, "warm-up determinism");
        } else {
            reference = Some(current);
        }
    }
    let reference = reference.expect("at least one warm-up run is required");

    let mut samples = Vec::with_capacity(MEASURED_RUNS);
    for repeat in 0..MEASURED_RUNS {
        let (outcome, elapsed) = import_once(&engine, &content);
        assert_eq!(fingerprint(&outcome), reference, "measured determinism");
        samples.push(elapsed);
        eprintln!(
            "scale_import_matrix: records={} input_bytes={} repeat={} warmup_runs={} measured_runs={} records_valid={} rows_read={} rejected={} elapsed_secs={:.9} correctness=passed determinism=passed",
            RECORD_COUNT,
            content.len(),
            repeat + 1,
            WARMUP_RUNS,
            MEASURED_RUNS,
            outcome.report.records_valid,
            outcome.report.rows_read,
            outcome.report.records_rejected,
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
    let mean = sum / samples.len() as f64;
    let mean_records_per_sec = RECORD_COUNT as f64 / mean;
    eprintln!(
        "scale_import_matrix_summary: records={} input_bytes={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} mean_records_per_sec={:.3} deterministic=true correctness=passed",
        RECORD_COUNT,
        content.len(),
        samples.len(),
        WARMUP_RUNS,
        min,
        max,
        mean,
        max - min,
        mean_records_per_sec,
    );
}
