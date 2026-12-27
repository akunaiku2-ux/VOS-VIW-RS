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

## Operation-isolated graph matrix

Dispatch `resource=true` juga menjalankan job terpisah
`Operation-isolated graph resource benchmark (opt-in)` untuk
`resource_graph_matrix` di `bibsna-core` (graf/viewport/render/analysis/export,
33 measured samples/11 cases, dispatch `52173639358` pada head `b9f47e2`;
sebelumnya 24 measured samples/8 cases pada dispatch `52128595542`, head
`e1bafa4`). Metode isolasi identik; angka dan audit keselamatan allocator ada
di [`resource-graph-matrix.md`](resource-graph-matrix.md).

## Operation-isolated matrix

Dispatch `resource=true` juga menjalankan job terpisah
`Operation-isolated resource benchmark (opt-in)` untuk
`resource_operation_matrix` di `bibsna-core`. Matrix ini mengukur **11 kasus**
pada fixture sintetis: tujuh format import (RIS, PubMed XML, EndNote XML, CSV,
BibTeX, MEDLINE NBIB, dan EndNote Tagged) serta empat kasus dedup RIS (unique,
exact DOI, exact title+year, dan fuzzy title). Setiap kasus mempunyai satu
warm-up referensi dan tiga measured runs; gate meminta **33 measured
samples/11 cases**, correctness, dan determinism.

Metode isolasi:

- Parent test menyiapkan fixture untuk setiap kasus sekali, lalu memanggil test
  binary yang sama sebagai child process terpisah untuk warm-up dan setiap
  measured run. Child measured tidak mewarisi operasi sebelumnya. Fixture
  loading, engine/config construction, setup import untuk dedup, dan cloning
  input terjadi sebelum measurement boundary.
- Test-only `CountingAllocator` mendelegasikan allocation ke `System` dan
  mengaktifkan counter atomik hanya sekitar facade call. Setup, validasi, dan
  serialisasi setelah call tidak dihitung. Counter bersifat process-wide dan
  dapat mencakup worker Rayon yang masih aktif selama call; tidak diklaim
  sebagai counter thread-isolated.
- CPU user/system dibaca dari `/proc/self/stat` menggunakan `CLK_TCK` yang
  disediakan job melalui `getconf`. RSS current dan high-water mark dibaca dari
  `/proc/self/status`. `peak_rss_delta_kib` adalah kenaikan high-water mark
  selama call; `peak_rss_kib` tetap dicatat sebagai high-water mark proses
  absolut. Keduanya dilaporkan agar tidak menyamarkan baseline setup.
- Fresh child berarti measured run adalah cold-start setelah setup. Satu warm-up
  child per kasus hanya menjadi referensi fingerprint; wall time measured
  termasuk cold-start dan overhead allocator instrumentation. Karena itu wall
  time matrix ini **bukan** pengganti atau baseline untuk matrix import/dedup
  yang tidak diinstrumentasi.

### Safety audit untuk instrumentation

Unsafe hanya terdapat pada implementasi test-only `GlobalAlloc` di integration
test ini, bukan pada production crate. Implementasi mendelegasikan
`alloc`/`realloc`/`dealloc` langsung ke `System` dengan layout dan pointer yang
sama, tidak mengubah ownership atau menyimpan resource, dan hanya menambahkan
atomic counter saat measurement aktif. Audit keselamatan ini mendampingi
benchmark; tidak ada unsafe production atau perubahan public API/contract.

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
diverifikasi, bukan dari klaim isi ZIP. Re-dispatch `52117962431`
(`1f37b1b`) menjalankan ulang job yang sama dengan SUCCESS; ringkasan angka
segar tercantum pada bagian `Operation-isolated actual evidence — matrix 11
kasus`.

## Operation-isolated actual evidence — baseline tiga kasus

Angka di bawah adalah bukti historis untuk matriks awal tiga kasus; matriks
yang diperluas menjadi tujuh format import dan empat kasus dedup diverifikasi
secara terpisah pada dispatch `52117962431` dan tidak ditutupi oleh tabel
baseline ini.

Dispatch [`52074137417`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52074137417)
on head `6980c471cbd82e264e64c6035fc21b126011f5d8`, job
`161015953268` (`Operation-isolated resource benchmark (opt-in)`), berstatus
**SUCCESS**. Gate melaporkan **9 measured samples/3 cases**; setiap kasus
mempunyai satu warm-up referensi dan tiga measured runs, dengan correctness dan
determinism lulus. Artifact `benchmark-resource-operation-log` ID `17961841978`
tersedia. Angka berikut adalah mean dari tiga measured runs; wall time adalah
instrumented cold-start, bukan baseline timing uninstrumented.

