# ADR-0206 — Transport TLS nyata untuk OpenAlex (T3-14, RES-HC-11)

**Status:** Accepted · **Owner:** AGENT-RESEARCH

## Konteks

`res-corpus::fetch` sudah memuat urutan keamanan §22.3 (validasi URL,
resolusi DNS, pin alamat publik, batas redirect) dengan transport yang
diinjeksi lewat trait [`Transport`], tetapi belum ada implementasi TLS
nyata. ADR-0205 keputusan 6 menyatakan pengambilan HTTP dilakukan caller;
tanpa transport nyata, `netguard` belum terpasang pada pengambilan data
nyata dan T3-14 tetap sebagian (perencanaan + parser ada, HTTP belum).

Transport nyata harus memenuhi semua butir §22.3: hanya HTTPS ke host
allowlist, koneksi hanya ke alamat publik yang sudah di-pin (anti DNS
rebinding), SNI dan verifikasi sertifikat terhadap hostname asli, validasi
setiap redirect, batas ukuran respons dan waktu baca, serta tidak
melewatkan kebijakan lewat proxy environment.

## Keputusan

1. **TLS: `rustls` 0.23 dengan provider `ring`, tanpa fitur default.**
   `res-corpus` bergantung pada `rustls` (`default-features = false`,
   fitur `ring`, `std`, `tls12`) dan `webpki-roots` 1.0 (root Mozilla
   tertanam). Klien HTTP ditulis manual di atas `TcpStream` + TLS
   (HTTP/1.1 minimal: `GET`, `Host`, `User-Agent`, `Accept:
   application/json`, `Accept-Encoding: identity`, `Connection: close`).
   Alasan:
   - Klien HTTP tingkat tinggi (`reqwest`/`hyper`/`ureq`) menyelesaikan
     DNS di dalam dan tidak dapat dipaksa menghubungi alamat yang sudah
     di-pin tanpa konektor kustom; HTTP manual memberi kendali penuh atas
     pin, SNI, dan framing, dengan permukaan audit kecil.
   - `openssl-sys`/`native-tls` dilarang oleh grep CI
     (`ci-research.yml`) dan menambah rantai C/OpenSSL; `rustls`+`ring`
     adalah Rust murni kecuali `ring` (C/assembly, didukung Android
     arm64 dan Windows MSVC, diverifikasi CI).
   - `aws-lc-rs` (provider default `rustls`) tidak dipakai: ia
     memerlukan CMake/NASM dan rantai lebih berat; `ring` cukup untuk
     kebutuhan ini.
2. **`SystemResolver` + `TlsTransport` mengimplementasikan trait yang
   sudah ada.** `SystemResolver` memakai `std::net::ToSocketAddrs` dan
   mengembalikan semua alamat; `pin_addresses` tetap menolak bila ada
   satu pun alamat non-publik. `TlsTransport::get` hanya menghubungi
   `SocketAddr::new(pinned, 443)`, memakai `url.host` untuk SNI dan
   verifikasi sertifikat, dan mengabaikan proxy environment secara
   desain (tidak ada kode proxy).
3. **HTTP/1.1 minimal, defensif.** Respons dibaca dengan batas header
   64 KiB, batas body yang ditegakkan selama pembacaan (bukan sesudahnya),
   dukungan `Content-Length`, `chunked`, dan close-delimited. `Content-
   Encoding` selain `identity` ditolak (klien tidak mengirim
   `Accept-Encoding` kompresi, sehingga server wajib mengembalikan
   identity; menolak lebih aman daripada salah urai). Timeout konek
   10 dtk dan baca/tulis 30 dtk (dapat dikonfigurasi).
4. **`HttpReply` ditambah `retry_after_s`.** Header `Retry-After`
   (bentuk delta-detik) diparse ke `Option<u64>` agar lapisan retry
   dapat menghormati jeda server. `fetch_validated_retry` mengulang
   hanya pada 429 dan 5xx (transien), memakai `enrich::backoff_ms`
   (hormati `Retry-After`, eksponensial dengan plafon 30 dtk, maks.
   5 percobaan), memeriksa pembatalan sebelum tiap percobaan dan
   sebelum tidur, dan tidur lewat trait `Sleeper` yang dapat diinjeksi
   (uji tanpa tidur nyata). Kesalahan transport/DNS gagal cepat
   (tidak diulang), agar kegagalan pin tidak tersamar.
5. **`enrich::fetch_openalex_works` mengorkestrasi batch.**
   Merencanakan URL (`plan_requests`), mengambil tiap batch lewat
   `fetch_validated_retry`, mengonversi body ke UTF-8, mem-parse
   (`parse_openalex_works`), dan memeriksa pembatalan antar batch.
   `res-core::openalex_fetch` menyediakan pemanggilan eksplisit dengan
   `SystemResolver`/`TlsTransport`/`SystemSleeper` untuk caller
   (`windows/`); perencanaan tetap murni dan tidak memicu jaringan.
   Keputusan ini menggantikan sebagian ADR-0205 keputusan 6: HTTP kini
   tinggal di `res-corpus` sebagai transport eksplisit, bukan di luar
   crate, tetapi tetap tidak dipanggil otomatis oleh facade.
6. **Lisensi.** Semua dependensi baru permissive dan lolos
   `research/deny.toml` tanpa perubahan: `rustls` (Apache-2.0 OR ISC OR
   MIT), `rustls-webpki` (ISC), `rustls-pki-types` (MIT OR Apache-2.0),
   `webpki-roots` (CDLA-Permissive-2.0, sudah diizinkan), `ring`
   (Apache-2.0 AND ISC), `subtle` (BSD-3-Clause), `untrusted` (ISC),
   `getrandom`/`cfg-if`/`libc`/`cc`/`once_cell`/`zeroize` (MIT OR
   Apache-2.0). Tidak ada GPL/AGPL/SSPL. `Cargo.lock` diperbarui dengan
   checksum dari indeks crates.io (via GitHub) dan diverifikasi
   `cargo deny --locked` + `cargo test --locked` di CI.

## Konsekuensi

- T3-14 selesai di kode (perencanaan, pengambilan TLS, retry 429,
  parsing, peringatan retraksi). Verifikasi live hanya di CI
  (`ci-research-openalex-fixture.yml`): sandbox pengembangan tidak
  dapat menjangkau `api.openalex.org`, sehingga klaim "Verified"
  menunggu run CI hijau (§33.6).
- `res-corpus` kini bergantung pada `ring` (build C). Build Android
  arm64 (16 KB) dan Windows check tetap wajib hijau di
  `ci-research-ffi.yml`.
- Batas jujur: tidak ada HTTP/2, tidak ada kompresi respons, tidak ada
  cache HTTP (`res_cache_kv` tetap untuk caller), tidak ada retry pada
  kesalahan transport. Bentuk `Retry-After` tanggal HTTP tidak
  didukung (diabaikan, memakai backoff eksponensial).
