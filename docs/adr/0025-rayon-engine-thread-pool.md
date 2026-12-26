# ADR-0025 — Instance-local Rayon engine thread pool

- Status: Accepted
- Date: 2026-12-24
- Related: handoff issue #30; master §6.12 and §19.5

## Context

`FfiEngine::new(rayon_threads)` previously stored its argument and returned it
from `rayon_threads()`, but no engine owned a Rayon pool. The value therefore
did not control any parallel work. The core contract also described an
`EngineConfig`/`job_pool_size` facade that had not been implemented. Calling
`ThreadPoolBuilder::build_global()` would be a poor fix: the first engine would
win process-wide, later engines could silently receive a different size, and a
pool-build failure could not be associated with the requesting engine.

## Decision

Add additive contract `1.7.0` with an instance-local pool in `bibsna-core`:

- `EngineConfig { rayon_threads: Option<usize>, limits: ResourceLimits,
  android_mode: bool }` is the explicit configuration type.
- `BibSnaEngine::new()` and `with_limits()` retain legacy global-Rayon behavior.
- `BibSnaEngine::with_config()` validates configuration and builds a dedicated
  `ThreadPool` when `rayon_threads` is explicit or Android mode is enabled. It
  never calls `build_global()` and never silently falls back after a build
  failure.
- `job_pool_size()` reports the actual dedicated-pool size, or the current
  global-pool size for legacy engines. `run_in_pool()` installs a closure in
  the dedicated pool so nested Rayon operations use that pool. The existing
  betweenness `par_iter` path is wrapped with this mechanism.
- Explicit desktop counts are 1–64. Zero returns
  `EngineConfigError::InvalidThreadCount`; values above 64 return
  `ThreadCountExceeded`. Android mode caps the pool at four workers; zero is
  still invalid. With Android mode and no explicit count, the available
  parallelism is capped at four. These are resource bounds, not a performance
  or battery benchmark claim.

At the FFI boundary, the foreign primary constructor remains
`FfiEngine(rayon_threads: u32)` and now returns a structured `FfiError` for an
invalid count or pool-build failure. Its Rust implementation is named `create`
and renamed to `new` for UniFFI. The legacy Rust method
`FfiEngine::new(u32) -> Self` remains source-compatible; it retains an
initialization error without panicking and returns that error from subsequent
operations. `new_with_mode(rayon_threads, android_mode)` is an additive foreign
constructor for explicit Android/desktop policy. `rayon_threads()` reports the
actual worker count for a valid engine.

All FFI engine operations run their existing panic boundary through the
engine's pool wrapper. JSON inputs, outputs, envelopes, cancellation tokens,
and legacy method signatures are unchanged. Serial work is not claimed to
become parallel; the configured pool governs Rayon work executed in its scope.

## Consequences

Android and Windows callers can choose a real worker count without mutating a
process-global pool. Multiple engines can coexist with different limits, and
configuration failures are visible instead of being hidden by a fallback.
The bounds are conservative resource limits; adaptive Android tuning and
cross-runner performance verification remain separate work. UI consumption and
device/emulator verification remain UI-owned; this increment changes no UI or
research-owned files.

## Verification

`rust/crates/bibsna-core/tests/engine_config.rs` checks actual
`rayon::current_num_threads()` inside explicit and Android-capped pools,
invalid/excessive counts, and legacy behavior. FFI tests cover non-panicking
legacy initialization errors, fallible constructor errors, and Android versus
desktop effective counts. `ci-rust` and `ci-ffi-check` are required for the
final implementation; results are recorded on PR #36 rather than assumed here.
