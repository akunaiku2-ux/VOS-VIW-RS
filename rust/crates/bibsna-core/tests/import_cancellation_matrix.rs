use bibsna_core::{BibSnaEngine, CoreError, ImportOutcome, PaperImportFormat};
use bibsna_ingest::IngestError;
use bibsna_model::{CancellationToken, ModelError};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const XML_RECORD_COUNT: usize = 20_000;
const CSV_RECORD_COUNT: usize = 100_000;
const RIS_RECORD_COUNT: usize = 20_000;
const TEXT_RECORD_COUNT: usize = 50_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

#[derive(Clone, Copy)]
struct Sample {
    total_secs: f64,
    cancel_latency_secs: f64,
}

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

fn assert_cancelled(result: &std::result::Result<ImportOutcome, CoreError>) {
    assert!(
        matches!(
            result,
            Err(CoreError::Model(ModelError::Cancelled))
                | Err(CoreError::Ingest(IngestError::Cancelled))
        ),
        "paper import must return structured cancellation"
    );
}

/// Run one facade import while another thread requests cancellation. The
/// timestamp is taken immediately before `cancel()`, so latency includes the
/// time until the cooperative import returns its structured Cancelled error.
fn run_once(engine: &BibSnaEngine, case: &Case, delay: Duration) -> Sample {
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

    let started = Instant::now();
    let result = engine.import_papers(&case.content, case.format, "scopus", &token, &None);
    let returned_at = Instant::now();
    let cancelled_at = receiver
        .recv()
        .expect("canceller must publish its timestamp");
    canceller.join().expect("canceller thread must not panic");

    assert_cancelled(&result);
    assert!(token.is_cancelled());
    Sample {
        total_secs: returned_at.duration_since(started).as_secs_f64(),
        cancel_latency_secs: returned_at
            .saturating_duration_since(cancelled_at)
            .as_secs_f64(),
    }
}

/// Opt-in paper-import cancellation matrix for master §26. Fixture generation
/// is outside the timed region. The fixtures are synthetic and this single
/// runner matrix is observational evidence, not a complete performance gate.
#[test]
#[ignore = "scale paper-import cancellation matrix: run explicitly with --ignored"]
fn scale_import_cancellation_latency() {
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
    let delays: [(&str, u64); 3] = [("delay_1ms", 1), ("delay_5ms", 5), ("delay_20ms", 20)];

    for case in &cases {
        for &(delay_name, delay_ms) in &delays {
            let delay = Duration::from_millis(delay_ms);
            for _ in 0..WARMUP_RUNS {
                run_once(&engine, case, delay);
            }

            let mut samples = Vec::with_capacity(MEASURED_RUNS);
            for repeat in 0..MEASURED_RUNS {
                let sample = run_once(&engine, case, delay);
                samples.push(sample);
                eprintln!(
                    "scale_import_cancellation_latency: case={} format={:?} records={} input_bytes={} delay={} repeat={} warmup_runs={} measured_runs={} total_secs={:.9} cancel_latency_secs={:.9} error=Cancelled",
                    case.name,
                    case.format,
                    case.records,
                    case.content.len(),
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
                "scale_import_cancellation_latency_summary: case={} format={:?} records={} input_bytes={} delay={} runs={} warmup_runs={} min_total_secs={:.9} max_total_secs={:.9} mean_total_secs={:.9} min_cancel_latency_secs={:.9} max_cancel_latency_secs={:.9} mean_cancel_latency_secs={:.9} range_cancel_latency_secs={:.9} correctness=passed cancelled=true",
                case.name,
                case.format,
                case.records,
                case.content.len(),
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
            );
        }
    }
}
