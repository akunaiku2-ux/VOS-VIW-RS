# Algorithms — Definisi, Rumus, Kompleksitas, Oracle

Dokumen ini adalah sumber definisi yang dipakai implementasi. Setiap entri:
referensi, rumus, variabel, asumsi, kompleksitas, parameter, determinisme,
cancellation, test oracle, batasan. Semua algoritma stokastik menerima
`seed: u64` eksplisit (SplitMix64→xoshiro256** di `bibsna-model::rng`;
tidak memakai thread RNG global). Hasil identik dijamin pada build/runtime
yang sama; floating-point lintas CPU/compiler dapat berbeda pada digit jauh
— test determinisme membandingkan pada lingkungan yang sama dan/atau dengan
toleransi terdokumentasi (ADR-0008).

## 1. Jaro & Jaro-Winkler (`model::text`)

- Referensi: Jaro (1989); Winkler (1990).
- Jaro: \(sim = \frac{1}{3}(\frac{m}{|s_1|}+\frac{m}{|s_2|}+\frac{m-t}{m})\) bila m>0.
- Jaro-Winkler: \(sim + \ell\cdot p\cdot(1-sim)\), \(\ell\le4\), p=0.1; hanya
  boost bila sim > 0.7 (varian standar).
- Kompleksitas O(|s1|·|s2|). Dipakai fuzzy matching referensi & dedup judul
  (ambang default 0.92, konfigurabel — bukan hukum universal).
- Oracle: MARTHA/MARHTA Jaro ≈ 0.9444, JW ≈ 0.9611.

## 2. Association Strength (`netgen`)

- Referensi: van Eck & Waltman (2009), J. Informetrics 3(4), 363–378.
- \(s_{ij}=\dfrac{c_{ij}}{c_i c_j}\) dengan c_ij = bobot relasi i–j,
  c_i = total bobot relasi yang melibatkan i (Σ_j c_ij). Varian umum dengan
  faktor 2m adalah skala global — tidak mengubah layout/peringkat relatif
  bila diterapkan seragam; implementasi memakai bentuk di atas dan
  mendokumentasikannya. nol → 0 (bukan ∞).
- Fractionalization: bobot edge dibagi penyebut jumlah entitas dokumen sumber
  per definisi unit (per dokumen dengan k entitas, tiap pasangan menerima
  1/(k−1) untuk co-occurrence penulis gaya VOSviewer-fractional; untuk
  counting lain penyebut dinyatakan pada `BuiltNetwork.parameters`).

## 3. Counting

- Full: setiap pasangan tak-berurutan dalam satu dokumen dihitung 1× (undirected).
- Fractional (co-authorship/co-occurrence): kontribusi per pasangan =
  1/(k−1) untuk k entitas dokumen (k≥2); bobot node (occurrences) tetap
  menghitung dokumen. Rasionale: dokumen multi-penulis besar tidak mendominasi.

## 4. VOS Mapping (`algo::layout::vos`)

- Referensi: van Eck & Waltman (2010) Scientometrics 84(2); energi mengikuti
  konsep VOS: minimalkan \(E=\sum_{i<j} s_{ij}\,d_{ij}^2\) kendala jarak
  rerata = 1. Implementasi clean-room: gradien analitik
  \(\partial E/\partial x_i = 2\sum_j s_{ij}(x_i-x_j)\), langkah gradien
  adaptif (step awal × pengurangan per iterasi, seperti parameter
  `initial_step_size`/`step_size_reduction` referensi), renormalisasi skala
  tiap iterasi agar rerata jarak berpasangan = 1, `random_starts` dengan
  `seed`, pemilihan run energi terendah. Parameter: attraction=1,
  repulsion=0 dipakai gaya VOS (kendala skala menggantikan repulsion);
  `edge_weight_increment` menaikkan bobot edge lemah minimum gaya referensi
  (diimplementasikan: s_ij += increment untuk edge yang ada, sebelum optimasi).
