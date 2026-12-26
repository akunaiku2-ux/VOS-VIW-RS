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
  iterasi. ForceAtlas2 memakai `theta = 0.0` (exact all-pairs) agar boundary
  cancellation pada jalur yang mahal ikut teruji; Barnes–Hut tidak diklaim
  oleh matrix ini.
- Setiap algoritma mempunyai delay `1 ms`, `5 ms`, dan `20 ms`, dengan satu
  warm-up dan tiga measured samples. Total terdapat **27 measured samples dan
  9 algorithm/delay cases**, ditambah **9 warm-up runs**.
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

Dispatch [`51924910164`](https://github.com/akunaiku2-ux/VOS-VIW-RS/actions/runs/51924910164)
on head `7c3e99dc08a8b8ed8de66f1bedd8771f15061e8a`, job
`160540573536` (`Cancellation latency benchmark (opt-in)`), berstatus
**SUCCESS**. Gate CI melaporkan:

```text
cancellation matrix completeness passed: 9 samples, 3 cases
layout cancellation matrix completeness passed: 27 samples, 9 cases
paper-import cancellation matrix completeness passed: 27 samples, 9 cases
```

Semua sembilan summary layout melaporkan `correctness=passed` dan
`cancelled=true`. Nilai berikut dalam detik dan dihitung dari tiga measured
samples pada algorithm/delay yang sama; `Cancel range` adalah `max − min`
cancellation latency. `build_elapsed_secs` untuk fixture adalah `0.012680449`.

| Algorithm | Delay | Total min–max | Total mean | Cancel min–max | Cancel mean | Cancel range |
|---|---|---:|---:|---:|---:|---:|
| VOS | 1 ms | 0.014497254–0.014724871 | 0.014591115 | 0.013412731–0.013642045 | 0.013505158 | 0.000229314 |
| VOS | 5 ms | 0.014343003–0.014525984 | 0.014405976 | 0.009262901–0.009445873 | 0.009325384 | 0.000182972 |
| VOS | 20 ms | 0.021665641–0.023704373 | 0.023003971 | 0.001540411–0.003583819 | 0.002880669 | 0.002043408 |
| ForceAtlas2 exact | 1 ms | 0.013585702–0.013642076 | 0.013610439 | 0.012501994–0.012549562 | 0.012523047 | 0.000047568 |
| ForceAtlas2 exact | 5 ms | 0.013444104–0.013807555 | 0.013660127 | 0.008393969–0.008718785 | 0.008586308 | 0.000324816 |
| ForceAtlas2 exact | 20 ms | 0.022142765–0.022275541 | 0.022197114 | 0.002035737–0.002079557 | 0.002051821 | 0.000043820 |
| Fruchterman–Reingold | 1 ms | 0.013686699–0.013865849 | 0.013793757 | 0.012566404–0.012786382 | 0.012712687 | 0.000219978 |
| Fruchterman–Reingold | 5 ms | 0.013786883–0.014146778 | 0.013923824 | 0.008554726–0.009066737 | 0.008771885 | 0.000512011 |
| Fruchterman–Reingold | 20 ms | 0.022147768–0.022183799 | 0.022163430 | 0.002048179–0.002095588 | 0.002069876 | 0.000047409 |

Raw log layout diunggah sebagai artifact `benchmark-layout-cancellation-latency-log`
(artifact ID `17902644947`). Pada dispatch yang sama, artifact Louvain adalah
`17903087251` (`benchmark-cancellation-latency-log`) dan artifact import adalah
`17903271919` (`benchmark-import-cancellation-latency-log`).

## Batas klaim

- Satu runner dan fixture sintetis tidak menjadi baseline, interval kepercayaan,
  atau SLO. Variasi scheduling, setup indeks, dan beban runner dapat material.
- Matrix ini tidak mengukur peak memory, CPU utilization, allocation count,
  fixture bibliographic nyata, Barnes–Hut ForceAtlas2, atau variasi lintas
  beberapa run/runner; item tersebut tetap `not-started`.
- Checkpoint layout tidak otomatis menutup cancellation latency untuk KDE,
  export besar, RIS, atau operasi lain. Cakupan penuh performance gate master
  §26 tetap `not-started`.
- Tidak ada perubahan signature publik, envelope JSON, atau
  `CONTRACT_VERSION`; token normal mempertahankan perilaku deterministik yang
  sudah diuji oleh test existing.
