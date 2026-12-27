# ADR-0029 — Candidate deduplication audit through FFI

- Status: Accepted
- Date: 2026-12-27
- Related: handoff issue #83; pairwise review issue #69; ADR-0028

## Context

The Android W-02 deduplication review needs the same candidate pairs that the
CORE review API consumes. The existing import FFI envelopes do not expose a
dedup audit, and `deduplicate_with_decisions_json` requires an `audit_json`
array supplied by its caller. Android must not implement or duplicate the CORE
deduplication algorithm to manufacture that array.

ADR-0028 added pairwise review decisions but deliberately left the legacy
`deduplicate`, `BibSnaEngine::deduplicate_papers`, `DedupAuditEntry`, and their
envelopes unchanged. This increment supplies the missing additive candidate
source without changing those contracts.

## Decision

Add additive contract **1.11.0** with two FFI entry points on `FfiEngine`:

```text
deduplicate_candidates_json(
  papers_json: String,
  config_json: Option<String>
) -> Result<String, FfiError>

deduplicate_candidates_json_cancellable(
  papers_json: String,
  config_json: Option<String>,
  token: Arc<FfiCancellationToken>
) -> Result<String, FfiError>
```

`papers_json` is a JSON array of `PaperRecord`. `config_json` accepts a
`DedupConfig` JSON object; `null`, an empty string, or an omitted value selects
`DedupConfig::default()`. Both candidate generation and pairwise review use the
same configuration parser, so a caller cannot accidentally review a different
candidate set through different config semantics.

The result is a new additive envelope containing only the candidate audit:

```json
{
  "audit": [
    {
      "record_a": "a",
      "record_b": "b",
      "similarity": 1.0,
      "strategy": "exact-doi",
      "matched_identifiers": ["doi:10.1000/shared"],
      "field_conflicts": [],
      "fusion_decisions": []
    }
  ]
}
```

There is no `papers`, `paper_count`, or `report` field in this new envelope.
Each array element retains the existing `DedupAuditEntry` schema. The array
order is the deterministic candidate order used by the review implementation;
its position can be supplied as `DedupPairDecision::audit_index` when repeated
stable IDs make an ID-only pair ambiguous.

The implementation reuses `BibSnaEngine::deduplicate_papers` and the existing
ingest deduplication operation. It serializes only the resulting audit at the
FFI boundary; it does not introduce a second matching algorithm or change the
legacy automatic-dedup operation. The caller's input records are not mutated.
The existing review API remains the authority for applying `merge`, `split`,
and `defer` decisions.

## Errors and cancellation

The cancellable variant checks the token before parsing, during CORE candidate
generation, and before returning the serialized result. Malformed papers or
config JSON, invalid dedup input, and resource-limit errors map to
`FfiError::InvalidInput`; cooperative cancellation maps to
`FfiError::Cancelled`. Serialization failures and unexpected internal errors
retain the existing FFI error mapping and panic guard. No partial candidate
result is returned as a successful response.

## Verification and ownership

The PR includes FFI tests for the audit-only envelope, exact-DOI candidate
metadata, passing the returned array directly into pairwise review, fuzzy
configuration, malformed input, and pre-cancellation. Verification is performed
through GitHub Actions on the actual PR head; no local Cargo result is claimed.

This increment does not edit `windows/`, `app-android/`, research files, or UI
documentation. Android consumption and desktop/device verification remain
UI-owned. Issues #83 and #69 remain open until those consumers and the required
device acceptance checks are complete.
