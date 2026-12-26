# Resource-usage benchmark evidence

## Scope

Dispatch opt-in `resource=true` pada `ci-rust` mengukur resource usage untuk
benchmark RIS import yang sama dengan `scale_import_matrix`: 20.000 record
sintetis deterministik (2.086.670 byte), satu warm-up, dan tiga measured runs.
Job ini hanya berjalan pada Ubuntu melalui `workflow_dispatch`; stable push/PR
CI tidak menjalankan benchmark atau menginstal alat ukur eksternal.

Dua proses terpisah digunakan agar metrik tidak diklaim sebagai pengukuran
isolated per-import:

1. **GNU time** menjalankan test binary `scale_import_matrix`. Wall-clock per
   measured import dicatat oleh test; peak RSS, user/system CPU time, dan CPU
   utilization dicatat oleh GNU time untuk seluruh proses test.
2. **Valgrind Memcheck** menjalankan test binary yang sama secara terpisah.
   `total heap usage` dari Valgrind memberikan allocation events dan bytes
   allocated untuk seluruh proses test, termasuk fixture generation dan test
   harness. Gate juga memeriksa `ERROR SUMMARY: 0 errors`.

Karena itu angka resource di bawah adalah **process-level observational evidence**,
bukan peak memory atau allocation count yang diisolasi untuk satu panggilan
import. Fixture generation, warm-up, dan harness termasuk dalam cakupan proses
GNU time/Valgrind; hanya wall-clock measured import yang dikecualikan dari
region timing seperti pada `import_matrix.rs`.

## Actual evidence

Dispatch [`51936955870`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51936955870)
on head `c52006e0335631a90c9c972f559b885247dad287`, job
`160578599436` (`Resource usage benchmark (opt-in)`), berstatus **SUCCESS**.

```text
resource benchmark completeness passed: 3 measured samples, 1 deterministic case
```

### Wall-clock import

Nilai dalam detik; satu warm-up tidak dihitung sebagai measured sample.

| Repeat | Elapsed | Correctness | Determinism |
|---|---:|---|---|
| 1 | 0.110372410 | passed | passed |
| 2 | 0.104830784 | passed | passed |
| 3 | 0.100500786 | passed | passed |

```text
scale_import_matrix_summary: records=20000 input_bytes=2086670 runs=3 warmup_runs=1 min_secs=0.100500786 max_secs=0.110372410 mean_secs=0.105234660 range_secs=0.009871624 mean_records_per_sec=190051.453 deterministic=true correctness=passed
```

### Process resource usage

| Metric | Actual value | Source/scope |
|---|---:|---|
| Maximum resident set size | `54.040 KiB` (approximately `52.77 MiB`) | GNU time, complete test process |
| User CPU time | `1.64 s` | GNU time, complete test process |
| System CPU time | `0.03 s` | GNU time, complete test process |
| CPU utilization | `99%` | GNU time, complete test process |
| Allocation events | `2.750.387` | Valgrind Memcheck, complete test process |
| Bytes allocated | `401.375.149` (approximately `382.78 MiB`) | Valgrind Memcheck, complete test process |
| Memcheck errors | `0` | CI completeness gate |

Annotation mentah tersedia pada check-run job `160578599436`. Artifact
`benchmark-resource-usage-log` ID `17908306087` aktif (`expired=false`, 3.975
byte). Download ZIP artifact sebelumnya dari sandbox gagal dengan EOF pada
blob storage; untuk run ini, angka di atas diambil dari annotation GitHub yang
diverifikasi, bukan dari klaim isi ZIP.

## Reproduction

Jalankan dispatch pada branch yang sama:

```bash
gh workflow run ci-rust.yml --ref <branch> \
  -f resource=true -f benchmark=false -f cancellation=false -f fuzz=false
```

Job membangun test binary dengan Cargo JSON output, lalu menjalankan perintah
ekuivalen berikut di Ubuntu (alat `time` dan `valgrind` diinstal oleh job):

```bash
cargo test -p bibsna-core --locked --test import_matrix \
  --no-run --message-format=json > "$RUNNER_TEMP/resource-build.json"
executable=$(jq -r 'select(.reason == "compiler-artifact" and .target.name == "import_matrix") | .executable // empty' \
  "$RUNNER_TEMP/resource-build.json" | tail -n 1)

LC_ALL=C /usr/bin/time -v "$executable" \
  --exact scale_import_matrix --ignored --nocapture --test-threads=1

LC_ALL=C valgrind --tool=memcheck --leak-check=full \
  --errors-for-leak-kinds=none --error-exitcode=99 \
  "$executable" --exact scale_import_matrix --ignored --nocapture --test-threads=1
```

## Limits

- Satu dispatch/satu runner dan tiga measured samples bukan SLO, baseline
  regresi lintas-runner, atau interval kepercayaan statistik.
- Resource metrics bersifat process-level dan mencakup fixture/test harness;
  operation-isolated peak memory dan allocation count tetap `not-started`.
- Bukti ini hanya untuk RIS import sintetis. CPU/memory/allocation untuk Louvain,
  layout, viewport, rendering, cancellation, dan format import lain tetap
  `not-started`.
- Fixture bibliographic nyata, real-scale cross-format coverage, dan cakupan
  penuh performance gate master §26 tetap `not-started`.
- Valgrind/GNU time adalah tooling CI Linux, bukan dependensi runtime atau
  perubahan public API/contract version.
