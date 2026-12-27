# Benchmark deduplication matrix — master §26 increment

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut dibaca
from annotation CI aktual, bukan estimasi. Bukti ini bersifat observasional untuk
runner tersebut, bukan SLO atau baseline lintas perangkat.

## Scope dan fixture

- Test ignored `scale_dedup_matrix` berada di
  `rust/crates/bibsna-core/tests/dedup_matrix.rs` dan memanggil publik
  `BibSnaEngine::deduplicate_papers` dengan `DedupConfig::default()`.
- Empat kasus sintetis deterministik masing-masing memakai **20.000 input
  record**:
  - `unique`: 20.000 record unik; expected output 20.000 paper dan nol audit
    entry sebagai negative control terhadap false-positive merge.
  - `exact_doi`: 10.000 pasang record dengan DOI dan metadata yang sama; expected
    output 10.000 paper, 10.000 audit entry, strategi `exact-doi`.
  - `title_year`: 10.000 pasang record tanpa DOI dengan normalized title dan
    tahun yang sama; expected output 10.000 paper, 10.000 audit entry, strategi
    `exact-title-year`.
  - `fuzzy_title`: 10.000 pasang record dengan variasi satu karakter pada title,
    author/year yang sama; expected output 10.000 paper, 10.000 audit entry,
    strategi `fuzzy-title-jaro-winkler`.
- Setiap kasus mempunyai satu warm-up dan tiga measured samples. Cloning input
  yang dikonsumsi, konstruksi fixture, validasi hasil, dan serialisasi untuk
  pemeriksaan determinisme berada di luar region timing; yang diukur adalah
  panggilan facade deduplication.
- Correctness memeriksa jumlah output paper, jumlah audit entry, dan strategi
  audit untuk kasus yang relevan. Serialisasi paper dan audit dibandingkan
  lintas run untuk determinism.

## Bukti aktual

Dispatch [`52058925187`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52058925187)
on head `9d1f17e664866b61aac9f70cff14c17ea85cd556`, job
[`160967168881`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/52058925187/job/160967168881)
(`Scale, PNG DPI, and import benchmarks (opt-in)`), berstatus **SUCCESS**. Push
`ci-rust` `52058753636` pada head yang sama juga **SUCCESS**. Gate CI melaporkan:

```text
deduplication matrix completeness passed: 12 samples, 4 cases
```

Semua nilai waktu dalam detik; satu warm-up tidak dihitung sebagai measured
sample. `stddev` adalah population standard deviation dari tiga measured
samples. Nilai tabel memakai titik desimal seperti summary CI.

| Case | Input records | Output papers | Audit entries | Runs | Min (s) | Mean (s) | Max (s) | Range (s) | Stddev (s) | Mean input records/s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unique | 20.000 | 20.000 | 0 | 3 | 0.368655906 | 0.370253175 | 0.372115328 | 0.003459422 | 0.001424669 | 54017.092 |
| exact_doi | 20.000 | 10.000 | 10.000 | 3 | 7.462120973 | 7.468535899 | 7.479936239 | 0.017815266 | 0.008082355 | 2677.901 |
| title_year | 20.000 | 10.000 | 10.000 | 3 | 7.582394474 | 7.628507579 | 7.665845518 | 0.083451044 | 0.034629196 | 2621.745 |
| fuzzy_title | 20.000 | 10.000 | 10.000 | 3 | 7.740659816 | 7.751225264 | 7.767524079 | 0.026864263 | 0.011692612 | 2580.237 |

Semua summary melaporkan `correctness=passed` dan `deterministic=true`. Annotation
mentah tersedia pada check-run job `160967168881`. Artifact
`benchmark-dedup-matrix-log` ID `17954769470` aktif (`expired=false`), tetapi
download ZIP dari sandbox gagal dengan EOF; angka di atas diambil dari annotation
GitHub yang diverifikasi, bukan dari klaim isi ZIP.

## Reproduksi

Commit sumber run: `9d1f17e664866b61aac9f70cff14c17ea85cd556`.

```text
cargo test -p bibsna-core --locked --test dedup_matrix -- --ignored scale_dedup_matrix --nocapture
```

Dispatch menggunakan input `benchmark=true` pada workflow `ci-rust` dengan input
bench lain dimatikan:

```bash
gh workflow run ci-rust.yml --ref <branch> \
  -f benchmark=true -f fuzz=false -f cancellation=false -f resource=false
```

## Batas klaim

- Fixture hanya sintetis dan tidak melibatkan network access. Fixture
  bibliographic nyata berskala tetap **not-started**.
- Matrix ini mengukur wall-clock deduplication, bukan peak memory, CPU
  utilization, atau allocation count yang diisolasi per operasi. Resource
  measurement tersebut tetap **not-started**.
- Satu dispatch/runner dan tiga sampel per kasus tidak membentuk interval
  kepercayaan, SLO, atau baseline regresi lintas runner. Baseline lintas-runner
  tetap **not-started**.
- Matrix ini tidak menggantikan benchmark import, cancellation, rendering, atau
  resource usage. Cakupan penuh performance gate master §26 tetap
  **not-started**.
