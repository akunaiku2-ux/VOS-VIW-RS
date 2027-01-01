---
name: repo-readme
description: "Maintain the Biblionexa flagship README and its animated SVG assets. Use whenever a change touches anything README-visible: features, crates/modules, import formats, platforms, public commands, release tags, test counts, the frozen 1.1.0 contract, design tokens, or the README/SVG/AGENTS pointer/guard files themselves. Decides MUST UPDATE vs SKIP, re-verifies every fact from the repo, enforces the dark/light animated SVG suite rules, and ends with the guard checks."
license: Apache-2.0
metadata:
  version: "1.0"
---

# repo-readme — perawatan README flagship Biblionexa

README adalah permukaan publik repo. Skill ini menjaganya tetap benar:
setiap fakta di README dan di SVG harus bisa ditelusur ke kode, CI, atau
dokumen repo pada commit yang sama.

Prinsip pengikat:

- **The visual shows; the README tells.** SVG menunjukkan bentuk (pipeline,
  arsitektur). Teks README memberi fakta yang tidak terlihat di gambar
  (batas, versi, perintah). Jangan menulis paragraf yang menduplikasi SVG.
- **Nol fabrikasi.** Fitur, format, perintah, versi, angka, dan warna hanya
  boleh berasal dari pemeriksaan repo (lihat §4). Jika tidak bisa
  diverifikasi, jangan tulis.
- **Bahasa Indonesia.** README, teks SVG, dan alt text memakai Bahasa
  Indonesia (konvensi CHANGELOG dan catatan rilis repo), register formal
  teknis yang netral.

## 1. Pemicu: MUST UPDATE vs SKIP

Nilai setiap perubahan terhadap tabel ini sebelum commit.

| Perubahan | Keputusan | Yang diperbarui |
| --- | --- | --- |
| Fitur pengguna terlihat berubah (modul, format impor/ekspor, platform, pipeline SLR) | MUST UPDATE | README §Fitur; SVG bila bentuk berubah (hero tidak, arch/flow ya) |
| Crate/workspace ditambah, dipindah, atau dihapus di `rust/`, `research/`, `windows/`, `app-android/` | MUST UPDATE | README §Ringkasan (hitung crate), §Arsitektur bila node berubah |
| Perintah publik berubah (test, build, CI yang dikutip README) | MUST UPDATE | README §Mulai cepat, §Pemeriksaan |
| Tag/rilis baru menjadi rilis resmi terbaru | MUST UPDATE | README §Rilis; badge release bersifat dinamis, tidak perlu disentuh |
| Jumlah `#[test]` berubah | MUST UPDATE | README §Mutu (angka per workspace) |
| Kontrak API research berubah versi | MUST UPDATE | README §Ringkasan + `[!NOTE]`; SVG tidak menyebut versi kontrak |
| Token palet berubah di `windows/src/theme/palette.rs` | MUST UPDATE | Regenerasi keenam SVG dari token baru; cek kontras ulang |
| Path dokumen yang ditautkan README dipindah/dihapus | MUST UPDATE | Semua tautan di README |
| Refactor internal tanpa perubahan permukaan (nama fungsi privat, urutan internal, optimisasi) | SKIP | Cukup catat satu baris "repo-readme: SKIP — <alasan>" di deskripsi commit/PR |
| Perubahan CI internal yang tidak mengubah perintah/perilaku publik | SKIP | Sama seperti di atas |
| Perbaikan bug yang tidak mengubah perilaku terlihat | SKIP | Sama seperti di atas |
| Repo sendiri yang diubah skill ini (README/SVG/skill/pointer/guard) | MUST UPDATE (self-check) | Jalankan §6 penuh sebelum commit |

Jika ragu antara MUST UPDATE dan SKIP, pilih MUST UPDATE bila perubahan
tersebut bisa dibaca oleh pengguna repo dari luar (halaman repo, rilis,
perintah, format file, perilaku jaringan).

## 2. Fakta dan sumber kebenarannya

Verifikasi selalu dengan perintah, bukan ingatan:

| Klaim | Sumber |
| --- | --- |
| Jumlah crate | `ls rust/crates research/crates` |
| Jumlah tes per workspace | `grep -r '#\[test\]' --include='*.rs' <dir> \| wc -l` per `rust/`, `research/`, `windows/` |
| Format impor & batas | `research/crates/res-tabular/src/lib.rs` (`import_bytes`, `MAX_SOURCE_BYTES`, `MAX_ROWS`, `MAX_COLS`) |
| Perintah CI | File di `.github/workflows/` (baca `run:` apa adanya) |
| Rilis & tag | `gh release list`, `git ls-remote --tags origin` |
| Palet warna | `windows/src/theme/palette.rs` dan `docs/design-system.md` |
| Perilaku jaringan/privasi | `windows/README-PORTABLE.txt` |
| Versi kontrak | `docs/contracts/research-v1.1-api-spec.md` |

## 3. Aturan aset SVG (`.github/assets/`)

Suite wajib berpasangan dark/light untuk `hero`, `arch`, `flow`:

- File: `hero-dark.svg`/`hero-light.svg`, `arch-dark.svg`/`arch-light.svg`,
  `flow-dark.svg`/`flow-light.svg`. Di README selalu lewat `<picture>` dengan
  `media="(prefers-color-scheme: dark)"` dan `srcset` pasangan. Fragmen
  `#gh-dark-mode-only` / `#gh-light-mode-only` dilarang.
