# ADR-0024 — Paper anonymization, restoration, and sharing export

- Status: Accepted
- Date: 2026-12-26
- Related: handoff issue #30; master §16.11 and §23

## Context

`bibsna-stats` already provides deterministic structural pseudonymization of
author and affiliation labels, but it is not exposed through `BibSnaEngine` or
UniFFI. UI settings/export therefore cannot request it without duplicating
privacy logic. A single response containing both public records and private
restoration maps would also make accidental disclosure possible.

## Decision

Add additive contract `1.6.0` with separate structural and sharing operations:

- `BibSnaEngine::anonymize_papers` uses a new cancellable stats primitive and
  returns `AnonymizationResult { papers, author_map, affiliation_map }`.
- FFI `anonymize_papers_json` and `*_cancellable` return that result as JSON.
  `author_map` and `affiliation_map` are explicitly private restoration data;
  callers must store them locally and must not include them in public exports.
- `BibSnaEngine::restore_papers` and FFI `restore_papers_json`/`*_cancellable`
  reverse author, corresponding-author, and affiliation labels using private
  original-to-pseudonym maps. Unknown pseudonyms are preserved. Restoration
  checks the core token at record boundaries. The facade also has
  `anonymize_papers_with_progress`, `restore_papers_with_progress`, and
  `anonymized_papers_for_sharing_with_progress` for boundary `0.0`/`1.0`
  progress events; the synchronous FFI boundary does not retain a UI listener.
- `BibSnaEngine::anonymized_papers_for_sharing` and FFI
  `anonymized_papers_for_sharing_json`/`*_cancellable` return only
  `{"papers": [...]}`. They apply a lossy sharing policy and never return the
  private maps.

Structural pseudonymization assigns sorted, deterministic `Author_001`,
`Author_002`, … and `Affiliation_001`, … identifiers consistently within one
result. It checks cancellation before and after the operation and at record
boundaries while collecting and transforming records. The original synchronous
stats function remains available.

The sharing operation first applies structural pseudonymization, then replaces
record IDs with sequential `Paper_001`, … identifiers and removes titles,
abstracts, publication dates, document types, source/publisher details, pages,
all source identifiers, extra identifiers, keywords, raw references, countries,
funding, URLs, import timestamps, and raw metadata. Affiliations are removed
when affiliation pseudonymization was not requested. Year, language, citation
count, and source-database label may remain for bibliometric use. This is a
lossy export, not a reversible anonymization and not a claim of perfect
anonymity: corpus structure and residual metadata can still identify actors.
Restoration applies only to fields handled by structural pseudonymization; it
does not reconstruct fields removed by the sharing policy.

All new FFI methods use the existing JSON-string and panic-boundary conventions.
Legacy paper-list envelopes and public `papers_json` behavior are unchanged.

## Consequences

UI can offer structural pseudonymization with local restoration keys and a
separate lossy sharing action. UI must keep private maps out of exports and must
not describe the result as perfect anonymization. Actual UI consumption and
runtime verification remain UI-owned; no UI or research files are changed.
