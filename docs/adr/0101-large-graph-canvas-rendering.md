# ADR-0101: Strategi Rendering Kanvas Graf Besar (10k–50k node)

- Status: accepted
- Tanggal: 2026-12-24

## Konteks

Kanvas Windows (dan Android) harus tetap responsif pada 10.000–50.000+
node (master §5.9): target ≥60 FPS pada 10k node, ≥30 FPS saat bergerak
pada 50k node dengan LOD. Framework yang dipilih (ADR-0100) me-render
via `egui::Painter` (CPU tessellated), bukan GPU instancing mentah.
Engine menyediakan data lewat `BibSnaEngine` (`AnalysisBundle`:
posisi, klaster, metrik) dan `bibsna-render` (KDE grid, label
placement); UI tidak boleh membuat widget per node.

## Opsi

1. **Widget per node** (ditolak): 50k widget = 50k layout/draw call;
   tidak skalabel, melanggar master §5.9.
2. **Flat viewport buffers + culling + LOD** (dipilih): satu
   `allocate_response` untuk seluruh kanvas; per frame hanya node/edge
   di dalam viewport yang digambar; LOD mengatur anggaran edge/label.
3. **GPU instancing penuh** (ditunda): performa terbaik, tetapi
   memerlukan wgpu/shader sendiri dan menunda M1. Jalur migrasi
   dicatat di ADR-0100.

## Keputusan

Pipeline kanvas (`windows/src/ui/canvas_view.rs`, Android
`ui/canvas/`):

1. **Data datar**: `positions: Vec<(f64,f64)>`, `clusters: Vec<u32>`,
   ukuran/warna per node, pasangan indeks edge + bobot. Tidak ada
   objek widget per node; buffer diunggah ulang hanya saat data
   berubah (pan/zoom hanya mengubah transform kamera).
2. **Kamera**: satu modul transformasi dunia↔layar (zoom di titik
   kursor, batas zoom, `Ctrl+0` reset) dengan test round-trip.
3. **Culling spasial**: grid seragam atas posisi dunia; per frame
   hanya sel yang beririsan viewport yang digambar. Hit-test hover
   memakai grid yang sama (toleransi ≥6 px layar; titik bertumpuk
   memilih yang tergambar paling atas).
4. **LOD tiga tingkat** (jauh/menengah/dekat): anggaran edge teratas,
   label terpenting saja saat jauh; panah/kurva hanya saat dekat.
   LOD menyembunyikan tampilan, bukan data — status bar menulis
   "menampilkan X dari Y edge".
5. **Label**: prioritas seleksi → hover → hasil cari → metrik
   tertinggi; penempatan greedy tanpa tabrakan via
   `bibsna-render::place_labels` (quadtree/AABB), posisi stabil saat
   pan; slider `Labels` mengatur kepadatan; label panjang dielipsis
   dengan teks penuh di tooltip.
6. **Heatmap**: grid KDE dari `bibsna-render::density_grid` digambar
   sebagai rect berwarna (Viridis/Plasma/VOS Classic LUT 256);
   di Android dirender sebagai bitmap yang di-cache dan diperbarui
   setelah gesture berhenti.
7. **Overlay diagnostik**: waktu frame + jumlah instance (Settings),
   untuk pengukuran fisik Lampiran F.

Anggaran kinerja diukur dua lapis (master §5.27): CI mengukur
logika CPU (culling, label, hit-test, pembuatan buffer) pada fixture
sintetis deterministik 500/2k/10k/50k node; waktu frame p50/p95 di
perangkat fisik (laptop GPU terintegrasi 8 GB sebagai acuan). Klaim
FPS hanya dari angka ukur aktual — runner CI tanpa GPU tidak
mewakili GPU pengguna.

## Konsekuensi

- `canvas_view.rs` memisahkan: `Camera` (math murni, teruji),
  `SpatialGrid` (culling/hit-test, teruji), `Lod` (anggaran),
  dan `draw()` (painter). Android memakai kelas kamera Kotlin yang
  setara (diuji unit).
- Bila benchmark fisik gagal mencapai target, migrasi ke wgpu
  instancing di belakang trait yang sama; reducer/bridge tidak berubah.

## Sumber yang diverifikasi (URL + tanggal)

- `docs/contracts/core-api-spec.md` §2 (facade `BibSnaEngine`),
  `docs/algorithms.md` §17 (KDE/label) — repo lokal, 2026-12-24.
- Master prompt §5.9–5.10, §5.27 — `docs/prompts/PROMPT-AGENT-UI.md`.
