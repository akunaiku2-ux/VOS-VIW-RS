# NOTICE-UI — Pemberitahuan Lisensi Lapisan UI Biblionexa

Lapisan UI (AGENT-UI) dilisensikan **Apache-2.0**, sama seperti engine
core (`NOTICE-CORE.md`). Dokumen ini mencatat seluruh dependensi,
font, dan ikon yang dipakai `windows/` dan `app-android/`, beserta
status verifikasinya. Versi yang dipatok dicatat di
`docs/adr/0102-toolchain-and-versions.md` (tanggal verifikasi
2026-12-24).

## Dependensi Windows (`windows/Cargo.toml`)

| Crate | Versi | Lisensi | Keterangan |
|---|---|---|---|
| `bibsna-core` (+ `bibsna-model`, `bibsna-ingest`, `bibsna-nlp`, `bibsna-netgen`, `bibsna-algo`, `bibsna-stats`, `bibsna-render`) | 1.0.0 (path `../rust/crates/*`) | Apache-2.0 | Engine Biblionexa (AGENT-CORE). Lihat `NOTICE-CORE.md`. |
| `egui` / `eframe` | 0.38.1 | MIT / Apache-2.0 | Framework GUI immediate-mode Pure Rust (dipilih di ADR-0100). Terverifikasi ada di GitHub `emilk/egui` (rilis 0.38.1, 2026-12-15). |
| `rfd` | 0.18.0 | MIT / Apache-2.0 | Dialog file native (Windows Win32). Terverifikasi di GitHub `PolyMeilex/rfd` (0.18.0, 2026-11-07). |
| `serde` / `serde_json` | 1.0 | MIT / Apache-2.0 | Serialisasi proyek & JSON. |
| `winresource` (build-dep) | 0.1 | MIT | Ikon + VERSIONINFO Windows. |

Tidak ada crate `wry`, `tao`, `tauri`, `slint`, atau `webview2` pada
graf dependensi `windows/` (ditegakkan `ci-windows.yml` via
`cargo tree`). Tidak ada Java/Kotlin/JVM/Electron/WebView2.

## Dependensi Android (`app-android/gradle/libs.versions.toml`)

| Artefak | Versi | Lisensi | Keterangan |
|---|---|---|---|
| `androidx.compose.material3:material3` | 1.5.0 | Apache-2.0 | Material 3 Expressive (UI-HC-05). Versi mengikuti master prompt (stabil 18 Nov 2026); resolusi Maven diverifikasi CI (sandbox tidak dapat mengakses Maven). |
| `androidx.activity:activity-compose` | 1.9.3 | Apache-2.0 | Entry Compose. |
| `androidx.core:core-ktx` | 1.13.1 | Apache-2.0 | Core AndroidX. |
| `androidx.lifecycle:lifecycle-runtime-ktx` | 2.8.7 | Apache-2.0 | Lifecycle. |
| `org.jetbrains.kotlinx:kotlinx-coroutines-android` | 1.8.1 | Apache-2.0 | Dispatcher latar untuk FFI. |
| `net.java.dev.jna:jna` | 5.14.0 | Apache-2.0 | Runtime UniFFI Kotlin (dibangkitkan CI dari `bibsna-ffi`). |
| `uniffi` (Rust, `bibsna-ffi`) | 0.32.2 | MPL-2.0 | Batas FFI (AGENT-CORE, ADR-0012). |

Nol `androidx.compose.material.*` selain `material3` dan `icons`
(ditegakkan `ci-android-arm64.yml` via grep + `:app:dependencies`).

## Font

- **Windows**: font bawaan `egui`/`eframe` (font embedded framework)
  dipakai pada M1. Font OFL terpisah (Inter / Plus Jakarta Sans +
  JetBrains Mono, sesuai master §4.7) **belum disertakan**: file font
  tidak dapat diunduh dari sandbox (host font tidak tercantum dalam
  daftar akses) dan tidak ada font yang dikarang/dikomit. Status ini
  dinyatakan jujur di ADR-0102; penambahan font OFL + teks lisensinya
  adalah pekerjaan lanjutan yang tidak memblokir CI.
- **Android**: font sistem Android (Roboto) via Material 3. Tidak ada
  font kustom yang dikomit.

## Ikon

- **Windows**: ikon aplikasi `windows/assets/app.ico` dibangkitkan
  secara prosedural (bentuk geometris sederhana, tanpa aset pihak
  ketiga) — lihat skrip pembangkit di riwayat commit. Ikon UI memakai
  glif teks/vektor bawaan framework; emoji tidak dipakai sebagai ikon.
- **Android**: ikon vektor Material (`Icons.*` dari
  `material3`/`icons`) berlisensi Apache-2.0. Tidak ada aset ikon
  pihak ketiga.

## Clean-room

Tidak ada kode, aset, ikon, teks UI, nilai token, atau struktur file
yang disalin dari repo GPL-3.0/AGPL-3.0 mana pun (termasuk
`RookieEnough/Orion-Store`). Audit visual konseptual hanya mengamati
perilaku/hierarki dari tangkapan layar dan README, dengan temuan
ditulis ulang memakai kata-kata sendiri (master §4.2). Repo MIT
(`neesjanvaneck/VOSviewer-Online`) hanya dipakai sebagai rujukan
pola tata letak; tidak ada kode yang disalin.

## Atribusi

- Biblionexa adalah proyek independen, bukan produk resmi VOSviewer,
  Gephi, CiteSpace, maupun Bibliometrix. Nama pihak ketiga hanya
  dipakai deskriptif untuk kompatibilitas format.
- Brand produk: **Biblionexa** (`io.biblionexa.desktop`;
  Android `io.biblionexa.android`) — ADR-0001.
