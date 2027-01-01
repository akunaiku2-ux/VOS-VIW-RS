use bibsna_core::{BibSnaEngine, DedupOutcome, ImportOutcome, PaperImportFormat};
use bibsna_ingest::{DedupAuditEntry, DedupConfig};
use bibsna_model::{CancellationToken, PaperRecord};
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

const UNIQUE_COUNT: usize = 20_000;
const PAIR_COUNT: usize = 10_000;
const WARMUP_RUNS: usize = 1;
const MEASURED_RUNS: usize = 3;

static ALLOCATION_EVENTS: AtomicU64 = AtomicU64::new(0);
static ALLOCATED_BYTES: AtomicU64 = AtomicU64::new(0);
static MEASURE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Test-only allocator instrumentation. Counters are process-wide and are
/// enabled only around the facade call; fixture setup and validation are not
/// included. The atomics make the instrumentation safe for Rayon workers.
struct CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() && MEASURE_ACTIVE.load(Ordering::Relaxed) {
            ALLOCATION_EVENTS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        }
        pointer
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, new_size) };
        if !new_pointer.is_null() && MEASURE_ACTIVE.load(Ordering::Relaxed) {
            ALLOCATION_EVENTS.fetch_add(1, Ordering::Relaxed);
            ALLOCATED_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        }
        new_pointer
    }
}

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

#[derive(Clone, Copy, PartialEq, Eq)]
enum FixtureKind {
    Unique,
    DuplicateExactDoi,
    DuplicateTitleYear,
    DuplicateFuzzyTitle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OperationKind {
    Import,
    Dedup,
}

impl OperationKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Import => "import",
            Self::Dedup => "dedup",
        }
    }
}

#[derive(Clone, Copy)]
struct CaseSpec {
    name: &'static str,
    fixture: FixtureKind,
    operation: OperationKind,
    format: PaperImportFormat,
    source_database: &'static str,
    expected_input: usize,
    expected_output: usize,
    expected_audit: usize,
    last_index: usize,
    expected_strategy: Option<&'static str>,
    title_suffix: &'static str,
    expect_doi: bool,
}

fn import_case(name: &'static str, format: PaperImportFormat) -> CaseSpec {
    CaseSpec {
        name,
        fixture: FixtureKind::Unique,
        operation: OperationKind::Import,
        format,
        source_database: match format {
            PaperImportFormat::Csv => "scopus",
            PaperImportFormat::Ris => "ris",
            _ => "",
        },
        expected_input: UNIQUE_COUNT,
        expected_output: UNIQUE_COUNT,
        expected_audit: 0,
        last_index: UNIQUE_COUNT - 1,
        expected_strategy: None,
        title_suffix: "",
        expect_doi: true,
    }
}

fn dedup_case(
    name: &'static str,
    fixture: FixtureKind,
    expected_strategy: Option<&'static str>,
) -> CaseSpec {
    let (expected_input, expected_output, expected_audit, last_index, title_suffix, expect_doi) =
        match fixture {
            FixtureKind::Unique => (UNIQUE_COUNT, UNIQUE_COUNT, 0, UNIQUE_COUNT - 1, "", true),
            FixtureKind::DuplicateExactDoi => (
                PAIR_COUNT * 2,
                PAIR_COUNT,
                PAIR_COUNT,
                PAIR_COUNT - 1,
                "",
                true,
            ),
            FixtureKind::DuplicateTitleYear => (
                PAIR_COUNT * 2,
                PAIR_COUNT,
                PAIR_COUNT,
                PAIR_COUNT - 1,
                "",
                false,
            ),
            FixtureKind::DuplicateFuzzyTitle => (
                PAIR_COUNT * 2,
                PAIR_COUNT,
                PAIR_COUNT,
                PAIR_COUNT - 1,
                " for graph learning",
                false,
            ),
        };
    CaseSpec {
        name,
        fixture,
        operation: OperationKind::Dedup,
        format: PaperImportFormat::Ris,
        source_database: "ris",
        expected_input,
        expected_output,
        expected_audit,
        last_index,
        expected_strategy,
        title_suffix,
        expect_doi,
    }
}