- Kompleksitas O(iter·(E + V²)) karena rerata jarak; memori O(V+E).
- Determinisme: inisialisasi dari RNG bersemai; urutan iterasi tetap.
- Oracle: graf bintang/K5 — energi turun monoton-ish (≥99% iterasi),
  koordinat berhingga, seed sama → posisi identik. Batasan: gradien penuh,
  bukan SMACOF minorization; untuk graf raksasa gunakan ForceAtlas2.

## 5. ForceAtlas2 (`algo::layout::force_atlas2`)

- Referensi: Jacomy et al. (2014) PLoS ONE 9(6) — paper CC-BY; implementasi
  clean-room, tanpa crate AGPL `forceatlas2`.
- Gaya: repulsion antar node ∝ (size_i+1)(size_j+1)/d² (direct) atau
  Barnes-Hut theta (approximation quadtree, O(V log V) tipikal tergantung
  distribusi spasial — bukan jaminan untuk semua distribusi). `theta = 0`
  memakai exact all-pairs; `theta` harus finite dan non-negative. Quadtree
  memakai aggregate mass/center of mass, tetapi cell yang mengandung target
  selalu diturunkan agar tidak menghitung self-force. Leaf coincident atau
  pada depth cap (12) diperlakukan pairwise exact; worst case tetap dapat
  menjadi O(V²). Prevent-overlap adalah pass exact all-pairs pada kedua mode
  dan menambah radius node, sehingga tetap O(V²) ketika diaktifkan.
  Attraction ∝ w·d (linear) atau w·log(1+d) (LinLog); gravity ke pusat ∝ d;
  strong gravity ∝ d² di pusat. Edge-weight influence: exponent pada w.
  `dissuade_hubs`/`outbound_attraction_distribution`: versi sederhana yang
  terdokumentasi (hubs = node degree tinggi menerima repulsion tambahan
  proporsional) — bila opsi non-default tidak diaktifkan, perilakunya identik
  FA2 dasar.
- Speed adaptif disederhanakan: kecepatan global menurun mengikuti
  swinging/traction yang dihitung per node (rasio gaya berubah) dengan
  faktor damping terdokumentasi; max displacement per iterasi dibatasi.
- Oracle: seed sama → posisi identik; graf dua klaster terpisah tetap
  terpisah; tidak ada NaN untuk graf kosong/1 node (hasil awal dikembalikan).
  Test internal membandingkan traversal Barnes–Hut dengan `theta` sangat kecil
  terhadap pairwise exact, memeriksa coincident nodes finite/deterministik,
  validasi `theta`, serta prevent-overlap pada exact dan Barnes–Hut. Bukti
  scale dan cancellation aktual ada di
  [`benchmarks/forceatlas2-barnes-hut-matrix.md`](benchmarks/forceatlas2-barnes-hut-matrix.md)
  dan [`benchmarks/layout-cancellation-matrix.md`](benchmarks/layout-cancellation-matrix.md).

## 6. Fruchterman-Reingold

- Referensi: Fruchterman & Reingold (1991). k = C·sqrt(area/V); gaya tolak
  k²/d, tarik d²/k; temperatur menurun linear. O(iter·V²). Preset <2000 node
  adalah rekomendasi, bukan batas matematis.

## 7. Circular & Radial (ego) layout

- Circular (`geometric::circular_layout`) memakai sudut seragam pada satu
  lingkaran. `CircularOrder` mendukung index, degree descending (incident
  degree; self-loop dihitung dua kali), label alphabetical, dan custom
  attribute. Attribute numeric dibanding numerik; tipe lain mengikuti rank
  Number/Text/Bool, missing attribute ditempatkan terakhir. Cluster dapat
  menjadi primary key (`group_by_cluster`). Tie-break adalah stable node ID
  lalu graph index; tidak ada urutan yang bergantung pada hash map.
