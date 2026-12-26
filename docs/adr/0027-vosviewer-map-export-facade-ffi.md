# ADR-0027 — VOSviewer `.map` export through facade and FFI

- Status: Accepted
- Date: 2026-12-24
- Related: handoff issue #30; master §10.7, §17.8, and §22.10

## Context

`bibsna-ingest` can read VOSviewer `.map` files, but `bibsna-render` had no
writer for the format. Windows W-09 therefore could not offer a core-backed
`.map` export even though VOSviewer JSON and Pajek `.net` exports existed.
The missing writer must not change the existing `GraphExportFormat` enum:
downstream UI code matches that enum exhaustively.

## Decision

Add additive contract **1.9.0** with dedicated, additive entry points rather
than a new `GraphExportFormat` variant.

### Render and facade APIs

`bibsna-render` exposes:

- `export_vosviewer_map(graph)` for attribute-based item export;
- `export_vosviewer_map_with_layout(graph, positions, clusters)` for optional
  analysis layout and cluster assignments; and
- `export_vosviewer_map_cancellable(graph, positions, clusters, token)` for
  cooperative cancellation.

`BibSnaEngine::export_vosviewer_map(graph)` is the convenience facade method.
`BibSnaEngine::export_vosviewer_map_with_layout(graph, positions, clusters,
token, progress)` additionally enforces the engine's graph/field resource
limits and emits `export`/`vos-map` boundary progress at `0.0` and `1.0`.
Positions and clusters, when supplied, must have exactly `graph.nodes.len()`
entries and override the corresponding node attributes. Cancellation is
checked before validation, during bounded node and edge strides, after the
final facade progress callback, and before returning the completed document.

### `.map` schema and lossiness

The output is deterministic UTF-8 tab-separated text in graph order. Its
standard header is:

```text
id	label	x	y	cluster	weight
```

Custom attribute names are appended in sorted order, unioned across all nodes;
missing cells are empty. Numeric `x`, `y`, `cluster`, and `weight` attributes
are used when no explicit layout/cluster is supplied. If `weight` is absent,
it is the node's incident edge strength. An empty label is written as the node
ID, matching the existing importer's default. Explicit layout values replace
only the corresponding attributes.

A `.map` file contains **items, not links**. Edges are not silently represented
as if they were present; callers needing relationships must also export VOSviewer
JSON or Pajek `.net`. Numeric values use the exporter's deterministic numeric
formatting. Non-finite numbers, misaligned layout arrays, empty IDs, reserved or
ambiguous custom headers, and text containing tab/newline characters are rejected
with structured errors instead of being corrupted. Custom boolean attributes are
written as `true`/`false`; the existing `.map` reader treats them as text on
re-import. These limitations are part of the format contract, not a claim of
lossless graph round-trip.

### FFI APIs

- `export_vosviewer_map_json(graph_json, positions_json?, clusters_json?)`
  returns the raw `.map` text. `positions_json` and `clusters_json` are optional
  JSON arrays aligned with `graph.nodes`.
- `export_vosviewer_map_json_cancellable(..., token)` has the same inputs and
  output and accepts `Arc<FfiCancellationToken>`.
- Legacy `export_graph_text(graph_json, "vos_map")` is also accepted and performs
  attribute-based item export without changing its signature or other formats.

The `_json` suffix describes the graph/input boundary, not a JSON output
envelope. Malformed graph/layout JSON, invalid values, and resource-limit
failures map to `FfiError::InvalidInput`; cooperative cancellation maps to
`FfiError::Cancelled`. The common panic guard remains in force.

## Verification and handoff

Tests cover standard/custom columns, repeated custom attributes across nodes,
explicit layout and clusters, incident weights, import round-trip of supported
fields, node-only edge semantics, invalid layout, limits, pre-cancellation,
final-progress cancellation, and self-loop incident weights. Validation is
through GitHub Actions on the actual PR head; no local Cargo result is claimed.

Actual Windows/Android controls, file naming, and device/emulator verification
remain UI-owned. This ADR does not modify UI or research trees and does not
claim that UI consumption is complete.
