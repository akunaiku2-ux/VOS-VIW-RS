# Audit M6 — polish dan checklist §8.2 (AGENT-UI)

Basis: `main` @ `8dd64a1` (PR #112). Status tiap butir: **terbukti** (ada bukti yang bisa
diperiksa ulang), **sebagian**, atau **belum**. Bukti yang tidak bisa diverifikasi dari
sandbox ditandai terpisah.

## 1. Kondisi kosong, memuat, dan error per layar

Sumber: `windows/src/ui/app.rs`. "Memuat" berarti job latar berjalan; banner
`busy_banner` menampilkan spinner dan tombol batal di layar yang memulai job.

| Layar | Kosong | Memuat | Error | Catatan |
| :--- | :--- | :--- | :--- | :--- |
| Import | ya (`common.empty`, `drop.hint`) | ya (banner) | sebagian (status bar: `error.read`, `drop.unsupported`) | Tidak ada panel error khusus. |
| Map Builder | ya (`builder.no_papers`) | ya (banner) | ya (`builder.thesaurus_error`) | |
| Canvas | ya (`canvas.empty`) | ya (banner) | ya (`canvas.failed`, `canvas.unreachable`) | |
| Inspector (layar) | ya (`inspector.empty`, `inspector.no_selection`) | tidak relevan | tidak relevan | Data sinkron dari peta. |
| Export | ya (`exp.empty`) | ya (banner) | sebagian (status bar) | |
| Data Table | ya (`table.empty`) | tidak relevan | tidak relevan | Data sinkron. |
| Stats | ya (`stats.empty`) | ya (banner) | sebagian | |
| Settings | tidak relevan | tidak relevan | sebagian (dialog folder data, `dataprob.*`) | Tidak ada data yang dimuat. |
| Projects | ya (`projects.empty`) | ya (banner) | ya (`projects.failed`) | |

Kesimpulan: butir ini **sebagian**. Error yang sekarang hanya tampil di status bar
belum punya panel error per layar. Itu pekerjaan berikutnya.

## 2. Checklist §8.2

- [x] **Nol Material 2.** Dicek dengan grep di `app-android` (tidak ada `com.google.android.material` selain Material 3).
- [x] **Nol cleartext HTTP global.** `AndroidManifest.xml`: `usesCleartextTraffic="false"`.
- [x] **Nol Kotlin/WebView2 di `windows/`.** Job `Territory and purity guards` di `ci-windows.yml`.
- [x] **Nol mock data di kode rilis.** Guard CI `No todo!/unimplemented!/mock in shipped code`.
- [x] **Tidak ada secret di repo.** Pindai `git grep` untuk pola kunci privat dan token: bersih.
- [x] **ProGuard keep rules JNA/UniFFI.** `app-android/app/proguard-rules.pro`.
- [ ] **APK release benar-benar memanggil engine.** Belum: butuh uji pada perangkat atau instrumentasi. Ini masuk Lampiran F.
- [ ] **Nol GPL/AGPL di dependensi.** Sebagian: `cargo-deny` berjalan di CI untuk Rust. Dependensi Gradle belum diaudit lisensinya di sini.
- [x] **WCAG ≥ 4.5:1.** Tes `text_contrast_at_least_4_5` dan `status_and_secondary_text_contrast_at_least_4_5` (`theme/palette.rs`) untuk teks utama, teks sekunder, aksen, dan warna status. Pasangan UI lain belum diuji satu per satu.
- [ ] **`tabular-nums`.** Sebagian: egui 0.38.1 tidak punya API fitur OpenType (diperiksa pada sumber crate). Angka penting memakai `theme::numeric` (font monospace, lebar digit tetap): kolom Year dan Citations di tabel, nilai inspector (derajat, PageRank, klaster), dan KPI Stats.
- [x] **Parity i18n EN/ID.** Tes `i18n_parity_en_id` dan `--self-check` (`i18n_parity`).
- [ ] **Tidak ada string tampil yang ditulis langsung di kode.** Sebagian. Judul job sudah lewat i18n (`job_title`, PR #116), dan label internal dipisah dari tampilan. Yang masih literal: nama bahasa (endonim, sengaja tidak diterjemahkan), merek "Biblionexa", dan beberapa teks di layar yang belum diaudit baris per baris.
- [ ] **Semua aksi panjang punya progres dan batal.** Sebagian: setiap job punya tombol batal dan banner. Progres berupa spinner, bukan persentase.
- [ ] **Semua layar punya kondisi kosong, memuat, dan error.** Sebagian, lihat tabel di atas.
- [ ] **`NOTICE-UI.md` lengkap.** Berkas ada (77 baris). Kelengkapannya belum diaudit terhadap seluruh dependensi.

## 3. Yang tidak bisa diverifikasi dari sandbox

- Output `llvm-readelf` untuk gate 16 KB. Unduhan artifact dan log GitHub diblokir oleh allowlist jaringan sandbox.
- Perilaku pada perangkat (Lampiran F): tidak dijalankan atas permintaan pengguna.
