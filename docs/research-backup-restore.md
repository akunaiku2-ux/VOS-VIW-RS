# Backup dan Pemulihan (Master Prompt §20.4, §38.4)

Strategi backup, verifikasi, pemulihan, penanganan WAL/SHM, pemulihan
setelah berhenti mendadak, deteksi migrasi tidak lengkap, dan ekspor
netral untuk database AGENT-RESEARCH (SQLite, `res-db`).

## Membuat backup konsisten

**Jangan pernah menyalin file `.db`, `.db-wal`, dan `.db-shm` secara manual
saat aplikasi berjalan.** Kombinasi file yang disalin di tengah transaksi
dapat menghasilkan backup yang tidak konsisten dan tidak dapat dideteksi
hanya dari keberadaan file-nya.

Gunakan [`backup_to`](../research/crates/res-db/src/backup.rs)
(facade: `ResearchEngine::backup_database`) yang menjalankan `VACUUM INTO`:

- Hasilnya satu file mandiri yang konsisten pada satu titik waktu
  (snapshot transaksional), dibuat dengan aman selagi database live
  dalam mode WAL.
- File backup tidak memerlukan file `-wal`/`-shm` pendamping; ia dapat
  disimpan, dipindahkan, dan diverifikasi secara terpisah.
- Target harus belum ada (mis. nama berstempel waktu
  `research-2026-12-27.db`); penimpaan file lama ditolak secara eksplisit
  agar backup lama tidak terhapus diam-diam.

## Memverifikasi backup

`verify_backup` (facade: `ResearchEngine::verify_backup_file`) membuka file
secara read-only dan melaporkan:

- hasil `PRAGMA integrity_check` (`integrity_ok`),
- versi skema tertinggi yang tercatat di `schema_migrations`
  (`schema_version`; 0 = tidak ada migrasi yang selesai),
- jumlah baris per tabel pengguna,
- SHA-256 atas byte file (`sha256`) untuk pencocokan salinan/diarsip.

File yang bukan database SQLite yang dapat dibaca menghasilkan error.
Verifikasi selalu dilakukan sebelum restore dan secara berkala pada salinan
arsip (deteksi degradasi media).

## Memulihkan database

`restore_from` (facade: `ResearchEngine::restore_database`):

1. Memverifikasi backup (integritas + versi skema).
2. Menolak backup yang versinya tidak sama dengan database tujuan, atau
   yang tata letak tabel/kolomnya berbeda — melindungi dari restore
   lintas-versi yang diam-diam merusak data.
3. Menyalin isi tabel dalam **satu transaksi** (foreign key dimatikan
   sementara hanya untuk urutan penyalinan, lalu dihidupkan dan
   `PRAGMA foreign_key_check` harus bersih).
4. Tidak pernah menimpa `schema_migrations` tujuan.

File live dan WAL-nya tidak pernah ditukar di bawah koneksi yang terbuka,
sehingga tidak ada jendela di mana proses lain melihat database setengah
terpulihkan. Pada error apa pun, transaksi dibatalkan dan database tujuan
tetap seperti semula.

Untuk memulihkan database yang **filenya rusak** (§38.4): hentikan operasi
tulis, pertahankan salinan diagnostik, verifikasi salinan itu, lalu
pulihkan dari backup terverifikasi ke atas salinan/DB yang sehat dengan
prosedur di atas. Jangan menjalankan perbaikan destruktif pada satu-satunya
file, dan catat rentang data yang mungkin hilang dalam laporan pemulihan
(baris per tabel pada `BackupInfo`/`RestoreReport` membantu membandingkan
keadaan sebelum–sesudah).

## Penanganan file WAL dan SHM

- Backup: dihasilkan oleh `VACUUM INTO`, jadi file hasil tidak punya
  pendamping `-wal`/`-shm`. Jangan membuat salinan manual file live.
- `checkpoint_wal` (`PRAGMA wal_checkpoint(TRUNCATE)`) memaksa semua frame
  WAL masuk ke file utama — berguna sebelum menutup aplikasi secara wajar
  atau sebelum mengambil salinan diagnostik.
- Restore tidak menyentuh file WAL/SHM sama sekali: konten disalin antar
  tabel di dalam database yang sama, sehingga mode WAL tetap berfungsi
  normal setelahnya.
- Setelah berhenti mendadak, SQLite memulihkan WAL secara otomatis saat
  pembukaan berikutnya (frame yang ter-commit utuh; transaksi yang belum
  commit dibuang). Tidak ada prosedur manual yang diperlukan; jangan
  menghapus file `-wal`/`-shm` yang tersisa karena di sanalah transaksi
  ter-commit yang belum ter-checkpoint berada.

## Deteksi migrasi yang tidak lengkap

`migrate` menerapkan DDL V001 dan pencatatan versi+checksum dalam **satu
transaksi**: migrasi yang terhenti di tengah tidak meninggalkan versi yang
tercatat. Akibatnya:

- database tanpa catatan versi terlaporkan sebagai versi 0 oleh
  `verify_backup`, dan ditolak sebagai sumber restore;
- checksum yang tercatat berbeda dari DDL tertanam terdeteksi saat migrasi
  berikutnya (`DbError::MigrationChecksum`) — indikasi file diubah di luar
  jalur migrasi;
- `restore_from` menolak backup berversi lain, sehingga tidak ada restore
  parsial yang menyamar sebagai sukses.

## Ekspor data proyek ke format netral

`export_project_neutral` (facade: `ResearchEngine::export_project_neutral`)
menulis satu dokumen JSON (`format: "vos-research-neutral-export"`,
`format_version: 1`) berisi metadata ekspor (proyek, waktu, versi skema)
dan, per tabel berruang-lingkup proyek, seluruh baris milik proyek itu
termasuk baris `res_projects`. Dump bersifat generik dari skema live
(`SELECT *` per tabel + kolom `project_id`), sehingga tetap valid saat
migrasi menambah tabel/kolom. Nilai blob diekspor sebagai
`{"blob_hex": "..."}` dan real tak-hingga sebagai `null` (keduanya
didokumentasikan pada format versi 1).

Ekspor netral adalah format pertukaran/arsip: ia tidak dipakai untuk
restore (restore selalu dari backup SQLite terverifikasi), tetapi cukup
lengkap untuk dibaca ulang oleh alat lain atau audit jangka panjang.
