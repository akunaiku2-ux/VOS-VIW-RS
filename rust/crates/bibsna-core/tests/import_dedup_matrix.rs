use bibsna_core::{BibSnaEngine, DedupOutcome, ImportOutcome, PaperImportFormat};
use bibsna_ingest::DedupConfig;
use bibsna_model::{CancellationToken, PaperRecord};
use std::time::Instant;

const PAIR_COUNT: usize = 10_000;
const UNIQUE_COUNT: usize = 20_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

struct Case {
    name: &'static str,
    content: String,
    input_records: usize,
    expected_output: usize,
    expected_audit: usize,
    last_index: usize,
    expected_strategy: Option<&'static str>,
}

struct Sample {
    import_secs: f64,
    dedup_secs: f64,
    fingerprint: String,
    output_records: usize,
    audit_entries: usize,
}

struct Stats {
    min: f64,
    max: f64,
    mean: f64,
    range: f64,
    stddev: f64,
}

fn push_ris(content: &mut String, index: usize) {
    content.push_str(&format!(
        "TY  - JOUR\nTI  - Benchmark paper {index}\nAU  - Benchmark Author{index}\nPY  - 2020\nDO  - 10.1000/benchmark-{index}\nER  - \n"
    ));
}

fn build_unique_ris() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 180);
    for index in 0..UNIQUE_COUNT {
        push_ris(&mut content, index);
    }
    content
}

fn build_duplicate_ris() -> String {
    let mut content = String::with_capacity(PAIR_COUNT * 2 * 180);
    for index in 0..PAIR_COUNT {
        push_ris(&mut content, index);
        push_ris(&mut content, index);
    }
    content
}

fn build_cases() -> Vec<Case> {
    vec![
        Case {
            name: "unique_ris",
            content: build_unique_ris(),
            input_records: UNIQUE_COUNT,
            expected_output: UNIQUE_COUNT,
            expected_audit: 0,
            last_index: UNIQUE_COUNT - 1,
            expected_strategy: None,
        },
        Case {
            name: "duplicate_ris",
            content: build_duplicate_ris(),
            input_records: PAIR_COUNT * 2,
            expected_output: PAIR_COUNT,
            expected_audit: PAIR_COUNT,
            last_index: PAIR_COUNT - 1,
            expected_strategy: Some("exact-doi"),
        },
    ]
}

fn validate_papers(papers: &[PaperRecord], expected_count: usize, last_index: usize) {
    assert_eq!(papers.len(), expected_count);
    assert_eq!(
        papers.first().and_then(|paper| paper.title.as_deref()),
        Some("Benchmark paper 0")
    );
    assert_eq!(
        papers.first().and_then(|paper| paper.doi.as_deref()),
        Some("10.1000/benchmark-0")
    );
    let expected_last_title = format!("Benchmark paper {last_index}");
    assert_eq!(
        papers.last().and_then(|paper| paper.title.as_deref()),
        Some(expected_last_title.as_str())
    );
    let expected_last_doi = format!("10.1000/benchmark-{last_index}");
    assert_eq!(
        papers.last().and_then(|paper| paper.doi.as_deref()),
        Some(expected_last_doi.as_str())
    );
}

fn validate_import(case: &Case, outcome: &ImportOutcome) {
    validate_papers(&outcome.papers, case.input_records, case.last_index);
    assert_eq!(outcome.report.rows_read, case.input_records);
    assert_eq!(outcome.report.records_valid, case.input_records);
    assert_eq!(outcome.report.records_rejected, 0);
}