| Case | Output / audits | Instrumented wall mean (s) | CPU user / system mean (s) | Process peak RSS mean (KiB) | RSS HWM delta mean (KiB) | Allocation events mean | Allocated bytes mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| `import_ris` | 20.000 / 0 | 0.170462738 | 0.160000000 / 0.003333333 | 27.751 | 21.881 | 682.522 | 65.611.323 |
| `dedup_unique_ris` | 20.000 / 0 | 0.316657554 | 0.293333333 / 0.023333333 | 91.257 | 41.968 | 783.170 | 90.134.380 |
| `dedup_duplicate_ris` | 10.000 / 10.000 | 5.389260540 | 5.373333333 / 0.016666667 | 73.873 | 24.588 | 692.982 | 55.733.844 |

Allocation events identik pada ketiga measured run untuk setiap kasus. CPU
procfs mempunyai resolusi tick sehingga angka CPU bersifat observasional. RSS
HWM delta adalah kenaikan high-water mark selama call, bukan peak memory murni
per instruksi; process peak RSS absolut juga dicatat pada log. Detail min/max,
range, dan standard deviation wall time tersedia pada annotation job dan
artifact di atas.

## Operation-isolated actual evidence — matrix 11 kasus

Dispatch [`52117962431`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52117962431)
on head `1f37b1b12b5aa22a1dc654c1b84183b1dc8dd41f`, job
`161157141192` (`Operation-isolated resource benchmark (opt-in)`), berstatus
**SUCCESS**. Gate completeness melaporkan **33 measured samples/11 cases**;
setiap kasus mempunyai satu warm-up referensi dan tiga measured runs, dengan
correctness, determinism, `cpu_supported=true`, dan `rss_supported=true` pada
seluruh sampel. Artifact `benchmark-resource-operation-log` ID `17980212054`
(`expired=false`, 5.156 byte) tercatat pada job, tetapi tiga unduhan ZIP dari
sandbox gagal dengan EOF pada blob storage; angka di bawah diambil dari
annotation GitHub yang diverifikasi, bukan dari klaim isi ZIP.

GitHub hanya menampilkan maksimal 10 annotation summary per step, sehingga
annotation log baris 26 (`dedup_fuzzy_title_ris`) tidak tampil. Gate completeness
tetap memverifikasi keberadaannya: 3 sampel untuk case tersebut dengan
`deterministic=true correctness=passed` serta dukungan procfs `cpu`/`rss`.
Angka numerik `dedup_fuzzy_title_ris` karena itu **tidak** diklaim di tabel
ini; artifact di atas adalah satu-satunya sumber nilainya.

Angka berikut adalah mean dari tiga measured runs; wall time adalah
instrumented cold-start, bukan baseline timing uninstrumented. Nilai
allocation events identik pada ketiga measured runs untuk setiap kasus pada
annotation yang tampil.

| Case | Output / audits | Instrumented wall mean (s) | CPU user / system mean (s) | Process peak RSS mean (KiB) | RSS HWM delta mean (KiB) (min–max) | Allocation events mean | Allocated bytes mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| `import_ris` | 20.000 / 0 | 0.235970976 | 0.216666667 / 0.010000000 | 27.801 | 21.884 (21.884–21.884) | 682.522 | 65.611.323 |
| `import_pubmed_xml` | 20.000 / 0 | 3.211266739 | 3.053333333 / 0.153333333 | 188.715 | 175.112 (175.060–175.172) | 13.241.417 | 596.840.437 |
| `import_endnote_xml` | 20.000 / 0 | 1.736322059 | 1.666666667 / 0.070000000 | 103.404 | 94.443 (94.348–94.524) | 7.421.447 | 345.001.656 |
| `import_csv` | 20.000 / 0 | 0.190240356 | 0.163333333 / 0.020000000 | 33.787 | 28.859 (28.852–28.864) | 541.176 | 68.418.784 |
| `import_bibtex` | 20.000 / 0 | 0.508515660 | 0.480000000 / 0.020000000 | 38.488 | 32.555 (32.460–32.704) | 1.042.684 | 96.803.334 |
| `import_medline` | 20.000 / 0 | 0.246743069 | 0.223333333 / 0.016666667 | 32.225 | 26.456 (26.376–26.500) | 581.834 | 68.711.809 |
| `import_endnote_tagged` | 20.000 / 0 | 0.201266787 | 0.183333333 / 0.006666667 | 29.273 | 23.759 (23.756–23.764) | 561.820 | 65.542.672 |
| `dedup_unique_ris` | 20.000 / 0 | 0.440260760 | 0.413333333 / 0.033333333 | 81.389 | 32.024 (31.108–32.512) | 783.170 | 90.134.380 |
| `dedup_duplicate_ris` | 10.000 / 10.000 | 8.019302541 | 8.003333333 / 0.016666667 | 66.276 | 16.932 (16.876–16.984) | 692.983 | 54.632.724 |
| `dedup_title_year_ris` | 10.000 / 10.000 | 8.098268269 | 8.080000000 / 0.013333333 | 63.015 | 15.480 (15.416–15.544) | 722.983 | 55.042.436 |
| `dedup_fuzzy_title_ris` | gate-verified | tidak tampil | tidak tampil | tidak tampil | tidak tampil | tidak tampil | tidak tampil |