- Radial (`geometric::radial_layout`) memakai BFS pada adjacency weak
  (directed edge dibaca dua arah untuk ego exploration). Selected node ada di
  origin, ring k pada radius yang direquest `inner_radius + (k-1)*ring_spacing`;
  dengan demikian ring 1 tepat pada `inner_radius`.
  `max_hops` membatasi ring yang ditampilkan; node disconnected atau terpotong
  tetap ditempatkan pada ring overflow, tidak dibuang. Progress BFS memakai
  processed/total node aktual; batas `max_hops` atau node disconnected dapat
  membuat stage BFS berhenti di bawah 100%, lalu stage positioning mencakup
  seluruh node hingga 100%. Cluster-aware ordering memakai cluster lalu BFS
  discovery order dan node index. Self-loop tidak menciptakan hop baru.
- Collision-aware radial menghitung radius minimum agar jarak chord antar
  node yang berjarak sudut sama memenuhi `min_node_separation`; outer ring
  didorong keluar bila perlu agar urutan ring tetap. Optional alter–alter
  edges hanya untuk true 1-hop ring, dikembalikan sebagai `alter_alter_edges`
  display metadata dan tidak pernah ditambahkan ke `Graph::edges`.
- Transformasi `rotate`, `flip_x` (negate x), `flip_y` (negate y), dan
  `normalize_bounds` mengubah positions saja. Normalisasi tiap sumbu ke bounds;
  sumbu konstan dipusatkan. Varian `*_cancellable` menyediakan checkpoint dan
  progress per node.
- Auto-select (`auto_select_layout`) memakai prioritas ego exploration →
  bibliometric mapping → comparative display → small graph (`<2000` node oleh
  default) → general SNA. Alasan dipulangkan dan pengguna dapat override dengan
  request eksplisit; tidak ada klaim satu layout selalu terbaik.
- Kompleksitas circular O(V log V) karena sorting dan O(V) untuk positioning;
  radial O(V+E) untuk BFS ditambah sorting ring, memori O(V+E). Oracle test
  mencakup geometri exact, deterministic repeat, disconnected/overflow nodes,
  collision spacing, display-edge separation, transforms, empty/single graph,
  invalid parameters, dan cancellation. Benchmark skala tetap dilaporkan secara
  terpisah pada §26; test unit bukan bukti performa skala.

## 8. Louvain (`algo::community::louvain`)

- Referensi: Blondel et al. (2008). Local moving memaksimalkan ΔQ
  (modularity dengan faktor resolusi γ) atau CPM:
  Q_CPM = Σ_c [e_c − γ·n_c(n_c−1)/2] (undirected, bobot).
  Agregasi berulang sampai ΔQ < 1e-7 (tol). Mengembalikan assignment +
  modularity terhitung ulang dari definisi standar.
- Kompleksitas praktis mendekati O(E) per level. Deterministik: urutan node
  tetap menurut indeks internal; pergeseran seri (bukan paralel) pada fase
  moving untuk determinisme penuh.
- Oracle: dua klaster padat terhubung lemah → modularity ≥ 0.4 dan dua
  assignment berbeda; Karate Club Q ∈ [0.35, 0.45].

## 9. Leiden (disederhanakan, dinyatakan jujur)

- Referensi: Traag, Waltman & van Eck (2019). Implementasi kami:
  (1) local moving (sama mesinnya dengan Louvain fase-1, objektif modularity
  atau CPM), (2) **refinement**: setiap cluster dipecah menjadi komponen
  terhubungnya (subgraf terinduksi); node di subgraf bagian dipindah bila
  menaikkan objektif, (3) agregasi. Berbeda dari leidenalg penuh: tidak ada
  split-merge move probabilistik & fase refinement tidak memakai subset move
  acak. Hasil merge small-cluster (`merge_small_clusters`) adalah
  post-processing terpisah dan tidak diberi label hasil Leiden murni.
- Oracle: tidak ada cluster yang terputus (sifat yang dijaminkan fase
  refinement); determinisme seed sama.

## 10. Modularity Q