- Warna hanya dari token repo: light bg `#FFFFFF`, surface `#F7F8FA`, teks
  `#1A1D21`, aksen `#0072B2`; dark base `#121417`, surface `#1B1E23`, teks
  `#F2F4F6`, aksen `#56B4E9`; edge bersama `#6B747E`. Maksimal 5 hex unik per
  berkas (bg, surface, edge, text, accent). Maksimal 80 KB per berkas.
- Animasi hanya CSS `@keyframes` di satu blok `<style>`: dash flow, pulse
  kedatangan, bead, breathe. Dilarang: JavaScript, SMIL (`<animate>`),
  `foreignObject`, referensi eksternal (font, gambar, stylesheet).
  Setiap SVG beranimasi wajib memuat blok
  `@media (prefers-reduced-motion: reduce)` yang mematikan animasi; frame
  statis harus tetap terbaca lengkap tanpa gerakan.
- Diagram arsitektur maks. 9 node. Grid 4px. Kontras teks terhadap bg dan
  surface ≥ 4.5:1. Lebar teks diverifikasi konservatif (faktor ≥ 0.62 untuk
  sans, 0.66 bold, 0.60 mono dari ukuran font) dan, bila tersedia renderer
  dengan font, diukur dengan font yang lebih lebar dari system-ui
  (mis. DejaVu) — teks yang muat di DejaVu aman di browser.
- Generator bersifat ad-hoc di `/tmp`; yang masuk repo hanya SVG hasil.
  Jangan commit skrip generator, dan jangan run dari dalam working tree.

## 4. Aturan teks README

- Maksimal 5 badge `img.shields.io` bermakna, gaya `flat-square`. Nol
  screenshot, video, GIF, dan emoji dekoratif (target: 0 emoji).
- Maksimal 1–2 GitHub Alerts; pakai hanya bila informasinya earned
  (mis. kontrak dibekukan). Referensi padat pembaca masuk `<details>`.
- Dilarang: pembuka "Welcome to", pola "It's not just X, it's Y",
  buzzword kosong — blazingly fast, seamless, revolutionary, cutting-edge,
  sleek, premium, next-gen, powerful, effortless, robust, game-changing,
  AI-powered (kecuali harfiah), serta daftar tiga adjektiva marketing.
  Em-dash secukupnya (judul dan pemisah wajar; bukan setiap kalimat).
- Skor anti-slop (rubrik 5 dimensi × 10: Directness, Rhythm, Trust,
  Authenticity, Density) wajib ≥ 38/50, target ≥ 42/50. Skor < 35/50:
  revisi wajib sebelum commit. Laporkan skor apa adanya.
- Panjang kalimat bervariasi. Angka, nama file, dan nama perintah selalu
  dieja eksplisit lebih baik daripada kata sifat ("200.000 baris",
  bukan "ribuan baris").

## 5. Alur kerja perubahan

1. Nilai pemicu (§1). Tulis keputusan MUST UPDATE/SKIP di commit/PR.
2. Verifikasi fakta baru (§2) untuk semua klaim yang akan disentuh.
3. Ubah SVG dulu bila bentuk berubah, lalu README. Jangan edit file yang
   sama secara paralel.
4. Jalankan validasi §6. Perbaiki semua kegagalan hard.
5. Commit path yang diizinkan saja: `README.md`, `.github/assets/*.svg`,
   skill ini, pointer `AGENTS.md`, `.github/workflows/readme-guard.yml`.
   Perubahan kode aplikasi di luar pekerjaan ini adalah pelanggaran scope.

## 6. Validasi sebelum commit (sama dengan guard CI)

Hard (wajib lolos):

- Keenam SVG ada, XML well-formed, ≤ 80 KB, ≤ 5 hex unik, memuat
  `prefers-reduced-motion`, tanpa `<script>`, `<animate>`,
  `foreignObject`, dan tanpa `url(...)` eksternal.
- README memuat `<picture>` dark+light yang menunjuk file yang ada;
  badge ≤ 5; fragmen `#gh-*-mode-only` absen; tidak ada embed
  `.gif`/`.png`/`.jpg`/`.mp4`/`.webm` pada image markdown; tidak ada
  emoji dekoratif (blok U+1F300–U+1FAFF); buzzword §4 absen.
- Semua tautan relatif README menunjuk file yang ada.

Advisory (peringatan, tidak memblokir, exit 0) — tapi tetap perbaiki bila
memang salah:

- Angka tes di README §Mutu dibandingkan dengan grep live per workspace.
- Setiap SVG di `.github/assets/` direferensikan dari README.

## 7. Anti-pattern yang harus ditolak

- Screenshot aplikasi, GIF demo, video, mockup, placeholder "coming soon".
- Badge wall ≥ 10, hit counter, typing-effect, banner gelombang,
  gradien ungu-pink/neon, efek matrix, emoji memantul.
- Diagram hasil generate tanpa verifikasi node ≤ 9, warna ≤ 5, dan
  lebar teks.
- Klaim "mendukung format X" tanpa membaca dispatch impor di kode.
- Angka tes dari ingatan alih-alih grep.
