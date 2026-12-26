use bibsna_core::{BibSnaEngine, ImportOutcome, PaperImportFormat};
use bibsna_model::CancellationToken;
use std::time::Instant;

const XML_RECORD_COUNT: usize = 20_000;
const CSV_RECORD_COUNT: usize = 20_000;
const RIS_RECORD_COUNT: usize = 20_000;
const TEXT_RECORD_COUNT: usize = 50_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

struct Case {
    name: &'static str,
    format: PaperImportFormat,
    content: String,
    records: usize,
}

fn build_pubmed_xml() -> String {
    let mut content = String::with_capacity(XML_RECORD_COUNT * 700);
    content.push_str("<PubmedArticleSet>");
    for index in 0..XML_RECORD_COUNT {
        content.push_str(&format!(
            "<PubmedArticle><MedlineCitation><Article><ArticleTitle>Benchmark paper {index}</ArticleTitle><AuthorList><Author><LastName>Author</LastName><ForeName>Benchmark</ForeName></Author></AuthorList><Journal><Title>Benchmark Journal</Title><JournalIssue><PubDate><Year>2020</Year></PubDate></JournalIssue></Journal></Article></MedlineCitation><PubmedData><ArticleIdList><ArticleId IdType=\"pubmed\">{index}</ArticleId><ArticleId IdType=\"doi\">10.1000/benchmark-{index}</ArticleId></ArticleIdList></PubmedData></PubmedArticle>"
        ));
    }
    content.push_str("</PubmedArticleSet>");
    content
}

fn build_endnote_xml() -> String {
    let mut content = String::with_capacity(XML_RECORD_COUNT * 400);
    content.push_str("<xml><records>");
    for index in 0..XML_RECORD_COUNT {
        content.push_str(&format!(
            "<Record><Titles><Title>Benchmark paper {index}</Title><SecondaryTitle>Benchmark Journal</SecondaryTitle></Titles><Authors><Author>Author {index}</Author></Authors><Dates><Year>2020</Year></Dates><ElectronicResourceNum>10.1000/benchmark-{index}</ElectronicResourceNum></Record>"
        ));
    }
    content.push_str("</records></xml>");
    content
}

fn build_csv() -> String {
    let mut content = String::with_capacity(CSV_RECORD_COUNT * 110);
    content.push_str("Title,Authors,Publication Year,DOI\n");
    for index in 0..CSV_RECORD_COUNT {
        content.push_str(&format!(
            "Benchmark paper {index},Author {index},2020,10.1000/benchmark-{index}\n"
        ));
    }
    content
}

fn build_ris() -> String {
    let mut content = String::with_capacity(RIS_RECORD_COUNT * 160);
    for index in 0..RIS_RECORD_COUNT {
        content.push_str(&format!(
            "TY  - JOUR\nTI  - Benchmark paper {index}\nAU  - Author {index}\nPY  - 2020\nDO  - 10.1000/benchmark-{index}\nER  - \n"
        ));
    }
    content
}

fn build_bibtex() -> String {
    let mut content = String::with_capacity(TEXT_RECORD_COUNT * 180);
    for index in 0..TEXT_RECORD_COUNT {
        content.push_str(&format!(
            "@article{{key{index}, title={{Benchmark paper {index}}}, author={{Author {index}}}, year={{2020}}, doi={{10.1000/benchmark-{index}}}}}\n"
        ));
    }
    content
}

fn build_medline() -> String {
    let mut content = String::with_capacity(TEXT_RECORD_COUNT * 180);
    for index in 0..TEXT_RECORD_COUNT {
        content.push_str(&format!(
            "PMID- {index}\nTI  - Benchmark paper {index}\nFAU - Author {index}\nDP  - 2020\nLID - 10.1000/benchmark-{index} [doi]\n\n"
        ));
    }
    content
}

fn build_endnote_tagged() -> String {
    let mut content = String::with_capacity(TEXT_RECORD_COUNT * 140);
    for index in 0..TEXT_RECORD_COUNT {
        content.push_str(&format!(
            "%0 Journal Article\n%T Benchmark paper {index}\n%A Author {index}\n%D 2020\n%R 10.1000/benchmark-{index}\n\n"
        ));
    }
    content
}

