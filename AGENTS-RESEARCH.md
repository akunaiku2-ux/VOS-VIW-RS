# AGENTS-RESEARCH — AGENT-RESEARCH (Agent 3)

Dokumen ini adalah instruksi lengkap untuk **AGENT-RESEARCH**. Sumber mandat
penuh: [`docs/prompts/PROMPT-AGENT-RESEARCH.md`](docs/prompts/PROMPT-AGENT-RESEARCH.md)
(salinan verbatim, sha256 `ec9031aa…b1bb`, 3221 baris).

## Cakupan kepemilikan (ZERO OVERLAP)

| Path | Status |
| --- | --- |
| `research/**` (Cargo workspace, semua crate) | **OWNER — tulis eksklusif** |
| `docs/prompts/PROMPT-AGENT-RESEARCH.md` | **OWNER** |
| `AGENTS-RESEARCH.md`, `NOTICE-RESEARCH.md` | **OWNER** |
| `docs/contracts/research-*.md` | **OWNER** |
| `docs/research-audit.md`, `docs/research-algorithms.md` | **OWNER** |
| `docs/adr/0200-0299*.md` | **OWNER** |
| `.github/workflows/ci-research.yml`, `ci-research-ffi.yml` | **OWNER** |
| `rust/**`, `docs/contracts/core-*.md`, `docs/adr/0001-0099*`, `ci-rust.yml`, `ci-ffi-check.yml`, `AGENTS.md`, `AGENTS-CORE.md`, `.gitignore`, `README.md` | **DILARANG disentuh** (milik AGENT-CORE) |
| `windows/**`, `app-android/**`, `docs/ui-inventory.md`, `docs/design-system.md`, `docs/adr/0100-0199*`, `AGENTS-UI.md`, `ci-windows.yml`, `ci-android-arm64.yml`, `release.yml` | **DILARANG disentuh** (milik AGENT-UI) |

## Aturan kerja

1. Branch `research/<tugas>` *atau* branch sesi Arena yang sedang aktif
   (nama branch sesi Arena berubah antar sesi; sesi aktif saat dokumen ini
   diperbarui: `arena/e6dfb0f9-vos-viw-rs`). Commit prefix `[AGENT-RESEARCH]`.
   PR judul `[AGENT-RESEARCH] <judul>`, label `agent:research`.
2. **Tanpa** trailer `Co-Authored-By:` AI. Bot CI memakai identitas resmi
   `github-actions[bot]` <`41898282+github-actions[bot]@users.noreply.github.com`>.
3. **Nol kompilasi lokal.** Seluruh `cargo fmt/clippy/test/audit/deny/ndk/bindgen`
   berjalan di GitHub Actions (RES-HC-01).
4. Tidak ada `workspace = true` di `research/crates/*` (RES-HC-03).
5. Tidak ada Reference Manager, plugin pengolah kata, formatter sitasi, atau PDF
   reader/annotator (RES-HC-04).
6. Lisensi hanya permisif (RES-HC-06); AGPL/GPL ditolak oleh `research/deny.toml`.
7. Tidak ada `unwrap()`/`expect()` pada input runtime (RES-HC-12, pengecualian hanya test).
8. Berhenti tepat sebelum merge PR branch sesi aktif; pengguna menekan `Continue`.

## Koordinasi

- Status Board: Issue #2 `[COORDINATION] Status Board` (label `status:coordination`).
- Issue handoff: `handoff:research-to-core` / `handoff:core-to-research` (ke AGENT-CORE),
  `handoff:research-to-ui` / `handoff:ui-to-research` (ke AGENT-UI).
- Perubahan breaking pasca `research-contract-v0.1.0`: label `contract-change` + kenaikan SemVer.

## Tag

- `research-contract-v0.1.0` — akhir M0 (kontrak + scaffold kompilabel).
- `research-ready-v1.0.0` — akhir M6 (semua 36 modul, nol stub).
- `research-contract-v1.1.0` — pembekuan kontrak addendum v1.1 (Bagian 22).
- `research-ready-v1.1.0` — evaluasi penutup addendum v1.1 (Bagian 22); Bagian 23–26
  adalah penguatan pasca-tag di branch PR yang sama dan tidak menggerakkan tag ini.
