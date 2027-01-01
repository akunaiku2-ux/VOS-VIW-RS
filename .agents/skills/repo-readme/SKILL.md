---
name: repo-readme
description: "Maintain the Biblionexa flagship README and its animated SVG assets. Use whenever a change touches anything README-visible: features, crates/modules, import formats, platforms, public commands, release tags, test counts, contracts, design tokens, or the README/SVG/skill/AGENTS/guard files themselves. Decides MUST UPDATE vs SKIP, re-verifies every fact from the repo, preserves the locked soulful voice fingerprint (epistolary letter, folio-constellation motif, aku/kamu), and ends with the guard checks."
license: Apache-2.0
metadata:
  version: "2.0"
---

# repo-readme — perawatan README flagship Biblionexa

README adalah permukaan publik repo. Skill ini menjaganya tetap benar dan
tetap hidup: setiap fakta bisa ditelusur ke kode/CI/dokumen pada commit yang
sama, dan suara penulisnya tidak pernah kembali menjadi formal-robotik.

## 1. Fingerprint terkunci repo ini (jangan diganti tanpa keputusan pemilik)

- **Layout Archetype: A. Epistolary / Intimate Letter.** Pembuka berupa surat
  pendek; seksi dipisah hairline `---`; tiap seksi didahului lead-in puitis
  satu baris; spesifikasi teknis yang tajam hidup di tabel, daftar perintah,
  dan `<details>` di bawahnya.
- **SVG Visual Motif: "Folio constellation".** Garis buku tulis (ruling
  lines) + konstelasi node sitasi terhubung hairline + bookmark ribbon kecil.
  Hero tanpa bingkai persegi. Motif ini domain-native (folio riset +
  jaringan sitasi) dan tidak boleh diganti motif generik repo lain.
- **Palet (dari `windows/src/theme/palette.rs`, maks. 5 hex/SVG):**
  Light bg `#FFFFFF`, surface `#F7F8FA`, teks `#1A1D21`, aksen `#0072B2`.
  Dark base `#121417`, surface `#1B1E23`, teks `#F2F4F6`, aksen `#56B4E9`.
  Edge bersama `#6B747E`.
- **Voice Persona: penjaga yang begadang.** `aku` (Biblionexa) menyapa
  `kamu` (peneliti). Bucin terkendali: devosi berarti mengingat, mencatat,
  tidak membuang diam-diam. Melankolis pelan; dramatis hanya bila earned.
  Satu protect-list seam berlaku: pola suara di bagian ini adalah kanon —
  strip anti-slop tidak boleh meratakannya (bila bertabrakan, laporkan,
  jangan sunting diam-diam).
- **Jangkar metafora domain (lulus swap-test — rusak bila nama proyek
  diganti):**
  1. Audit screening → "tidak ada keputusan yang dibuang diam-diam".
  2. Dedup berlapis → sumber yang datang dua kali disapa sekali.
  3. Lokal tanpa telemetri → data tidur di perangkatmu; jaringan hanya
     dibuka atas permintaanmu.
  4. Jaringan sitasi/SNA → karya yang tak bertemu di rak akhirnya saling
     menyapa di satu peta.
  5. Penolakan `.sav` typed → yang belum bisa kubaca, kubilang terus terang.
- **Contoh DO (pertahankan pola ini):**
  - DO: "Sumber yang datang dua kali kusapa sekali — dedup berlapis
    mencatatnya, supaya tidak ada yang terhitung dua kali."
  - DO: "File `.sav` belum bisa kubaca. Kutolak dengan pesan yang jelas;
    aku tidak berpura-pura mengerti."
  - DO: "Datamu tetap di komputermu. Jaringan hanya kubuka saat kamu
    sendiri yang memintanya."
- **Contoh DON'T (selalu tolak):**
  - DON'T: "Biblionexa menghadirkan pengalaman tanpa batas menjelajahi lautan
    literatur." (tumpukan cliché)
  - DON'T: "Hal ini memungkinkanmu untuk melakukan analisis yang mana
    hasilnya dapat..." (rantai calque)
  - DON'T: "Kami dengan bangga mempersembahkan mesin bibliometrik kelas
    dunia yang revolusioner." (korporat + buzzword)

## 2. Matriks pemicu: MUST UPDATE vs SKIP

Nilai setiap perubahan terhadap tabel ini sebelum commit. Catat hasilnya di
pesan commit dan ringkasan PR sebagai `README: Updated (<seksi>)` atau
`README: N/A (<alasan singkat>)`.

