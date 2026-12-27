# ADR-0207 — Strategi backup/pemulihan SQLite (§20.4)

**Status:** Accepted · **Owner:** AGENT-RESEARCH

## Konteks

Master prompt §20.4 mewajibkan strategi backup yang tidak bergantung pada
menyalin file database saat transaksi aktif tanpa prosedur aman, beserta
dokumentasi: pembuatan backup konsisten, verifikasi, pemulihan,
penanganan WAL/SHM, pemulihan setelah berhenti mendadak, deteksi migrasi
tidak lengkap, dan ekspor data proyek ke format netral. Sebelumnya tidak
ada kode backup sama sekali; operator hanya punya file WAL yang tidak
aman disalin manual.

## Keputusan

1. **Backup memakai `VACUUM INTO`.** Snapshot transaksional satu file,
   dibuat aman selagi mode WAL aktif, tanpa pendamping `-wal`/`-shm`.
   Target harus berupa path baru (penimpaan ditolak) agar arsip tidak
   terhapus diam-diam. API SQLite Online Backup (`sqlite3_backup_*`)
   ditolak untuk sekarang: butuh fitur tambahan rusqlite dan loop
   halaman manual, sedangkan `VACUUM INTO` sudah atomik-per-snapshot dan
   cukup untuk ukuran database riset per proyek.
2. **Verifikasi adalah operasi tersendiri** (`verify_backup`): buka
   read-only, `integrity_check`, versi skema dari `schema_migrations`,
   hitungan baris per tabel, SHA-256 byte file. File bukan-SQLite adalah
   error; database valid dengan integritas gagal dilaporkan sebagai
   `integrity_ok: false` (bukan error) agar operator dapat memeriksa.
3. **Restore menyalin isi tabel, bukan file.** Di bawah satu transaksi
   dengan `ATTACH`, setelah pemeriksaan versi skema **persis sama** dan
   tata letak tabel/kolom identik. `schema_migrations` tujuan tidak
   pernah ditimpa. Ini menghindari pertukaran file di bawah koneksi
   terbuka dan jendela inkonsistensi apa pun; kesalahan di tengah jalan
   membatalkan seluruh transaksi.
4. **Deteksi migrasi tidak lengkap** bersandar pada sifat yang sudah ada:
   `migrate()` mencatat versi+checksum dalam transaksi yang sama dengan
   DDL, sehingga migrasi terputus meninggalkan versi 0 (terlaporkan oleh
   verifikasi, ditolak oleh restore) atau ketidakcocokan checksum saat
   migrasi berikutnya.
5. **Ekspor netral terpisah dari restore.** `export_project_neutral`
   menulis JSON generik per tabel ber-`project_id` untuk pertukaran/
   arsip/audit; restore hanya dari backup SQLite terverifikasi.
6. Dokumentasi operator hidup di `docs/research-backup-restore.md` dan
   dirujuk dari kode (`res-db/src/backup.rs`).

## Konsekuensi

- Backup dapat dibuat kapan saja tanpa menghentikan aplikasi; tidak ada
  lagi alasan menyalin file live.
- Restore lintas-versi sengaja ditolak: upgrade skema harus melalui jalur
  migrasi pada database tujuan, bukan menimpa dari masa lalu.
- SHA-256 file backup memberikan sidik jari arsip yang dapat dicocokkan
  antarmedia penyimpanan.
