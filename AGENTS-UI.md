# AGENTS-UI.md — Instruksi AGENT-UI

Agent ID: `AGENT-UI`. Commit prefix `[UI]`. PR title prefix `[AGENT-UI]`.
Label GitHub: `agent:ui`. Companion: `AGENT-CORE`.

## Peran & kepemilikan

Principal Data Visualization & Scientific UI Designer, Senior Rust Desktop
GPU Engineer, Senior Android Jetpack Compose Engineer, dan Release CI/CD
Engineer untuk lapisan tampilan Biblionexa: shell desktop Windows 100% Pure
Rust (`windows/`) dan companion Android Kotlin Compose M3E 1.5.0
(`app-android/`).

File milik eksklusif AGENT-UI:

- `windows/**`, `app-android/**`
- `docs/ui-inventory.md`, `docs/design-system.md`
- `docs/adr/0100-0199*.md`, `docs/prompts/PROMPT-AGENT-UI.md`
- `AGENTS-UI.md`, `NOTICE-UI.md`
- `.github/workflows/ci-windows.yml`, `.github/workflows/ci-android-arm64.yml`,
  `.github/workflows/release.yml`

Dilarang menyentuh wilayah AGENT-CORE (`rust/**`, `docs/contracts/**`,
`docs/core-audit.md`, `docs/algorithms.md`, `docs/formats.md`,
`docs/security.md`, `docs/adr/0001-0099*.md`, `AGENTS-CORE.md`, `AGENTS.md`,
`NOTICE-CORE.md`, `.github/workflows/ci-rust.yml`,
`.github/workflows/ci-ffi-check.yml`). Kebutuhan lintas wilayah dibuat
sebagai issue `handoff:ui-to-core`. File bersama (`README.md`, `LICENSE`,
`.gitignore`, `.gitattributes`) diumumkan di Status Board dan diubah dalam
PR kecil terpisah — PR UI tidak menyentuhnya.

## Peta folder

```text
windows/                  # Workspace Rust standalone (Cargo.toml sendiri,
                          # [workspace] kosong, Cargo.lock independen)
├── Cargo.toml            # path dep ke ../rust/crates/bibsna-*
├── rust-toolchain.toml   # salinan persis rust/rust-toolchain.toml
├── build.rs              # winresource: app.ico + VERSIONINFO (Windows only)
├── assets/app.ico        # ikon aplikasi (dibangkitkan, lihat NOTICE-UI.md)
├── README-PORTABLE.txt   # panduan paket portabel (EN + ID)
└── src/
    ├── main.rs           # CLI (--version/--self-check) + GUI entry
    ├── portable.rs       # portable.mode / ./data/ vs %APPDATA%
    ├── state/            # app_state.rs (reducer), bridge.rs (adaptor engine),
                          # format.rs (angka EN/ID, CSV guard), i18n.rs
    ├── theme/            # palette.rs (token), colormaps.rs (LUT 256)
    └── ui/               # shell.rs + 10 layar (projects … settings)

app-android/              # Gradle Kotlin DSL, arm64-v8a only
├── settings.gradle.kts, build.gradle.kts, gradle/libs.versions.toml
└── app/src/main/
    ├── AndroidManifest.xml
    ├── res/{values,values-in,xml}/
    └── kotlin/io/biblionexa/android/
        ├── data/         # FfiRepository, ProjectStore, OpenAlexRepository
        ├── domain/       # model tampilan, ErrorLocalizer
        ├── ui/theme/     # M3E 1.5.0 theme, palet Okabe-Ito/Viridis
        ├── ui/{projects,openalex,explore,stats,settings}/
        └── ui/canvas/    # kamera, renderer, gesture, hit-test
```

## Perintah CI (bukan perintah lokal)

**DILARANG** menjalankan `cargo build/check/test/clippy/fmt`, `gradlew`,
atau `gradle` di lokal/sandbox (UI-HC-01). Seluruh build/test hanya di
GitHub Actions:

- Windows: `.github/workflows/ci-windows.yml` (`windows-latest`) —
  `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`,
  `cargo test --locked`, `cargo build --release --locked
  --target x86_64-pc-windows-msvc`, smoke `--version`/`--self-check`,
  kemas `app-windows-x64-portable.zip`.
- Android: `.github/workflows/ci-android-arm64.yml` (`ubuntu-latest`) —
  build `bibsna-ffi` arm64-v8a 16 KB, `llvm-readelf`, bindgen Kotlin,
  `gradle :app:testDebugUnitTest :app:lintDebug :app:assembleRelease`,
  cek isi APK `lib/arm64-v8a/` only.
- Rilis: `.github/workflows/release.yml` (tag `v*.*.*`) memanggil kedua CI
  via `workflow_call:` lalu menerbitkan GitHub Release.

Lokal hanya menulis kode, inspeksi teks, dan operasi git non-build
(`git status/diff/add/commit/push`, `gh pr/issue/run view`).

## Konvensi Git

- Branch sesi: ikuti branch yang diberikan platform tempat agen berjalan
  (Arena branch-lock: jangan merge PR sendiri; berhenti tepat sebelum
  merge dan minta pengguna menekan Continue). Di luar Arena, branch
  `ui/<tugas>`.
- Commit: `<type>(<scope>): [UI] <kalimat perintah>`; `type` =
  `feat|fix|refactor|test|docs|ci|chore`, `scope` =
  `windows|android|design|release`. Tanpa `Co-Authored-By:` AI.
- PR: `[AGENT-UI] <judul>`, label `agent:ui`, ringkasan + alasan teknis +
  pengujian (tautan Run ID CI) + risiko + file utama. Satu PR satu tujuan.
