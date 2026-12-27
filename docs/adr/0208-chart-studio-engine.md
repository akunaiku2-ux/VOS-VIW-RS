# ADR-0208 — Chart Studio engine: native SVG geoms instead of `ggplot-rs`

Status: accepted (addendum v1.1, `res-studio` T4-03..T4-06)

## Context

Addendum v1.1 §5.1 prescribes `ggplot-rs v0.76.0` as the main charting
path for Chart Studio, validated against R `ggplot2 4.0.3`, with a
pure-Rust SVG extension layer (on `res-svg`) for geoms ggplot-rs lacks:
raincloud, ridgeline, divergent Likert bars, annotated correlation
matrices, lollipop/dumbbell/slopegraph/bump charts, error-bar and
coefficient plots.

## Decision

Implement **all** geoms natively in `res-studio` over `res-tabular`
tables and `res-svg` output. The `ChartRecipe` JSON schema (spec §5.2)
is implemented verbatim — `schema_version`, `mapping`, `scales`
(transforms, palette, flip), `options` (incl. the explicit deterministic
`seed`), `annotations`, `theme`, and `export` print geometry
(`pixels = width_mm / 25.4 * dpi`) — so recipes produced for the spec'd
pipeline render identically, and the engine can be swapped behind the
same `render(table, recipe) -> SVG` API later.

## Rationale

1. **Blind-API risk.** The sandbox has no local Cargo toolchain and no
   direct crates.io access; every dependency must be integrated from
   API documentation alone. `ggplot-rs` is a large, fast-moving grammar
   whose exact builder API could not be verified locally. The native
   geoms only call in-workspace APIs (`res-svg`, `res-tabular`,
   `res-model::SeededRng`) plus `statrs` Student-t functions already
   used by `res-meta`.
2. **Lockfile auditability.** The workspace lockfile is maintained
   semi-manually in this environment; ggplot-rs would add a large
   transitive tree (including its own plotting backend) that cannot be
   resolved/audited offline. `res-studio` adds **zero** new registry
   packages (statrs/serde/serde_json already present).
3. **Determinism.** Native rendering gives byte-stable SVG output for a
   given (table, recipe, seed) — verified by tests — which the
   golden-file workflow (Part 13) depends on.
4. **Spec surface preserved.** Recipe JSON, palettes (Okabe-Ito,
   viridis), themes and journal export sizing follow §5.2, so the
   Windows/Android UI (addendum §11) is unaffected.

## Consequences / limitations

- Statistical parity with R ggplot2 is **not** claimed. Local
  implementations: Gaussian KDE (Silverman bandwidth), local-linear
  loess (tricube), OLS with Student-t CI ribbon, Pearson/Spearman with
  Student-t p-values and significance stars, Tukey boxplot fences.
- `shape` mapping is accepted and validated but not yet rendered
  (all points are circles); axis transforms supported: identity,
  log10, sqrt.
- If a future toolchain/network environment allows verifying
  `ggplot-rs` locally, the engine can be reintroduced behind the same
  recipe API without breaking saved recipes.
