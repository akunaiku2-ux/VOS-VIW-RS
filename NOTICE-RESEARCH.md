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

## Data pihak ketiga (rencana M4, `T3-02`)

- **Natural Earth 110m countries** — Public Domain / CC0-1.0 (wajib, RES-HC-06).
  Akan disederhanakan menjadi `research/assets/world_110m_cc0.json` (< 150 KB) dengan kode
  ISO 3166-1 alpha-2/alpha-3. Keputusan: ADR-0204. *Belum ditambahkan pada M0.*

## Data layanan eksternal (rencana M4, `T3-14`/`T3-16`)

- OpenAlex, Crossref, Unpaywall: hanya dipanggil atas permintaan pengguna. Tidak ada
  kunci API yang disimpan di repositori (RES-HC-13). Ketentuan penggunaan masing-masing
  penyedia tetap berlaku bagi pengguna.