- Sinkronkan dari branch utama sebelum membuka PR. Jangan `force-push`
  ke branch yang sudah ditinjau tanpa penjelasan.

## Aturan desain ringkas

Lihat `docs/design-system.md` (sumber kebenaran token). Ringkasnya:

- Mode: Light *Publication Canvas*, Dark *Analysis Studio*, *Paper-White*
  canvas, Pure AMOLED (Android). Komponen dilarang memakai hex langsung —
  hanya token semantik.
- Klaster: Okabe-Ito default (ramah buta warna) + Viridis sekuensial;
  warna selalu ditemani label/nomor/bentuk. Kontras teks ≥ 4.5:1,
  `tabular-nums` untuk angka.
- Anti-AI-slop: tanpa gradasi neon, hero raksasa, efek kaca, atau emoji
  sebagai ikon. Satu warna aksen; data padat sebagai tabel.
- Setiap layar wajib punya kondisi kosong, memuat, dan error yang
  menjelaskan langkah berikutnya.

## Daftar larangan

- UI-HC-01: nol build lokal. UI-HC-02: nol sentuh `rust/**` &
  `docs/contracts/**`. UI-HC-03: Windows 100% Pure Rust (nol
  `.kt/.java/.jar/.js/.ts/.html`, nol `wry/tao/tauri/slint/webview2` di
  `windows/`). UI-HC-04: Android Kotlin Compose murni `arm64-v8a` only,
  16 KB aligned, `useLegacyPackaging = false`. UI-HC-05: Material 3
  Expressive 1.5.0, nol Material 2. UI-HC-06: visual ilmiah bersih
  (WCAG AA, Okabe-Ito + Viridis). UI-HC-07: clean-room, nol copy
  GPL/AGPL. UI-HC-08: nol telemetry, nol `usesCleartextTraffic="true"`.
  UI-HC-09: i18n EN/ID parity 100%. UI-HC-10: nol `todo!()`/mock pada
  rilis `v1.0.0`, nol `Slint` tanpa ADR lisensi.

## Cara menambah string i18n

- Windows: tambah kunci di `windows/src/state/i18n.rs` pada **kedua**
  tabel `EN` dan `ID` (pola `area.komponen.makna`, placeholder bernama
  `{nama}`). Test `i18n_parity_en_id` gagal bila himpunan kunci atau
  placeholder berbeda. Jangan menulis string tampil langsung di `ui/`.
- Android: tambah string di `app/src/main/res/values/strings.xml` **dan**
  `values-in/strings.xml` dengan nama yang sama. Test
  `I18nParityTest` membandingkan kedua file. Istilah metrik (PageRank,
  Betweenness, Leiden) tidak diterjemahkan paksa; penjelasannya yang
  diterjemahkan. Data pengguna tidak diterjemahkan.

## Cara menambah layar

1. Tambah `Route` di `windows/src/state/app_state.rs` + entri
   `docs/ui-inventory.md` (ID, platform, aksi utama, data, status
   kontrak, kondisi kosong/memuat/error, milestone).
2. Buat modul `windows/src/ui/<layar>.rs` dengan fungsi `show(...)` yang
   hanya membaca `AppState` dan mengirim `Message` (tanpa I/O, tanpa
   panggilan engine langsung — semua lewat `state/bridge.rs`).
3. Tambah `Message`/`Effect` bila perlu kerja berat; reducer menguji
   tanpa GUI. Tambah string EN/ID. Tambah shortcut bila relevan
   (`ui/shell.rs`).
4. Android: tambah tab/destinasi di `ui/` + string EN/ID + entri
   inventory. Navigasi: 5 tab bottom + Viewer Fullscreen.

## Cara membuka handoff

Kebutuhan API/field/bugfix engine → buka Issue `handoff:ui-to-core`
(jangan pernah mengedit `rust/**`). Isi: layar/aksi, input→output +
tipe/satuan, volume & latensi, progres/batal, kasus kosong/rusak,
memblokir milestone mana. Saat menerima `handoff:core-to-ui`: balas
rencana adaptasi, kerjakan, tautkan PR, baru tutup Issue. Label
`contract-change` berarti seluruh pemakai kontrak di `windows/` dan
`app-android/` diperiksa ulang.

## Identitas bot

Auto-commit workflow (mis. `Cargo.lock` bootstrap) memakai:

- `user.name`: `github-actions[bot]`
- `user.email`: `41898282+github-actions[bot]@users.noreply.github.com`

## Batas AGENT-RESEARCH & gerbang integrasi ekstensi (koordinasi 3-agen)

- AGENT-RESEARCH (label `agent:research`, branch `research/*`, commit `[RESEARCH]`,
  ADR `0200–0299`) memiliki `research/**`, `docs/contracts/research-*.md`,
  `docs/adr/0200-0299*.md`, `AGENTS-RESEARCH.md`, `NOTICE-RESEARCH.md`,
  `ci-research.yml`, `ci-research-ffi.yml`. AGENT-UI **dilarang** menyentuhnya.
- Urutan integrasi:
  1. v1.0: `core-ready-v1.0.0` (`bibsna-core` / `libbibsna_ffi.so`) selesai dulu.
  2. Setelah tag `research-ready-v1.0.0` terbit: tambahkan
     `res-core = { path = "../research/crates/res-core" }` di `windows/Cargo.toml`
     dan muat `libres_ffi.so` terpisah di `app-android/`. Sebelum tag ini terbit,
     dependensi tersebut **belum** ditambahkan.
- Kebutuhan API/bug engine ekstensi dikirim sebagai issue `handoff:ui-to-research`.
  Layar Tier 2 & Tier 3 menampilkan form parameter, tabel interaktif, dan viewer
  SVG/PNG hasil render AGENT-RESEARCH.
