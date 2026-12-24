# ADR-0007 — Graph storage representation

- Status: Accepted
- Date: 2026-12-24

## Context
Core membutuhkan representasi untuk konstruksi jaringan (builder), traversal algoritma, serialisasi FFI/JSON, dan viewport buffer datar. Memaksakan satu struktur (mis. petgraph) untuk semuanya menyulitkan policy self-loop/multiedge dan determinisme.

## Decision
- Representasi kanonik serializable di bibsna-model: `Vec<GraphNode>` + `Vec<GraphEdge>` dengan endpoint String ID stabil.
- Algoritma membangun adjacency index lokal (HashMap id→index + CSR Vec<Vec<(usize,f64)>> sesuai directedness) per panggilan; biaya konversi O(V+E) dan terukur.
- Viewport memakai buffer datar Vec<f32>/Vec<u32> terpisah.
petgraph tidak diadopsi pada v1.

## Alternatives considered
- petgraph sebagai satu-satunya graf (ditolak: serialisasi/policy dan API version churn; manfaatnya kecil untuk algoritma yang ditulis tangan).
- CSR permanen di model (ditolak: konstruksi dinamis menjadi canggung).

## Consequences
Model bersih untuk FFI/DB; algoritma memiliki kontrol penuh atas representasi trav-nya.

## Risks / Validation
Biaya rebuild adjacency per panggilan diterima; benchmark estimator memori mencatatnya. Validasi test round-trip & metrik.