\[ Q=\frac{1}{2m}\sum_{ij}\left[A_{ij}-\gamma\frac{k_i k_j}{2m}\right]\delta(c_i,c_j) \]
undirected; directed memakai bentuk k^{out}k^{in}/m. m = total bobot edge/2 undirected.

## 11. Degree & Strength

Undirected: degree menghitung loop 2× (konvensi standar). Directed:
in/out/total terpisah. Strength = jumlah bobot; bobot negatif ditolak untuk
metrik yang mengasumsikan non-negatif (pesan jelas), kecuali sign dipertahankan
pada graf untuk analisis signed terpisah.

## 12. Betweenness (Brandes, exact)

- Referensi: Brandes (2001). Unweighted: BFS dari tiap sumber, akumulasi
  dependensi. Weighted: Dijkstra (jarak = cost eksplisit; strength tidak
  pernah diam-diam menjadi distance). Normalisasi undirected membagi 2;
  versi ternormalisasi dibagi (n−1)(n−2)/2 (undirected) bila diminta —
  API mengembalikan nilai mentah pasangan dan menyediakan normalisasi
  eksplisit. Kompleksitas O(VE) unweighted, O(V(E log V)) weighted.
- Approximate: sampling k sumber dengan RNG bersemai (seed dicatat), hasil
  berlabel approximate. Default exact bila V ≤ 3000 (terkalibrasi, dapat
  dioverride) — keputusan mempertimbangkan E juga di facade.

## 13. Closeness (Wasserman-Faust)

Untuk graf terdiskoneksi: \(C_{WF}(v)=\frac{|R|-1}{n-1}\cdot\frac{|R|-1}{\sum_{u\in R}d(v,u)}\),
R = himpunan terjangkau. Directed memakai jarak keluar. Graf terhubung mereduksi ke closeness klasik.

## 14. Harmonic centrality

\(H(v)=\sum_{u\ne v} 1/d(v,u)\), tak-terjangkau berkontribusi 0 (definisi,
bukan substitusi ∞ arbitrer). Versi ternormalisasi membagi (n−1).

## 15. PageRank

Iterasi: \(pr = (1-d)/n + d(\sum_{u→v} pr_u/outdeg_w(u) + dangling/n)\), d=0.85
default, tol 1e-6 (maks iterasi param). Bobot membagi menurut out-strength.
Jumlah ≈ 1.0. Oracle: graf bintang — pusat tertinggi; graf 2 node simetris — 0.5/0.5.

## 16. Eigenvector centrality

Power iteration pada A (undirected) / A^T (directed: otoritas masuk,
terdokumentasi). Non-negatif disyaratkan. Kegagalan konver/atol dalam
iterasi maksimum → status `FailedToConverge`, bukan angka dipaksa.
Graf terputus: iterasi dari vektor initial bersemai seragam menyatakan
keterbatasan apa adanya.

## 17. K-core (Batagelj–Zaveršnik)

Pengupasan berulang node degree < k. Core number per node; k-core subgraph =
node dengan core ≥ k. O(V+E) dengan bucket degree.

## 18. Burt structural holes

- Constraint (Burt 1992): \(c_i=\sum_j (p_{ij}+\sum_q p_{iq}p_{qj})^2\),
  p_ij = proporsi investasi i ke j (bobot ternormalisasi out-strength).
- Effective size: \(n_i - \frac{2t}{\bar{}} \)… bentuk implementasi:
  size − (2·t_hubungan_antar_alter / (size))... — definisi operasional yang
  dipakai ditulis pada kode & test: untuk unweighted undirected,
  effective_size = Σ_j (1 − Σ_q p_iq·m_jq) dengan m_jq = 1 bila alter j
  terhubung q (Burt). Efficiency = effective_size / size. Directed memakai
  alter keluar. Batasan: interpretasi broker bergantung asumsi relasi.

## 19. Transitivity & local clustering