fn case_specs() -> Vec<CaseSpec> {
    vec![
        import_case("import_ris", PaperImportFormat::Ris),
        dedup_case("dedup_unique_ris", FixtureKind::Unique, None),
        dedup_case(
            "dedup_duplicate_ris",
            FixtureKind::DuplicateExactDoi,
            Some("exact-doi"),
        ),
        import_case("import_pubmed_xml", PaperImportFormat::PubMedXml),
        import_case("import_endnote_xml", PaperImportFormat::EndNoteXml),
        import_case("import_csv", PaperImportFormat::Csv),
        import_case("import_bibtex", PaperImportFormat::Bibtex),
        import_case("import_medline", PaperImportFormat::MedlineNbib),
        import_case("import_endnote_tagged", PaperImportFormat::EndNoteTagged),
        dedup_case(
            "dedup_title_year_ris",
            FixtureKind::DuplicateTitleYear,
            Some("exact-title-year"),
        ),
        dedup_case(
            "dedup_fuzzy_title_ris",
            FixtureKind::DuplicateFuzzyTitle,
            Some("fuzzy-title-jaro-winkler"),
        ),
    ]
}

fn case_spec(name: &str) -> CaseSpec {
    case_specs()
        .into_iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("unknown resource operation case: {name}"))
}

fn push_ris(content: &mut String, index: usize) {
    content.push_str(&format!(
        "TY  - JOUR\nTI  - Benchmark paper {index}\nAU  - Benchmark Author{index}\nPY  - 2020\nDO  - 10.1000/benchmark-{index}\nER  - \n"
    ));
}

fn push_ris_without_doi(content: &mut String, index: usize, title: &str) {
    content.push_str(&format!(
        "TY  - JOUR\nTI  - {title}\nAU  - Benchmark Author{index}\nPY  - 2020\nER  - \n"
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

fn build_title_year_ris() -> String {
    let mut content = String::with_capacity(PAIR_COUNT * 2 * 150);
    for index in 0..PAIR_COUNT {
        let title = format!("Benchmark paper {index}");
        push_ris_without_doi(&mut content, index, &title);
        push_ris_without_doi(&mut content, index, &title);
    }
    content
}

fn build_fuzzy_title_ris() -> String {
    let mut content = String::with_capacity(PAIR_COUNT * 2 * 180);
    for index in 0..PAIR_COUNT {
        let title_a = format!("Benchmark paper {index} for graph learning");
        let title_b = format!("Benchmark paper {index} for graph learnin");
        push_ris_without_doi(&mut content, index, &title_a);
        push_ris_without_doi(&mut content, index, &title_b);
    }
    content
}

fn build_pubmed_xml() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 700);
    content.push_str("<PubmedArticleSet>");
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "<PubmedArticle><MedlineCitation><Article><ArticleTitle>Benchmark paper {index}</ArticleTitle><AuthorList><Author><LastName>Author</LastName><ForeName>Benchmark</ForeName></Author></AuthorList><Journal><Title>Benchmark Journal</Title><JournalIssue><PubDate><Year>2020</Year></PubDate></JournalIssue></Journal></Article></MedlineCitation><PubmedData><ArticleIdList><ArticleId IdType=\"pubmed\">{index}</ArticleId><ArticleId IdType=\"doi\">10.1000/benchmark-{index}</ArticleId></ArticleIdList></PubmedData></PubmedArticle>"
        ));
    }
    content.push_str("</PubmedArticleSet>");
    content
}

fn build_endnote_xml() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 400);
    content.push_str("<xml><records>");
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "<Record><Titles><Title>Benchmark paper {index}</Title><SecondaryTitle>Benchmark Journal</SecondaryTitle></Titles><Authors><Author>Author {index}</Author></Authors><Dates><Year>2020</Year></Dates><ElectronicResourceNum>10.1000/benchmark-{index}</ElectronicResourceNum></Record>"
        ));
    }
    content.push_str("</records></xml>");
    content
}

fn build_csv() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 110);
    content.push_str("Title,Authors,Publication Year,DOI\n");
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "Benchmark paper {index},Author {index},2020,10.1000/benchmark-{index}\n"
        ));
    }
    content
}

