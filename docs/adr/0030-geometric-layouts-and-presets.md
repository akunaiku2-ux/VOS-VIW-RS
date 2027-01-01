# ADR-0030: Deterministic geometric layouts and explainable presets

Status: **Proposed for contract 1.12.0**; implementation and CI evidence are
tracked on the CORE branch. This ADR does not assert Android/UI/device
acceptance.

## Context

Master §§13.5–13.8 require circular/radial layouts, stable ordering,
cluster-aware and collision-aware behavior, transforms, and an explainable
preset selector. The previous CORE API exposed only VOS, ForceAtlas2, and
Fruchterman–Reingold through `AnalyzeOptions`/`LayoutKind`.

## Decision

Add an additive `LayoutRequest`/`LayoutOutcome` API rather than changing the
legacy analysis signature. The request supports explicit VOS, ForceAtlas2,
Fruchterman–Reingold, circular, radial, and auto variants. JSON uses adjacent
tags (`layout` and `parameters`). Missing parameter fields use documented
defaults; supplied values are validated. A wholly empty `{}` request is invalid
because `layout` is required; use `{"layout":"auto","parameters":{}}` when all
defaults are desired.

Circular layout provides index, descending-degree, label, and custom-attribute
ordering, optional cluster grouping, deterministic ID/index tie-breaks, start
angle, and direction. Radial layout uses weak BFS hop rings, retains disconnected
and max-hop-truncated nodes on an overflow ring. Ring 1 uses `inner_radius`;
later rings add `ring_spacing`. The layout supports cluster ordering and
collision-aware radius adjustment, and returns optional alter–alter edges as
display metadata only. The source `Graph` and its topology are never mutated.

Provide rotate, flip-x, flip-y, and normalize-bounds position transforms with
cancellable variants. Auto-select uses explicit intent before graph size, returns
a reason, and permits user override. The default small-graph threshold is 2000
nodes (`< 2000`), not a hard algorithm limit.

Expose `layout_graph_json` and `layout_graph_json_cancellable` through FFI using
JSON strings. Invalid input and resource-limit errors map to `InvalidInput`;
cancellation maps to `Cancelled`. Legacy analysis envelopes and signatures are
unchanged.

## Consequences

- New API is additive; contract version becomes `1.12.0`.
- Existing snapshot/analyze consumers do not need migration for this increment.
- Radial display edges must not be serialized back into graph topology.
- Scale benchmarks and continuous fuzzing remain separate master §26 work;
  unit-test success is not performance evidence.
- UI consumers must verify the new JSON methods on their own devices.

## Verification

Analytic unit tests cover circular geometry, radial rings/overflow/collision,
determinism, transforms, presets, empty/single graphs, invalid input, and
cancellation. CORE facade tests cover JSON requests and explicit override.
GitHub Actions is the only build/test authority under CORE-HC-01.