Dispatch yang sama juga menjalankan ulang job `Resource usage benchmark
(opt-in)` (`161157141072`, SUCCESS) dengan gate **3 measured samples/1
deterministic case**: mean wall-clock import `0.188192482` s, throughput mean
`106274.171` records/s, max RSS `54.076 KiB`, user/system CPU `2.96 s`/`0.04 s`,
allocation events `2.750.387`, bytes allocated `401.375.149`, dan `0` Memcheck
error. Artifact `benchmark-resource-usage-log` ID `17980200701` tercatat
(`expired=false`).

CPU procfs mempunyai resolusi tick sehingga angka CPU bersifat observasional. RSS
HWM delta adalah kenaikan high-water mark selama call, bukan peak memory murni
per instruksi; process peak RSS absolut juga dicatat pada log. Run ini satu
runner dan satu commit; bukan SLO, baseline regresi lintas-runner, atau cakupan
penuh master §26. Fixture bibliographic nyata tetap `not-started`.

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

### Operation-isolated reproduction

Jalankan dispatch yang sama pada branch yang berisi harness:

```bash
gh workflow run ci-rust.yml --ref <branch> \
  -f resource=true -f benchmark=false -f cancellation=false -f fuzz=false
```

Job `Operation-isolated resource benchmark (opt-in)` menjalankan:

```bash
RESOURCE_CLK_TCK="$(getconf CLK_TCK)" \
  cargo test -p bibsna-core --locked --test resource_operation_matrix -- \
  --exact resource_operation_matrix --ignored --nocapture --test-threads=1
```

Parent test membuat child process untuk setiap warm-up/measured run; child
membaca `RESOURCE_CASE`, `RESOURCE_FIXTURE`, `RESOURCE_MODE`, dan
`RESOURCE_REPEAT`. Gate wajib menemukan 33 measured samples untuk 11 kasus serta
`cpu_supported=true` dan `rss_supported=true` pada setiap sampel.

## Limits

- Satu dispatch/satu runner dan tiga measured samples bukan SLO, baseline
  regresi lintas-runner, atau interval kepercayaan statistik.
- Angka process-level di atas mencakup fixture/test harness. Tabel
  operation-isolated `baseline tiga kasus` di atas adalah bukti historis;
  bukti matriks 11 kasus aktual dispatch `52117962431` ada di bagian
  `Operation-isolated actual evidence — matrix 11 kasus`. Fixture
  bibliographic nyata dan baseline lintas-runner tetap `not-started`.
  `peak_rss_delta_kib` adalah delta high-water mark, bukan pengukuran peak RSS
  murni per instruksi/allocation.
- Bukti resource ini tidak mencakup Louvain, layout, viewport, rendering, atau
  cancellation. Harness mencakup tujuh format import dan empat strategi/
  kontrol dedup; angka 11 kasus dispatch `52117962431` tercantum di bagian
  matriks 11 kasus (`dedup_fuzzy_title_ris` gate-verified tanpa annotation
  numerik). Fixture bibliographic nyata tetap `not-started`.
- Fixture bibliographic nyata, real-scale cross-format coverage, dan cakupan
  penuh performance gate master §26 tetap `not-started`.
- GNU time/Valgrind digunakan untuk bukti process-level; procfs dan
  instrumentation test-only digunakan untuk matrix operation-isolated. Keduanya
  bukan dependensi runtime atau perubahan public API/contract version.
