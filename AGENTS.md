# AGENTS.md — Indeks Agen

Dokumen ini hanya indeks pendek. Instruksi lengkap berada di dokumen pemiliknya:

- **AGENT-CORE**: [`AGENTS-CORE.md`](AGENTS-CORE.md) — seluruh engine Rust (`rust/**`),
  kontrak (`docs/contracts/**`), ADR core `docs/adr/0001-0099*.md`, workflow
  `.github/workflows/ci-rust.yml` dan `.github/workflows/ci-ffi-check.yml`.
- **AGENT-UI**: `AGENTS-UI.md` (milik AGENT-UI) — `windows/**`, `app-android/**`,
  `docs/ui-inventory.md`, `docs/design-system.md`, ADR UI `docs/adr/0100-0199*.md`.

Aturan utama lintas agen:

1. Zero overlap file. Jangan mengubah file milik agen lain; buat issue
   `handoff:core-to-ui` / `handoff:ui-to-core`.
2. Seluruh build/test Rust hanya di GitHub Actions (nol kompilasi lokal).
3. Jangan merge PR dari branch sesi aktif Arena; berhenti tepat sebelum merge
   dan minta pengguna menekan Continue.
4. Prompt ulung AGENT-CORE tersimpan verbatim di
   [`docs/prompts/PROMPT-AGENT-CORE.md`](docs/prompts/PROMPT-AGENT-CORE.md)
   (salinan identik di `PROMPT-AGENT-CORE.md`).
5. Objek GitHub yang dibagi antar agen, komentar issue, body PR, dan label,
   jangan ditimpa tanpa dua hal, id yang sudah terbukti milik sendiri, jangan
   diambil dari daftar yang urutan hasilnya tidak Anda pastikan, dan salinan
   isi lama yang tersimpan sebelum `PATCH`. Riwayat revisi REST tidak mengembalikan
   teks yang hilang.

## README & aset visual

README utama dan SVG animasi di `.github/assets/` dirawat oleh skill
[`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md).
Muat dan nilai skill tersebut **sebelum menyelesaikan tugas atau PR apa pun**,
setiap kali membaca atau mengedit repo ini. Aturan utamanya:

1. Evaluasi matriks pemicu skill (MUST UPDATE vs SKIP). Bila terpicu, commit
   pembaruan README dan SVG terdampak pada PR yang sama; bila tidak, catat
   `README: N/A (<alasan>)` di ringkasan PR.
2. Jaga fingerprint yang terkunci di skill - dialek Melayu Medan,
   bukan bahasa Indonesia ditaburi slang Jakarta, dan bukan nada promosi. README
   dibuka dengan sapaan, "Woi bujang, cak lah ko tengok ini dulu...", bukan
   perkenalan produk. Penanda dialek (`ko`, `gada`, `tak ado`, `reti`, `cak lah`,
   `dah`, `belom`, `kek`, `ni`/`tu`, `mari`, `kalok`, `jan`) wajib kelihatan di
   tiap blok suara; kontraksi dan prokitik tetap dipakai, konjungsi tulis serta
   pasif `di-...-kan` berantai dicabut. `python3
   .agents/skills/repo-readme/tools/gaya.py` wajib skor >= 0.60, temuan 0, dan
   tanpa blok yang gada penanda Medan. Motif folio-constellation, grid gerak
   bersetara, dan palet Okabe-Ito tetap.3. **Empat larangan keras, tanpa pengecualian.** Nol kata ganti `aku` (juga
   `akulah`, `akupun`, `diriku`, `saya`, `kami`) di prosa README maupun di teks
   SVG, dan nol `awak` karena di Medan kata itu bisa berarti saya atau kamu;
   pakai `kita`, `kelen`, atau kalimat tanpa subjek, `kau` hanya sesekali. Nol
   titik dua `:` di kalimat manusia. Nol makian kasar, vulgar, rasisme, SARA, dan
   penghinaan personal, sekeras apa pun nadanya. Nol pula kalimat pengatur
   suasana, personifikasi alat, dan penutup aforisme. Nada lama surat nokturnal,
   narrator `aku/kamu`, dan gaya v3.1 yang masih menyisakan kiasan sudah dicabut
   pemilik produk (skill v3.0, v3.1, dan v3.2) dan jangan dipulihkan. Slang tidak
   masuk ke blok perintah, tabel, angka, atau teks legal.
4. Verifikasi setiap angka dan klaim dari kode, CI, atau dokumen pada commit
   yang sama. Nol screenshot, nol video, nol GIF, nol emoji dekoratif.
5. Nol perubahan pada kode aplikasi, skrip build, logika keamanan, workflow
   signing, dan GitHub Secrets. Path yang boleh disentuh hanya `README.md`,
   `.github/assets/*.svg`, skill ini, pointer bagian ini, dan
   `.github/workflows/readme-guard.yml`.

Workflow `.github/workflows/readme-guard.yml` memvalidasi 1 sampai 4 di CI,
dengan langkah keras untuk aset rusak dan peringatan advisory untuk suara.
