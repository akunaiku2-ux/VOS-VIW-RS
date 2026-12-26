# ADR-0026 — Bipartite projection facade and FFI

- Status: Accepted
- Date: 2026-12-24
- Related: handoff issue #30; master §12.6; UI PR #35 (read-only evidence)

## Context

`bibsna-netgen` already implements weighted bipartite projection with
`ProjectionMode::{Raw, Jaccard, Cosine}`, but `BibSnaEngine` and `bibsna-ffi`
did not expose it. UI Map Builder therefore could not request the operation
through the approved facade boundary. The primitive also had no cancellation
checkpoint during its aggregation and pairwise loops.

## Decision

Add additive contract **1.8.0**. Do not change existing netgen signatures,
legacy Graph/BuiltNetwork envelopes, UI code, or research code.

### Core facade

`BibSnaEngine::bipartite_projection(edges, mode, token)` returns an undirected
`Graph` containing only left-mode nodes. `bipartite_projection_with_progress`
adds the standard optional `ProgressCallback` and emits boundary events `0.0`
and `1.0` for job `network`, stage `bipartite-projection`; it does not claim
per-pair UI progress events.

The engine validates `max_records` (input edge count), `max_nodes` (unique left
entities), and `max_field_chars` (left/right IDs) before projection, then checks
`max_edges` against the output graph. Limits produce structured errors; input
is never silently truncated or trimmed, and duplicate input edges may produce
a smaller output graph.

### Netgen compatibility and cancellation

The existing `bipartite_projection(edges, mode)` remains a fresh-token wrapper
around the new `bipartite_projection_cancellable(edges, mode, token)`. The
cancellable implementation checks the token during edge aggregation, left-node
creation, and pairwise similarity work (strides 1,024 and 256 respectively), as
well as before and after the operation. A pre-cancelled token returns
`Cancelled` even for an empty input.

Duplicate `(left,right)` pairs are summed. For each left entity `a`, let `M_a`
be its map from right entity to summed weight `w_a(r)`. For a pair `a,b`:

- Raw: `sum(w_a(r) * w_b(r))` over the intersection of right keys.
- Jaccard: `abs(intersection) / abs(union)` of right-key sets; weights do not
  determine similarity, and an empty union yields zero.
- Cosine: `sum(w_a(r) * w_b(r)) / (norm(w_a) * norm(w_b))`; a zero norm yields
  zero.

Only a positive final weight creates an output edge. Non-finite input weights
are rejected. The output graph has `bipartite_degree` as the number of distinct
right keys for each left node.

### FFI surface

`FfiEngine::bipartite_projection_json(edges_json, mode)` accepts a JSON array of
`{"left": string, "right": string, "weight": number}` and a case-insensitive
mode `raw`, `jaccard`, or `cosine` (thus also accepting `Raw`, `Jaccard`, and
`Cosine`). `bipartite_projection_json_cancellable(..., token)` accepts the same
arguments plus `Arc<FfiCancellationToken>` and returns the identical JSON
`Graph` envelope. The result is a Graph serialization directly, **not** a
`BuiltNetwork` object with `parameters` and `diagnostics`.

Malformed JSON, an unknown mode, invalid/non-finite weights, and resource-limit
failures map to `FfiError::InvalidInput`; cooperative cancellation maps to
`FfiError::Cancelled`. Panic containment remains the common `guard` boundary.
The synchronous FFI boundary does not retain a UI progress listener; Rust
callers use `bipartite_projection_with_progress`.

## Verification and handoff

Unit/integration tests cover all three formulas, JSON Graph round trips,
cancellable/non-cancellable envelope equality, malformed input, unknown modes,
resource limits, empty input, non-finite weights, boundary progress, and
pre-cancellation. Validation is through GitHub Actions (`ci-rust`, `ci-ffi-check`,
`ci-android-arm64`, and `ci-windows`) on the actual head; no local Cargo result
is claimed.

UI consumption, Android/Windows integration, device/emulator verification, and
any Map Builder control remain UI-owned. This ADR does not modify or merge UI
PR #35 and does not claim a completed UI handoff.
