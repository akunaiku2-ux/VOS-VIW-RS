# Parser fuzzing (cargo-fuzz / libFuzzer)

Workspace ini sengaja independen dari workspace produksi di `rust/Cargo.toml`.
Dengan demikian dependensi nightly-only `libfuzzer-sys` tidak ikut dalam build,
test, clippy, atau audit stable untuk crate produksi.

## Target dan seed

- `fuzz_biblio`: RIS, BibTeX/BibLaTeX, MEDLINE/NBIB, CSV multi-database, dan
  EndNote Tagged.
- `fuzz_xml`: parser XML umum serta entry point PubMed XML dan EndNote XML dengan
  batas kedalaman, jumlah elemen, dan cancellation token fresh.
- `fuzz_sna`: GML, Pajek, GEXF, dan GraphML.

Setiap target mempunyai seed di `corpus/<target>/*.seed`. File hasil fuzzing
lain diabaikan oleh `.gitignore`; hanya seed yang ditambahkan ke Git.

## Menjalankan

Dari root checkout, dengan Rust nightly, `cargo-fuzz`, dan C++ compiler C++11:

```sh
cargo +nightly fuzz run --fuzz-dir rust/fuzz --target x86_64-unknown-linux-gnu fuzz_biblio -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir rust/fuzz --target x86_64-unknown-linux-gnu fuzz_xml -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir rust/fuzz --target x86_64-unknown-linux-gnu fuzz_sna -- -max_total_time=60
```

`--fuzz-dir` diperlukan karena manifest fuzz berada pada workspace independen.
Target GNU dieksplisitkan agar tidak memakai default musl yang inkompatibel
dengan AddressSanitizer pada runner Linux. Jangan menjalankan perintah ini pada
stable CI produksi; libFuzzer memerlukan
nightly dan hanya didukung pada platform Unix-like x86-64/AArch64.

## CI

Job `fuzz` pada `ci-rust` hanya aktif pada `workflow_dispatch` dengan input
`fuzz=true` pada branch. Job menjalankan pemeriksaan lockfile, `cargo deny`,
`cargo audit`, fmt, build dengan AddressSanitizer, dan smoke singkat 45 detik
per target. Crash artifact diunggah bila job gagal. Ini bukan fuzzing kontinu
dan bukan bukti bahwa semua input aman.

Bila `rust/fuzz/Cargo.lock` belum ada, job bootstrap membuatnya dan meng-commit
hanya file tersebut sebagai `github-actions[bot]` dengan identitas noreply yang
ditetapkan repository. Setelah itu lockfile diperiksa dengan `--locked` dan
perubahan lockfile selama build/run dianggap gagal.

`libfuzzer-sys` dipatok pada `0.4.13`. Lisensinya
`(MIT OR Apache-2.0) AND NCSA`; `NCSA` dicatat sebagai lisensi permissive pada
`rust/deny.toml` dan diverifikasi oleh job fuzz. Dependency ini tidak menjadi
dependency runtime aplikasi Android/Windows.