Undirected: global = 3·triangles / triples terhubung. Lokal per node:
2·e(N(v))/(deg(deg−1)); deg<2 → 0 (atau Undefined sesuai API grafik
directed: konversi ke undirected dinyatakan). Weighted clustering tidak
dicampur: versi weighted memakai metode Barrat bila diminta (terdokumentasi
pada fungsi). Transitivity ≠ rata-rata clustering lokal.

## 20. Reciprocity & assortativity

- Reciprocity directed: proporsi edge yang pasangannya ada (definisi bobot
  tak berbobot; loop tidak dihitung).
- Degree assortativity (Newman 2002): korelasi Pearson degree di ujung edge.
  Undirected dengan rumus excess-degree; directed memakai korelasi
  out-degree sumber vs in-degree target (dinyatakan eksplisit).

## 21. Diameter & average path length

Exact: BFS semua sumber (tereduksi per komponen untuk diameter komponen
terbesar bila diminta). Sampling: BFS dari k sumber bersemai; hasil
berlabel approximate + seed + jumlah sumber disimpan. Graf tak terhubung:
diameter = tak terdefinisi global → kembalikan diameter komponen terbesar
dengan catatan, bukan ∞.

## 22. Components, ego, shortest path

- WCC: union-find/BFS pada proyeksi undirected. SCC: Kosaraju iteratif
  (tanpa rekursi dalam).
- Ego: induced subgraph dalam radius 1–3 hop pada UI; facade menerima
  `max_hops` arbitrer. Directed mengikuti outgoing, undirected mengikuti kedua
  arah; edge asli dipertahankan bila kedua endpoint terpilih, termasuk
  multiedge/self-loop. ID asli dan hop dari seed disimpan.
- Shortest path: BFS (unweighted) / Dijkstra (cost ≥ 0); jalur tunggal
  deterministik (tie-break predecessor indeks terkecil). Target disconnected
  dikembalikan dengan `reachable=false`, bukan error atau jarak nol palsu.
  Alternatif semua jalur-terpendek tidak diimplementasikan (batasan dinyatakan).

## 23. Term relevance (NLP)

- Skor utama (gaya VOSviewer, van Eck et al. 2010 untuk term mapping):
  untuk term i, distribusi term lain yang ber-ko-okurensi P_i(j) dibandingkan
  distribusi global P(j); relevance_i = frekuensi_i × KL(P_i || P) /
  normalisasi... Bentuk operasional implementasi:
  \(rel_i = \sum_j P_i(j)\ln\frac{P_i(j)}{P(j)}\) dibobot frekuensi; tie-break
  alfabetis. Korpus < 20 dokumen → fallback TF-IDF (tf·ln(docfreq terbalik)),
  kriteria & parameter (fraksi top 0.6) dapat dikonfigurasi. Ini aproksimasi
  terinspirasi, bukan klaim identik perangkat referensi.

## 24. h/g/m-index

- h: maks h s.t. ≥h paper ≥ h sitasi. g: maks g s.t. Σ_{i≤g} cit_i ≥ g².
  m: h / tahun_aktif, tahun_aktif = tahun_terakhir − tahun_pertama + 1
  berdasarkan tahun publikasi entitas; bila tahun tidak diketahui →
  status Undefined (bukan tebakan).

## 25. Bradford zones

Sumber diurutkan menurun produktivitas (tie: nama). Zona dibuat dengan
menambah sumber sampai kumulatif artikel mencapai sepertiga total (zona 2)
dan dua pertiga (zona 3). Toleransi tie dinyatakan; tidak memaksa jumlah
sumber sama rata.

## 26. Lotka

Distribusi observasi f(n) = jumlah penulis dengan n paper. Eksponen β dari
regresi log f(n) vs log n (n≥1, f>0). Teoritis: C/n^β, C dinormalisasi agar
Σ=1 pada rentang teramati. KS distance sebagai diagnostik — tidak mengklaim
fit hanya dari visual.

## 27. Thematic map (Callon)

