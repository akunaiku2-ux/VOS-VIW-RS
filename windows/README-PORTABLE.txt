BIBLIONEXA — Portable Windows (x64)  |  Versi 1.0.0
=================================================

[EN] ENGLISH
------------
Run:       Double-click Biblionexa.exe. No installer, no admin rights.
Data:      This folder contains a file named "portable.mode". While it exists,
           all projects and settings are stored in the "data" folder next to
           Biblionexa.exe. Nothing is written to the registry or to %APPDATA%.
Move:      Copy the whole folder (including "data") to another drive or PC.
Delete:    Delete the folder. No other files remain on the system.
Privacy:   No telemetry, no advertisements, no account. Network access is only
           used for the OpenAlex queries you start yourself.
SmartScreen: The executable may not be digitally signed yet. Windows may show
           "Windows protected your PC". Click "More info" > "Run anyway" only if
           you downloaded this file from the official GitHub release page, and
           verify the SHA-256 hash first (see below).
Requirements: Windows 10/11 x64. The C runtime is linked statically (verified in CI
           with dumpbin: no VCRUNTIME/MSVCP DLL dependency).
           Minimum screen (target): 1024 x 640. Recommended: 1440 x 900.
Verify:    Compare with SHA256SUMS-windows.txt:
             certutil -hashfile Biblionexa.exe SHA256
License:   Apache-2.0. See NOTICE-UI.md and NOTICE-CORE.md (third-party notices).

[ID] BAHASA INDONESIA
---------------------
Jalankan:  Klik ganda Biblionexa.exe. Tanpa instalasi, tanpa hak admin.
Data:      Folder ini berisi berkas bernama "portable.mode". Selama berkas itu
           ada, seluruh proyek dan pengaturan disimpan di folder "data" di
           samping Biblionexa.exe. Tidak ada yang ditulis ke registry atau
           %APPDATA%.
Pindah:    Salin seluruh folder (termasuk "data") ke drive atau PC lain.
Hapus:     Hapus folder ini. Tidak ada berkas lain yang tertinggal di sistem.
Privasi:   Tanpa telemetri, tanpa iklan, tanpa akun. Akses jaringan hanya untuk
           kueri OpenAlex yang Anda mulai sendiri.
SmartScreen: Berkas EXE mungkin belum ditandatangani secara digital. Windows
           dapat menampilkan "Windows protected your PC". Pilih "More info" >
           "Run anyway" hanya bila Anda mengunduh berkas ini dari halaman rilis
           GitHub resmi, dan verifikasi hash SHA-256 terlebih dahulu (lihat
           di bawah).
Syarat:    Windows 10/11 x64. Runtime C ditautkan secara statis (diverifikasi di
           CI dengan dumpbin: tidak ada ketergantungan DLL VCRUNTIME/MSVCP).
           Layar minimum (target): 1024 x 640. Disarankan: 1440 x 900.
Verifikasi: Bandingkan dengan SHA256SUMS-windows.txt:
             certutil -hashfile Biblionexa.exe SHA256
Lisensi:   Apache-2.0. Lihat NOTICE-UI.md dan NOTICE-CORE.md (pemberitahuan pihak ketiga).
