# AGENTS.md — Indeks Agen

Dokumen ini hanya indeks pendek. Instruksi lengkap berada di dokumen pemiliknya:

- **AGENT-CORE**: [`AGENTS-CORE.md`](AGENTS-CORE.md) — seluruh engine Rust (`rust/**`),
  kontrak (`docs/contracts/**`), ADR core `docs/adr/0001-0099*.md`, workflow
  `.github/workflows/ci-rust.yml` dan `.github/workflows/ci-ffi-check.yml`.
- **AGENT-UI**: `AGENTS-UI.md` (milik AGENT-UI) — `windows/**`, `app-android/**`,
  `docs/ui-inventory.md`, `docs/design-system.md`, ADR UI `docs/adr/0100-0199*.md`.

Aturan utama lintas agen:

1. Zero overlap file. Jangan mengubah file milik agen lain; buat issue
   `handoff:core-to-ui` / `handoff:ui-to-core`.
2. Seluruh build/test Rust hanya di GitHub Actions (nol kompilasi lokal).
3. Jangan merge PR dari branch sesi aktif Arena; berhenti tepat sebelum merge
   dan minta pengguna menekan Continue.
4. Prompt ulung AGENT-CORE tersimpan verbatim di
   [`docs/prompts/PROMPT-AGENT-CORE.md`](docs/prompts/PROMPT-AGENT-CORE.md)
   (salinan identik di `PROMPT-AGENT-CORE.md`).

## README & aset visual

README utama dan SVG animasi di `.github/assets/` dirawat oleh skill
[`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md).
Muat dan nilai skill tersebut setiap kali membaca atau mengedit repo ini
atau menyelesaikan PR: commit pembaruan README/SVG pada PR yang sama bila
terpicu (atau catat `README: N/A (<alasan>)` di ringkasan PR), dan jaga
fingerprint suara epistolary-aku/kamu + motif folio di skill itu. Workflow
`.github/workflows/readme-guard.yml` memvalidasi hasilnya di CI.
