# AGENT-RESEARCH — Algoritma & Kontrak Matematis

Dokumen ini mendefinisikan invarian matematis yang diuji. Setiap algoritma
wajib memiliki test dengan nilai acuan yang dihitung manual (toleransi `1e-6` s.d. `1e-3`).

## 1. Ringkasan per modul (rencana)

| Modul | Algoritma | Invarian / uji |
| --- | --- | --- |
| T1-01 | Kesamaan kosinus (Salton) pada vektor referensi | kesamaan identik = 1; ortogonal = 0 |
| T1-04 | Bridge score = media geometris | nilai acuan manual |
| T1-05 | DAG sitasi, pemutusan siklus | graf tanpa siklus setelah pemutusan |
| T1-07 | *h*, *g*, *m*, *e*, *hI,norm*, *hI,annual*, *AWCR* | vektor sitasi hitung manual |
| T2-03 | Active learning: Multinomial NB & Logistic Regression, tie-break dengan `seed` | recall menaik ≥ 10× acak pada korpus sintetis |
| T2-04 | Cohen's κ | κ = 1.0 (sepakat sempurna), 0.0 (acak), `P_e == 1.0` → tanpa NaN |
| T2-06 | Keseimbangan PRISMA 2020 | `identified − removed = screened`; `screened − excluded_ta = sought`; `sought − not_retrieved = assessed`; `assessed − excluded_ft = included` — tidak seimbang → error |
| T3-09 | Hedges' *g*, OR/RR (koreksi nol-sel +0.5), Fisher's *z*, DL & REML (τ², Q, I², CI, p_Q) | cocok dengan dataset buku teks (Borenstein et al.) |
| T3-10 | Egger intercept & p, Begg–Mazumdar τ, leave-one-out | konsisten dengan hitungan manual |
| T3-03 | SVD/CA/MCA/PCA/MDS; inersia kumulatif | jumlah inersia = 100 % |
| T3-06 | RPYS: median deviasi 5 tahun | menangkap puncak sintetis |
| T3-11 | LDA/NMF deterministik dengan `seed` | Σ_k θ_{d,k} ≈ 1.0 |
| T3-13 | Word cloud | 0 tumpang-tindih label |
| T3-04 | Inclusion Index (Cobo et al., 2011) | nilai ∈ [0, 1] |

## 2. Determinisme (RES-HC-08)

- Setiap algoritma stokastik menerima `seed: u64` eksplisit.
- Generator: SplitMix64 (`res-model::SeededRng`). Urutan keluaran identik pada semua platform.
- Pengurutan selalu stabil dan tie-break memakai indeks terurut, bukan alamat memori.

## 3. Pembatalan & progres (RES-HC-10)

- Komputasi berat menerima `CancellationToken` dan memanggil `checkpoint()` secara berkala.
- Progres dilaporkan sebagai `f64` dalam `0.0..=1.0` melalui `res_model::clamp_progress`.

## 4. Urutan TDD

Setiap modul: (1) tulis test dengan nilai acuan, (2) implementasi minimal, (3) refactor
dengan test hijau. Stub `todo!()` tidak boleh ada pada `research-ready-v1.0.0`.

## 5. Status M0

Implementasi aljabar linier dan statistik (`nalgebra`, `statrs`) belum ditambahkan ke
`Cargo.lock` pada M0. Keputusan pemilihan ada di ADR-0202.
