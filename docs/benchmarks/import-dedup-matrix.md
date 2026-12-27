# Benchmark RIS import + deduplication matrix — master §26 increment

Status: **verified from actual CI run**. Angka berikut berasal dari annotation CI aktual, bukan estimasi atau target.

## Benchmark dan parameter

- Benchmark: `scale_import_dedup_matrix` di `bibsna-core`.
- Fixture: RIS sintetis deterministik, 20.000 record per kasus.
- Kasus:
  - `unique_ris`: 20.000 record unik; import harus mempertahankan 20.000; dedup tanpa kandidat audit.
  - `duplicate_ris`: 10.000 pasangan dengan DOI identik; import mempertahankan 20.000; dedup menghasilkan 10.000 record dan 10.000 `exact-doi` audit entries.
- Setiap kasus memiliki satu warm-up dan tiga measured runs.
- Import dan dedup diukur sebagai dua facade call terpisah; validasi dan serialisasi tidak masuk ke region timing masing-masing.
- Dispatch menggunakan `benchmark=true` pada workflow `ci-rust`.

## Run aktual

Dispatch [`52125964389`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52125964389) pada head `91fdc04be9f2ae84738a4bfd7e01f53b6e2571e7`, job `161182170572` (`Scale, PNG DPI, and import benchmarks (opt-in)`), berstatus **SUCCESS**.

Completeness gate: **6 measured samples/2 cases** (tiga measured samples per kasus), correctness/determinism lulus.

| Case | Output / audits | Import mean (s) ± stddev | Import min–max (s) | Dedup mean (s) ± stddev | Dedup min–max (s) | Mean input records/s |
|---|---:|---:|---:|---:|---:|---:|
| `unique_ris` | 20.000 / 0 | 0.146488126 ± 0.000343861 | 0.146227273–0.146973978 | 0.309133283 ± 0.003013991 | 0.304969245–0.312003849 | 64697.013 |
| `duplicate_ris` | 10.000 / 10.000 | 0.145751123 ± 0.000233473 | 0.145429765–0.145977462 | 6.697614677 ± 0.037261480 | 6.660423562–6.748540445 | 2986.138 |

Annotation lengkap:

```text
scale_import_dedup_matrix_summary: case=unique_ris input_records=20000 output_records=20000 audit_entries=0 runs=3 warmup_runs=1 import_min_secs=0.146227273 import_mean_secs=0.146488126 import_max_secs=0.146973978 import_range_secs=0.000746705 import_stddev_secs=0.000343861 dedup_min_secs=0.304969245 dedup_mean_secs=0.309133283 dedup_max_secs=0.312003849 dedup_range_secs=0.007034604 dedup_stddev_secs=0.003013991 mean_input_records_per_sec=64697.013 deterministic=true correctness=passed
scale_import_dedup_matrix_summary: case=duplicate_ris input_records=20000 output_records=10000 audit_entries=10000 runs=3 warmup_runs=1 import_min_secs=0.145429765 import_mean_secs=0.145751123 import_max_secs=0.145977462 import_range_secs=0.000547697 import_stddev_secs=0.000233473 dedup_min_secs=6.660423562 dedup_mean_secs=6.697614677 dedup_max_secs=6.748540445 dedup_range_secs=0.088116883 dedup_stddev_secs=0.037261480 mean_input_records_per_sec=2986.138 deterministic=true correctness=passed
```

Artifact `benchmark-import-dedup-matrix-log` ID `17982218918` tercatat (`expired=false`, 1.153 byte). Angka di atas diambil dari annotation GitHub yang diverifikasi, bukan dari klaim isi ZIP artifact.

## Reproduction

Jalankan dispatch pada branch yang sama:

```bash
gh workflow run ci-rust.yml --ref <branch> \
  -f benchmark=true -f resource=false -f cancellation=false -f fuzz=false
```

Job `Scale, PNG DPI, and import benchmarks (opt-in)` menjalankan:

```bash
cargo test -p bibsna-core --locked --test import_dedup_matrix -- \
  --ignored scale_import_dedup_matrix --nocapture
```

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline lintas perangkat, SLO, atau interval kepercayaan statistik.
- Benchmark ini mengukur wall-clock import dan dedup pada RIS sintetis; ini bukan bukti fixture bibliographic nyata berskala.
- CPU utilization, peak memory, allocation count, dan resource measurement yang diisolasi per operasi tidak diklaim di sini. Bukti operation-isolated import/dedup terpisah ada di [`resource-usage.md`](resource-usage.md).
- Matrix ini tidak menutup cakupan penuh performance gate master §26; cakupan penuh tetap `not-started` sampai kekurangan dataset, resource metrics, runner variance, dan real fixture diselesaikan.
