# ADR-0014 — Resource limits dan security model

- Status: Accepted
- Date: 2026-12-24

## Context
Semua input file tidak tepercaya (master §23). Batas harus eksplisit, dapat dijelaskan, dan ditegakkan sebelum alokasi besar.

## Decision
- `ResourceLimits` terpusat di bibsna-model (ukuran file, jumlah record, panjang field, node/edge, kedalaman & elemen XML, ukuran respons HTTP, jumlah halaman, dimensi export) dengan default konservatif yang terdokumentasi.
- Parser XML sendiri: tanpa DOCTYPE/entitas eksternal; hanya entitas bawaan & numerik; batas kedalaman/elemen.
- Estimasi memori facade memakai checked arithmetic dan menolak pekerjaan yang melampaui batas yang dikonfigurasi.
- SSRF: allowlist host OpenAlex saja; tanpa fetch dari metadata impor.
- Tidak ada telemetry/remote logging; secret tidak masuk log/cache/export.

## Alternatives considered
- Batas ad-hoc per parser (ditolak: tidak konsisten).
- Percaya ekstensi file (ditolak: ekstensi bukan bukti isi).

## Risks / Validation
Validasi security tests (XXE bomb fixture ditolak, limits, formula injection, anonymization scan) + secret scan CI.
