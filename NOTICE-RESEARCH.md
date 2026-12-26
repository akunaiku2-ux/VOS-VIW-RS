# NOTICE — AGENT-RESEARCH (`research/`)

## Lisensi kode

Seluruh crate di `research/crates/*` berlisensi **Apache-2.0** (lihat `LICENSE` di root).
Kode ditulis dari nol (clean-room). Tidak ada kode GPL-3.0 / AGPL-3.0 yang disalin.
Metodologi (PRISMA 2020, RoB 2, DerSimonian–Laird, REML, Egger, Begg & Mazumdar, RPYS,
Dual-Map Overlay, Historiograph) diimplementasikan dari deskripsi matematis publik
pada makalah asli, bukan dari salinan perangkat lunak pihak ketiga.

## Dependensi pihak ketiga

Seluruh dependensi memakai lisensi permisif yang di-allow oleh `research/deny.toml`
(MIT, Apache-2.0, BSD, ISC, MPL-2.0, Zlib, Unicode-3.0, CC0-1.0, CDLA-Permissive-2.0).
Versi dikunci di `research/Cargo.lock`.

## Data pihak ketiga

- **Natural Earth 110m countries** (Natural Earth 4.1.0) — Public Domain / CC0-1.0 (wajib, RES-HC-06).
  Diambil dari paket npm `world-atlas@2.0.2` (berkas `countries-110m.json`, pembungkus ISC; lisensi
  teks di `research/assets/world_110m_cc0.LICENSE.txt`). Disimpan sebagai
  `research/assets/world_110m_cc0.json` (112.890 byte, < 150 KB) dan di-embed ke biner melalui
  `include_str!` pada `res-viz-adv`. Keputusan: ADR-0204.
- **Kode ISO 3166-1 alpha-2 dan alpha-3** setiap geometri (`properties.iso_a2`, `properties.iso_a3`)
  dipetakan dari ID numerik memakai tabel `codes.json` paket npm `i18n-iso-countries@7.14.0`
  (lisensi MIT). Pengecualian yang didokumentasikan: **N. Cyprus**, **Somaliland**, dan **Kosovo**
  tidak memiliki kode ISO 3166-1 dan diberi nilai `null`.

## Data layanan eksternal (rencana M4, `T3-14`/`T3-16`)

- OpenAlex, Crossref, Unpaywall: hanya dipanggil atas permintaan pengguna. Tidak ada
  kunci API yang disimpan di repositori (RES-HC-13). Ketentuan penggunaan masing-masing
  penyedia tetap berlaku bagi pengguna.