fn build_bibtex() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 180);
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "@article{{key{index}, title={{Benchmark paper {index}}}, author={{Author {index}}}, year={{2020}}, doi={{10.1000/benchmark-{index}}}}}\n"
        ));
    }
    content
}

fn build_medline() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 180);
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "PMID- {index}\nTI  - Benchmark paper {index}\nFAU - Author {index}\nDP  - 2020\nLID - 10.1000/benchmark-{index} [doi]\n\n"
        ));
    }
    content
}

fn build_endnote_tagged() -> String {
    let mut content = String::with_capacity(UNIQUE_COUNT * 140);
    for index in 0..UNIQUE_COUNT {
        content.push_str(&format!(
            "%0 Journal Article\n%T Benchmark paper {index}\n%A Author {index}\n%D 2020\n%R 10.1000/benchmark-{index}\n\n"
        ));
    }
    content
}

fn build_unique(format: PaperImportFormat) -> String {
    match format {
        PaperImportFormat::Ris => build_unique_ris(),
        PaperImportFormat::PubMedXml => build_pubmed_xml(),
        PaperImportFormat::EndNoteXml => build_endnote_xml(),
        PaperImportFormat::Csv => build_csv(),
        PaperImportFormat::Bibtex => build_bibtex(),
        PaperImportFormat::MedlineNbib => build_medline(),
        PaperImportFormat::EndNoteTagged => build_endnote_tagged(),
    }
}

fn build_fixture(case: &CaseSpec) -> String {
    match case.operation {
        OperationKind::Import => build_unique(case.format),
        OperationKind::Dedup => {
            assert_eq!(
                case.format,
                PaperImportFormat::Ris,
                "dedup resource fixtures use RIS setup import"
            );
            match case.fixture {
                FixtureKind::Unique => build_unique_ris(),
                FixtureKind::DuplicateExactDoi => build_duplicate_ris(),
                FixtureKind::DuplicateTitleYear => build_title_year_ris(),
                FixtureKind::DuplicateFuzzyTitle => build_fuzzy_title_ris(),
            }
        }
    }
}

fn validate_papers(
    papers: &[PaperRecord],
    expected_count: usize,
    last_index: usize,
    title_suffix: &str,
    expect_doi: bool,
) {
    assert_eq!(papers.len(), expected_count);
    let expected_first_title = format!("Benchmark paper 0{title_suffix}");
    assert_eq!(
        papers.first().and_then(|paper| paper.title.as_deref()),
        Some(expected_first_title.as_str())
    );
    let expected_last_title = format!("Benchmark paper {last_index}{title_suffix}");
    assert_eq!(
        papers.last().and_then(|paper| paper.title.as_deref()),
        Some(expected_last_title.as_str())
    );
    if expect_doi {
        assert_eq!(
            papers.first().and_then(|paper| paper.doi.as_deref()),
            Some("10.1000/benchmark-0")
        );
        let expected_last_doi = format!("10.1000/benchmark-{last_index}");
        assert_eq!(
            papers.last().and_then(|paper| paper.doi.as_deref()),
            Some(expected_last_doi.as_str())
        );
    } else {
        assert!(papers.iter().all(|paper| paper.doi.is_none()));
    }
}

fn validate_import_counts(case: &CaseSpec, outcome: &ImportOutcome) {
    assert_eq!(outcome.papers.len(), case.expected_input);
    assert_eq!(outcome.report.rows_read, case.expected_input);
    assert_eq!(outcome.report.records_valid, case.expected_input);
    assert_eq!(outcome.report.records_rejected, 0);
}

fn validate_import(case: &CaseSpec, outcome: &ImportOutcome) {
    validate_import_counts(case, outcome);
    validate_papers(
        &outcome.papers,
        case.expected_input,
        case.last_index,
        case.title_suffix,
        case.expect_doi,
    );
}

