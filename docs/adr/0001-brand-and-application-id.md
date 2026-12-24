# ADR-0001 — Brand dan Application ID

- Status: Accepted
- Date: 2026-12-24

## Context
Nama produk harus orisinal, tidak menyiratkan afiliasi VOSviewer/Gephi/CiteSpace/Bibliometrix, dan diputuskan sebelum kontrak dibekukan (master §1.2). Repo bernama VOS-VIW-RS (nama repo, bukan brand produk).

## Decision
- Brand produk: **Biblionexa**.
- Desktop application ID: `io.biblionexa.desktop`.
- Android applicationId: `io.biblionexa.android`.
- Nama crate internal tetap `bibsna-*` (codename Bibliometrics & SNA) karena kontrak teknis memakai prefix tersebut; brand tampilan pengguna adalah Biblionexa.
- Nama pihak ketiga hanya dipakai deskriptif untuk kompatibilitas format.

## Alternatives considered
- Nama memakai "VOS" (ditolak: kesan afiliasi & risiko merek).
- Mengganti prefix crate (ditolak: churn kontrak tanpa manfaat).

## Consequences
AGENT-UI memakai brand & applicationId ini; perubahan nama setelah ini memerlukan ADR superseding + koordinasi.

## Risks / Validation
Risiko konflik merek dagang tidak dapat dihilangkan sepenuhnya oleh tim kecil; validasi: pencarian nama dasar sebelum rilis publik oleh pemilik produk.
