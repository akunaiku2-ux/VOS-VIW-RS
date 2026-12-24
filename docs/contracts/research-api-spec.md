# AGENT-RESEARCH — Spesifikasi API `res-core` (kontrak v0.1.0)

**Status:** Draft kontrak, versi `0.1.0` (`research-contract-v0.1.0`).
**Owner:** AGENT-RESEARCH. Dibaca oleh AGENT-UI; perubahan breaking memerlukan
`contract-change` + kenaikan SemVer + issue `handoff:research-to-ui`.

## 1. Facade `ResearchEngine`

| Metode | Tanda tangan (Rust) | Kontrak |
| --- | --- | --- |
| `new` | `fn new() -> Result<ResearchEngine, CoreError>` | Membuka SQLite in-memory dengan `foreign_keys = ON`. |
| `version` | `fn version(&self) -> &'static str` | Versi crate. |
| `contract_version` | `fn contract_version(&self) -> &'static str` | `"0.1.0"`. |
| `sqlite_version` | `fn sqlite_version(&self) -> Result<String, CoreError>` | Versi runtime SQLite. |
| `cancellation_token` | `fn cancellation_token(&self) -> CancellationToken` | Token akar; klon berbagi bendera. |
| `self_check` | `fn self_check(&self) -> SelfCheckReport` | Lima cek tetap (lihat §3). |

Fungsi bebas: `res_core::version()`, `res_core::contract_version()`.

## 2. DTO netral (`res-model`)

`ResearchPaper { id, title, year?, doi?, authors[], source?, abstract?, references[] }`.
- `id` tidak boleh kosong (setelah trim).
- `year`, bila ada, harus dalam `1000..=3000`.
- Serialisasi JSON memakai kunci `abstract` untuk `abstract_text`.

## 3. `SelfCheckReport`

Urutan item tetap: `sqlite_version_gate`, `seeded_rng_reproducible`, `svg_smoke_render`,
`contract_version`, `cancellation_checkpoint`. `all_ok()` hanya `true` bila seluruhnya lolos.

## 4. Galat

`CoreError = Db | Model | Svg` (lihat `docs/contracts/research-events-and-errors.md`).

## 5. Ruang lingkup M0

Metode di atas adalah **seluruh permukaan publik v0.1.0**. Impor data, analisis,
dan rendering modul T1–T3 ditambahkan pada M1–M4 sebagai penambahan kompatibel
(SemVer minor), kecuali dinyatakan lain.
