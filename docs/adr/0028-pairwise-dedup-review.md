# ADR-0028 — Per-pair deduplication review through facade and FFI

- Status: Accepted
- Date: 2026-12-24
- Related: handoff issue #69; W-02 Import & Dedup Wizard; master §8.7–8.10

## Context

`bibsna-ingest::deduplicate` automatically merges every candidate returned by
its layered matching stages. The W-02 UI needs to show the candidate pairs and
let the user approve `merge`, reject with `split`, or postpone with `defer`
before producing the final records. Changing the existing function or adding a
field to `DedupAuditEntry` would break existing Rust struct literals and JSON
consumers.

## Decision

Add additive contract **1.10.0** with dedicated review types and entry points.
The legacy `deduplicate` function, `DedupAuditEntry`,
`BibSnaEngine::deduplicate_papers`, and their envelopes remain unchanged.

### Review types and facade API

`bibsna-ingest` exposes:

- `DedupDecision::{Merge, Split, Defer}`, serialized as `merge`, `split`, and
  `defer`;
- `DedupPairDecision { record_a, record_b, decision, audit_index? }`;
- `DedupReviewedAuditEntry`, containing the original candidate fields plus
  `decision`, `audit_index`, `record_a_index`, and `record_b_index`;
- `DedupReviewOutcome { papers, audit }`;
- `deduplicate_with_decisions(records, audit, decisions, config, limits, token,
  progress)`.

`BibSnaEngine::deduplicate_papers_with_decisions` provides the same operation
with the engine's `ResourceLimits`. The input `records` are the original
pre-deduplication records; `audit` is the candidate list previously returned by
`deduplicate` with the same `config`, or an equivalent candidate list supplied
by the caller. Candidate matching is repeated internally so original record
indices remain available even when duplicate records have the same stable ID.
`DedupPairDecision::audit_index` is optional for unique-ID pairs and is required
to disambiguate repeated ID pairs. Reviewed audit entries also expose
`audit_index`, `record_a_index`, and `record_b_index`.

### Review semantics

- Pair IDs are stable paper IDs and pair orientation is insignificant. When
  repeated IDs make a pair ambiguous, `audit_index` selects the exact candidate;
  otherwise an ambiguous decision is rejected rather than guessing.
- Only `merge` edges participate in union-find. `split` and `defer` never fuse
  their pair. An omitted decision is conservatively converted to `defer`.
- Merge components use the existing fusion policy: most complete base record,
  earliest original record on ties, deterministic original-order fusion, and
  conflict/decision logging. Output groups retain deterministic original-order
  ordering.
- A `split` or `defer` pair that would become connected through other approved
  merge edges is contradictory and returns `IngestError::InvalidInput`; the
  engine does not silently override the user's choice.
- Empty IDs, unknown candidate pairs, duplicate candidates or decisions,
  out-of-range audit indices, and decisions for pairs absent from the candidate
  audit are rejected with structured errors. Duplicate stable IDs are supported
  through indexed candidates rather than rejected; a self-pair is invalid only
  when it resolves to the same original record index. Resource limits and
  cooperative cancellation retain their existing error mapping.
- Reviewed audit entries preserve candidate metadata. Fusion notes describe the
  final reviewed operation for merge entries and are empty for split/deferred
  entries, so an old automatic-fusion note is not misrepresented as a new
  approved fusion.

### JSON/FFI API

`FfiEngine` adds `deduplicate_with_decisions_json` and
`deduplicate_with_decisions_json_cancellable`. The first three input arguments
are JSON arrays and `config_json` is an optional `DedupConfig` JSON value:

```text
papers_json: PaperRecord[]
audit_json: DedupAuditEntry[]
decisions_json: [
  {"record_a":"a","record_b":"b","decision":"merge"},
  {"record_a":"c","record_b":"d","decision":"defer","audit_index":1}
]
config_json: {"fuzzy_threshold":0.92,"year_tolerance":1,"use_fuzzy":true}
```

`config_json` may be `null`/omitted for defaults. `audit_index` is omitted when
IDs uniquely identify a candidate and included when repeated IDs require it.

The result is a new additive envelope:

```json
{
  "papers": ["PaperRecord..."],
  "audit": [
    {
      "record_a": "a",
      "record_b": "b",
      "similarity": 1.0,
      "strategy": "exact-doi",
      "matched_identifiers": [],
      "field_conflicts": [],
      "fusion_decisions": [],
      "decision": "merge",
      "audit_index": 0,
      "record_a_index": 0,
      "record_b_index": 1
    }
  ]
}
```

The cancellable variant accepts `Arc<FfiCancellationToken>` and checks the
token before parsing, during core processing, and after completion. Malformed
JSON and review validation failures map to `FfiError::InvalidInput`; cooperative
cancellation maps to `FfiError::Cancelled`. The common UniFFI panic guard is
unchanged.

## Verification and handoff

Tests cover merge/split/defer output, reversed pair orientation, omitted
decisions, deterministic fusion notes, duplicate/unknown/contradictory input,
duplicate decisions, out-of-bounds/mismatched audit indices, record limits,
transitive groups, 200 independent pairs, pre-cancellation, JSON schema
decisions, and FFI cancellation. Verification is performed through GitHub
Actions on the actual PR head; no local Cargo result is claimed. Actual
Windows/Android consumption and device verification remain UI-owned. This ADR
does not modify UI or research trees and does not claim that UI consumption is
complete.
