# Confidence-interval methodology untuk bukti §26 — master §26 increment

Status: **metodologi yang diterapkan pada bukti yang sudah tercatat** — bukan
verified CI/SLO. Dokumen ini mendefinisikan cara menghitung confidence
interval (CI) dari summary yang dipancarkan CI dispatch, dan menerapkannya
pada satu dispatch sebagai contoh kerja (worked example) dengan data verbatim
yang tersedia. Tidak ada dispatch baru dibuat untuk dokumen ini; tidak ada
angka yang direkayasa.

## Metode

Untuk setiap ringkasan `*_summary:` (atau `resource_*_summary:`) yang memuat
`runs=N`, `mean_*`, dan `range_*`/`stddev` (bila tersedia):

1. n = jumlah measured runs (di CI kita, n = 3; warm-up tidak dihitung).
2. stderr = sample stddev / √n. Perhatian: stddev yang tercatat di summary
   Matrix timing adalah **population divisor (√n)** — lihat catatan di bawah;
   harness menentukan divisor sendiri, sehingga pembacaan langsung harus
   memakai nilai tercatat, bukan menghitung ulang dari min/max.
3. CI dua sisi 95% memakai distribusi Student-t dengan df = n − 1
   (n=3 → t = 4.303): mean ± t × stderr.
4. CI harus selalu melaporkan: dispatch ID, head commit, runner, n, mean,
   stddev, stderr, t, CI half-width, dan batas atas/bawah. Interval tidak
   boleh dibaca sebagai SLO atau gate regresi.
5. Interval dari n=3 bersifat demonstrasi metodologi; keyakinan statistik
   nyata membutuhkan n lebih besar dari dispatch berulang pada head yang
   sama — belum tersedia; dijadikan pekerjaan lanjutan.

### Catatan harness (jujur)

- Summary `*_cancellation_latency_summary:` mencatat `range_cancel_latency_secs`
  (max − min) dan bukan stddev; summary resource mencatat `wall_stddev_secs`
  dengan divisor n (population), bukan n − 1 (sample). Contoh kerja di bawah
  memakai nilai tercatat tanpa koreksi divisor; koreksi t-factor tidak diklaim.
- Angka per kasus tidak retrievable dari annotation selain empat kasus di
  bawah (cap 10 annotation/step); contoh kerja dibatasi pada data verbatim
  yang tersedia di annotation check-run `164234011459` (dispatch
  `53039003634`, head `658cfa3`, ubuntu-latest).

## Worked example — resource matrix (verbatim, dispatch `53039003634`)

n = 3 measured runs per case; t(0.975, df=2) = 4.303.

| Case | mean (s) | stddev (s) | stderr (s) | CI95 95% (s) |
|---|---|---|---|---|
| `netgen_bibliographic_coupling_5k` | 0.693281540 | 0.002191055 | 0.001265006 | **[0.687838, 0.698725]** (±0.005443) |
| `netgen_keyword_cooccurrence_20k` | 0.297466908 | 0.000810046 | 0.000467680 | **[0.295454, 0.299479]** (±0.002012) |
| `ego_network_3hop_ring_50k` | 0.135646678 | 0.004443194 | 0.002565279 | **[0.124608, 0.146685]** (±0.011038) |
| `openalex_execute_oql_precancelled` | 0.000012089 | 0.000000671 | 0.000000387 | **[0.000010, 0.000014]** (±0.0000017) |

Keempat interval berada di sekitar mean tercatat dan konsisten dengan
`min/max` tercatat (mis. coupling min 0.691522459 / max 0.696370223 berada
di dalam interval). Rentang lebar pada `ego_network_3hop_ring_50k`
(±0.011 s pada mean 0.136 s, ~8,1%) menunjukkan varians antar-run yang
signifikan untuk workload yang sama; pembacaan latency tunggal tanpa CI
akan menyesatkan — inilah alasan CI masuk metodologi §26.

## Aturan penggunaan

- CI hanya boleh dilaporkan bila mean/stddev tercatat tersedia verbatim;
  menghitung dari min/max saja tidak sah (distribusi tidak diketahui).
- CI tidak menggantikan gate completeness (jumlah sampel/kasus) — keduanya
  melayani pertanyaan berbeda (validitas data vs keyakinan estimasi).
- CI lintas-runner (dua runner) tetap observasional; menggabungkan ubuntu +
  windows menjadi satu interval tidak sah tanpa asumsi homogenity yang tidak
  dibuktikan.
- OQL penuh melalui jaringan tetap `not-started`; tidak ada CI untuknya.

## Pekerjaan lanjutan (belum dilakukan)

- n yang lebih besar (≥ 10 measured runs) pada dispatch berulang untuk
  estimasi yang bermakna secara statistik;
- rekonsiliasi divisor stddev harness (population vs sample) — memerlukan
  perubahan telemetry atau dokumentasi eksplisit per matrix;
- CI untuk matrix cancellation (memakai range atau penambahan stddev ke
  summary lines);
- interval lintas-run Louvain baseline/confirmation (data historis
  tersedia sebagai annotation? tidak retrievable — perlu dispatch baru).
