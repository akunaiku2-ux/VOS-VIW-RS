# ADR-0004 — Clean-room VOS mapping dan ForceAtlas2

- Status: Accepted
- Date: 2026-12-24

## Context
Crate `forceatlas2` teridentifikasi AGPL-3.0 dan dilarang mutlak (CORE-HC-03). `leiden-rs` belum terverifikasi API/jaminannya pada audit. VOS mapping dan ForceAtlas2 memiliki paper primer yang dapat diimplementasikan ulang secara bersih.

## Decision
- ForceAtlas2 diimplementasikan clean-room dari Jacomy et al. (2014, CC-BY) dengan atribusi di NOTICE-CORE.md; Barnes-Hut opsional via quadtree sendiri.
- VOS mapping diimplementasikan clean-room dari konsep energi van Eck & Waltman (2010) dengan gradien analitik + kendala skala; referensi MIT CWTSLeiden/networkanalysis hanya dibaca sebagai referensi konsep, tanpa penyalinan kode.
- Komunitas: Louvain + Leiden-sederhana (local-move + refinement komponen-terhubung + agregasi) ditulis sendiri; deviasi dari leidenalg penuh dinyatakan di algorithms.md. Crate `forceatlas2` dan `leiden-rs` tidak dipakai.

## Alternatives considered
- Menggunakan crate AGPL (ditolak mutlak oleh lisensi target Apache-2.0).
- Melewatkan layout VOS/FA2 (ditolak: fitur inti produk).

## Consequences
Kita menanggung beban correctness sendiri; sebagai gantinya lisensi bersih dan determinisme penuh (seed eksplisit) terkendali.

## Risks / Validation
Risiko deviasi perilaku dibanding referensi; validasi melalui oracle di algorithms.md (energi, modularity, determinism tests) dan pencatatan parameter pada hasil.

Validasi Barnes–Hut pada increment ini juga menegaskan bahwa cell yang
mengandung target tidak diaproksimasi, leaf coincident/depth-cap memakai
fallback pairwise exact, dan prevent-overlap tetap exact all-pairs pada kedua
mode. Test determinisme, coincident-node, invalid-`theta`, serta matrix scale
dan cancellation aktual dicatat di `docs/algorithms.md` dan
`docs/benchmarks/forceatlas2-barnes-hut-matrix.md`; angka satu runner tidak
dijadikan SLO atau bukti kompleksitas universal.
