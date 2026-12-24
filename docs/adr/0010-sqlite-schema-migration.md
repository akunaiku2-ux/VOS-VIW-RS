# ADR-0010 — SQLite schema and migration strategy

- Status: Accepted
- Date: 2026-12-24

## Context
Persistensi lokal embedded, FTS5, migrasi terkontrol, dan perbaikan advisory RUSTSEC-2026-0459 (bundled SQLite ≥ 3.54.1 via rusqlite 0.43.0) (CORE-HC-05).

## Decision
- rusqlite feature `bundled` (libsqlite3-sys 0.40.x); tanpa openssl-sys.
- Skema awal v1 sesuai master §18.2 (projects, sources_imported, papers + papers_fts dengan trigger, dedup_audit_log, thesaurus_entries, stopwords_custom, networks, openalex_query_cache, anonymize_map, app_settings).
- Versi skema pada `PRAGMA user_version`; migrasi sekuensial idempoten; penolakan bila versi ditemukan > yang didukung (tidak downgrade diam-diam).
- Setiap koneksi menerapkan journal_mode=WAL, foreign_keys=ON, busy_timeout=5000, synchronous=NORMAL.
- integrity_check melaporkan: quick_check, foreign_key_check, keselarasan FTS (count), versi skema — tanpa memperbaiki diam-diam.

## Alternatives considered
- Migration framework eksternal (ditolak v1: cukup user_version + SQL idempoten untuk skema awal).
- System SQLite (ditolak: versi bervariasi per OS, advisory tidak terkendali).

## Consequences
Build C SQLite di semua target (termasuk Android via cargo-ndk & Windows check). Test menegaskan versi runtime ≥3.54.1.

## Risks / Validation
Validasi CI: db tests (CRUD FTS, migrasi idempoten, integrity) + cargo audit mendeteksi regresi advisory.