Per cluster kata: centrality = Σ bobot edge eksternal ke cluster lain;
density = Σ bobot edge internal / pasangan mungkin. Cut = median
centrality & density. Kuadran: Motor (tinggi/tinggi), Basic (tinggi/rendah),
Niche (rendah/tinggi), Emerging-or-Declining (rendah/rendah). Sensitif pada
thesaurus/threshold — dinyatakan.

## 28. Kleinberg burst (2-state, disederhanakan & dinyatakan)

- Referensi: Kleinberg (2003). Model: tiap tahun t, x_t kemunculan dari N_t
  dokumen, baseline rate p0 = Σx/ΣN. State 0 rate p0; state 1 rate
  p1 = min(0.999, s·p0), s=2 default. Viterbi meminimalkan
  −Σ log-lik binomial + γ·ln(T)·(transisi ke atas), γ default 1.
  Interval burst = run state 1 berurutan; strength = peningkatan log-likelihood
  selama interval vs selalu state 0. Batasan: 2-state (bukan multi-state
  berjenjang Kleinberg penuh), tanpa smoothing; dinyatakan eksplisit.

## 29. KDE heatmap

Gaussian 2D separable: konvolusi kernel radius 3σ pada grid (default 512;
1024 untuk export tinggi), boundary di-clamp (tepi berkurang kepadatan —
dinyatakan), bobot node = size param. Bukan histogram.

## 30. Label placement

Kandidat diurutkan prioritas (param: citations/TLS/betweenness/pagerank/
weight/custom) lalu ID. Spatial hash grid sel = ukuran label maks;
langkah bbox collision; label yang tak muat disembunyikan dan dilaporkan.
Tidak mengklaim nol overlap untuk label yang disembunyikan.

## 31. Benchmark (metodologi)

Dataset sintetis berlabel parameter (V 1k/10k/50k, E bervariasi, komponen
terputus) diuji sebagai test yang diabaikan default (`--ignored`) yang
dicatat developer di CI bila perlu; angka target master §26 adalah target
engineering, bukan jaminan universal, dan tidak diklaim tanpa run aktual.
Fungsi `estimate_memory` memakai checked arithmetic. Peta cakupan §26→evidence,
termasuk gap eksplisit untuk fixture nyata, resource metrics untuk operasi
lain, dan baseline lintas-runner, ada di
[`benchmarks/section26-coverage.md`](benchmarks/section26-coverage.md);
metodologi dan batas klaim ada di ADR-0015 dan
[`benchmarks/import-dedup-matrix.md`](benchmarks/import-dedup-matrix.md);
resource terinstrumentasi per operasi untuk workload
graf/viewport/render/analysis/export/network-build/ego-network/OQL-boundary
(dispatch `52250960578`, 45/15; sebelumnya `52180584439` 39/13,
`52173639358` 33/11, `52128595542` 24/8) ada di
[`benchmarks/resource-graph-matrix.md`](benchmarks/resource-graph-matrix.md);
cancellation untuk permukaan analisis non-import/non-layout/non-Louvain
(exact betweenness 20k, Leiden 50k; dispatch `52132673197`) ada di
[`benchmarks/analysis-cancellation-matrix.md`](benchmarks/analysis-cancellation-matrix.md);
overhead boundary UniFFI JSON untuk payload besar (viewport query / export
VOSviewer / import edge-list CSV pada grid 50k/200k, boundary vs typed
internal; dispatch `52141760797`) ada di
[`benchmarks/ffi-transfer-matrix.md`](benchmarks/ffi-transfer-matrix.md);
cancellation untuk export besar VOSviewer `.map` 50k dua jalur
(positions/atribut; dispatch `52170829691`) ada di
[`benchmarks/export-cancellation-matrix.md`](benchmarks/export-cancellation-matrix.md);
cancellation untuk bipartite projection Raw/Cosine (dispatch `52231112628`) ada di
[`benchmarks/bipartite-projection-cancellation-matrix.md`](benchmarks/bipartite-projection-cancellation-matrix.md);
cancellation untuk KDE heatmap (dispatch `52239169873`) ada di
[`benchmarks/kde-cancellation-matrix.md`](benchmarks/kde-cancellation-matrix.md);
cancellation untuk render dokumen SVG/PDF/PNG (dispatch `52242508545`) ada di
[`benchmarks/document-export-cancellation-matrix.md`](benchmarks/document-export-cancellation-matrix.md);
cancellation untuk ego network (facade engine, seed `0`/`12500`, hop ≤3; dispatch `52253262295`, 18/6) ada di
[`benchmarks/ego-cancellation-matrix.md`](benchmarks/ego-cancellation-matrix.md);
cancellation untuk shortest path (facade engine, BFS unweighted + Dijkstra non-negatif; ring 50k `0`→`25000`, grid 50k/200k `12500`→`49999`, weights non-uniform deterministik; dispatch `53033488768`/`53033491652`, 36/12; unweighted awal `53029355868`/`53029359120`, 18/6) ada di
[`benchmarks/shortest-path-cancellation-matrix.md`](benchmarks/shortest-path-cancellation-matrix.md);
cancellation untuk netgen network-build (cooccurrence 20k dan bibliographic coupling 5k; dispatch `53035798039`/`53035801139`, 18/6) ada di
[`benchmarks/netgen-cancellation-matrix.md`](benchmarks/netgen-cancellation-matrix.md);
bukti cancellation lintas-runner (ubuntu + windows-latest, seluruh sebelas matrix;
dispatch `52245018838`) ada di
[`benchmarks/windows-cancellation-matrix.md`](benchmarks/windows-cancellation-matrix.md).

