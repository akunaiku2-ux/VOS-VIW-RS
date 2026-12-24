# ADR-0202 — Aljabar linier & statistik: `nalgebra 0.35` dan `statrs 0.19`

**Status:** Proposed (ditetapkan M0, dipakai mulai M2/M3) · **Owner:** AGENT-RESEARCH

## Keputusan
1. **`nalgebra 0.35.x`** (Apache-2.0) untuk SVD, EVD, dan matriks padat: MCA, CA, PCA, MDS.
2. **`statrs 0.19.x`** (MIT) untuk CDF/SF distribusi Normal, Student's *t*, χ², F, Beta, Gamma
   guna p-value dan interval kepercayaan.
3. Alternatif untuk matriks besar: `faer` — hanya jika benchmark M3 menunjukkan `nalgebra` tidak memadai.
   Keputusan final dicatat sebagai ADR baru.
4. Seluruh rumus meta-analisis diimplementasikan sendiri agar dapat diaudit (tidak bergantung pada
   crate meta-analisis pihak ketiga).

## Verifikasi yang disyaratkan
- SVD: rekonstruksi `‖A − UΣVᵀ‖ < 1e-9` pada matriks kecil.
- CDF Normal: `Φ(1.96) ≈ 0.975002` dalam toleransi `1e-6`.
