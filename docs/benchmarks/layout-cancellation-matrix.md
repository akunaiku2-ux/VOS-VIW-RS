# Layout cancellation latency matrix — master §26 increment

Status: **verified from one actual GitHub Actions dispatch**. Angka berikut
dibaca dari annotation CI, bukan estimasi. Bukti ini observasional untuk runner
tersebut, bukan SLO, baseline lintas perangkat, atau gate performa §26 penuh.

## Scope dan fixture

- Test ignored `scale_layout_cancellation_latency` berada di
  `rust/crates/bibsna-algo/tests/layout_cancellation_matrix.rs` dan memanggil
  publik `vos_mapping`, `force_atlas2`, serta `fruchterman_reingold`.
- Fixture sintetis deterministik: ring undirected dengan **10.000 node dan
  10.000 edge**. Seed default `42`; setiap algoritma memakai maksimal 300
  iterasi. ForceAtlas2 mempunyai dua jalur: `theta = 0.0` (exact all-pairs)
  dan `theta = 1.2` (Barnes–Hut). VOS dan Fruchterman–Reingold ikut menguji
  boundary cancellation yang sama.
- Empat jalur algoritma mempunyai delay `1 ms`, `5 ms`, dan `20 ms`, dengan
  satu warm-up dan tiga measured samples. Total terdapat **36 measured samples
  dan 12 algorithm/delay cases**, ditambah **12 warm-up runs**.
- Thread canceller mengambil timestamp segera sebelum
  `CancellationToken::cancel()`. `total_secs` mengukur panggilan layout sampai
  kembali; `cancel_latency_secs` mengukur timestamp request cancellation sampai
  layout kembali dengan error terstruktur `AlgoError::Cancelled`.
- Pembangunan graph berada di luar region timing. Namun panggilan publik juga
  membangun `IndexedGraph` dan setup di dalam region timing, sehingga total dan
  cancellation latency dapat dipengaruhi setup. Delay pendek dapat didominasi
  setup; delay 20 ms pada run ini mencapai region layout setelah setup.
  Scheduling runner menentukan checkpoint yang tercapai dan timing tidak
  diklaim deterministik.

## Reproduksi

```text
cargo test -p bibsna-algo --locked --test layout_cancellation_matrix -- --ignored scale_layout_cancellation_latency --nocapture
```

Dispatch CI menggunakan input `cancellation=true`. Job cancellation yang sama
menjalankan matrix Louvain, layout, dan paper-import dengan log, annotation,
artifact, dan completeness gate terpisah.

## Bukti aktual

Dispatch [`51942021308`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51942021308)
on head `ff83f2812ec6d81d8dc4a49e09bfef918eda1670`, job
[`160594482190`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51942021308/job/160594482190)
(`Cancellation latency benchmark (opt-in)`), berstatus **SUCCESS**. Gate CI
melaporkan:

```text
cancellation matrix completeness passed: 9 samples, 3 cases
layout cancellation matrix completeness passed: 36 samples, 12 cases
paper-import cancellation matrix completeness passed: 36 samples, 12 cases
```

Semua 12 summary layout melaporkan `correctness=passed` dan `cancelled=true`.
Tabel berikut fokus pada dua jalur ForceAtlas2; VOS dan Fruchterman–Reingold
juga lulus gate yang sama. Nilai dalam detik dan dihitung dari tiga measured
samples pada algorithm/delay yang sama; `Cancel range` adalah `max − min`
cancellation latency. `build_elapsed_secs` untuk fixture adalah
`0.018464216`.

| Algorithm | Delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---:|---:|---:|---:|---:|
| ForceAtlas2 exact | 1 ms | 0.019032669–0.019101387 | 0.019067243 | 0.017939003–0.017991801 | 0.017969426 | 0.000052798 |
| ForceAtlas2 exact | 5 ms | 0.018889480–0.019483523 | 0.019143396 | 0.013799127–0.014391189 | 0.014045246 | 0.000592062 |
| ForceAtlas2 exact | 20 ms | 0.022408143–0.022671704 | 0.022556393 | 0.002312763–0.002571898 | 0.002460112 | 0.000259135 |
| ForceAtlas2 Barnes–Hut | 1 ms | 0.018850729–0.019061191 | 0.018949616 | 0.017755588–0.017970176 | 0.017857026 | 0.000214588 |
| ForceAtlas2 Barnes–Hut | 5 ms | 0.018776911–0.019079926 | 0.018928818 | 0.013666133–0.013979515 | 0.013826206 | 0.000313382 |
| ForceAtlas2 Barnes–Hut | 20 ms | 0.022480618–0.022539868 | 0.022518966 | 0.002391291–0.002447426 | 0.002426467 | 0.000056135 |

Raw log layout diunggah sebagai artifact `benchmark-layout-cancellation-latency-log`
pada dispatch yang sama. Artifact Louvain dan import juga tersedia pada run
tersebut; angka pada tabel ini tidak dicampur dengan run atau runner lain.

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling, setup indeks, dan beban runner dapat material.
- Matrix ini tidak mengukur peak memory, CPU utilization, allocation count,
  fixture bibliographic nyata, atau variasi lintas beberapa run/runner; item
  tersebut tetap `not-started`.
- Checkpoint layout tidak otomatis menutup cancellation latency untuk KDE,
  export besar, RIS, atau operasi lain. KDE dan mayoritas export masih belum
  terukur (export VOSviewer `.map` 50k tercakup pada dispatch `52170829691`);
  Cakupan penuh performance gate master §26 tetap `not-started`.
- Barnes–Hut adalah aproksimasi pada `theta > 0`; hasil cancellation pada jalur
  ini tidak berarti posisi identik dengan exact all-pairs. Determinisme dan
  correctness yang diperiksa adalah pada lingkungan dan fixture yang sama.
- Tidak ada perubahan signature publik, envelope JSON, atau
  `CONTRACT_VERSION`; token normal mempertahankan perilaku deterministik yang
  sudah diuji oleh test existing.