## 32. Validasi analitik fixtures (master §22)

Fixture klasik dengan nilai analitis yang diverifikasi di
`rust/crates/bibsna-algo/src/metrics.rs` (modul `tests`):

- **K5** (lengkap): degree 4, transitivity 1, density 1, diameter 1,
  betweenness 0 — `classic_fixtures_analytic`.
- **C5** (cycle): degree 2, diameter 2, APL 1.5, betweenness 1 (tak
  ternormalisasi), k-core 2 — `classic_fixtures_analytic`.
- **Star**: degree/strength, center betweenness = C(4,2) = 6 —
  `degree_and_strength_star`, `betweenness_path_and_star`.
- **Path**: a-b-c-d betweenness 2.0 (unnormalized) dan 1/3 (ternormalisasi
  directred, (n-1)(n-2)) — `betweenness_path_and_star`,
  `directed_path_analytic_metrics`.
- **Directed path** `a→b→c→d`: out/in/total degree, betweenness 2.0 →
  1/3 (normalized), harmonic `1+1/2+1/3`, SCC = 4, WCC = 1, reciprocity
  0.0, `largest_wcc_ratio` = 1.0 — `directed_path_analytic_metrics`.
- **Branching DAG** `a→{b,c}→d`: betweenness b = c = 1/2 (dua jalur
  terpendek a→d), harmonic source = 2.5 — `branching_dag_analytic_metrics`.
- **Directed 3-cycle**: betweenness 1.0 dan harmonic 1.5 per node, SCC = 1 —
  `directed_cycle_analytic_metrics`.
- **Reciprocity**: penuh mutual = 1.0; campuran (2 dari 3 arc mutual) =
  2/3; graf tanpa arc → `MetricStatus::Undefined` (bukan angka
  fabrikasi) — `reciprocity_mutual_and_mixed`.
- **Dua komponen diskrit** `{a-b}`+`{c-d}`: harmonic 1.0, closeness WF
  1/3, WCC = 2, `largest_wcc_ratio` = 0.5 —
  `disconnected_two_components_analytic`.
- **Approximate vs exact betweenness** (master §22.4): graph path
  N=60; exact adalah bentuk tertutup `i*(N-1-i)`; sampling 10/20/40
  sumber (seed 42) — bitwise deterministik lintas-panggilan;
  Spearman rank correlation pada fixture ini ≥ 0.5 (batas smoke sanity,
  **bukan ambang universal** — master melarang satu nilai korelasi
  sebagai keberhasilan universal) — `approximate_betweenness_tracks_exact`.

