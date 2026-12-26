# ADR-0104 — Kebijakan kunci API OpenAlex dan transport (UI)

Status: Diterima (2026-12-24) · Pemilik: AGENT-UI · Terkait: master §7.4, ADR-0100, Issue #14 (`handoff:ui-to-core`)

## Konteks

Layar OpenAlex (W-03, A-02) memanggil `validate_oql`, `execute_oql`, dan
`search_works`. Core (#14) meminta AGENT-UI memutuskan cara kunci API
opsional dikelola sebelum method tersebut diekspos di facade dan FFI.
Kunci API bersifat rahasia: bila bocor ke disk, log, berkas proyek, atau
ekspor, ia dapat dipakai pihak lain atas nama pengguna.

## Opsi

- **A. Simpan kunci di berkas konfigurasi** — ditolak: plaintext di disk,
  ikut ter-backup dan bisa tersalin bersama folder portable.
- **B. Simpan terenkripsi (DPAPI di Windows, Android Keystore di Android)** —
  ditunda: menambah dependensi platform dan izin baru yang belum diuji.
- **C. Kunci hanya di memori sesi, diisi ulang per sesi** — dipilih.

## Keputusan

1. Kunci API opsional. Tanpa kunci, layar OpenAlex tetap bisa dipakai
   dengan batas laju publik; UI menampilkan batas itu, tidak
   menjanjikan kuota tertentu.
2. Penyimpanan: hanya di memori sesi aplikasi (Windows: state `App`;
   Android: ViewModel). Tidak ditulis ke disk, `SharedPreferences`,
   berkas proyek, portable folder, atau ekspor graf/peta.
3. Transport: hanya HTTPS dengan verifikasi sertifikat (UI-HC-08, tanpa
   cleartext). Kunci dikirim sebagai parameter per panggilan, bukan
   variabel global di core. Core tidak boleh menyimpan atau mencatatnya.
4. Log dan pesan error: kunci diredaksi (`****`). UI tidak pernah
   menampilkan nilai kunci di pesan error atau diagnostik.
5. Input di UI memakai field bertopeng (password). Nilai kosong berarti
   "tanpa kunci", bukan nilai default.
6. Tidak ada telemetri (UI-HC-08). Permintaan OpenAlex hanya terjadi saat
   pengguna menekan Validate atau Fetch, tidak saat aplikasi dibuka.

## Konsekuensi

- Pengguna harus memasukkan ulang kunci setiap membuka aplikasi. Ini
  disengaja demi keamanan dan disebut jelas di UI (`settings.api_key_note`).
- Opsi B dapat dibuka kembali sebagai ADR baru bila pengguna meminta
  penyimpanan permanen.
- Permintaan ke core: method OpenAlex menerima `api_key: Option<&str>` per
  panggilan dan tidak menyimpannya di state engine.

## Tambahan (Android, A-02)

- Izin `android.permission.INTERNET` ditambahkan hanya untuk OpenAlex.
  Permintaan jaringan terjadi saat pengguna menekan Validasi atau Ambil.
  `usesCleartextTraffic` tetap `false`.
- Kunci disimpan di state `MainActivity` (`remember`, bukan
  `rememberSaveable`) agar tidak masuk ke saved-instance state.
- Ambil hanya satu halaman (25 rekaman) per tekanan tombol. Tidak ada
  pengambilan otomatis.