fn validate_dedup(case: &CaseSpec, outcome: &DedupOutcome) {
    validate_papers(
        &outcome.papers,
        case.expected_output,
        case.last_index,
        case.title_suffix,
        case.expect_doi,
    );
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

#[derive(Clone, Copy)]
struct ProcessSnapshot {
    user_ticks: u64,
    system_ticks: u64,
    rss_kib: u64,
    high_water_rss_kib: u64,
}

fn read_proc(path: &str, buffer: &mut [u8]) -> Option<usize> {
    let mut file = File::open(path).ok()?;
    let mut used = 0;
    loop {
        let count = file.read(&mut buffer[used..]).ok()?;
        if count == 0 || used + count == buffer.len() {
            return Some(used + count);
        }
        used += count;
    }
}

fn parse_proc_kib(value: &str) -> Option<u64> {
    value.split_whitespace().next()?.parse().ok()
}

impl ProcessSnapshot {
    /// Reads Linux procfs without allocating a string. The resource matrix is
    /// dispatched only on Ubuntu; a missing procfs entry is a hard failure so
    /// CI cannot silently report unsupported metrics as zero.
    fn read() -> Option<Self> {
        let mut stat_buffer = [0u8; 4096];
        let stat_len = read_proc("/proc/self/stat", &mut stat_buffer)?;
        let stat = std::str::from_utf8(&stat_buffer[..stat_len]).ok()?;
        let fields = stat
            .rsplit_once(')')
            .map(|(_, fields)| fields)
            .unwrap_or(stat);
        let user_ticks = fields.split_whitespace().nth(11)?.parse().ok()?;
        let system_ticks = fields.split_whitespace().nth(12)?.parse().ok()?;

        let mut status_buffer = [0u8; 16 * 1024];
        let status_len = read_proc("/proc/self/status", &mut status_buffer)?;
        let status = std::str::from_utf8(&status_buffer[..status_len]).ok()?;
        let mut rss_kib = None;
        let mut high_water_rss_kib = None;
        for line in status.lines() {
            if let Some(value) = line.strip_prefix("VmRSS:") {
                rss_kib = parse_proc_kib(value);
            } else if let Some(value) = line.strip_prefix("VmHWM:") {
                high_water_rss_kib = parse_proc_kib(value);
            }
        }
        Some(Self {
            user_ticks,
            system_ticks,
            rss_kib: rss_kib?,
            high_water_rss_kib: high_water_rss_kib?,
        })
    }
}

fn reset_allocation_counters() {
    ALLOCATION_EVENTS.store(0, Ordering::Relaxed);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
}

fn allocation_snapshot() -> (u64, u64) {
    (
        ALLOCATION_EVENTS.load(Ordering::Relaxed),
        ALLOCATED_BYTES.load(Ordering::Relaxed),
    )
}

fn deterministic_fingerprint(papers_json: &str, audit_json: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in papers_json
        .bytes()
        .chain(std::iter::once(0xff))
        .chain(audit_json.bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

struct ChildResult {
    output_records: usize,
    audit_entries: usize,
    rows_read: usize,
    records_valid: usize,
    records_rejected: usize,
    fingerprint: String,
}

fn finish_child(
    papers: Vec<PaperRecord>,
    audit: Vec<DedupAuditEntry>,
    rows_read: usize,
    records_valid: usize,
    records_rejected: usize,
) -> ChildResult {
    let output_records = papers.len();
    let audit_entries = audit.len();
    let papers_json = serde_json::to_string(&papers).expect("paper serialization must succeed");
    let audit_json = serde_json::to_string(&audit).expect("audit serialization must succeed");
    let fingerprint = deterministic_fingerprint(&papers_json, &audit_json);
    ChildResult {
        output_records,
        audit_entries,
        rows_read,
        records_valid,
        records_rejected,
        fingerprint,
    }
}

enum OperationOutcome {
    Import(ImportOutcome),
    Dedup(DedupOutcome),
}

fn finish_outcome(case: &CaseSpec, outcome: OperationOutcome) -> ChildResult {
    match outcome {
        OperationOutcome::Import(outcome) => {
            validate_import(case, &outcome);
            let ImportOutcome { papers, report } = outcome;
            finish_child(
                papers,
                Vec::new(),
                report.rows_read,
                report.records_valid,
                report.records_rejected,
            )
        }
        OperationOutcome::Dedup(outcome) => {
            validate_dedup(case, &outcome);
            let DedupOutcome { papers, audit } = outcome;
            finish_child(papers, audit, case.expected_input, case.expected_input, 0)
        }
    }
}

/// One child process executes exactly one facade operation. Setup import for a
/// dedup case, fixture loading, input cloning, and engine construction happen
/// before the measurement boundary. The parent uses a fresh child for every
/// warm-up/measured run so earlier operations cannot contaminate RSS high-water
/// marks or allocator counters.
#[test]
#[ignore = "resource operation child: invoked by resource_operation_matrix"]
fn resource_operation_child() {
    let Ok(case_name) = std::env::var("RESOURCE_CASE") else {
        return;
    };
    let case = case_spec(&case_name);
    let fixture_path = std::env::var("RESOURCE_FIXTURE")
        .expect("RESOURCE_FIXTURE is required for a resource child");
    let mode = std::env::var("RESOURCE_MODE").unwrap_or_else(|_| "measured".to_string());
    let repeat = std::env::var("RESOURCE_REPEAT")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let ticks_per_second = std::env::var("RESOURCE_CLK_TCK")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|value| *value > 0.0)
        .unwrap_or(100.0);

    let content = std::fs::read_to_string(fixture_path).expect("resource fixture must be readable");
    let engine = BibSnaEngine::new();
    let config = DedupConfig::default();
    let token = CancellationToken::new();

    // Dedup input preparation is setup, not part of the dedup measurement.
    let imported_papers = if case.operation == OperationKind::Dedup {
        let imported = engine
            .import_papers(&content, case.format, case.source_database, &token, &None)
            .unwrap_or_else(|error| panic!("{} setup import must succeed: {error}", case.name));
        validate_import_counts(&case, &imported);
        Some(imported.papers)
    } else {
        None
    };
    let input_papers = imported_papers.clone();

    let before = ProcessSnapshot::read().expect("Linux procfs metrics must be available");
    reset_allocation_counters();
    MEASURE_ACTIVE.store(true, Ordering::Relaxed);
    let started = Instant::now();
    let outcome = match case.operation {
        OperationKind::Import => OperationOutcome::Import(
            engine
                .import_papers(&content, case.format, case.source_database, &token, &None)
                .unwrap_or_else(|error| {
                    panic!("{} measured import must succeed: {error}", case.name)
                }),
        ),
        OperationKind::Dedup => OperationOutcome::Dedup(
            engine
                .deduplicate_papers(
                    input_papers.expect("dedup input must be prepared"),
                    &config,
                    &token,
                    &None,
                )
                .expect("measured deduplication must succeed"),
        ),
    };
    let wall_secs = started.elapsed().as_secs_f64();
    MEASURE_ACTIVE.store(false, Ordering::Relaxed);
    let (allocation_events, allocated_bytes) = allocation_snapshot();
    let after = ProcessSnapshot::read().expect("Linux procfs metrics must be available");
    let result = finish_outcome(&case, outcome);

    let cpu_user_secs =
        after.user_ticks.saturating_sub(before.user_ticks) as f64 / ticks_per_second;
    let cpu_system_secs =
        after.system_ticks.saturating_sub(before.system_ticks) as f64 / ticks_per_second;
    let peak_rss_delta_kib = after
        .high_water_rss_kib
        .saturating_sub(before.high_water_rss_kib);

    println!(
        "resource_operation_matrix: case={} operation={} input_records={} output_records={} audit_entries={} repeat={} mode={} warmup_runs={} measured_runs={} wall_secs={:.9} cpu_user_secs={:.9} cpu_system_secs={:.9} cpu_supported=true rss_supported=true rss_baseline_kib={} rss_after_kib={} peak_rss_kib={} peak_rss_delta_kib={} allocation_events={} allocated_bytes={} rows_read={} records_valid={} records_rejected={} fingerprint={} correctness=passed",
        case.name,
        case.operation.as_str(),
        case.expected_input,
        result.output_records,
        result.audit_entries,
        repeat,
        mode,
        WARMUP_RUNS,
        MEASURED_RUNS,
        wall_secs,
        cpu_user_secs,
        cpu_system_secs,
        before.rss_kib,
        after.rss_kib,
        after.high_water_rss_kib,
        peak_rss_delta_kib,
        allocation_events,
        allocated_bytes,
        result.rows_read,
        result.records_valid,
        result.records_rejected,
        result.fingerprint,
    );
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "bibsna-resource-operation-matrix-{}",
            std::process::id()
        ));
        if path.exists() {
            std::fs::remove_dir_all(&path)
                .expect("stale resource temp directory must be removable");
        }
        std::fs::create_dir_all(&path).expect("resource temp directory must be creatable");
        Self { path }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.path.join(name);
        std::fs::write(&path, content).expect("resource fixture must be writable");
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
struct ChildSample {
    fields: BTreeMap<String, String>,
}

impl ChildSample {
    fn fingerprint(&self) -> &str {
        self.field("fingerprint")
    }

    fn field(&self, key: &str) -> &str {
        self.fields
            .get(key)
            .unwrap_or_else(|| panic!("missing child metric {key}"))
    }

    fn f64(&self, key: &str) -> f64 {
        self.field(key)
            .parse()
            .unwrap_or_else(|error| panic!("invalid {key}={}: {error}", self.field(key)))
    }

    fn u64(&self, key: &str) -> u64 {
        self.field(key)
            .parse()
            .unwrap_or_else(|error| panic!("invalid {key}={}: {error}", self.field(key)))
    }
}

fn run_child(
    executable: &Path,
    case: &CaseSpec,
    fixture: &Path,
    repeat: usize,
    mode: &str,
) -> ChildSample {
    let output = Command::new(executable)
        .args([
            "--exact",
            "resource_operation_child",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("RESOURCE_CASE", case.name)
        .env("RESOURCE_FIXTURE", fixture)
        .env("RESOURCE_REPEAT", repeat.to_string())
        .env("RESOURCE_MODE", mode)
        .output()
        .unwrap_or_else(|error| panic!("failed to start resource child: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = format!("{stdout}\n{stderr}");
    assert!(
        output.status.success(),
        "resource child failed for {} ({mode}): {}\n{}",
        case.name,
        output.status,
        text
    );
    let line = text
        .lines()
        .find(|line| line.contains("resource_operation_matrix: case="))
        .unwrap_or_else(|| panic!("resource child emitted no metrics: {text}"));
    let line = &line[line
        .find("resource_operation_matrix: case=")
        .expect("metric prefix")..];
    if mode == "measured" {
        println!("{line}");
    }
    let fields = line
        .strip_prefix("resource_operation_matrix: ")
        .expect("resource metric prefix")
        .split_whitespace()
        .filter_map(|field| field.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect::<BTreeMap<_, _>>();
    let sample = ChildSample { fields };
    assert_eq!(sample.field("correctness"), "passed");
    assert_eq!(sample.field("cpu_supported"), "true");
    assert_eq!(sample.field("rss_supported"), "true");
    assert_eq!(sample.u64("output_records") as usize, case.expected_output);
    assert_eq!(sample.u64("audit_entries") as usize, case.expected_audit);
    sample
}

#[derive(Clone, Copy)]
struct Stats {
    min: f64,
    max: f64,
    mean: f64,
    range: f64,
    stddev: f64,
}

fn stats(values: &[f64]) -> Stats {
    assert!(
        !values.is_empty(),
        "at least one resource sample is required"
    );
    let mut min = f64::INFINITY;
    let mut max = 0.0f64;
    let mut sum = 0.0f64;
    for value in values {
        min = min.min(*value);
        max = max.max(*value);
        sum += *value;
    }
    let mean = sum / values.len() as f64;
    let variance = values
        .iter()
        .map(|value| (value - mean).powi(2))
        .sum::<f64>()
        / values.len() as f64;
    Stats {
        min,
        max,
        mean,
        range: max - min,
        stddev: variance.sqrt(),
    }
}

fn values(samples: &[ChildSample], key: &str) -> Vec<f64> {
    samples.iter().map(|sample| sample.f64(key)).collect()
}

fn print_summary(case: &CaseSpec, samples: &[ChildSample]) {
    assert_eq!(samples.len(), MEASURED_RUNS);
    let wall = stats(&values(samples, "wall_secs"));
    let cpu_user = stats(&values(samples, "cpu_user_secs"));
    let cpu_system = stats(&values(samples, "cpu_system_secs"));
    let peak_rss = stats(&values(samples, "peak_rss_kib"));
    let peak_rss_delta = stats(&values(samples, "peak_rss_delta_kib"));
    let allocations = stats(&values(samples, "allocation_events"));
    let allocated_bytes = stats(&values(samples, "allocated_bytes"));
    println!(
        "resource_operation_matrix_summary: case={} operation={} input_records={} output_records={} audit_entries={} runs={} warmup_runs={} wall_min_secs={:.9} wall_mean_secs={:.9} wall_max_secs={:.9} wall_range_secs={:.9} wall_stddev_secs={:.9} cpu_user_mean_secs={:.9} cpu_system_mean_secs={:.9} peak_rss_process_mean_kib={:.0} peak_rss_delta_min_kib={:.0} peak_rss_delta_mean_kib={:.0} peak_rss_delta_max_kib={:.0} allocation_events_min={:.0} allocation_events_mean={:.3} allocation_events_max={:.0} allocated_bytes_mean={:.0} deterministic=true correctness=passed",
        case.name,
        case.operation.as_str(),
        case.expected_input,
        case.expected_output,
        case.expected_audit,
        samples.len(),
        WARMUP_RUNS,
        wall.min,
        wall.mean,
        wall.max,
        wall.range,
        wall.stddev,
        cpu_user.mean,
        cpu_system.mean,
        peak_rss.mean,
        peak_rss_delta.min,
        peak_rss_delta.mean,
        peak_rss_delta.max,
        allocations.min,
        allocations.mean,
        allocations.max,
        allocated_bytes.mean,
    );
}

#[test]
fn resource_case_matrix_covers_all_import_formats_and_dedup_strategies() {
    let cases = case_specs();
    assert_eq!(cases.len(), 11);
    for format in [
        PaperImportFormat::Ris,
        PaperImportFormat::PubMedXml,
        PaperImportFormat::EndNoteXml,
        PaperImportFormat::Csv,
        PaperImportFormat::Bibtex,
        PaperImportFormat::MedlineNbib,
        PaperImportFormat::EndNoteTagged,
    ] {
        assert!(
            cases
                .iter()
                .any(|case| case.operation == OperationKind::Import && case.format == format),
            "missing import resource case for {format:?}"
        );
    }
    for strategy in ["exact-doi", "exact-title-year", "fuzzy-title-jaro-winkler"] {
        assert!(
            cases
                .iter()
                .any(|case| case.expected_strategy == Some(strategy)),
            "missing dedup resource case for {strategy}"
        );
    }
    assert!(cases
        .iter()
        .any(|case| { case.name == "dedup_unique_ris" && case.expected_audit == 0 }));
}

/// Opt-in operation-isolated resource matrix for master §26. Each measured
/// operation runs in a fresh child process after setup. Allocator counters are
/// process-wide and enabled only around the facade call; CPU/RSS come from
/// procfs. Instrumented wall times include allocator instrumentation and are
/// not a replacement for the uninstrumented import/dedup timing matrices.
#[test]
#[ignore = "operation-isolated resource matrix: run explicitly with --ignored"]
fn resource_operation_matrix() {
    let temp = TempDir::new();
    let executable = std::env::current_exe().expect("current test executable must be available");

    for case in case_specs() {
        let content = build_fixture(&case);
        let fixture = temp.write(&format!("{}.fixture", case.name), &content);
        let warmup = run_child(&executable, &case, &fixture, 0, "warmup");
        let mut samples = Vec::with_capacity(MEASURED_RUNS);
        for repeat in 1..=MEASURED_RUNS {
            let sample = run_child(&executable, &case, &fixture, repeat, "measured");
            assert_eq!(
                sample.fingerprint(),
                warmup.fingerprint(),
                "{} measured determinism",
                case.name
            );
            samples.push(sample);
        }
        print_summary(&case, &samples);
    }
}