**Belum divalidasi / tidak didukung (dinyatakan, bukan disembunyikan):**

- **Florentine Families**: fixture ini belum ditanamkan — tidak ada
  nilai referensi tepercaya yang tersedia secara offline untuk
  validasi analitik/oracle, dan kami tidak akan mengarang angka
  (CORE-HC-11). Validasi sejauh ini memakai fixture analitik di atas.
- **Graf signed**: belum didukung (tidak ada metrik signed di
  `bibsna-algo`); master §22.2 menyatakan fixture signed *jika
  didukung*.
- **OpenAlex JSON / abstract inverted index**: fixture parser ada di
  `bibsna-ingest`; validasi reference external (bukan oracle eksternal)
  tetap berupa unit test deterministis, bukan perbandingan ke sistem
  VOSviewer/Gephi.

### Validasi lanjutan (§22.2/§22.3/§22.5) — increment 2027-01-01

Fixture tambahan bernilai bentuk tertutup; nilai betweenness
diverifikasi terlebih dahulu terhadap oracle Brandes independen
(implementasi Python terpisah) sebelum test ditulis:

- **Star K_{1,5}** (`star_k1_5_analytic_metrics`): degree pusat 5 /
  daun 1; betweenness pusat C(5,2) = 10 (ternormalisasi 1.0), daun 0;
  harmonic pusat 5.0 / daun 3.0 (1 + 4·1/2); closeness WF pusat 1.0 /
  daun 5/9; diameter 2; transitivity 0.0 (tanpa segitiga); density
  1/3; average degree 5/3; 2-core kosong (core number 1); PageRank
  pusat 0.47297297… / daun 0.10540540… (titik tetap eksak, d = 0.85);
  Burt constraint pusat 1/5, daun 1.0; effective size pusat 5,
  efficiency 1.0.
- **K_5 lengkap** (`complete_graph_k5_analytic_metrics`): degree 4;
  betweenness 0; harmonic 4.0; closeness 1.0; density 1.0;
  transitivity 1.0; diameter 1; k-core 4 di semua node; PageRank
  seragam 0.2; eigenvector 1/√5 (all-ones adalah eigenvector dengan
  eigenvalue 4); Burt constraint 49/64, effective size 1,
  efficiency 1/4.
- **Cycle C_5** (`cycle_c5_analytic_metrics`): degree 2; betweenness
  1.0 per node; harmonic 3.0; closeness WF 2/3; density 0.5;
  transitivity 0.0; diameter 2; k-core 2; PageRank seragam 0.2;
  eigenvector seragam 1/√5 (eigenvalue 2).
- **Graf tertimbang** (`weighted_graph_analytic_metrics`): segitiga
  a-b 1.0, b-c 1.0, a-c 3.0 — betweenness tertimbang b = 1.0 (jalur
  a→c terpendek 2.0 via b), jalur tak tertimbang (direct) → 0.0;
  PageRank pada path tertimbang a-b 2.0, b-c 1.0 → a ≈ 0.3257,
  b ≈ 0.4865, c ≈ 0.1878 (titik tetap eksak); bobot negatif →
  `AlgoError::InvalidWeight` (bukan diabaikan diam-diam).
- **Determinism §22.5**: `leiden_determinism_same_seed` (community.rs,
  assignment identik lintas run dengan seed sama) dan
  `vos_mapping_is_deterministic_same_seed` (layouts.rs, koordinat
  identik). Louvain/F2A2/Fruchterman–Reingold/approximate-betweenness
  sudah memiliki test determinism sebelumnya.

Catatan metodologis: eigenvector centrality hanya di-assert untuk graf
non-bipartite yang konvergen (K_5, C_5). Pada graf bipartite seperti
star, matriks adjacency memiliki eigenvalue ±λ sehingga iterasi pangkat
memantul tanpa konvergen; nilai tidak dipaksakan di sana.
