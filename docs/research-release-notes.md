# AGENT-RESEARCH — Catatan rilis (kandidat, branch `arena/7f33a1df-vos-viw-rs`)

## Cakupan
- **Tier 1 (`res-discovery`, `res-db::watch`):** T1-01..T1-08 terimplementasi sebagai fungsi murni dan persistensi watch. Pengambilan data OpenAlex dilakukan caller.
- **Tier 2 (`res-slr`):** T2-01..T2-10 terimplementasi (lihat `docs/research-audit.md` §5).
- **Tier 3 (`res-corpus`, `res-meta`, `res-viz-adv`):** sebagian; status per modul di `docs/research-audit.md` §4.
- **Facade dan FFI (`res-core`, `res-ffi`):** facade, job registry, self-check (8 item), dan ekspor UniFFI dasar.

## Verifikasi
- CI hijau pada head kandidat: `ci-rust`, `ci-ffi-check`, `CI — Research Extensions Workspace` (tes unit, clippy `-D warnings`, rustfmt, tes integrasi `res-core/tests/e2e_pipeline.rs`), `CI — Research FFI Check` (Android arm64 16 KB, binding Kotlin, Windows x64).

## Batas yang diketahui (tidak diklaim sebagai selesai)
1. **Pengambilan OpenAlex (T3-14, bagian T1):** `api.openalex.org` tidak ada di allowlist sandbox pengembangan. Parsing, perencanaan batch, dan logika retraksi sudah ada dan diuji; panggilan HTTP belum.
2. **Performa:** tidak ada benchmark terukur.
3. **Keamanan:** `cargo deny` belum dijalankan di lingkungan ini.
4. **Kontrak UI (Issue #7)** dan **konsumsi core atas `papers.json` (Issue #9)** menunggu konfirmasi pihak lain.
5. **Tag `research-ready-v1.0.0`** belum dibuat, karena butir 1–3 belum terverifikasi.

## Tag
- `research-contract-v0.1.0`: dibuat pada commit merge PR ini (kontrak `docs/contracts/research-*.md`, `CONTRACT_VERSION = 0.1.0`).