fn validate_dedup(case: &Case, outcome: &DedupOutcome) {
    validate_papers(&outcome.papers, case.expected_output, case.last_index);
    assert_eq!(outcome.audit.len(), case.expected_audit);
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

fn run_once(engine: &BibSnaEngine, case: &Case) -> Sample {
    let import_token = CancellationToken::new();
    let import_started = Instant::now();
    let imported = engine
        .import_papers(
            &case.content,
            PaperImportFormat::Ris,
            "ris",
            &import_token,
            &None,
        )
        .unwrap_or_else(|error| panic!("{} RIS import must succeed: {error}", case.name));
    let import_secs = import_started.elapsed().as_secs_f64();
    validate_import(case, &imported);
    let imported_json =
        serde_json::to_string(&imported.papers).expect("imported paper serialization must succeed");

    let config = DedupConfig::default();
    let dedup_token = CancellationToken::new();
    let dedup_started = Instant::now();
    let deduped = engine
        .deduplicate_papers(imported.papers, &config, &dedup_token, &None)
        .unwrap_or_else(|error| panic!("{} RIS deduplication must succeed: {error}", case.name));
    let dedup_secs = dedup_started.elapsed().as_secs_f64();
    validate_dedup(case, &deduped);
    let deduped_json = serde_json::to_string(&deduped.papers)
        .expect("deduplicated paper serialization must succeed");
    let audit_json =
        serde_json::to_string(&deduped.audit).expect("dedup audit serialization must succeed");
    let fingerprint = format!("{imported_json}\n{deduped_json}\n{audit_json}");
    Sample {
        import_secs,
        dedup_secs,
        fingerprint,
        output_records: deduped.papers.len(),
        audit_entries: deduped.audit.len(),
    }
}

fn stats(values: &[f64]) -> Stats {
    assert!(
        !values.is_empty(),
        "at least one measured sample is required"
    );
    let mut min = f64::INFINITY;
    let mut max = 0.0f64;
    let mut sum = 0.0f64;
    for value in values {
        min = min.min(*value);
        max = max.max(*value);
        sum += *value;
    }
    let count = values.len() as f64;
    let mean = sum / count;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / count;
    Stats {
        min,
        max,
        mean,
        range: max - min,
        stddev: variance.sqrt(),
    }
}

/// Opt-in RIS import followed by deduplication matrix for master §26. Each
/// case imports 20,000 records. Import validation/serialization is outside the
/// import timing region, and dedup validation/serialization is outside the
/// dedup timing region. The two facade calls are measured independently.
#[test]
#[ignore = "RIS import and deduplication matrix: run explicitly with --ignored"]
fn scale_import_dedup_matrix() {
    let engine = BibSnaEngine::new();
    let cases = build_cases();

    for case in &cases {
        let mut reference = None;
        for _ in 0..WARMUP_RUNS {
            let sample = run_once(&engine, case);
            if let Some(expected) = &reference {
                assert_eq!(
                    &sample.fingerprint, expected,
                    "{} warm-up determinism",
                    case.name
                );
            } else {
                reference = Some(sample.fingerprint);
            }
        }
        let reference = reference.expect("at least one warm-up run is required");

        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 0..MEASURED_RUNS {
            let sample = run_once(&engine, case);
            assert_eq!(
                &sample.fingerprint, &reference,
                "{} measured determinism",
                case.name
            );
            eprintln!(
                "scale_import_dedup_matrix: case={} input_records={} output_records={} audit_entries={} repeat={} warmup_runs={} measured_runs={} import_secs={:.9} dedup_secs={:.9} correctness=passed determinism=passed",
                case.name,
                case.input_records,
                sample.output_records,
                sample.audit_entries,
                repeat + 1,
                WARMUP_RUNS,
                MEASURED_RUNS,
                sample.import_secs,
                sample.dedup_secs,
            );
            samples.push(sample);
        }

        let import_values: Vec<f64> = samples.iter().map(|sample| sample.import_secs).collect();
        let dedup_values: Vec<f64> = samples.iter().map(|sample| sample.dedup_secs).collect();
        let import_stats = stats(&import_values);
        let dedup_stats = stats(&dedup_values);
        eprintln!(
            "scale_import_dedup_matrix_summary: case={} input_records={} output_records={} audit_entries={} runs={} warmup_runs={} import_min_secs={:.9} import_mean_secs={:.9} import_max_secs={:.9} import_range_secs={:.9} import_stddev_secs={:.9} dedup_min_secs={:.9} dedup_mean_secs={:.9} dedup_max_secs={:.9} dedup_range_secs={:.9} dedup_stddev_secs={:.9} mean_input_records_per_sec={:.3} deterministic=true correctness=passed",
            case.name,
            case.input_records,
            case.expected_output,
            case.expected_audit,
            samples.len(),
            WARMUP_RUNS,
            import_stats.min,
            import_stats.mean,
            import_stats.max,
            import_stats.range,
            import_stats.stddev,
            dedup_stats.min,
            dedup_stats.mean,
            dedup_stats.max,
            dedup_stats.range,
            dedup_stats.stddev,
            case.input_records as f64 / dedup_stats.mean,
        );
    }
}
