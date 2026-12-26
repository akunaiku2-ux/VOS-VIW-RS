# ADR-0205 — Facade `ResearchEngine`, registry job, dan batas FFI

**Status:** Accepted (M4) · **Owner:** AGENT-RESEARCH

## Konteks
Modul M4 (korpus, topic model, disambiguasi, report) harus terhubung ke satu facade
(`res-core`) dan diekspos ke Android dan Windows lewat `res-ffi`. Operasi berat harus bisa
dibatalkan dan melaporkan progres, tanpa mengunci UI dan tanpa panic lolos ke Kotlin.

## Keputusan
1. **Token dimiliki pemanggil.** `JobRegistry::start_with(token)` menerima token dari luar.
   Pembatalan lewat token mana pun (clone) atau lewat `cancel_job` berlaku sama. Operasi
   facade berjalan sinkron dalam satu thread; pembatalan lintas-thread memakai clone token.
2. **Progres lewat registry.** Setiap job menyimpan progres terakhir (dijepit ke `0..=1`, NaN
   menjadi `0`). Event diteruskan hanya jika lolos `ProgressThrottle` (150–250 ms, default 250 ms);
   nilai akhir `1.0` selalu dikirim saat sukses.
3. **Job selalu dibersihkan.** `run_job` menghapus job dari registry sebelum kembali, baik
   sukses, gagal, maupun dibatalkan.
4. **Callback progres sebagai `&mut dyn FnMut(f64)`.** Bukan channel dan bukan thread,
   sehingga tetap deterministik dan dapat diuji tanpa waktu nyata.
5. **FFI sinkron dan berbasis JSON.** Payload kompleks dikirim sebagai JSON `String`
   (maks. 16 MiB). Setiap ekspor dibungkus `catch_unwind` → `FfiError::Panic`.
6. **HTTP di luar crate.** `res-corpus` hanya merencanakan permintaan OpenAlex. Pengambilan
   HTTP dilakukan caller, sehingga guard SSRF/redirect RES-HC-11 wajib dipasang di sisi
   klien tersebut sebelum fitur itu dirilis.

## Konsekuensi
- Progres belum sampai ke UI di v0.1.0; listener menunggu kontrak v0.2.0.
- Operasi CA, PCA, MDS, MCA, leave-one-out memiliki varian `_observed` dengan token, tetapi belum
  diekspos ke facade.
- `res-core` bergantung pada `res-corpus`. Varian error `Model(ModelError)` ditambahkan di
  `res-viz-adv` dan `res-meta` agar pembatalan terlihat sebagai `Cancelled`.