fn validate_outcome(outcome: &ImportOutcome, records: usize) {
    assert_eq!(outcome.papers.len(), records);
    assert_eq!(outcome.report.rows_read, records);
    assert_eq!(outcome.report.records_valid, records);
    assert_eq!(outcome.report.records_rejected, 0);
    assert_eq!(
        outcome
            .papers
            .first()
            .and_then(|paper| paper.title.as_deref()),
        Some("Benchmark paper 0")
    );
    let expected_last_title = format!("Benchmark paper {}", records - 1);
    assert_eq!(
        outcome
            .papers
            .last()
            .and_then(|paper| paper.title.as_deref()),
        Some(expected_last_title.as_str())
    );
    assert_eq!(
        outcome
            .papers
            .first()
            .and_then(|paper| paper.doi.as_deref()),
        Some("10.1000/benchmark-0")
    );
    let expected_last_doi = format!("10.1000/benchmark-{}", records - 1);
    assert_eq!(
        outcome.papers.last().and_then(|paper| paper.doi.as_deref()),
        Some(expected_last_doi.as_str())
    );
}

fn import_once(engine: &BibSnaEngine, case: &Case) -> (ImportOutcome, f64) {
    let token = CancellationToken::new();
    let started = Instant::now();
    let outcome = engine
        .import_papers(&case.content, case.format, "scopus", &token, &None)
        .unwrap_or_else(|error| panic!("{} import must succeed: {error}", case.name));
    let elapsed = started.elapsed().as_secs_f64();
    validate_outcome(&outcome, case.records);
    (outcome, elapsed)
}

fn fingerprint(outcome: &ImportOutcome) -> String {
    serde_json::to_string(&outcome.papers).expect("paper serialization must succeed")
}

/// Opt-in seven-format import throughput matrix for master §26. Fixture
/// generation, validation, and serialization are outside the timed region;
/// only facade import is timed. Warm-up and measured runs use identical input.
#[test]
#[ignore = "seven-format import throughput matrix: run explicitly with --ignored"]
fn scale_import_throughput_matrix() {
    let engine = BibSnaEngine::new();
    let cases = [
        Case {
            name: "pubmed_xml",
            format: PaperImportFormat::PubMedXml,
            content: build_pubmed_xml(),
            records: XML_RECORD_COUNT,
        },
        Case {
            name: "endnote_xml",
            format: PaperImportFormat::EndNoteXml,
            content: build_endnote_xml(),
            records: XML_RECORD_COUNT,
        },
        Case {
            name: "csv",
            format: PaperImportFormat::Csv,
            content: build_csv(),
            records: CSV_RECORD_COUNT,
        },
        Case {
            name: "ris",
            format: PaperImportFormat::Ris,
            content: build_ris(),
            records: RIS_RECORD_COUNT,
        },
        Case {
            name: "bibtex",
            format: PaperImportFormat::Bibtex,
            content: build_bibtex(),
            records: TEXT_RECORD_COUNT,
        },
        Case {
            name: "medline",
            format: PaperImportFormat::MedlineNbib,
            content: build_medline(),
            records: TEXT_RECORD_COUNT,
        },
        Case {
            name: "endnote_tagged",
            format: PaperImportFormat::EndNoteTagged,
            content: build_endnote_tagged(),
            records: TEXT_RECORD_COUNT,
        },
    ];

    for case in &cases {
        let mut reference = None;
        for _ in 0..WARMUP_RUNS {
            let (outcome, _) = import_once(&engine, case);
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
            let (outcome, elapsed) = import_once(&engine, case);
            assert_eq!(
                fingerprint(&outcome),
                reference,
                "{} measured determinism",
                case.name
            );
            samples.push(elapsed);
            eprintln!(
                "scale_import_throughput_matrix: case={} format={:?} records={} input_bytes={} repeat={} warmup_runs={} measured_runs={} records_valid={} rows_read={} rejected={} elapsed_secs={:.9} correctness=passed determinism=passed",
                case.name,
                case.format,
                case.records,
                case.content.len(),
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
        let count = samples.len() as f64;
        let mean = sum / count;
        let variance = samples
            .iter()
            .map(|sample| (sample - mean).powi(2))
            .sum::<f64>()
            / count;
        eprintln!(
            "scale_import_throughput_matrix_summary: case={} format={:?} records={} input_bytes={} runs={} warmup_runs={} min_secs={:.9} max_secs={:.9} mean_secs={:.9} range_secs={:.9} stddev_secs={:.9} mean_records_per_sec={:.3} deterministic=true correctness=passed",
            case.name,
            case.format,
            case.records,
            case.content.len(),
            samples.len(),
            WARMUP_RUNS,
            min,
            max,
            mean,
            max - min,
            variance.sqrt(),
            case.records as f64 / mean,
        );
    }
}