| Perubahan | Keputusan | Yang diperbarui |
| --- | --- | --- |
| Fitur/mekanisme pengguna terlihat berubah (modul, format impor/ekspor, platform, pipeline) | MUST UPDATE | README §Fitur; SVG bila bentuk berubah (arch/flow) |
| Crate/workspace ditambah, dipindah, atau dihapus | MUST UPDATE | README §singkasan & §Arsitektur (hitung crate, node) |
| Perintah publik berubah (test, build, CI yang dikutip) | MUST UPDATE | README §Mulai cepat, §Pemeriksaan |
| Tag/rilis resmi terbaru berubah | MUST UPDATE | README §Rilis (badge release dinamis, tak perlu disentuh) |
| Jumlah `#[test]` berubah | MUST UPDATE | README §Mutu (angka per workspace) |
| Versi kontrak API (inti/research) berubah | MUST UPDATE | README §Arsitektur / alert kontrak |
| Token palet berubah di `palette.rs` | MUST UPDATE | Regenerasi keenam SVG; cek kontras ulang |
| Path dokumen yang ditautkan README berubah | MUST UPDATE | Semua tautan README |
| Refactor internal, rename privat, komentar, formatting | SKIP | `README: N/A (internal)` |
| Bug fix yang memulihkan perilaku terdokumentasi | SKIP | `README: N/A (bug fix dokumentasi)` — kecuali menutup batasan yang tertulis di README |
| Test-only, tweak piksel UI, bump patch dependensi tanpa syarat berubah, cache CI, draf WIP | SKIP | `README: N/A (<alasan>)` |
| File tugas ini sendiri berubah | MUST UPDATE (self-check) | Jalankan §6 penuh |

Ragu? Bila pengguna repo bisa melihat perubahannya dari luar, pilih
MUST UPDATE.

## 3. Fakta dan sumber kebenarannya (claim ledger)

Verifikasi dengan perintah, bukan ingatan. Klasifikasi internal tiap klaim:
**Verified** (terbukti di repo), **Attributed** (menurut dokumen repo —
sebutkan sumbernya bila klaimnya kuat), **Qualified** (beri syarat/batas
di dekat klaimnya).

| Klaim | Sumber |
| --- | --- |
| Jumlah crate | `ls rust/crates research/crates` |
| Jumlah tes per workspace | `grep -r '#\[test\]' --include='*.rs' <dir> \| wc -l` per `rust/`, `research/`, `windows/` |
| Format impor & batas | `research/crates/res-tabular/src/lib.rs` (`import_bytes`, `MAX_*`) |
| Fitur inti (parsing, NLP, SNA, render, FFI) | `docs/contracts/core-api-spec.md`, kode `rust/crates/bibsna-*` |
| Perintah CI | File di `.github/workflows/` (baca `run:` apa adanya) |
| Rilis & tag | `gh release list`, `git ls-remote --tags origin` |
| Palet warna | `windows/src/theme/palette.rs`, `docs/design-system.md` |
| Perilaku jaringan/privasi | `windows/README-PORTABLE.txt` |
| Versi kontrak | `docs/contracts/core-api-spec.md` (inti), `docs/contracts/research-v1.1-api-spec.md` (research) |

## 4. Aturan aset SVG (`.github/assets/`)

Suite wajib berpasangan dark/light: `hero`, `arch`, `flow` × `-dark`/`-light`.
Di README selalu lewat `<picture>` + `prefers-color-scheme`; fragmen
`#gh-dark-mode-only` dilarang.

- Satu blok `<style>`, animasi hanya CSS `@keyframes`. Dilarang: JavaScript,
  atribut `on*`, SMIL `<animate*>`, `foreignObject`, referensi eksternal
  (`@import`, `url()` non-local, `href` http). Wajib
  `@media (prefers-reduced-motion: reduce)` yang mematikan animasi; frame
  statis harus terbaca lengkap.
- Maks. 5 hex unik/berkas, maks. 80 KB (target ≤ 25–40 KB), diagram ≤ 9
  node, grid 4px, padding teks ≥ 16px, kontras teks ≥ 4.5:1, huruf di-escape
  XML (`&amp;` dst.). Lebar teks diverifikasi konservatif; bila ada renderer,
  ukur dengan font yang lebih lebar dari system-ui (DejaVu) — muat di DejaVu
  aman di browser.
- Hero micro-line boleh puitis (maks. ~10 kata, domain-native, tidak
  mengulang paragraf pembuka).
- Generator ad-hoc tinggal di `/tmp`; yang masuk repo hanya SVG hasil.

## 5. Aturan teks README (suara + ketajaman)

