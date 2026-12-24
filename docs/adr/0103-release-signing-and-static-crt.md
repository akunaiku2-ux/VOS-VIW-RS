# ADR-0103 — Rilis `v*.*.*`, penandatanganan APK, dan CRT statis (Windows)

Status: Diterima (2026-12-24) · Pemilik: AGENT-UI · Terkait: master §7.3, §7.6, Lampiran F

## Konteks

Rilis `v1.0.0` mensyaratkan tiga berkas: `app-windows-x64-portable.zip`,
`app-arm64-v8a.apk`, dan `SHA256SUMS.txt`. Dua masalah:

1. APK rilis tanpa `signingConfig` menjadi **unsigned** dan tidak bisa dipasang.
   Repo tidak boleh menyimpan keystore.
2. Paket portable harus berjalan tanpa instalasi runtime C++. Klaim ini
   harus diuji, bukan diasumsikan.

## Opsi

- **A. Keystore di repo** — ditolak: rahasia masuk riwayat git.
- **B. Keystore sebagai secret CI** — dipilih. Gradle membaca env
  `ANDROID_KEYSTORE_PATH` dan kawan-kawan; CI men-decode secret
  `ANDROID_KEYSTORE_B64` ke `RUNNER_TEMP`. Tanpa secret, build CI tetap
  jalan tetapi APK unsigned, dan `release.yml` **membatalkan** tag.
- **C. Tanda tangan debug untuk rilis** — ditolak: bukan kunci rilis.
- **CRT:** `crt-static` via `windows/.cargo/config.toml`. Diverifikasi di CI
  dengan `dumpbin /dependents` yang gagal bila muncul `VCRUNTIME`/`MSVCP`.

## Keputusan

Keystore: PKCS#12 (`storeType = "PKCS12"`), alias `biblionexa-release`,
dibuat dengan OpenSSL (RSA 2048, 10000 hari). File dan password **tidak**
pernah masuk git atau GitHub; disimpan internal di `.arena-secrets/` (diabaikan
lewat `.git/info/exclude`). Cadangan offline wajib dibuat pemilik repo.

1. Penandatanganan APK via secret CI (opsi B). Secret yang dibutuhkan:
   `ANDROID_KEYSTORE_B64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
   `ANDROID_KEY_PASSWORD`. Pemilik repo wajib membuat dan menyimpannya.
2. `release.yml`: preflight memastikan versi `windows/Cargo.toml` dan
   `versionName` Android sama dengan tag, dan secret keystore ada. Publish
   hanya untuk event `push` tag. `workflow_dispatch` hanya build (dry run).
3. CRT statis untuk `x86_64-pc-windows-msvc`. Dicek di CI.
4. Paket Windows berisi `Biblionexa.exe`, `portable.mode`, `README-PORTABLE.txt`
   (EN+ID), `NOTICE-UI.md`, `NOTICE-CORE.md`, dan `SHA256SUMS-windows.txt`.

## Konsekuensi

- Tag rilis tidak bisa diterbitkan sebelum pemilik menambahkan secret.
  Ini disengaja.
- `release.yml` hanya dapat diuji dengan `workflow_dispatch` setelah file
  ini berada di `main` (GitHub hanya menjalankan dispatch dari default branch).
- SmartScreen tetap mungkin muncul karena EXE belum tentu bertanda tangan
  digital. README dan catatan rilis menyatakannya.

## Sumber

- Konfigurasi `signingConfigs`, `apksigner`, dan `dumpbin /dependents`
  mengikuti perilaku alat standar Android SDK dan MSVC. Sumber ini belum
  dibuka ulang dalam sesi ini; validitasnya dibuktikan oleh run CI.
- Bukti CI (run ID Windows, Android, dan release): diisi setelah run
  pertama pada branch ini.
