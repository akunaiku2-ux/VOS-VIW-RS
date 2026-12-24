# ADR-0100: Pilihan Framework GUI Rust Windows (iced vs gpui vs egui/eframe)

- Status: accepted
- Tanggal: 2026-12-24

## Konteks

Aplikasi utama `windows/` wajib 100% Pure Rust (UI-HC-03): nol
Java/Kotlin/JVM/Electron/Tauri/WebView2. Master §1.6 memberi kebebasan
memilih framework GUI Pure Rust Windows dengan default `iced 0.14.x`
(MIT), alternatif `gpui 0.3.x` (Apache-2.0) dan `egui`/`eframe`.
Kebutuhan: workstation 3-pane 1440×900 (min 1024×640), canvas graf
interaktif 10k–50k node dengan LOD, tabel virtual besar, drag-and-drop
multi-file, dialog file native, keyboard shortcuts, dan CLI headless
(`--version`/`--self-check`) yang lulus di CI tanpa GPU.

## Opsi

| Kriteria (bobot master §4.4) | Bobot | iced 0.14.0 | gpui 0.3.x | egui/eframe 0.38.1 |
|---|---|---|---|---|
| Custom GPU canvas (instancing, shader) | 25 | Baik (canvas `Program` + `Geometry`, tapi bukan instancing mentah) | Sangat baik (GPU-native) | Cukup (painter CPU tessellated; mitigasi: viewport culling + LOD, ADR-0101) |
| Stabilitas API & dokumentasi | 20 | Sedang (API berubah antar minor; 0.14.0 rilis 2025-12-07) | Rendah (API internal Zed, berubah cepat) | Tinggi (immediate-mode stabil bertahun-tahun; 0.38.1 rilis 2026-12-15) |
| Teks: shaping, fallback, tabel besar | 15 | Baik | Baik | Baik (tabel virtual via `ScrollArea` + baris virtual; shaping bawaan) |
| Drag-and-drop, dialog, clipboard, IME | 15 | Baik (dialog via rfd terpisah) | Sedang | Baik (`dropped_files` eframe + rfd 0.18.0) |
| Aksesibilitas | 10 | Sedang | Sedang | Sedang (navigasi keyboard; pembaca layar terbatas — dinyatakan jujur) |
| Lisensi & kesehatan dependensi | 10 | MIT, sehat | Apache-2.0, sehat tapi terikat ekosistem Zed | MIT/Apache-2.0, sehat, tanpa WebView |
| Ukuran biner & waktu start | 5 | Kecil–sedang | Sedang | Kecil (diukur CI) |

## Keputusan

Memakai **`egui`/`eframe` 0.38.1** untuk `windows/`:

1. API immediate-mode paling stabil di antara opsi — risiko gagal
   kompilasi lintas versi paling rendah untuk kode yang ditulis tanpa
   build lokal (UI-HC-01), dan CI adalah satu-satunya pembukti.
2. `Painter` memberi kontrol penuh atas canvas (batching shape,
   culling per-viewport, LOD) tanpa menulis shader/wgpu sendiri.
3. Tabel virtual, slider+input angka, dialog, dan drag-and-drop
   tersedia sebagai primitif bawaan yang sesuai untuk UI ilmiah padat.
4. Pure Rust, nol WebView2/JVM; CLI headless diproses sebelum GUI
   dibuat sehingga smoke test CI tidak membuka jendela.

Spike pembuktian: scaffold M1 (`windows/` + `ci-windows.yml`) dibangun
di CI — hijau berarti framework ter-link dan `--self-check` lulus
headless. Kelemahan yang diterima: rendering CPU tessellated (bukan
GPU instancing) dan aksesibilitas pembaca layar terbatas. Jalan
keluar: bila benchmark fisik (Lampiran F) menunjukkan frame tidak
mencapai target pada 10k+ node, migrasi canvas ke lapisan `wgpu`
di belakang trait yang sama (ADR-0101) atau evaluasi ulang iced —
tanpa mengubah reducer/bridge.

## Konsekuensi

- `windows/Cargo.toml` mengunci `egui`/`eframe` 0.38.1; `Cargo.lock`
  independen dari `rust/Cargo.lock`.
- Seluruh layar memakai pola immediate-mode: `show()` membaca
  `AppState`, mengirim `Message`; kerja berat di thread pekerja via
  `bridge.rs` (master §5.4).
- Target FPS 60–120 (10k–50k node) **belum terverifikasi** sampai uji
  fisik; CI hanya mengukur logika CPU (culling, hit-test, buffer).

## Sumber yang diverifikasi (URL + tanggal)

- `https://api.github.com/repos/emilk/egui/releases` — 0.38.1
  (2026-12-15), diverifikasi 2026-12-24.
- `https://api.github.com/repos/iced-rs/iced/releases` — 0.14.0
  (2025-12-07), diverifikasi 2026-12-24.
- `https://api.github.com/repos/PolyMeilex/rfd/releases` — 0.18.0
  (2026-11-07), diverifikasi 2026-12-24.