**Zona suara** (puitis/bucin/melankolis hidup di sini): micro-line hero,
paragraf pembuka surat, lead-in satu baris tiap seksi, caption SVG,
pengantar `<details>`, nada batasan, kalimat penutup.
**Zona tajam** (fakta 100% persis, boleh ditempel-mentah): perintah, blok
kode, tabel spesifikasi/format/modul, target platform/SDK, jaminan
keamanan/privasi, teks lisensi/legal.

- Bahasa Indonesia non-formal: `aku`/`kamu`, kalimat bervariasi (panjang
  mengalir lalu jatuh pendek), ruang untuk sunyi. Dilarang calque
  penerjemah: "yang mana", "di mana" sebagai kata ganti-relatif calque,
  "hal ini memungkinkan", "selanjutnya, perlu dicatat bahwa",
  "secara keseluruhan", "tidak hanya itu", "dengan demikian",
  "merupakan sebuah solusi", inflasi kopula ("berfungsi sebagai" untuk
  "adalah").
- Dilarang cliché gombal: "di era digital yang serba cepat", "lautan/
  samudra kode", "bintang penuntun di kegelapan", "simfoni sempurna",
  "pengalaman tanpa batas", "pelukan hangat teknologi", "bukan sekadar
  aplikasi, melainkan...", "perjalanan panjang yang penuh makna",
  "dibangun dengan penuh cinta dan dedikasi", "tempat di mana teknologi
  bertemu seni", "setia menemani setiap langkahmu", seru bertumpuk
  (`!!!`), rima dipaksa, melodrama template.
- Dilarang buzzword Inggris: blazingly fast, seamless, revolutionary,
  cutting-edge, sleek, premium, next-gen, effortless, game-changing,
  robust, delve, tapestry, modern (sebagai pujian kosong).
- Em-dash hemat (judul + beberapa titik earned, bukan tiap kalimat).
  Hindari triad retoris tiga adjektiva dan penutup ringkasan robotik.
  Paragraf prosa tidak boleh diduplikasi ke kotak SVG.
- Maks. 5 badge `flat-square`; maks. 1–2 GitHub Alerts yang earned; nol
  screenshot/video/GIF/emoji dekoratif (target 0 emoji).
- Rubrik 5 dimensi (×10): Soul & Authentic Emotion, Project-Specific
  Metaphor Fit, Natural Non-Formal Flow, Technical Accuracy &
  Scanability, Structural & Visual Distinctiveness. Wajib ≥ 38/50,
  target ≥ 40/50; < 35/50 revisi wajib. Laporkan skor apa adanya.
  Uji baca-keras: bila satu baris terdengar kaku/terjemahan/memalukan
  dibacakan tengah malam, potong atau lunakkan.

## 6. Alur kerja & validasi (sama dengan guard CI)

1. Nilai pemicu (§2); tulis `README: Updated (...)` / `README: N/A (...)`.
2. Verifikasi fakta (§3) untuk semua klaim yang disentuh.
3. SVG dulu bila bentuk berubah, lalu README. Jangan edit file sama
   secara paralel.
4. Validasi hard — wajib lolos:
   - SVG: XML well-formed, ≤ 80 KB, ≤ 5 hex, `prefers-reduced-motion`
     bila ada `@keyframes`, tanpa `<script>`, `<animate`, `foreignObject`,
     atribut `on*`, dan referensi eksternal apa pun.
   - README: tiap `<picture>` dark punya sumber light + `<img>` fallback;
     badge ≤ 5; fragmen `#gh-*-mode-only` absen; embed
     `.mp4/.mov/.webm/.gif` (dan screenshot `.png/.jpg`) absen; emoji
     dekoratif absen; daftar larangan §5 absen; semua tautan & anchor
     relatif hidup.
5. Advisory (tidak memblokir): kesegaran angka tes vs grep live; orphan
   asset; peringatan high-signal-paths berubah tanpa README di PR yang sama.
6. Commit hanya path yang diizinkan: `README.md`, `.github/assets/*.svg`,
   skill ini, pointer `AGENTS.md`, `.github/workflows/readme-guard.yml`.

## 7. Anti-pattern yang harus ditolak

- Screenshot, GIF demo, video, mockup perangkat, placeholder "coming soon".
- Badge wall ≥ 10, hit counter, typing-effect, banner gelombang,
  gradien ungu-pink/neon, matrix rain, emoji memantul, glow terminal.
- Diagram generik tanpa motif folio repo ini; node > 9; warna > 5;
  teks tak terverifikasi lebarnya.
- Klaim format/fitur tanpa membaca kode dispatch-nya; angka dari ingatan.
- Prosa formal birokratis yang mengorbankan suara `aku/kamu` — atau
  sebaliknya puisi yang mengaburkan perintah/angka/legal.
