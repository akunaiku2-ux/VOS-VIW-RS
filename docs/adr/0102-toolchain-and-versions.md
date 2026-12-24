# ADR-0102: Toolchain dan Versi Terverifikasi

- Status: accepted
- Tanggal: 2026-12-24

## Konteks

Master prompt mewajibkan verifikasi ulang semua nomor versi pada
sumber resminya saat M0 dan mencatatnya di sini beserta tanggal
verifikasi. Sandbox agen hanya dapat mengakses `github.com`,
`api.github.com`, `codeload.github.com`, `registry.npmjs.org`,
`pypi.org`, dan `files.pythonhosted.org` — **Maven Central / Google
Maven / crates.io tidak tercapai dari sandbox**. Versi Rust/Android
yang hanya tersedia di Maven/crates.io oleh karena itu diverifikasi
melalui resolusi di GitHub Actions (yang memiliki akses penuh), dan
statusnya dinyatakan jujur di bawah.

## Keputusan

| Komponen | Versi dipatok | Sumber verifikasi | Tanggal |
|---|---|---|---|
| Rust toolchain | **1.100.1** (`rust/rust-toolchain.toml`, disalin persis ke `windows/rust-toolchain.toml`) | File repo `rust/rust-toolchain.toml` | 2026-12-24 |
| Engine contract | **1.0.0** (tag `core-ready-v1.0.0` terbit) | Status Board Issue #2 + `docs/contracts/*` | 2026-12-24 |
| Brand / applicationId | **Biblionexa** / `io.biblionexa.desktop` / `io.biblionexa.android` | ADR-0001 | 2026-12-24 |
| `egui` / `eframe` | **0.38.1** | GitHub API `emilk/egui` releases | 2026-12-24 |
| `iced` (dievaluasi, tidak dipakai) | 0.14.0 | GitHub API `iced-rs/iced` releases | 2026-12-24 |
| `rfd` | **0.18.0** | GitHub API `PolyMeilex/rfd` releases | 2026-12-24 |
| `cargo-ndk` | **4.1.2** | GitHub API `bbqsrc/cargo-ndk` releases | 2026-12-24 |
| Kotlin | **2.5.0** (rilis stabil; 2.5.20-Beta1 adalah prarilis) | GitHub API `JetBrains/kotlin` releases | 2026-12-24 |
| Gradle | **8.14.3** (dipakai CI via `gradle/actions/setup-gradle`; wrapper jar tidak dikomit karena tidak dapat diunduh dari sandbox). Dipilih karena Kotlin 2.5.0 mensyaratkan Gradle ≥ 8.14 (CI run `51622127528`: `Gradle Version Incompatible with Kotlin Gradle Plugin`). Gradle 9.9.4 tidak dipakai bersama AGP 8.7.3 (gagal). Tag `v8.14.3` terverifikasi via GitHub API | GitHub API `gradle/gradle` (`v8.14.3`, `v9.9.4`); CI sebagai bukti kompatibilitas | 2026-12-24 |
| Android Gradle Plugin | **8.9.1** | Kotlin 2.5.0 mensyaratkan AGP ≥ 8.8.2 (CI run `51623314110`: `Android Gradle Plugin Version Incompatible with Kotlin Gradle Plugin`). AGP 8.9.1 mensyaratkan Gradle ≥ 8.11.1; kompatibel dengan Gradle 8.14.3. Resolusi diverifikasi CI `ci-android-arm64.yml` | 2026-12-24 |
| `compileSdk` / `targetSdk` / `minSdk` | **37 / 35 / 26** | `compileSdk` 37 wajib oleh `material3 1.5.0` (CI `51626424451`: `checkReleaseAarMetadata` — 22 issues). `targetSdk` tetap 35 agar perilaku runtime stabil. Dipasang CI via `sdkmanager` (`platforms;android-37`; build-tools tetap 35.0.0 — AGP memilih build-tools sendiri) | 2026-12-24 |
| NDK | **27.2.12479018** (sesuai master §7.2) | Belum terverifikasi dari sandbox; dipasang CI via `sdkmanager` | 2026-12-24 |
| JDK | **17** (Temurin, sesuai master §7.2) | `actions/setup-java` di CI | 2026-12-24 |
| Material 3 Expressive | **1.5.0** (sesuai master §6.1; stabil 18 Nov 2026 menurut master) | Belum terverifikasi dari sandbox (Maven tak tercapai); resolusi + gate Material 2 diverifikasi CI | 2026-12-24 |
| UniFFI (Rust + bindgen) | **0.32.2** | `docs/contracts/uniffi-contract.md` + `rust/crates/bibsna-ffi/Cargo.toml` | 2026-12-24 |
| `serde` / `serde_json` | **1.0** | crates.io (resolusi CI; `Cargo.lock` windows dikomit setelah bootstrap CI) | 2026-12-24 |
| `winresource` (build-dep) | **0.1** | crates.io (resolusi CI) | 2026-12-24 |
| JNA (Android) | **5.14.0** | Maven (resolusi CI) | 2026-12-24 |

## Catatan kejujuran

- Baris bertanda "Belum terverifikasi dari sandbox" **bukan** klaim
  terverifikasi. Bukti verifikasinya adalah Run ID CI yang
  meresolusi versi tersebut (dicatat di PR). Bila CI gagal
  meresolusi, versi dikoreksi berdasarkan metadata Maven yang
  dicetak langkah discovery di `ci-android-arm64.yml`, lalu ADR ini
  diperbarui.
- `windows/Cargo.lock` tidak dapat dibangkitkan di sandbox (nol
  build lokal, UI-HC-01). Ia dibangkitkan di CI
  (`workflow_dispatch` bootstrap / langkah generate) dan dikomit
  dengan identitas `github-actions[bot]`; setelah itu CI selalu
  memakai `--locked`.
- Font OFL terpisah (Inter/Plus Jakarta Sans + JetBrains Mono)
  belum disertakan — lihat `NOTICE-UI.md`. Tidak ada font yang
  dikarang.

## Sumber yang diverifikasi (URL + tanggal)

- `https://api.github.com/repos/emilk/egui/releases` (2026-12-24)
- `https://api.github.com/repos/iced-rs/iced/releases` (2026-12-24)
- `https://api.github.com/repos/PolyMeilex/rfd/releases` (2026-12-24)
- `https://api.github.com/repos/bbqsrc/cargo-ndk/releases` (2026-12-24)
- `https://api.github.com/repos/JetBrains/kotlin/releases` (2026-12-24)
- `https://api.github.com/repos/gradle/gradle/releases` (2026-12-24)
- File repo: `rust/rust-toolchain.toml`, `docs/adr/0001-*.md`,
  `docs/contracts/*`, Status Board Issue #2 (2026-12-24).
