# ADR-0017 — Parser fuzzing workspace dan CI opt-in

- Status: Accepted
- Date: 2026-12-24

## Context

M5 memerlukan malformed-input fuzzing, tetapi stable toolchain produksi tidak
boleh terganggu oleh dependensi libFuzzer yang memerlukan nightly. Parser
biblio, XML, dan SNA menerima input tidak tepercaya dan sudah memiliki
`ResourceLimits` serta smoke test deterministik.

## Decision

- Tambahkan workspace independen `rust/fuzz` dengan `libfuzzer-sys =0.4.13`;
  jangan menambahkannya sebagai member workspace produksi `rust/Cargo.toml`.
- Daftarkan target `fuzz_biblio`, `fuzz_xml`, dan `fuzz_sna` sebagai `[[bin]]`
  dan sertakan seed corpus yang ditinjau. Jalankan dari root checkout dengan
  `--fuzz-dir rust/fuzz`.
- Job fuzz hanya aktif pada `workflow_dispatch` branch dengan input `fuzz=true`;
  push/PR stable tetap tidak memerlukan nightly. Job memakai target GNU eksplisit
  `x86_64-unknown-linux-gnu`, membatasi setiap target selama 45 detik, membangun
  dengan AddressSanitizer, dan mengunggah crash artifact bila gagal.
- Bootstrap `rust/fuzz/Cargo.lock` hanya melalui commit bot
  `github-actions[bot]`; lockfile kemudian diperiksa dan perubahan selama run
  dianggap gagal.
- `libfuzzer-sys` menggunakan lisensi `(MIT OR Apache-2.0) AND NCSA`. `NCSA`
  dicatat pada allowlist permissive `rust/deny.toml` dan diperiksa oleh job
  fuzz. Dependency ini tidak menjadi dependency runtime Android/Windows.

## Consequences

Coverage-guided fuzzing dapat direproduksi tanpa mengubah build stable.
Build dan smoke 45 detik untuk ketiga target telah diverifikasi pada run
`51621041221` (`1c311cf`); lockfile fuzz tetap tidak berubah. Smoke CI bukan
fuzzing kontinu atau bukti keamanan lengkap, dan fuzzing kontinu tetap
`not-started`. Benchmark ring 50k serta gate regresi relatif awal didokumentasikan
secara terpisah pada ADR-0015; cakupan penuh performance regression master §26
tetap `not-started`.

## Alternatives considered

- Menambahkan fuzz ke workspace stable: ditolak karena mengikat nightly dan
  dependency libFuzzer ke seluruh gate produksi.
- Hanya mempertahankan fuzz-lite deterministik: cukup untuk smoke awal, tetapi
  tidak memenuhi kebutuhan coverage-guided malformed-input fuzzing.
