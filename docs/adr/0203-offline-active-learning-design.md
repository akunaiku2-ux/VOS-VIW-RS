# ADR-0203 — Desain active learning offline (T2-03)

**Status:** Accepted (M0 — desain; implementasi di M2) · **Owner:** AGENT-RESEARCH

## Keputusan
1. Pure-Rust, tanpa Python, tanpa API LLM eksternal (RES-HC-05).
2. Model: **Multinomial Naive Bayes** (default) dan **Logistic Regression** (opsional),
   dengan fitur TF-IDF dari `res-corpus`.
3. Urutan prioritas: skor probabilitas "relevan" tertinggi dulu; seri diputus oleh
   urutan `seed`-deterministik, bukan oleh urutan memori.
4. Retrain: setiap label baru; dapat dibatalkan (`CancellationToken`) dan melaporkan progres.
5. Metrik evaluasi yang dilaporkan: recall-vs-effort dan titik *stop* yang dinyatakan pengguna;
   sistem tidak mengklaim "tuntas" secara otomatis.

## Batas metodologis
Active learning mempercepat penyaringan, tetapi tidak menggantikan keputusan reviewer.
Laporan wajib memuat pernyataan ini (lihat `docs/research-algorithms.md`).
