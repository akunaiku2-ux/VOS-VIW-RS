# ADR-0011 — OpenAlex API client dan caching

- Status: Accepted
- Date: 2026-12-24

## Context
Master §9 + verifikasi docs resmi Des 2026: cursor paging (halaman pertama tanpa key; cursor berikutnya wajib key), per_page maksimum 100, OQL via POST / dan validasi GET /query/oql/, batas waktu server ±5 detik dengan jawaban parsial, key melalui query `api_key` atau header Authorization Bearer.

## Decision
- Klien di bibsna-ingest atas ureq 3.5 (rustls). Base URL tetap allowlist `https://api.openalex.org`; validasi HTTPS/host sebelum request; redirect antar-host ditolak di wrapper; timeout eksplisit; batas ukuran respons.
- API key opsional hanya via header `Authorization: Bearer <key>`; tidak pernah di URL/log/cache/export. Tanpa key: halaman pertama bekerja, paging cursor berhenti dengan error jelas saat server menolak (401) — bukan loop tak berujung.
- Pada kontrak `1.4.0`, facade/FFI menerima key eksplisit per panggilan dari UI. Client bersifat short-lived sehingga engine tidak menyimpan key; `Debug` konfigurasi menampilkan `[redacted]`. UI tetap bertanggung jawab atas penyimpanan dan penghapusan key di lapisannya.
- Pagination cursor dengan batas record & halaman konfigurabel, cancellation antarhalaman, progress per halaman, retry/backoff terbatas untuk 429/5xx transien (maks percobaan pada config), dedup antarhalaman berdasarkan OpenAlex ID.
- Cache query adalah record data (query canonical, waktu, jumlah) di tabel `openalex_query_cache`; implementasi cache file/respons penuh adalah lapisan di atasnya dan tidak menyimpan key. Respons parsial (`meta.timed_out`) ditandai partial.

## Alternatives considered
- Mengirim key sebagai query param (ditolak: risiko lolos ke log/proxy secara tidak perlu; header sama-sama didukung resmi).
- Fetch tanpa batas (ditolak oleh CORE-HC-07/§9.3).

## Consequences
Klien mematuhi perilaku server aktual terverifikasi; angka kuota/harga tidak diklaim di UI/dokumen.

## Risks / Validation
Validasi offline: parser & rekonstruksi abstract diuji fixture; URL builder & SSRF guard diuji unit; panggilan jaringan nyata tidak diuji di CI (klien JSON fixture + builder test).
