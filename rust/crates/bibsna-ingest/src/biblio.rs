//! Bibliographic text formats: multi-database CSV (alias registry), RIS,
//! BibTeX/BibLaTeX, MEDLINE `.nbib`, and EndNote Tagged (master §8).

use crate::csv_parse::{normalize_header, parse_csv_table_cancellable};
use crate::error::{IngestError, Result};
use crate::report::{ColumnMappingSuggestion, ImportReport};
use bibsna_model::text::{normalize_doi, normalize_openalex_id, normalize_pmcid, normalize_pmid};
use bibsna_model::{
    emit_progress, stable_id, CancellationToken, PaperRecord, ProgressCallback, ProgressEvent,
    ResourceLimits,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// Extract a plausible 4-digit publication year from a date-ish string.
pub fn extract_year(value: &str) -> Option<i32> {
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0;
    while i + 4 <= chars.len() {
        if chars[i..i + 4].iter().all(|c| c.is_ascii_digit()) {
            let digits: String = chars[i..i + 4].iter().collect();
            if let Ok(year) = digits.parse::<i32>() {
                if (1000..=2999).contains(&year) {
                    return Some(year);
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    None
}

/// Split a `;`-separated export field into trimmed non-empty parts.
pub fn split_semicolon(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Stable internal id for a freshly parsed record (master §7.1).
pub fn stable_paper_id(record: &PaperRecord) -> String {
    if let Some(id) = &record.openalex_id {
        return stable_id("paper", &["openalex", id]);
    }
    if let Some(doi) = &record.doi {
        return stable_id("paper", &["doi", doi]);
    }
    if let Some(pmid) = &record.pmid {
        return stable_id("paper", &["pmid", pmid]);
    }
    let year = record
        .publication_year
        .map(|y| y.to_string())
        .unwrap_or_default();
    stable_id(
        "paper",
        &[
            &record.title_key(),
            &year,
            &record.first_author_surname_key(),
        ],
    )
}

fn begin_report(content: &str, limits: &ResourceLimits) -> Result<ImportReport> {
    limits.ensure_file_size(content.len() as u64)?;
    Ok(ImportReport::new(content.len() as u64))
}

fn finish_report(report: &mut ImportReport, started: Instant) {
    report.duration_ms = started.elapsed().as_millis() as u64;
}

// ---------------------------------------------------------------------------
// CSV with alias registry (master §8.2-8.5)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Canon {
    Title,
    Authors,
    Affiliations,
    Year,
    Doi,
    Abstract,
    AuthorKeywords,
    IndexKeywords,
    CitedBy,
    Source,
    Volume,
    Issue,
    Pages,
    BeginPage,
    EndPage,
    Issn,
    Isbn,
    Pmid,
    Pmcid,
    OpenAlexId,
    ScopusEid,
    WosId,
    Language,
    Countries,
    DocumentType,
    Publisher,
    Url,
    References,
    Funding,
    CorrespondingAuthor,
}

impl Canon {
    fn field_name(self) -> &'static str {
        match self {
            Canon::Title => "title",
            Canon::Authors => "authors",
            Canon::Affiliations => "affiliations",
            Canon::Year => "publication_year",
            Canon::Doi => "doi",
            Canon::Abstract => "abstract",
            Canon::AuthorKeywords => "author_keywords",
            Canon::IndexKeywords => "index_keywords",
            Canon::CitedBy => "cited_by_count",
            Canon::Source => "source",
            Canon::Volume => "volume",
            Canon::Issue => "issue",
            Canon::Pages => "pages",
            Canon::BeginPage => "first_page",
            Canon::EndPage => "last_page",
            Canon::Issn => "issn",
            Canon::Isbn => "isbn",
            Canon::Pmid => "pmid",
            Canon::Pmcid => "pmcid",
            Canon::OpenAlexId => "openalex_id",
            Canon::ScopusEid => "scopus_eid",
            Canon::WosId => "wos_id",
            Canon::Language => "language",
            Canon::Countries => "countries",
            Canon::DocumentType => "document_type",
            Canon::Publisher => "publisher",
            Canon::Url => "url",
            Canon::References => "references",
            Canon::Funding => "funding",
            Canon::CorrespondingAuthor => "corresponding_author",
        }
    }
}

fn canonical_for(normalized: &str) -> Option<Canon> {
    Some(match normalized {
        "title" | "articletitle" | "documenttitle" => Canon::Title,
        "authors" | "author" | "authorfullnames" | "authorsfullnames" | "authornames"
        | "creators" | "authorlist" => Canon::Authors,
        "affiliations"
        | "affiliation"
        | "authoraffiliations"
        | "authorsaffiliations"
        | "institutions"
        | "institution" => Canon::Affiliations,
        "year" | "publicationyear" | "py" | "pubyear" | "date" | "publicationdate"
        | "coverdate" | "issuedate" => Canon::Year,
        "doi" | "digitalobjectidentifier" => Canon::Doi,
        "abstract" | "description" | "abstractnote" => Canon::Abstract,
        "authorkeywords" | "de" => Canon::AuthorKeywords,
        "indexkeywords" | "keywordsplus" | "indexterms" | "id" | "meshterms" => {
            Canon::IndexKeywords
        }
        "citedby" | "timescited" | "citationcount" | "citedbycount" | "tc" | "z9"
        | "timescitedwoscore" | "citedbywos" => Canon::CitedBy,
        "source" | "sourcetitle" | "journal" | "journalname" | "publicationname" | "sourcename"
        | "booktitle" | "secondarytitle" => Canon::Source,
        "volume" | "v" | "vol" => Canon::Volume,
        "issue" | "number" | "issuenumber" => Canon::Issue,
        "pages" | "page" | "pagerange" => Canon::Pages,
        "beginpage" | "bp" | "firstpage" => Canon::BeginPage,
        "endpage" | "ep" | "lastpage" => Canon::EndPage,
        "issn" | "sourceissn" => Canon::Issn,
        "isbn" => Canon::Isbn,
        "pmid" | "pubmedid" | "pubmedidnumber" => Canon::Pmid,
        "pmcid" | "pmcidnumber" => Canon::Pmcid,
        "openalexid" | "openalexworkid" | "openalex" => Canon::OpenAlexId,
        "eid" | "scopusid" | "scopuseid" => Canon::ScopusEid,
        "wosid" | "ut" | "accessionnumber" | "wosaccessionnumber" => Canon::WosId,
        "language" | "lang" => Canon::Language,
        "countries" | "country" => Canon::Countries,
        "documenttype" | "type" | "itemtype" | "publicationtype" | "sourcetype" => {
            Canon::DocumentType
        }
        "publisher" => Canon::Publisher,
        "url" | "link" | "weblink" => Canon::Url,
        "references" | "citedreferences" | "reference" | "cr" => Canon::References,
        "funding" | "fundingtext" | "fundingsponsors" | "fundingsponsor" | "grants" => {
            Canon::Funding
        }
        "correspondingauthor" | "reprintaddress" => Canon::CorrespondingAuthor,
        _ => return None,
    })
}

fn suggest_mapping(raw_column: &str) -> ColumnMappingSuggestion {
    let lower = raw_column.to_lowercase();
    let hints: [(&str, Canon, f64); 12] = [
        ("title", Canon::Title, 0.9),
        ("author", Canon::Authors, 0.9),
        ("affiliation", Canon::Affiliations, 0.9),
        ("institution", Canon::Affiliations, 0.8),
        ("year", Canon::Year, 0.9),
        ("doi", Canon::Doi, 0.9),
        ("abstract", Canon::Abstract, 0.9),
        ("keyword", Canon::AuthorKeywords, 0.8),
        ("citation", Canon::CitedBy, 0.8),
        ("cited", Canon::CitedBy, 0.7),
        ("journal", Canon::Source, 0.8),
        ("source", Canon::Source, 0.8),
    ];
    for (needle, canon, score) in hints {
        if lower.contains(needle) {
            return ColumnMappingSuggestion {
                raw_column: raw_column.to_string(),
                candidate_field: canon.field_name().to_string(),
                score,
            };
        }
    }
    ColumnMappingSuggestion {
        raw_column: raw_column.to_string(),
        candidate_field: "unknown".to_string(),
        score: 0.0,
    }
}

/// One explicit source-column to canonical-field assignment.
///
/// `field = null` (or an omitted field) deliberately ignores that column.
/// Unlisted columns retain the normal alias-registry behavior. The JSON form
/// is also a reusable import preset; callers may persist this value locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvColumnMapping {
    #[serde(alias = "source_column", alias = "source")]
    pub column: String,
    pub field: Option<String>,
}

/// A CSV preview with the resolved mapping and at most `max_preview_rows`
/// parsed records. `report.records_valid` still describes the complete import,
/// while `papers` and `preview_count` describe only the preview.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvImportPreview {
    pub headers: Vec<String>,
    pub mapping: Vec<CsvColumnMapping>,
    pub papers: Vec<PaperRecord>,
    pub report: ImportReport,
    pub preview_count: usize,
}

struct ResolvedCsvMapping {
    fields: Vec<Option<Canon>>,
    entries: Vec<CsvColumnMapping>,
}

struct CsvParseOutcome {
    papers: Vec<PaperRecord>,
    report: ImportReport,
    headers: Vec<String>,
    mapping: Vec<CsvColumnMapping>,
}

fn canonical_field_from_name(value: &str) -> Option<Canon> {
    let normalized = normalize_header(value);
    // PaperRecord calls this field abstract_text; the established CSV alias
    // registry and suggestions call it abstract. Accept both at the new
    // explicit-mapping boundary without changing the legacy registry.
    if normalized == "abstracttext" {
        return Some(Canon::Abstract);
    }
    let canon = canonical_for(&normalized)?;
    (normalize_header(canon.field_name()) == normalized).then_some(canon)
}

fn resolved_mapping_entries(headers: &[String], fields: &[Option<Canon>]) -> Vec<CsvColumnMapping> {
    headers
        .iter()
        .zip(fields.iter())
        .map(|(column, field)| CsvColumnMapping {
            column: column.clone(),
            field: (*field).map(|canon| canon.field_name().to_string()),
        })
        .collect()
}

fn resolve_csv_mapping(
    headers: &[String],
    overrides: Option<&[CsvColumnMapping]>,
    report: &mut ImportReport,
) -> Result<ResolvedCsvMapping> {
    let automatic = overrides.is_none_or(|entries| entries.is_empty());
    let mut fields: Vec<Option<Canon>> = headers
        .iter()
        .map(|raw| canonical_for(&normalize_header(raw)))
        .collect();

    if automatic {
        for (raw, field) in headers.iter().zip(fields.iter()) {
            if field.is_none() {
                report.unknown_fields.push(suggest_mapping(raw));
            }
        }
        let entries = resolved_mapping_entries(headers, &fields);
        return Ok(ResolvedCsvMapping { fields, entries });
    }

    let overrides = overrides.unwrap_or(&[]);
    let mut header_indices = BTreeMap::new();
    for (index, raw) in headers.iter().enumerate() {
        if header_indices.insert(raw.clone(), index).is_some() {
            return Err(IngestError::InvalidInput(format!(
                "duplicate CSV header '{raw}' makes manual mapping ambiguous"
            )));
        }
    }

    let mut explicit_sources = BTreeSet::new();
    let mut explicitly_ignored = BTreeSet::new();
    for entry in overrides {
        if entry.column.is_empty() {
            return Err(IngestError::InvalidInput(
                "manual CSV mapping contains an empty source column".to_string(),
            ));
        }
        let Some(&index) = header_indices.get(&entry.column) else {
            return Err(IngestError::InvalidInput(format!(
                "manual CSV mapping references unknown column '{}'",
                entry.column
            )));
        };
        if !explicit_sources.insert(entry.column.clone()) {
            return Err(IngestError::InvalidInput(format!(
                "manual CSV mapping contains duplicate source column '{}'",
                entry.column
            )));
        }
        let field = match entry.field.as_deref() {
            None => None,
            Some(value) => Some(canonical_field_from_name(value).ok_or_else(|| {
                IngestError::InvalidInput(format!(
                    "unknown canonical field '{}' for column '{}'",
                    value, entry.column
                ))
            })?),
        };
        fields[index] = field;
        if field.is_none() {
            explicitly_ignored.insert(index);
        } else {
            explicitly_ignored.remove(&index);
        }
    }

    // A canonical field has one unambiguous destination. This check also
    // covers collisions between an override and an automatic alias.
    let mut targets: BTreeMap<&'static str, String> = BTreeMap::new();
    for (index, field) in fields.iter().enumerate() {
        if let Some(canon) = field {
            if let Some(previous) = targets.insert(canon.field_name(), headers[index].clone()) {
                return Err(IngestError::InvalidInput(format!(
                    "CSV columns '{previous}' and '{}' both map to '{}'",
                    headers[index],
                    canon.field_name()
                )));
            }
        }
    }

    for (index, raw) in headers.iter().enumerate() {
        if fields[index].is_none() && !explicitly_ignored.contains(&index) {
            report.unknown_fields.push(suggest_mapping(raw));
        }
    }
    let entries = resolved_mapping_entries(headers, &fields);
    Ok(ResolvedCsvMapping { fields, entries })
}

fn parse_csv_bibliographic_impl(
    content: &str,
    source_database: &str,
    mapping_overrides: Option<&[CsvColumnMapping]>,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<CsvParseOutcome> {
    token.check()?;
    let started = Instant::now();
    let mut report = begin_report(content, limits)?;
    let table = parse_csv_table_cancellable(content, limits, token)?;
    token.check()?;
    report.delimiter = Some((table.delimiter as char).to_string());

    let resolved = resolve_csv_mapping(&table.headers, mapping_overrides, &mut report)?;
    let mapping = resolved.fields;
    let resolved_entries = resolved.entries;

    let mut records = Vec::new();
    let mut begin_page_tmp = String::new();
    let mut end_page_tmp = String::new();
    for (idx, row) in table.rows.iter().enumerate() {
        token.check()?;
        let line = table.row_lines.get(idx).copied().unwrap_or(idx + 2);
        if row.iter().all(|c| c.trim().is_empty()) {
            continue;
        }
        report.rows_read += 1;
        emit_progress(
            progress,
            ProgressEvent::new(
                "import-csv",
                "import",
                if table.rows.is_empty() {
                    1.0
                } else {
                    idx as f64 / table.rows.len() as f64
                },
                "parsing rows",
            )
            .with_counts(idx as u64, table.rows.len() as u64),
        );
        token.check()?;

        let mut rec = PaperRecord {
            source_database: source_database.to_string(),
            ..PaperRecord::default()
        };
        begin_page_tmp.clear();
        end_page_tmp.clear();
        let mut row_error: Option<String> = None;
        for (col, cell) in row.iter().enumerate() {
            let value = cell.trim();
            let canon = match mapping.get(col).copied().flatten() {
                Some(c) => c,
                None => continue,
            };
            if value.is_empty() {
                continue;
            }
            if let Err(e) = limits.ensure_field_len(value, canon.field_name()) {
                row_error = Some(e.to_string());
                break;
            }
            match canon {
                Canon::Title => rec.title = Some(value.to_string()),
                Canon::Authors => rec.authors = split_semicolon(value),
                Canon::Affiliations => rec.affiliations = split_semicolon(value),
                Canon::Year => {
                    rec.publication_date = Some(value.to_string());
                    rec.publication_year = extract_year(value);
                }
                Canon::Doi => rec.doi = normalize_doi(value),
                Canon::Abstract => rec.abstract_text = Some(value.to_string()),
                Canon::AuthorKeywords => rec.author_keywords = split_semicolon(value),
                Canon::IndexKeywords => rec.index_keywords = split_semicolon(value),
                Canon::CitedBy => {
                    let cleaned: String = value.chars().filter(|c| c.is_ascii_digit()).collect();
                    rec.cited_by_count = cleaned.parse::<i64>().ok();
                }
                Canon::Source => rec.source = Some(value.to_string()),
                Canon::Volume => rec.volume = Some(value.to_string()),
                Canon::Issue => rec.issue = Some(value.to_string()),
                Canon::Pages => rec.pages = Some(value.to_string()),
                Canon::BeginPage => begin_page_tmp = value.to_string(),
                Canon::EndPage => end_page_tmp = value.to_string(),
                Canon::Issn => rec.issn = Some(value.to_string()),
                Canon::Isbn => rec.isbn = Some(value.to_string()),
                Canon::Pmid => rec.pmid = normalize_pmid(value),
                Canon::Pmcid => rec.pmcid = normalize_pmcid(value),
                Canon::OpenAlexId => rec.openalex_id = normalize_openalex_id(value),
                Canon::ScopusEid => {
                    rec.scopus_eid = Some(value.to_string());
                }
                Canon::WosId => {
                    rec.wos_id = Some(value.to_string());
                }
                Canon::Language => rec.language = Some(value.to_string()),
                Canon::Countries => rec.countries = split_semicolon(value),
                Canon::DocumentType => rec.document_type = Some(value.to_string()),
                Canon::Publisher => rec.publisher = Some(value.to_string()),
                Canon::Url => rec.url = Some(value.to_string()),
                Canon::References => rec.references = split_semicolon(value),
                Canon::Funding => rec.funding = split_semicolon(value),
                Canon::CorrespondingAuthor => rec.corresponding_author = Some(value.to_string()),
            }
        }
        if let Some(reason) = row_error {
            report.reject(line, reason);
            continue;
        }
        if rec.pages.is_none() && (!begin_page_tmp.is_empty() || !end_page_tmp.is_empty()) {
            rec.pages = Some(match (begin_page_tmp.is_empty(), end_page_tmp.is_empty()) {
                (false, false) => format!("{begin_page_tmp}-{end_page_tmp}"),
                (false, true) => begin_page_tmp.clone(),
                _ => end_page_tmp.clone(),
            });
        }
        if rec.title.is_none()
            && rec.doi.is_none()
            && rec.openalex_id.is_none()
            && rec.authors.is_empty()
        {
            report.reject(
                line,
                "row has no identifying content (title/doi/id/authors)",
            );
            continue;
        }
        let warned = rec.title.is_none() || rec.publication_year.is_none();
        if warned {
            report.records_with_warnings += 1;
        }
        rec.id = stable_paper_id(&rec);
        records.push(rec);
    }
    report.records_valid = records.len();
    if records.len() > limits.max_records {
        return Err(IngestError::LimitExceeded(format!(
            "record count {} exceeds limit {}",
            records.len(),
            limits.max_records
        )));
    }
    finish_report(&mut report, started);
    token.check()?;
    Ok(CsvParseOutcome {
        papers: records,
        report,
        headers: table.headers.clone(),
        mapping: resolved_entries,
    })
}

/// Parse a multi-database bibliographic CSV/TSV export using the original
/// alias-registry behavior. This signature and its diagnostics remain legacy.
pub fn parse_csv_bibliographic(
    content: &str,
    source_database: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    let outcome =
        parse_csv_bibliographic_impl(content, source_database, None, limits, token, progress)?;
    Ok((outcome.papers, outcome.report))
}

/// Parse CSV with explicit source-column overrides. Unlisted columns retain
/// alias detection; `field = None` ignores a column. Invalid or ambiguous
/// mappings are rejected before any records are returned.
pub fn parse_csv_bibliographic_with_mapping(
    content: &str,
    source_database: &str,
    mapping: &[CsvColumnMapping],
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    let outcome = parse_csv_bibliographic_impl(
        content,
        source_database,
        Some(mapping),
        limits,
        token,
        progress,
    )?;
    Ok((outcome.papers, outcome.report))
}

/// Maximum number of records returned by one CSV preview. The complete input
/// is still parsed and resource-checked; only the returned preview is capped.
pub const MAX_CSV_PREVIEW_ROWS: usize = 1000;

/// Parse CSV and return a bounded, mapped preview. `mapping = None` requests
/// automatic alias detection. The report describes the complete import;
/// `papers` contains at most `max_preview_rows` records.
pub fn preview_csv_bibliographic(
    content: &str,
    source_database: &str,
    mapping: Option<&[CsvColumnMapping]>,
    max_preview_rows: usize,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<CsvImportPreview> {
    if max_preview_rows > MAX_CSV_PREVIEW_ROWS {
        return Err(IngestError::InvalidInput(format!(
            "CSV preview limit {max_preview_rows} exceeds {MAX_CSV_PREVIEW_ROWS} rows"
        )));
    }
    let outcome =
        parse_csv_bibliographic_impl(content, source_database, mapping, limits, token, progress)?;
    let CsvParseOutcome {
        papers,
        report,
        headers,
        mapping,
    } = outcome;
    let preview_count = papers.len().min(max_preview_rows);
    let papers = papers.into_iter().take(preview_count).collect();
    Ok(CsvImportPreview {
        headers,
        mapping,
        papers,
        report,
        preview_count,
    })
}

// ---------------------------------------------------------------------------
// Shared tagged-line handling (RIS / MEDLINE / EndNote Tagged)
// ---------------------------------------------------------------------------

const RIS_CHECKPOINT_STRIDE: usize = 256;
const BIBTEX_CHECKPOINT_STRIDE: usize = 4096;
const MEDLINE_CHECKPOINT_STRIDE: usize = 512;
const ENDNOTE_CHECKPOINT_STRIDE: usize = 512;

/// Split a `TAG  - value` style line into (tag, value).
fn split_tag_line(line: &str) -> Option<(String, String)> {
    // The tag is the leading run of alphanumeric characters (2 chars for
    // RIS; 2-4 for MEDLINE, e.g. FAU, LID, PMID), followed by optional
    // spaces and a '-' separator.
    let mut tag_end = 0usize;
    for (i, c) in line.char_indices() {
        if c.is_ascii_alphanumeric() {
            tag_end = i + c.len_utf8();
        } else {
            break;
        }
    }
    if tag_end < 2 {
        return None;
    }
    let tag = &line[..tag_end];
    let rest = line[tag_end..].trim_start();
    let value = rest.strip_prefix('-').unwrap_or(rest).trim();
    Some((tag.to_string(), value.to_string()))
}

fn set_single(slot: &mut Option<String>, value: &str, append: bool) {
    if append {
        match slot {
            Some(existing) if !existing.is_empty() => {
                existing.push_str(value);
            }
            _ => *slot = Some(value.trim().to_string()),
        }
    } else {
        *slot = Some(value.to_string());
    }
}

/// Parse RIS (master §8.1).
pub fn parse_ris(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    token.check()?;
    let started = Instant::now();
    let mut report = begin_report(content, limits)?;
    let mut records = Vec::new();
    let mut current: Option<PaperRecord> = None;
    let mut last_tag: Option<String> = None;
    let mut page_start = String::new();
    let mut page_end = String::new();
    let mut unknown_tags = 0usize;
    let total_bytes = content.len();
    let mut processed_bytes = 0usize;

    let flush = |rec: &mut PaperRecord,
                 ps: &str,
                 pe: &str,
                 records: &mut Vec<PaperRecord>,
                 report: &mut ImportReport| {
        if rec.pages.is_none() && (!ps.is_empty() || !pe.is_empty()) {
            rec.pages = Some(match (ps.is_empty(), pe.is_empty()) {
                (false, false) => format!("{ps}-{pe}"),
                (false, true) => ps.to_string(),
                _ => pe.to_string(),
            });
        }
        if rec.title.is_none() && rec.authors.is_empty() && rec.doi.is_none() {
            report.reject(0, "RIS record without title/authors/doi discarded");
            return;
        }
        if rec.title.is_none() || rec.publication_year.is_none() {
            report.records_with_warnings += 1;
        }
        rec.id = stable_paper_id(rec);
        records.push(rec.clone());
    };

    for (i, raw_line) in content.split_inclusive('\n').enumerate() {
        if i.is_multiple_of(RIS_CHECKPOINT_STRIDE) {
            token.check()?;
            if i > 0 {
                emit_progress(
                    progress,
                    ProgressEvent::new(
                        "import-ris",
                        "import",
                        if total_bytes == 0 {
                            1.0
                        } else {
                            processed_bytes as f64 / total_bytes as f64
                        },
                        "parsing input",
                    )
                    .with_counts(processed_bytes as u64, total_bytes as u64),
                );
                // A progress callback may request cancellation. Check again
                // before doing more work so deterministic mid-stream tests and
                // UI cancellation have the same boundary behavior.
                token.check()?;
            }
        }
        processed_bytes = processed_bytes.saturating_add(raw_line.len());
        let line = raw_line.trim_end();
        if line.is_empty() {
            continue;
        }
        let Some((tag, value)) = split_tag_line(line) else {
            // Continuation of the previous field.
            if let (Some(rec), Some(tag)) = (current.as_mut(), last_tag.clone()) {
                apply_ris_value(
                    rec,
                    &tag,
                    &format!(" {}", line),
                    true,
                    &mut page_start,
                    &mut page_end,
                );
            }
            continue;
        };
        if tag == "TY" {
            if let Some(mut rec) = current.take() {
                flush(&mut rec, &page_start, &page_end, &mut records, &mut report);
            }
            page_start.clear();
            page_end.clear();
            let mut rec = PaperRecord {
                source_database: "ris".to_string(),
                ..PaperRecord::default()
            };
            rec.document_type = Some(value.clone());
            current = Some(rec);
            last_tag = Some(tag);
            report.rows_read += 1;
            continue;
        }
        if tag == "ER" {
            if let Some(mut rec) = current.take() {
                flush(&mut rec, &page_start, &page_end, &mut records, &mut report);
                page_start.clear();
                page_end.clear();
            }
            last_tag = None;
            continue;
        }
        let Some(rec) = current.as_mut() else {
            continue;
        };
        if !apply_ris_value(rec, &tag, &value, false, &mut page_start, &mut page_end) {
            unknown_tags += 1;
        }
        last_tag = Some(tag);
    }
    if let Some(mut rec) = current.take() {
        flush(&mut rec, &page_start, &page_end, &mut records, &mut report);
    }
    if unknown_tags > 0 {
        report.warnings.push(format!(
            "{unknown_tags} RIS field occurrence(s) had unrecognized tags and were ignored"
        ));
    }
    report.records_valid = records.len();
    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("import-ris", "import", 1.0, "done"),
    );
    token.check()?;
    finish_report(&mut report, started);
    token.check()?;
    Ok((records, report))
}

fn apply_ris_value(
    rec: &mut PaperRecord,
    tag: &str,
    value: &str,
    append: bool,
    page_start: &mut String,
    page_end: &mut String,
) -> bool {
    let v = value.trim();
    match tag {
        "TI" | "T1" | "TT" => set_single(&mut rec.title, v, append),
        "AB" | "N2" | "M1" => set_single(&mut rec.abstract_text, v, append),
        "AU" | "A1" | "Y1" if tag != "Y1" => {
            if !v.is_empty() {
                rec.authors.push(v.to_string());
            }
        }
        "PY" | "Y1" | "DA" => {
            rec.publication_date = Some(v.to_string());
            rec.publication_year = extract_year(v);
        }
        "JO" | "JO " | "JF" | "JA" | "T2" => set_single(&mut rec.source, v, append),
        "DO" | "DI" => rec.doi = normalize_doi(v),
        "KW" => {
            if !v.is_empty() {
                rec.author_keywords.push(v.to_string());
            }
        }
        "UR" => rec.url = Some(v.to_string()),
        "VL" => rec.volume = Some(v.to_string()),
        "IS" | "SN" if tag == "IS" => rec.issue = Some(v.to_string()),
        "SN" => {
            let cleaned: String = v.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
            if cleaned.len() == 8 {
                rec.issn = Some(v.to_string());
            } else if cleaned.len() >= 10 {
                rec.isbn = Some(v.to_string());
            } else {
                rec.extra_identifiers
                    .insert("SN".to_string(), v.to_string());
            }
        }
        "SP" => *page_start = v.to_string(),
        "EP" => *page_end = v.to_string(),
        "LA" => rec.language = Some(v.to_string()),
        "CY" => rec.countries.push(v.to_string()),
        "PB" => rec.publisher = Some(v.to_string()),
        "ID" => {
            rec.extra_identifiers
                .insert("ID".to_string(), v.to_string());
        }
        "TY" => rec.document_type = Some(v.to_string()),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------------------
// BibTeX / BibLaTeX
// ---------------------------------------------------------------------------

fn clean_bibtex_value(raw: &str) -> String {
    let without_braces: String = raw.chars().filter(|c| *c != '{' && *c != '}').collect();
    crate::biblio::collapse_ws(&without_braces)
}

/// Collapse whitespace (small local helper to avoid a public dependency).
pub fn collapse_ws(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_space = true;
    for c in input.chars() {
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().to_string()
}

struct BibScanner {
    chars: Vec<char>,
    pos: usize,
    line: usize,
}

impl BibScanner {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if let Some(ch) = c {
            if ch == '\n' {
                self.line += 1;
            }
            self.pos += 1;
        }
        c
    }

    fn skip_ws_and_comments(&mut self) {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => {
                    self.bump();
                }
                Some('%') => {
                    while let Some(c) = self.peek() {
                        if c == '\n' {
                            break;
                        }
                        self.bump();
                    }
                }
                _ => break,
            }
        }
    }
}

/// Parse BibTeX/BibLaTeX. `@string` definitions are skipped, not evaluated.
pub fn parse_bibtex(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    token.check()?;
    let started = Instant::now();
    let mut report = begin_report(content, limits)?;
    let mut chars = Vec::with_capacity(content.len());
    for (index, c) in content.chars().enumerate() {
        if index.is_multiple_of(BIBTEX_CHECKPOINT_STRIDE) {
            token.check()?;
        }
        chars.push(c);
    }
    let mut scanner = BibScanner {
        chars,
        pos: 0,
        line: 1,
    };
    let mut records = Vec::new();
    let total_chars = scanner.chars.len();

    while scanner.pos < scanner.chars.len() {
        if scanner.pos.is_multiple_of(BIBTEX_CHECKPOINT_STRIDE) {
            token.check()?;
            if scanner.pos > 0 {
                emit_progress(
                    progress,
                    ProgressEvent::new(
                        "import-bibtex",
                        "import",
                        scanner.pos as f64 / total_chars as f64,
                        "parsing input",
                    )
                    .with_counts(scanner.pos as u64, total_chars as u64),
                );
                token.check()?;
            }
        }
        if scanner.peek() != Some('@') {
            scanner.bump();
            continue;
        }
        let entry_line = scanner.line;
        scanner.bump(); // '@'
        scanner.skip_ws_and_comments();
        let mut entry_type = String::new();
        while let Some(c) = scanner.peek() {
            if c.is_ascii_alphabetic() {
                entry_type.push(c.to_ascii_lowercase());
                scanner.bump();
            } else {
                break;
            }
        }
        scanner.skip_ws_and_comments();
        let open = scanner.peek();
        let close = match open {
            Some('{') => '}',
            Some('(') => ')',
            _ => continue,
        };
        scanner.bump();
        // Capture entry body with brace-depth awareness.
        let mut body = String::new();
        let mut depth = 1i32;
        let mut in_quote = false;
        let mut terminated = false;
        while let Some(c) = scanner.bump() {
            if scanner.pos.is_multiple_of(BIBTEX_CHECKPOINT_STRIDE) {
                token.check()?;
                emit_progress(
                    progress,
                    ProgressEvent::new(
                        "import-bibtex",
                        "import",
                        scanner.pos as f64 / total_chars as f64,
                        "parsing input",
                    )
                    .with_counts(scanner.pos as u64, total_chars as u64),
                );
                token.check()?;
            }
            if in_quote {
                body.push(c);
                if c == '"' && depth == 1 {
                    in_quote = false;
                }
                continue;
            }
            match c {
                '"' if depth == 1 => {
                    in_quote = true;
                    body.push(c);
                }
                '{' => {
                    depth += 1;
                    body.push(c);
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        terminated = true;
                        break;
                    }
                    body.push(c);
                }
                c if c == close && depth == 1 => {
                    terminated = true;
                    break;
                }
                _ => body.push(c),
            }
        }
        if entry_type == "string" || entry_type == "preamble" || entry_type == "comment" {
            continue;
        }
        if !terminated {
            report.reject(entry_line, "unterminated BibTeX entry");
            break;
        }
        report.rows_read += 1;
        match parse_bibtex_entry(&entry_type, &body) {
            Ok(mut rec) => {
                if let Err(e) = limits.ensure_field_len(rec.title.as_deref().unwrap_or(""), "title")
                {
                    report.reject(entry_line, e.to_string());
                    continue;
                }
                if rec.title.is_none() && rec.doi.is_none() && rec.authors.is_empty() {
                    report.reject(entry_line, "BibTeX entry without title/doi/authors");
                    continue;
                }
                if rec.title.is_none() || rec.publication_year.is_none() {
                    report.records_with_warnings += 1;
                }
                if rec.document_type.is_none() {
                    rec.document_type = Some(entry_type.clone());
                }
                rec.id = stable_paper_id(&rec);
                records.push(rec);
            }
            Err(reason) => report.reject(entry_line, reason),
        }
    }

    report.records_valid = records.len();
    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("import-bibtex", "import", 1.0, "done"),
    );
    token.check()?;
    finish_report(&mut report, started);
    token.check()?;
    Ok((records, report))
}

fn parse_bibtex_entry(entry_type: &str, body: &str) -> std::result::Result<PaperRecord, String> {
    let _ = entry_type;
    let mut rec = PaperRecord {
        source_database: "bibtex".to_string(),
        ..PaperRecord::default()
    };
    // Split the cite key from the field list at the first top-level comma.
    let fields_part = {
        let mut depth = 0i32;
        let mut in_q = false;
        let mut split_at: Option<usize> = None;
        for (i, c) in body.char_indices() {
            match c {
                '"' if depth == 0 => in_q = !in_q,
                '{' if !in_q => depth += 1,
                '}' if !in_q => depth -= 1,
                ',' if !in_q && depth == 0 => {
                    split_at = Some(i);
                    break;
                }
                _ => {}
            }
        }
        match split_at {
            Some(idx) => &body[idx + 1..],
            None => body,
        }
    };

    let chars: Vec<char> = fields_part.chars().collect();
    let mut i = 0usize;
    let mut page_start = String::new();
    let mut page_end = String::new();
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == ',') {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let name_start = i;
        while i < chars.len()
            && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-')
        {
            i += 1;
        }
        if i == name_start {
            return Err("malformed BibTeX field".to_string());
        }
        let name: String = chars[name_start..i]
            .iter()
            .collect::<String>()
            .to_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() || chars[i] != '=' {
            return Err(format!("expected '=' after BibTeX field '{name}'"));
        }
        i += 1;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let value: String = if i < chars.len() && chars[i] == '{' {
            i += 1;
            let start = i;
            let mut depth = 1i32;
            while i < chars.len() {
                match chars[i] {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let captured: String = chars[start..i.min(chars.len())].iter().collect();
            if i < chars.len() {
                i += 1; // closing brace
            }
            captured
        } else if i < chars.len() && chars[i] == '"' {
            i += 1;
            let start = i;
            let mut depth = 0i32;
            while i < chars.len() {
                match chars[i] {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    '"' if depth <= 0 => break,
                    _ => {}
                }
                i += 1;
            }
            let captured: String = chars[start..i.min(chars.len())].iter().collect();
            if i < chars.len() {
                i += 1;
            }
            captured
        } else {
            let start = i;
            while i < chars.len() && chars[i] != ',' {
                i += 1;
            }
            chars[start..i]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };
        let cleaned = clean_bibtex_value(&value);
        match name.as_str() {
            "title" => rec.title = Some(cleaned),
            "author" | "editor" if rec.authors.is_empty() || name == "author" => {
                rec.authors = cleaned
                    .split(" and ")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "year" | "date" => {
                rec.publication_date = Some(cleaned.clone());
                rec.publication_year = extract_year(&cleaned);
            }
            "journal" | "booktitle" | "journaltitle" => rec.source = Some(cleaned),
            "doi" => rec.doi = normalize_doi(&cleaned),
            "volume" => rec.volume = Some(cleaned),
            "number" | "issue" => rec.issue = Some(cleaned),
            "pages" => {
                if let Some((a, b)) = cleaned.split_once("--").or_else(|| cleaned.split_once('-')) {
                    page_start = a.trim().to_string();
                    page_end = b.trim().to_string();
                } else {
                    rec.pages = Some(cleaned);
                }
            }
            "abstract" | "annotation" => rec.abstract_text = Some(cleaned),
            "keywords" => {
                rec.author_keywords = cleaned
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "isbn" => rec.isbn = Some(cleaned),
            "issn" => rec.issn = Some(cleaned),
            "publisher" => rec.publisher = Some(cleaned),
            "url" | "howpublished" => rec.url = Some(cleaned),
            "language" => rec.language = Some(cleaned),
            _ => {}
        }
    }
    if rec.pages.is_none() {
        if !page_start.is_empty() && !page_end.is_empty() {
            rec.pages = Some(format!("{page_start}-{page_end}"));
        } else if !page_start.is_empty() {
            rec.pages = Some(page_start);
        }
    }
    Ok(rec)
}

// ---------------------------------------------------------------------------
// MEDLINE .nbib
// ---------------------------------------------------------------------------

/// Parse PubMed/MEDLINE `.nbib` text.
pub fn parse_medline_nbib(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    token.check()?;
    let started = Instant::now();
    let mut report = begin_report(content, limits)?;
    let mut records = Vec::new();

    // Records are separated by blank lines.
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut current_block: Vec<&str> = Vec::new();
    let total_bytes = content.len();
    let mut processed_bytes = 0usize;
    for (line_index, raw_line) in content.split_inclusive('\n').enumerate() {
        if line_index.is_multiple_of(MEDLINE_CHECKPOINT_STRIDE) {
            token.check()?;
            if line_index > 0 {
                emit_progress(
                    progress,
                    ProgressEvent::new(
                        "import-medline",
                        "scan",
                        processed_bytes as f64 / total_bytes as f64,
                        "scanning records",
                    )
                    .with_counts(processed_bytes as u64, total_bytes as u64),
                );
                token.check()?;
            }
        }
        processed_bytes = processed_bytes.saturating_add(raw_line.len());
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            if !current_block.is_empty() {
                blocks.push(std::mem::take(&mut current_block));
            }
        } else {
            current_block.push(line);
        }
    }
    if !current_block.is_empty() {
        blocks.push(current_block);
    }

    for (bidx, block) in blocks.iter().enumerate() {
        token.check()?;
        emit_progress(
            progress,
            ProgressEvent::new(
                "import-medline",
                "import",
                bidx as f64 / blocks.len().max(1) as f64,
                "parsing records",
            ),
        );
        token.check()?;
        report.rows_read += 1;
        let mut rec = PaperRecord {
            source_database: "pubmed".to_string(),
            ..PaperRecord::default()
        };
        let mut au_authors: Vec<String> = Vec::new();
        let mut fau_authors: Vec<String> = Vec::new();
        for raw in block {
            if let Some(rest) = raw.strip_prefix("PMCID-") {
                rec.pmcid = normalize_pmcid(rest.trim());
                continue;
            }
            let Some((tag, value)) = split_tag_line(raw) else {
                continue;
            };
            match tag.as_str() {
                "TI" => rec.title = Some(value),
                "AB" => rec.abstract_text = Some(value),
                "AU" => au_authors.push(value),
                "FAU" => fau_authors.push(value),
                "AD" => rec.affiliations.push(value),
                "DP" => {
                    rec.publication_date = Some(value.clone());
                    rec.publication_year = extract_year(&value);
                }
                "JT" => rec.source = Some(value),
                "TA" if rec.source.is_none() => rec.source = Some(value),
                "VI" => rec.volume = Some(value),
                "IP" => rec.issue = Some(value),
                "PG" => rec.pages = Some(value),
                "IS" => rec.issn = Some(value),
                "PMID" => rec.pmid = normalize_pmid(&value),
                "LID" | "AID" => {
                    if rec.doi.is_none() {
                        for token_v in value.split_whitespace() {
                            let cleaned = token_v.trim_end_matches("[doi]");
                            if cleaned.starts_with("10.") {
                                rec.doi = normalize_doi(cleaned);
                                break;
                            }
                        }
                    }
                }
                "MH" => rec.index_keywords.push(value),
                "OT" => rec.author_keywords.push(value),
                "LA" => rec.language = Some(value),
                "GR" => rec.funding.push(value),
                "LR" | "EDAT" | "PHST" | "DEP" | "SO" | "TT" | "JC" | "SB" | "STAT" | "CRDT"
                | "DA" | "DCOM" | "DCLS" | "OID" | "PHID" | "KEN" | "COIS" | "ED" | "PUBM" => {}
                _ => {
                    rec.extra_identifiers
                        .entry(tag)
                        .or_insert_with(|| value.clone());
                }
            }
        }
        rec.authors = if !fau_authors.is_empty() {
            fau_authors
        } else {
            au_authors
        };
        if rec.title.is_none() && rec.pmid.is_none() && rec.authors.is_empty() {
            report.reject(bidx + 1, "MEDLINE record without title/PMID/authors");
            continue;
        }
        if let Err(e) = limits.ensure_field_len(rec.title.as_deref().unwrap_or(""), "title") {
            report.reject(bidx + 1, e.to_string());
            continue;
        }
        if rec.title.is_none() || rec.publication_year.is_none() {
            report.records_with_warnings += 1;
        }
        rec.id = stable_paper_id(&rec);
        records.push(rec);
    }
    let _ = &blocks;
    report.records_valid = records.len();
    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("import-medline", "import", 1.0, "done"),
    );
    token.check()?;
    finish_report(&mut report, started);
    token.check()?;
    Ok((records, report))
}

// ---------------------------------------------------------------------------
// EndNote Tagged (.enw)
// ---------------------------------------------------------------------------

/// Parse EndNote Tagged `.enw` text.
pub fn parse_endnote_tagged(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
    progress: &Option<ProgressCallback>,
) -> Result<(Vec<PaperRecord>, ImportReport)> {
    token.check()?;
    let started = Instant::now();
    let mut report = begin_report(content, limits)?;
    let mut records = Vec::new();
    let mut current: Option<PaperRecord> = None;

    let flush = |current: &mut Option<PaperRecord>,
                 records: &mut Vec<PaperRecord>,
                 report: &mut ImportReport| {
        if let Some(mut rec) = current.take() {
            if rec.title.is_none() && rec.authors.is_empty() && rec.doi.is_none() {
                report.reject(0, "EndNote record without title/authors/doi discarded");
            } else {
                if rec.title.is_none() || rec.publication_year.is_none() {
                    report.records_with_warnings += 1;
                }
                rec.id = stable_paper_id(&rec);
                records.push(rec);
            }
        }
    };

    let total_bytes = content.len();
    let mut processed_bytes = 0usize;
    for (i, raw_line) in content.split_inclusive('\n').enumerate() {
        if i.is_multiple_of(ENDNOTE_CHECKPOINT_STRIDE) {
            token.check()?;
            if i > 0 {
                emit_progress(
                    progress,
                    ProgressEvent::new(
                        "import-endnote-tagged",
                        "import",
                        processed_bytes as f64 / total_bytes as f64,
                        "parsing input",
                    )
                    .with_counts(processed_bytes as u64, total_bytes as u64),
                );
                token.check()?;
            }
        }
        processed_bytes = processed_bytes.saturating_add(raw_line.len());
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line.strip_suffix('\r').unwrap_or(line);
        let Some(rest) = line.strip_prefix('%') else {
            continue;
        };
        let mut chars = rest.chars();
        let Some(code) = chars.next() else { continue };
        let value: String = chars.collect::<String>().trim_start().to_string();
        if code == '0' {
            flush(&mut current, &mut records, &mut report);
            let mut rec = PaperRecord {
                source_database: "endnote".to_string(),
                ..PaperRecord::default()
            };
            rec.document_type = Some(value);
            current = Some(rec);
            report.rows_read += 1;
            continue;
        }
        let Some(rec) = current.as_mut() else {
            continue;
        };
        match code {
            'A' => {
                if !value.is_empty() {
                    rec.authors.push(value);
                }
            }
            'T' | '1' => rec.title = Some(value),
            'D' | '8' => {
                rec.publication_date = Some(value.clone());
                rec.publication_year = extract_year(&value);
            }
            'J' | 'B' => {
                if rec.source.is_none() {
                    rec.source = Some(value);
                }
            }
            'R' => rec.doi = normalize_doi(&value),
            'X' => rec.abstract_text = Some(value),
            'K' => rec.author_keywords.extend(split_semicolon(&value)),
            'U' => rec.url = Some(value),
            'V' => rec.volume = Some(value),
            'N' => rec.issue = Some(value),
            'P' => rec.pages = Some(value),
            'G' | 'F' => rec.funding.push(value),
            _ => {}
        }
    }
    flush(&mut current, &mut records, &mut report);
    report.records_valid = records.len();
    token.check()?;
    emit_progress(
        progress,
        ProgressEvent::new("import-endnote-tagged", "import", 1.0, "done"),
    );
    token.check()?;
    finish_report(&mut report, started);
    token.check()?;
    Ok((records, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::CancellationToken;

    fn run<R>(r: R) -> R {
        r
    }

    type BibliographicParser = fn(
        &str,
        &ResourceLimits,
        &CancellationToken,
        &Option<ProgressCallback>,
    ) -> Result<(Vec<PaperRecord>, ImportReport)>;

    fn assert_pre_cancelled(parse: BibliographicParser) {
        let token = CancellationToken::new();
        token.cancel();
        assert!(matches!(
            parse("", &ResourceLimits::default(), &token, &None),
            Err(IngestError::Cancelled)
        ));
    }

    fn assert_intermediate_cancellation(parse: BibliographicParser, input: &str, job_id: &str) {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let token = CancellationToken::new();
        let canceller = token.clone();
        let intermediate_events = Arc::new(AtomicUsize::new(0));
        let events_seen = intermediate_events.clone();
        let job_id = job_id.to_string();
        let progress: Option<ProgressCallback> = Some(Arc::new(move |event| {
            if event.fraction < 1.0 {
                assert_eq!(event.job_id, job_id);
                assert!(event.processed.is_some());
                assert!(event.total.is_some());
                events_seen.fetch_add(1, Ordering::SeqCst);
                canceller.cancel();
            }
        }));

        assert!(matches!(
            parse(input, &ResourceLimits::default(), &token, &progress),
            Err(IngestError::Cancelled)
        ));
        assert!(
            intermediate_events.load(Ordering::SeqCst) > 0,
            "cancellation must be requested by an intermediate progress event"
        );
    }

    fn assert_final_callback_cancellation(parse: BibliographicParser, input: &str, job_id: &str) {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let token = CancellationToken::new();
        let canceller = token.clone();
        let final_events = Arc::new(AtomicUsize::new(0));
        let events_seen = final_events.clone();
        let job_id = job_id.to_string();
        let progress: Option<ProgressCallback> = Some(Arc::new(move |event| {
            if event.fraction == 1.0 {
                assert_eq!(event.job_id, job_id);
                events_seen.fetch_add(1, Ordering::SeqCst);
                canceller.cancel();
            }
        }));

        assert!(matches!(
            parse(input, &ResourceLimits::default(), &token, &progress),
            Err(IngestError::Cancelled)
        ));
        assert_eq!(final_events.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn bibtex_medline_and_endnote_reject_pre_cancelled_tokens() {
        let parsers: [BibliographicParser; 3] =
            [parse_bibtex, parse_medline_nbib, parse_endnote_tagged];
        for parse in parsers {
            assert_pre_cancelled(parse);
        }
    }

    #[test]
    fn bibtex_medline_and_endnote_progress_can_request_cancellation() {
        let mut bibtex = String::new();
        for index in 0..300 {
            bibtex.push_str(&format!(
                "@article{{key{index}, title={{Benchmark paper with a long title to reach cancellation checkpoints {index}}}, author={{Author}}, year={{2020}}, doi={{10.1000/benchmark-{index}}}}}\n"
            ));
        }
        assert_intermediate_cancellation(parse_bibtex, &bibtex, "import-bibtex");

        let mut medline = String::new();
        for index in 0..600 {
            medline.push_str(&format!("TI  - Benchmark paper {index}\n"));
        }
        assert_intermediate_cancellation(parse_medline_nbib, &medline, "import-medline");

        let mut endnote = String::new();
        for index in 0..600 {
            endnote.push_str(&format!("%T Benchmark paper {index}\n"));
        }
        assert_intermediate_cancellation(parse_endnote_tagged, &endnote, "import-endnote-tagged");
    }

    #[test]
    fn bibtex_medline_and_endnote_final_progress_can_request_cancellation() {
        assert_final_callback_cancellation(
            parse_bibtex,
            "@article{key, title={Deep Nets}, author={Author}, year={2020}}",
            "import-bibtex",
        );
        assert_final_callback_cancellation(
            parse_medline_nbib,
            "PMID- 12345\nTI  - Deep Nets\nFAU - Smith, Jane",
            "import-medline",
        );
        assert_final_callback_cancellation(
            parse_endnote_tagged,
            "%0 Journal Article\n%T Deep Nets\n%A Smith, Jane",
            "import-endnote-tagged",
        );
    }

    #[test]
    fn medline_progress_is_monotonic_within_each_stage() {
        use std::sync::{Arc, Mutex};

        let mut medline = String::new();
        for index in 0..600 {
            medline.push_str(&format!("TI  - Benchmark paper {index}\n"));
            if (index + 1) % 100 == 0 {
                medline.push('\n');
            }
        }
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = events.clone();
        let progress: Option<ProgressCallback> = Some(Arc::new(move |event| {
            sink.lock()
                .expect("progress event mutex must remain alive")
                .push((event.stage, event.fraction));
        }));
        parse_medline_nbib(
            &medline,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &progress,
        )
        .expect("valid MEDLINE fixture");

        let mut last_by_stage = BTreeMap::new();
        for (stage, fraction) in events
            .lock()
            .expect("progress event mutex must remain alive")
            .iter()
        {
            if let Some(previous) = last_by_stage.insert(stage.clone(), *fraction) {
                assert!(
                    *fraction >= previous,
                    "progress moved backwards within stage {stage}: {previous} -> {fraction}"
                );
            }
        }
    }

    #[test]
    fn extract_year_variants() {
        assert_eq!(extract_year("2020"), Some(2020));
        assert_eq!(extract_year("2020-05-01"), Some(2020));
        assert_eq!(extract_year("May 1999"), Some(1999));
        assert_eq!(extract_year("n.d."), None);
    }

    #[test]
    fn scopus_csv_aliases_and_suggestion() {
        let csv = "Title,Authors,Publication Year,DOI,Cited by,Author Keywords,Index Keywords,UnknownThing\n\
                   \"Deep, Nets\",\"Smith, J.; Doe, A.\",2021,https://doi.org/10.1000/ABC123,17,\"graph; nets\",\"ml; ai\",zzz";
        let (records, report) = parse_csv_bibliographic(
            csv,
            "scopus",
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("csv parse");
        assert_eq!(records.len(), 1);
        let r = &records[0];
        assert_eq!(r.title.as_deref(), Some("Deep, Nets"));
        assert_eq!(r.authors.len(), 2);
        assert_eq!(r.doi.as_deref(), Some("10.1000/abc123"));
        assert_eq!(r.cited_by_count, Some(17));
        assert_eq!(r.author_keywords, vec!["graph", "nets"]);
        assert_eq!(report.unknown_fields.len(), 1);
        assert_eq!(report.records_valid, 1);
    }

    #[test]
    fn manual_csv_mapping_and_bounded_preview() {
        let csv = "My Title,Writer,Year,IgnoreMe\nDeep Nets,Ada;Ben,2024,x\nSecond,Cy,2023,y";
        let mapping = vec![
            CsvColumnMapping {
                column: "My Title".to_string(),
                field: Some("title".to_string()),
            },
            CsvColumnMapping {
                column: "Writer".to_string(),
                field: Some("authors".to_string()),
            },
            CsvColumnMapping {
                column: "Year".to_string(),
                field: Some("publication_year".to_string()),
            },
            CsvColumnMapping {
                column: "IgnoreMe".to_string(),
                field: None,
            },
        ];
        let preview = preview_csv_bibliographic(
            csv,
            "custom",
            Some(&mapping),
            1,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("mapped preview");
        assert_eq!(preview.headers.len(), 4);
        assert_eq!(preview.mapping.len(), 4);
        assert_eq!(preview.mapping[3].field, None);
        assert_eq!(preview.preview_count, 1);
        assert_eq!(preview.papers.len(), 1);
        assert_eq!(preview.report.records_valid, 2);
        assert_eq!(preview.papers[0].title.as_deref(), Some("Deep Nets"));
        assert_eq!(preview.papers[0].authors.len(), 2);
        assert_eq!(preview.papers[0].publication_year, Some(2024));
        assert!(preview.report.unknown_fields.is_empty());

        let (records, _) = parse_csv_bibliographic_with_mapping(
            csv,
            "custom",
            &mapping,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("mapped import");
        assert_eq!(records.len(), 2);
        assert_eq!(records[1].title.as_deref(), Some("Second"));
    }

    #[test]
    fn manual_csv_mapping_rejects_ambiguous_input() {
        let csv = "A,B\nTitle,Other";
        let duplicate_target = vec![
            CsvColumnMapping {
                column: "A".to_string(),
                field: Some("title".to_string()),
            },
            CsvColumnMapping {
                column: "B".to_string(),
                field: Some("title".to_string()),
            },
        ];
        let error = parse_csv_bibliographic_with_mapping(
            csv,
            "custom",
            &duplicate_target,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("duplicate target must fail");
        assert!(matches!(error, IngestError::InvalidInput(_)));

        let unknown_column = vec![CsvColumnMapping {
            column: "missing".to_string(),
            field: Some("title".to_string()),
        }];
        let error = parse_csv_bibliographic_with_mapping(
            csv,
            "custom",
            &unknown_column,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("unknown source column must fail");
        assert!(matches!(error, IngestError::InvalidInput(_)));

        let unknown_field = vec![CsvColumnMapping {
            column: "A".to_string(),
            field: Some("not_a_field".to_string()),
        }];
        let error = parse_csv_bibliographic_with_mapping(
            csv,
            "custom",
            &unknown_field,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect_err("unknown target field must fail");
        assert!(matches!(error, IngestError::InvalidInput(_)));
    }

    #[test]
    fn mapped_csv_honors_pre_cancelled_token() {
        let token = CancellationToken::new();
        token.cancel();
        let mapping = [CsvColumnMapping {
            column: "Title".to_string(),
            field: Some("title".to_string()),
        }];
        assert!(matches!(
            parse_csv_bibliographic_with_mapping(
                "Title\nDeep Nets",
                "custom",
                &mapping,
                &ResourceLimits::default(),
                &token,
                &None,
            ),
            Err(IngestError::Cancelled)
        ));
        assert!(matches!(
            preview_csv_bibliographic(
                "Title\nDeep Nets",
                "custom",
                Some(&mapping),
                1,
                &ResourceLimits::default(),
                &token,
                &None,
            ),
            Err(IngestError::Cancelled)
        ));
    }

    #[test]
    fn ris_round_trip_fields() {
        let ris = "TY  - JOUR\nTI  - Deep Nets\nAU  - Smith, Jane\nAU  - Doe, Alan\nPY  - 2020\nDO  - 10.1000/XYZ\nKW  - graphs\nER  - ";
        let (records, _) = parse_ris(
            ris,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("ris");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].authors.len(), 2);
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/xyz"));
        assert_eq!(records[0].publication_year, Some(2020));
        run(());
    }

    #[test]
    fn ris_rejects_pre_cancelled_token() {
        let token = CancellationToken::new();
        token.cancel();
        assert!(matches!(
            parse_ris("", &ResourceLimits::default(), &token, &None),
            Err(IngestError::Cancelled)
        ));
    }

    #[test]
    fn ris_progress_can_request_cancellation() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let token = CancellationToken::new();
        let canceller = token.clone();
        let intermediate_events = Arc::new(AtomicUsize::new(0));
        let events_seen = intermediate_events.clone();
        let progress: Option<ProgressCallback> = Some(Arc::new(move |event| {
            if event.fraction < 1.0 {
                events_seen.fetch_add(1, Ordering::SeqCst);
                canceller.cancel();
            }
        }));
        let mut ris = String::new();
        for index in 0..50 {
            ris.push_str(&format!(
                "TY  - JOUR\nTI  - Benchmark paper {index}\nAU  - Author {index}\nPY  - 2020\nDO  - 10.1000/benchmark-{index}\nER  - \n"
            ));
        }

        let result = parse_ris(&ris, &ResourceLimits::default(), &token, &progress);
        assert!(matches!(result, Err(IngestError::Cancelled)));
        assert!(
            intermediate_events.load(Ordering::SeqCst) > 0,
            "the cancellation must be requested by an intermediate progress event"
        );
    }

    #[test]
    fn bibtex_fields() {
        let bib = "@article{smith2020, title={Deep {Nets}}, author={Smith, Jane and Doe, Alan}, year={2020}, doi={10.1000/ABC}, journal={J. Nets}, pages={1--10}}";
        let (records, _) = parse_bibtex(
            bib,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("bibtex");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].title.as_deref(), Some("Deep Nets"));
        assert_eq!(records[0].authors.len(), 2);
        assert_eq!(records[0].pages.as_deref(), Some("1-10"));
    }

    #[test]
    fn medline_nbib_fields() {
        let nbib = "PMID- 12345\nTI  - Deep Nets Study\nAB  - We study nets.\nFAU - Smith, Jane\nAU  - Smith J\nDP  - 2021 May\nJT  - Journal of Nets\nLID - 10.1000/abc [doi]\nMH  - Neural Networks\n\n";
        let (records, _) = parse_medline_nbib(
            nbib,
            &ResourceLimits::default(),
            &CancellationToken::new(),
            &None,
        )
        .expect("medline");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].authors, vec!["Smith, Jane".to_string()]);
        assert_eq!(records[0].pmid.as_deref(), Some("12345"));
        assert_eq!(records[0].doi.as_deref(), Some("10.1000/abc"));
    }

    /// Deterministic robustness sweep (M5 hardening, fuzz-lite): every
    /// character truncation and a seeded set of mutations of valid
    /// samples must return Ok/Err from each bibliographic parser, never
    /// panic. Coverage-guided harnesses live in `rust/fuzz`; this deterministic
    /// sweep remains a stable-CI smoke test.
    #[test]
    fn parsers_survive_truncations_and_mutations() {
        use bibsna_model::Rng;
        let limits = ResourceLimits::default();
        let token = CancellationToken::new();
        let ris =
            "TY  - JOUR\nTI  - Deep Nets\nAU  - Smith, Jane\nPY  - 2020\nDO  - 10.1000/XYZ\nER  - ";
        let bib = "@article{smith2020, title={Deep Nets}, author={Smith, Jane}, year={2020}}";
        let nbib = "PMID- 12345\nTI  - Deep Nets Study\nFAU - Smith, Jane\nDP  - 2021 May\nLID - 10.1000/abc [doi]\n\n";
        let samples = [ris, bib, nbib];
        let check = |text: &str| {
            let _ = parse_ris(text, &limits, &token, &None);
            let _ = parse_bibtex(text, &limits, &token, &None);
            let _ = parse_medline_nbib(text, &limits, &token, &None);
        };
        for sample in samples {
            let chars: Vec<char> = sample.chars().collect();
            for end in 0..=chars.len() {
                let prefix: String = chars[..end].iter().collect();
                check(&prefix);
            }
        }
        let alphabet: Vec<char> = "abcXYZ019 \n\t{}@,=-\"'[]#%<>".chars().collect();
        let mut rng = Rng::new(0x5eed);
        for sample in samples {
            for _ in 0..128 {
                let mut mutated: Vec<char> = sample.chars().collect();
                let edits = 1 + rng.next_usize(4);
                for _ in 0..edits {
                    if mutated.is_empty() {
                        break;
                    }
                    let idx = rng.next_usize(mutated.len());
                    match rng.next_u64() % 3 {
                        0 => {
                            mutated[idx] = alphabet[rng.next_usize(alphabet.len())];
                        }
                        1 => {
                            mutated.remove(idx);
                        }
                        _ => {
                            let ch = alphabet[rng.next_usize(alphabet.len())];
                            mutated.insert(idx, ch);
                        }
                    }
                }
                let text: String = mutated.iter().collect();
                check(&text);
            }
        }
    }
}
