# ADR-0023 — Manual CSV column mapping and preview

- Status: Accepted
- Date: 2026-12-26
- Related: handoff issue #30; master §8.2–8.3

## Context

The bibliographic CSV parser already recognizes database aliases and returns
`ColumnMappingSuggestion` for unknown headers. Android and Windows import
wizards nevertheless cannot select an arbitrary source column, inspect the
result before importing, or reuse a user-approved mapping. Changing the legacy
`parse_csv_bibliographic` or `import_papers_summary_json` signatures would break
existing consumers.

## Decision

Add an additive contract `1.6.0` with these Rust entry points:

- `bibsna_ingest::CsvColumnMapping { column, field }`; `field = None` deliberately
  ignores a column. `source_column` and `source` are accepted as serde aliases
  for `column` at the JSON boundary.
- `parse_csv_bibliographic_with_mapping(...)` and
  `BibSnaEngine::import_papers_with_mapping(...)` for a complete import.
- `preview_csv_bibliographic(...)` and `BibSnaEngine::preview_csv_import(...)`
  for a bounded preview. `None` means automatic alias detection.
- FFI `preview_csv_import_json`, `import_papers_mapped_json`, and their
  `*_cancellable` variants.

The mapping JSON accepted by FFI is either an entry array:

```json
[
  {"column": "My Title", "field": "title"},
  {"column": "Writer", "field": "authors"},
  {"column": "Internal note", "field": null}
]
```

or a source-column object:

```json
{"My Title": "title", "Writer": "authors", "Internal note": null}
```

Canonical names are the established suggestion names (`title`, `authors`,
`publication_year`, `doi`, `abstract`, `cited_by_count`, and so on);
`abstract_text` is also accepted as an explicit alias for `abstract`. Unlisted
columns retain automatic alias detection. A null/omitted `field` ignores only
that column. Empty mappings request automatic detection.

The resolver rejects unknown source columns, unknown target fields, duplicate
source assignments, duplicate headers when manual mapping is used, and two
columns competing for one canonical target. It never silently overwrites a
value. Unknown columns that remain unresolved stay in `ImportReport.unknown_fields`;
deliberately ignored columns are visible as `field: null` in the resolved preview
mapping.

`CsvImportPreview` contains `headers`, the resolved `mapping`, `papers`, `report`,
and `preview_count`. At most 1000 records are returned in `papers`; the complete
input is still parsed and resource-checked, and `report.records_valid` describes
the complete import. The mapping JSON is a reusable preset that a caller may
store locally for the next import. This increment does not claim a new database
preset store or project-file migration.

The mapped import returns the established `paper_count`/`papers`/`report`
envelope. Legacy parser and FFI signatures, alias behavior, and envelopes are
unchanged. CSV tokenization, row checkpoints, progress, resource limits, and
cancellation are shared with the legacy parser. Preview limits and mapping
errors are returned as structured errors; FFI maps new input/limit errors to
`InvalidInput` without changing legacy error mapping.

## Consequences

AGENT-UI can build column selection and preview without reimplementing parsing.
Actual UI consumption, preset persistence in a project, and device/emulator
verification remain UI-owned acceptance work. No UI or research files are
changed by this ADR.
