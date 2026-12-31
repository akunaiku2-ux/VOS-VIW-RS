# AGENT-RESEARCH — Kontrak Ekstensi untuk Layar UI (Tier 2 & Tier 3)

**Status:** Draft kontrak. Menjawab `handoff:ui-to-research` (Issue #7).
**Versi:** `research-contract-v0.2.0` (kontrak aktif: listener progres dan kode error di FFI). Sisa rancangan v0.2.0 (skema, tabel, byte payload, penamaan hash) belum terbit.
**Owner:** AGENT-RESEARCH. Dibaca oleh AGENT-UI.
**Aturan:** setiap bagian di bawah diberi status. `Terimplementasi` berarti ada kode dan test di `research/`. `Rancangan` berarti belum ada di kode dan belum boleh dipakai UI sebagai "siap". Bukti CI ditautkan di komentar Issue #7.

---

## 1. Skema parameter per modul (rancangan v0.2.0)

Status: **Rancangan.** Belum ada di kode.

Setiap modul memiliki satu skema deklaratif (JSON Schema draft 2020-12 subset). UI membangun form tanpa logika khusus per modul.

Bentuk satu parameter:

```json
{
  "module_id": "T3-09",
  "contract": "0.2.0",
  "params": [
    {
      "name": "effect_measure",
      "type": "enum",
      "values": ["MD", "SMD", "OR", "RR", "ZCOR"],
      "default": "SMD",
      "unit": null,
      "label": { "en": "Effect measure", "id": "Ukuran efek" },
      "help": { "en": "Scale used to pool studies.", "id": "Skala yang dipakai untuk menggabungkan studi." }
    },
    {
      "name": "tau2_method",
      "type": "enum",
      "values": ["DL", "REML"],
      "default": "REML",
      "label": { "en": "Tau² estimator", "id": "Estimator tau²" }
    }
  ]
}
```

Aturan:
- Paritas label: setiap `label` dan `help` wajib memiliki `en` dan `id`.
- `type` ∈ `integer`, `number`, `boolean`, `string`, `enum`.
- Rentang (`minimum`, `maximum`) dan `unit` (mis. `"mm"`, `"DPI"`, `"%"`) wajib disebut bila berlaku.
- `seed: u64` eksplisit wajib untuk setiap modul stokastik (ADD-HC-08).

## 2. Output tabel (rancangan v0.2.0)

Status: **Rancangan.**

```json
{
  "module_id": "T3-09",
  "contract": "0.2.0",
  "columns": [
    { "name": "study_id", "type": "string", "unit": null },
    { "name": "effect", "type": "number", "unit": "log-odds" },
    { "name": "ci_low", "type": "number", "unit": "log-odds" }
  ],
  "rows": [
    { "id": "paper:8f3a…", "values": ["Smith 2020", 0.42, 0.11] }
  ],
  "page": { "offset": 0, "limit": 500, "total": 1234 }
}
```

- ID baris stabil: berasal dari ID DB (`paper:`, `node:`), tidak pernah dari indeks urutan.
- Batas: `limit` maksimal 500 baris per halaman. Hasil lebih besar wajib dipaginasi.
- Kolom bertipe tetap; tipe `number` memakai `f64` dan `NaN` dilarang di output (ditulis `null`).

## 3. Artefak render

### 3.1 Format per artefak

| Artefak | Modul | SVG | PNG | PDF | Status |
| --- | --- | --- | --- | --- | --- |
| PRISMA 2020 flow | T2-06 | viewBox 1200×980 | 72–600 DPI | vektor | **Terimplementasi** (`res-slr::prisma::export_png` / `export_pdf`, `res-svg::render`) |
| RoB traffic-light | T2-09 | ya | — | — | **Terimplementasi** SVG (`res-slr::appraisal::traffic_light_svg`) |
| RoB summary bar | T2-09 | ya | — | — | **Terimplementasi** SVG (`res-slr::appraisal::summary_bar_svg`) |
| Forest plot | T3-10 | ya | — | — | **Terimplementasi** SVG (`res-meta::plot::forest_svg`, data dari `res-meta::bias::forest_rows`) |
| Funnel plot | T3-10 | ya | — | — | **Terimplementasi** SVG (`res-meta::plot::funnel_svg`, data dari `res-meta::bias::funnel`) |
| MCA, Dendrogram, World Map (T3-02), dan modul T3-01..T3-08, T3-13, T3-15 lainnya | T3-01..T3-15 | ya (lihat `docs/research-audit.md` §4) | — | — | **Terimplementasi** di `res-viz-adv` (SVG). Catatan: legenda belum diverifikasi secara visual. |
| Sankey, Thematic Evolution, Historiograph, RPYS, Dual-Map, Timeline | T3-01..T3-15 | ya | — | — | **Modul ada di `res-viz-adv`**; status per modul di `docs/research-audit.md` §4 |
| Word Cloud | T3-15 | — | — | — | **Lihat `docs/research-audit.md` §4** |

- **SVG** adalah format utama.
- **PNG** hanya pada DPI tetap: `72..=600`. Piksel = viewBox × DPI / 96. Metadata `pHYs` ditulis dari DPI.
- **PDF** adalah vektor (`svg2pdf`). Teks membutuhkan font sistem; bila tidak ada font, teks tidak tampil.

### 3.2 Cara pengambilan artefak

**Keputusan:** byte dalam payload, bukan path file.

- Untuk SVG dan PNG hingga 16 MiB, artefak dikembalikan sebagai `bytes` di payload FFI.
- Untuk artefak lebih besar (PNG 600 DPI, ZIP), engine menulis ke direktori yang diberikan pemanggil (`output_dir`) dan mengembalikan path. UI tidak boleh menebak path.
- Status: **Rancangan.** Mekanisme byte-payload dan batas 16 MiB belum ada di `res-ffi`.

### 3.3 Penamaan file deterministik

Rancangan: `{module_id}-{hash12}.{ext}`, dengan `hash12` = 12 karakter pertama SHA-256 dari (`module_id` + versi kontrak + parameter kanonis + `seed`).

Status: **Rancangan.** Belum ada fungsi SHA-256 di `res-model`. Hash yang ada saat ini hanya untuk `res-slr::package` (manifest), belum untuk penamaan artefak.

## 4. Progres dan pembatalan

Status: **Terimplementasi sebagian.**

Model yang berlaku: `res_model::CancellationToken` (bendera bersama, `checkpoint()`), dan callback progres `&mut dyn FnMut(f64)` yang nilainya dijepit ke `0.0..=1.0` (`res_model::clamp_progress`). Model ini tidak memakai tipe bernama `ProgressCallback`; rancangan v0.2.0 akan menambahkannya.

Operasi yang **sudah** menerima token dan progres:
- `res-slr::prisma::export_pdf`, `export_png`
- `res-svg::render::svg_to_pdf`, `svg_to_png` (cek pembatalan sebelum dan sesudah tiap tahap)
- Active learning (T2-03, `res-slr::active`): token dan progres.
- LDA dan NMF (T3-11): `res-corpus::topics::{lda_observed, nmf_observed}` dan facade `ResearchEngine::topic_model_*` (progres per iterasi/sweep, token per iterasi).
- CA, MCA, PCA, MDS (T3-03): `*_observed` di `res-viz-adv` (token dan progres per sweep Jacobi; belum diekspos ke facade).
- Leave-one-out (T3-10): `res-meta::bias::leave_one_out_observed` (token dan progres per studi).

Operasi yang **belum** memiliki token dan progres:
- Bootstrap (T3-10): belum diimplementasi.
- ZIP export (T2-10, `res-slr::package::build_package`): belum menerima token.
- Enrichment provider (T3-14): facade `res-core` melakukan pengambilan HTTP hanya saat dipanggil eksplisit — `openalex_fetch`, `crossref_fetch`, `crossref_xml_fetch` (unixref XML dengan penjaga RES-HC-11), dan `unpaywall_fetch`, semuanya lewat pipeline tervalidasi (pin DNS, TLS, retry, rate limit, cache `res_cache_kv`); `openalex_request_plan` tetap tersedia untuk perencanaan offline.

Event progres ke UI (throttle sekitar 250 ms) tersedia di FFI sejak v0.2.0 melalui `ProgressListener` (`res_topic_model_with_progress`). Operasi lain belum diekspos.

## 5. Kesalahan terstruktur

Status: **Terimplementasi sebagian.** Setiap crate memiliki enum error dengan pesan Display berbahasa Inggris, dan pesan tidak memuat rahasia (tidak ada token API atau path lengkap).

Rancangan kode tetap (`code`) untuk pemetaan UI EN/ID:

| `code` | Sumber | Makna |
| --- | --- | --- |
| `invalid_input` | `SlrError::InvalidInput`, `MetaError::InvalidInput` | Input melanggar prasyarat |
| `prisma_balance` | `SlrError::PrismaBalance` | Persamaan PRISMA (RES-HC-09) tidak seimbang |
| `boolean_syntax` | `SlrError::BooleanSyntax` | Sintaks Boolean salah; menyertakan posisi karakter |
| `numeric` | `MetaError::Numeric` | Kegagalan numerik (nilai tidak hingga) |
| `render` | `SvgError::Render` | Kegagalan parse atau render SVG/PDF/PNG |
| `invalid_dpi` | `SvgError::InvalidDpi` | DPI di luar 72..=600 |
| `too_large` | `SvgError::TooLarge` | Melebihi anggaran piksel |
| `cancelled` | `SvgError::Cancelled` | Dibatalkan pengguna |

Status: **sebagian di FFI v0.2.0.** `FfiError` memiliki `InvalidInput` (`invalid_input`) dan `Cancelled` (`cancelled`). Kode lain dalam tabel belum dapat dijangkau dari FFI karena belum ada ekspornya.

## 6. Konsumsi netral

Status: **Terimplementasi sebagian.**

- DTO input: `res_model::ResearchPaper` (id, title, year, doi, authors, source, abstract, references). Validasi: `id` tidak kosong, `year` ∈ `1000..=3000`.
- Data masuk dari core melalui JSON analisis, JSON VOSviewer, dan daftar paper. Permintaan Issue #7 merujuk "`core-api-spec.md` §9.1"; di dokumen itu §9 adalah *Rendering & export* dan tidak memiliki subbagian §9.1 yang membahas input data. Mohon AGENT-UI atau AGENT-CORE mengonfirmasi rujukan yang benar.
- UI **tidak perlu** mengetahui detail internal crate `research/**`. UI hanya memanggil facade `res-core` (setelah `research-ready-v1.0.0`) dan membaca DTO serta payload di bagian ini.

## 7. Prioritas dan batas yang diakui

Sesuai Issue #7, blok pertama adalah form T2-06 (PRISMA) dan T3 Forest/Funnel.

- **PRISMA (T2-06):** artefak SVG/PDF/PNG sudah ada. Skema parameter dan tabel input belum.
- **Forest/Funnel (T3-10):** data dan SVG sudah ada (`res-meta::plot`).

Batas yang harus diketahui UI:
- `ResearchEngine` facade tersedia sejak M4 (`res-core`). Sampai `research-ready-v1.0.0` (belum dibuat, menunggu konfirmasi kontrak), UI tidak memiliki dependensi ke `research/**`.
- Teks di PDF/PNG bergantung pada font sistem.
- PNG 600 DPI pada kanvas 1200×980 sekitar 46 juta piksel (sekitar 184 MB RGBA). Ini di bawah batas `64 M` piksel, tetapi wajib lewat jalur file (§3.2).

## 8. Yang belum dikerjakan

Semua item rancangan v0.2.0 di atas (skema, tabel, byte-payload, penamaan hash, `ProgressCallback`, kode `code`) akan diterbitkan sebagai `research-contract-v0.2.0` setelah dikerjakan dan lulus CI. Sampai itu, UI harus menganggap semua bagian berstatus **Rancangan** sebagai belum tersedia.
