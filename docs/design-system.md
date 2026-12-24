# Design System — Biblionexa UI

Sumber kebenaran token visual Biblionexa (Windows + Android).
Komponen **dilarang** memakai hex langsung — hanya token semantik di
bawah. Implementasi: `windows/src/theme/palette.rs` +
`windows/src/theme/colormaps.rs`; Android `ui/theme/`.

## Mode tampilan

| Mode | Fungsi |
|---|---|
| Light *Publication Canvas* | Kerja siang dan pratinjau cetak |
| Dark *Analysis Studio* | Eksplorasi lama; default bila sistem gelap |
| *Paper-White* canvas | Latar kanvas putih murni untuk ekspor, lepas dari tema UI |
| Pure AMOLED (Android) | Latar hitam murni |

## Token semantik (minimum master §4.5)

`bg/base`, `bg/surface`, `bg/raised`, `border/subtle`, `border/strong`,
`text/primary`, `text/secondary`, `text/disabled`, `accent`,
`on-accent`, `focus-ring`, `success`, `warning`, `danger`, `info`,
`canvas/bg`, `canvas/edge`, `canvas/edge-highlight`, `canvas/label`,
`canvas/label-halo`, `canvas/selection`, `canvas/dimmed`.

Nilai awal (Light): `bg/base #FFFFFF`, `bg/surface #F7F8FA`,
`bg/raised #FFFFFF`, `border/subtle #E1E4E8`, `border/strong #9AA3AD`,
`text/primary #1A1D21`, `text/secondary #5B6470`,
`text/disabled #9AA3AD`, `accent #0072B2` (Okabe-Ito blue),
`on-accent #FFFFFF`, `focus-ring #0072B2`, `success #009E73`,
`warning #E69F00`, `danger #D55E00`, `info #56B4E9`,
`canvas/bg #FFFFFF`, `canvas/edge #8A94A0`,
`canvas/edge-highlight #0072B2`, `canvas/label #1A1D21`,
`canvas/label-halo #FFFFFF`, `canvas/selection #E69F00`,
`canvas/dimmed #C8CDD2`. Dark memakai pasangan terang yang sama
dengan latar gelap (`bg/base #121417`, `text/primary #F2F4F6`,
dst. — lihat `palette.rs`). Uji kontras otomatis (`palette.rs`
tests) menegaskan teks normal ≥ 4.5:1 dan elemen penting ≥ 3:1
untuk setiap pasangan pada setiap mode. Status tidak pernah
disampaikan hanya dengan warna.

## Palet data

**Okabe-Ito (default klaster):** `#E69F00`, `#56B4E9`, `#009E73`,
`#F0E442`, `#0072B2`, `#D55E00`, `#CC79A7`, `#000000`.

- Di latar gelap, hitam diganti abu terang; di latar terang, kuning
  diberi garis tepi.
- Klaster ke-9+: variasi terang/gelap + bentuk node (lingkaran,
  kotak, segitiga, belah ketupat) + nomor klaster — jangan mengulang
  warna polos.
- Urutan warna mengikuti ukuran klaster (terbesar = C1), stabil
  selama parameter klaster tidak berubah. Warna per klaster dapat
  diganti pengguna dan disimpan di proyek.

**Tableau (alternatif):** `#4E79A7`, `#F28E2B`, `#E15759`, `#76B7B2`,
`#59A14F`, `#EDC948`, `#B07AA1`, `#FF9DA7`, `#9C755F`, `#BAB0AC`.
Catatan: tidak sepenuhnya aman buta warna.

**Viridis (default sekuensial):** interpolasi `#440154` → `#482878`
→ `#3E4989` → `#31688E` → `#26828E` → `#1F9E89` → `#35B779` →
`#6DCD59` → `#B4DE2C` → `#FDE725`. LUT 256 entri di
`colormaps.rs`; uji: entri pertama/terakhir benar, luminans naik
monoton.

**Plasma:** `#0D0887`, `#46039F`, `#7201A8`, `#9C179E`, `#BD3786`,
`#D8576B`, `#ED7953`, `#FB9F3A`, `#FDCA26`, `#F0F921`.

**VOS Classic:** gradasi biru → hijau → kuning (merah untuk ujung
density); ditandai kurang ramah buta warna dibanding Viridis.

## Tipografi, ruang, bentuk, gerak

- Font UI: font bawaan framework (lihat `NOTICE-UI.md` — font OFL
  terpisah belum disertakan, dinyatakan jujur). Angka/kode: font
  mono bawaan. Angka pada tabel/KPI/slider/status memakai
  `tabular-nums` (atau mono) dan rata kanan di tabel.
- Skala desktop: 11 (keterangan), 12 (tabel), 13 (isi), 15 (judul
  panel), 20 (judul layar), 28 (KPI). Tidak ada teks fungsional di
  bawah 11 px logis.
- Grid jarak 4 px: `4, 8, 12, 16, 24, 32`. Radius: 4 (input),
  8 (kartu), 12 (dialog). Kedalaman via tonal layering + garis
  tipis, bukan bayangan besar.
- Gerak UI 120–220 ms; kamera kanvas 250–450 ms ease-in-out.
  Hormati pengaturan "kurangi animasi" sistem.

## Checklist anti-AI-slop (master §4.8)

- Tidak ada hero raksasa, gradasi dekoratif, efek kaca, atau kilau.
- Tidak semua hal dibungkus kartu; data padat sebagai tabel.
- Satu warna aksen; warna jenuh dicadangkan untuk data.
- Label tombol berupa kata kerja spesifik ("Jalankan Layout").
- Kondisi kosong menjelaskan langkah berikutnya, tanpa ilustrasi
  generik.
- Tidak ada angka hias atau grafik tanpa sumbu dan satuan.

## Komponen dasar

Setiap komponen mendefinisikan keadaan: normal, hover, fokus,
ditekan, nonaktif, memuat, error.

`Button` (primer, sekunder, teks, berbahaya), `IconButton` (wajib
tooltip), `SegmentedControl`, `Select`, `Slider + input angka`,
`Toggle`, `TextField`, `SearchField`, `Tabs`, `Table` virtual,
`KpiCard`, `Banner`, `Toast`, `Dialog`, `Drawer`, `ProgressBar`,
`Badge` (Exact/Approx/Portable/Data Contoh), `EmptyState`,
`ErrorPanel`. Setiap slider numerik wajib punya input angka
berdampingan, batas min/maks, dan tombol kembali ke default.
