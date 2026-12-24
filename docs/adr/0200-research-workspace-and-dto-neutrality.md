# ADR-0200 — Workspace `research/` mandiri & DTO netral

**Status:** Accepted (M0) · **Owner:** AGENT-RESEARCH

## Konteks
AGENT-RESEARCH mengerjakan 36 modul analitik akademik. Bergantung pada internal
`rust/**` (AGENT-CORE) akan menciptakan konflik lock dan perubahan perilaku yang tidak
terkendali.

## Keputusan
1. `research/` adalah **virtual workspace** Cargo dengan `Cargo.lock` sendiri.
2. Tidak ada `[workspace.package]` / `[workspace.dependencies]`. Setiap crate menyatakan
   versi secara eksplisit (RES-HC-03), sehingga `windows/` dapat memakai
   `res-core = { path = "../research/crates/res-core" }` tanpa pewarisan.
3. Seluruh data masuk/keluar memakai DTO netral di `res-model` (`ResearchPaper`, dll.).
   Tidak ada dependensi ke crate core. Format pertukaran: JSON, VOSviewer JSON, paper-list JSON.
4. `rust-toolchain.toml` disalin persis dari `rust/rust-toolchain.toml`.

## Konsekuensi
- Build dan test `research/` berdiri sendiri; CI-nya terpisah (`ci-research*.yml`).
- Duplikasi kecil versi dependensi harus dijaga manual; setiap kenaikan versi wajib
  diperbarui di kedua workspace dan dicatat di ADR baru.
