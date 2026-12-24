# ADR-0009 — Job cancellation and progress model

- Status: Accepted
- Date: 2026-12-24

## Context
CORE-HC-07: semua pekerjaan berat dapat dibatalkan dan melaporkan progres, tanpa transaksi setengah jadi.

## Decision
- `CancellationToken` = `Arc<AtomicBool>` di bibsna-model; `cancel()` idempoten; `check()` mengembalikan error khusus Cancelled yang dapat dibedakan.
- Progress melalui callback `Arc<dyn Fn(ProgressEvent)>`; event memuat job_id, stage, fraction 0..=1, processed/total opsional, sequence monoton.
- Pemeriksaan token pada batas kerja wajar yang dinyatakan per algoritma/fungsi (per record, per iterasi, per halaman, per sumber BFS, per baris KDE).
- DB menulis dalam transaksi; job yang dibatalkan tidak me-commit parsial (khusus jalur agregasi) — hasil parsial hanya OpenAlex server yang ditandai `partial=true` secara eksplisit.

## Alternatives considered
- Channel/event loop per job (ditolak v1: overhead & kompleksitas threading; callback sinkron cukup untuk kontrak).
- Semaphore timeout (ditolak: bukan cancellation kooperatif).

## Risks / Validation
Callback yang lambat dapat memperlambat job — kontrak melarang callback berat. Test cancellation menggunakan token ter-cancel di awal/mid-loop.
