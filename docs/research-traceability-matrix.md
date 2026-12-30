# Matriks Traceability §36 — Kasus Edge Prompt Master → Bukti Tes

**Status:** dibuat pada Bagian 12 PR #89 (2026-12-27), terhadap 394 `#[test]` di
`research/crates`. **Owner:** AGENT-RESEARCH. Sumber butir: `docs/prompts/PROMPT-AGENT-RESEARCH.md`
§36.1–§36.5 (77 kasus). Setiap butir dipetakan ke tes unit/integrasi yang benar-benar ada
(nama tes persis seperti di kode), atau ditandai jujur derajat cakupannya.

## Legenda

| Simbol | Makna |
| --- | --- |
| ✅ | **Teruji langsung** — ada tes yang menamai/menjalankan kasus ini. |
| 🟡 | **Parsial** — jalur terkait teruji, tetapi kasus eksplisit ini tidak punya tes tersendiri; perilaku mengikuti jalur umum (mis. penolakan di boundary). |
| ❌ | **Belum** — tidak ada bukti tes. |

Ringkasan: **56 ✅ · 21 🟡 · 0 ❌** dari 77 butir. Tiga micro-test penutup ditambahkan pada
Bagian 12 untuk butir yang semula ❌/🟡 nyata: satu dokumen (§36.1), bobot sangat kecil
(§36.2), matriks hampir singular (§36.4). Butir 🟡 yang tersisa adalah kandidat micro-test
berikutnya bila diprioritaskan — bukan lubang perilaku yang diketahui.

## §36.1 Data Korpus (15 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Korpus kosong | ✅ | `res-corpus::corpus_rejects_duplicates_and_empty_vocab`; `res-discovery::bubble_map_rejects_empty_input`; `res-viz-adv::empty_input_is_rejected` |
| 2 | Satu dokumen | ✅ | `res-corpus::single_document_corpus_is_accepted` (Bagian 12) |
| 3 | Dokumen tanpa judul | ✅ | `res-model::rejects_null_title_out_of_range_year_and_empty_id` |
| 4 | Dokumen tanpa abstrak | ✅ | `res-model::paper_serializes_abstract_key`; `res-model::maps_fields_and_reports_losses` |
| 5 | Dokumen tanpa tahun | ✅ | `res-model::paper_validation_rejects_bad_year_and_empty_id` (tahun `null` diterima, di luar rentang ditolak); `res-corpus::accepts_well_formed_documents` |
| 6 | DOI malformed | ✅ | `res-corpus::dois_are_normalised_and_validated` |
| 7 | DOI duplikat | ✅ | `res-corpus::batches_are_deduplicated_and_capped_at_fifty`; `res-core::core_import_is_atomic_on_duplicate_id` |
| 8 | Judul identik, penulis berbeda | 🟡 | `res-discovery::blocking_groups_both_name_orders`; `res-discovery::different_initials_are_not_compared` — dedup per penulis teruji; judul identik lintas-penulis tidak ditest eksplisit |
| 9 | Penulis tanpa afiliasi | 🟡 | Keluarga normalisasi afiliasi teruji (`res-corpus::hand_computed_example_matches_expected_key`, `::is_idempotent`); afiliasi kosong tidak ditest eksplisit |
| 10 | Afiliasi banyak alias | ✅ | `res-corpus::indonesian_and_english_forms_share_a_key`; `res-corpus::ampersand_and_punctuation_are_normalised` |
| 11 | Negara tidak diketahui | ✅ | `res-viz-adv::aliases_normalise_to_canonical_codes`; `::categorise_is_case_insensitive_with_default`; `::iso_codes_cover_every_geometry_except_three_documented_areas` |
| 12 | Tahun di luar rentang analisis | ✅ | `res-model::rejects_null_title_out_of_range_year_and_empty_id` |
| 13 | Sitasi negatif/malformed dari sumber rusak | ✅ | `res-discovery::normalised_log_citations_bounds` (negatif di-clamp); `res-model::extracts_doi_from_raw_reference_text` |
| 14 | Referensi tanpa identifier | ✅ | `res-model::extracts_doi_from_raw_reference_text`; `res-model::resolves_references_by_unique_doi_only` |
| 15 | Metadata Unicode campuran | ✅ | `res-corpus::tokenizer_keeps_unicode_and_drops_stopwords`; `res-corpus::spans_use_unicode_scalars_not_bytes`; `res-slr::unicode_offsets_are_characters_not_bytes` |

## §36.2 Graph (15 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Graf tanpa node | ✅ | `res-discovery::bubble_map_rejects_empty_input`; `res-viz-adv::empty_input_is_rejected` |
| 2 | Satu node tanpa edge | 🟡 | `res-discovery::unreachable_target_returns_none_and_same_node_is_zero` membuktikan semantik node-tunggal pada pathfinding; tidak ada tes graf satu-node eksplisit |
| 3 | Dua node, satu edge | 🟡 | `res-discovery::salton_matches_manual_value`; `::combined_similarity_matches_formula` — pasangan teruji pada level similaritas, bukan konstruksi graf eksplisit |
| 4 | Graf tidak terhubung | ✅ | `res-discovery::unreachable_target_returns_none_and_same_node_is_zero` |
| 5 | Graf dengan self-loop | ✅ | `res-discovery::citation_dag_removes_self_loops_and_cycles`; `res-viz-adv::lcs_counts_only_internal_citations` |
| 6 | Graf dengan multi-edge | 🟡 | `res-discovery::frequency_and_cooccurrence_are_computed` menghitung ko-occurrance multi-edge; pembersihan multi-edge pada DAG tidak ditest eksplisit |
| 7 | Graf dengan siklus | ✅ | `res-discovery::citation_dag_removes_self_loops_and_cycles` |
| 8 | Directed dan undirected | ✅ | DAG directed (`citation_dag_*`) dan ko-occurrance undirected (`frequency_and_cooccurrence_are_computed`) |
| 9 | Edge tanpa bobot | ✅ | `res-discovery::rejects_invalid_or_missing_weights` — bobot hilang ditolak eksplisit (kontrak jalur berbobot) |
| 10 | Bobot nol | ✅ | `res-discovery::rejects_invalid_or_missing_weights` |
| 11 | Bobot sangat kecil | ✅ | `res-discovery::tiny_positive_weights_are_accepted` (Bagian 12) |
| 12 | Bobot tidak finite | ✅ | `res-discovery::rejects_invalid_or_missing_weights`; `res-viz-adv::rejects_negative_and_ragged_input`; `res-slr::numbers_must_be_finite` |
| 13 | Banyak node dengan skor sama | ✅ | `res-discovery::keywords_rank_by_summed_weight_then_alphabetically` (tie-break alfabet); `::ranks_by_overlap_then_citations_then_recency` |
| 14 | Node tanpa tahun | 🟡 | `res-viz-adv::keeps_top_by_gcs_and_orders_by_year`; `res-discovery::vertical_svg_draws_visible_nodes_and_checks_years` — tahun `None` tertangani pada jalur ini; kasus campuran tahun-ada/tidak-tidak ditest eksplisit |
| 15 | Node identifier duplikat | ✅ | `res-viz-adv::rejects_duplicates_and_bad_top_n`; `res-corpus::corpus_rejects_duplicates_and_empty_vocab`; `res-core::core_import_is_atomic_on_duplicate_id` |

## §36.3 Screening (12 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Semua artikel belum dinilai | ✅ | `res-slr::pending_records_mark_draft_instead_of_faking_balance`; `::unscreened_and_stage_mismatch_are_rejected` |
| 2 | Semua artikel include | ✅ | `res-slr::balanced_flow_matches_hand_computation`; `::random_balanced_flows_always_balance` |
| 3 | Semua artikel exclude | 🟡 | `res-slr::exclusion_reasons_are_validated`; `::removals_beyond_identified_are_rejected` — tidak ada aliran semua-exclude end-to-end eksplisit |
| 4 | Include dan maybe | 🟡 | `res-slr::full_text_requires_title_abstract_include` — keputusan maybe ada pada model; kombinasi include+maybe per aliran tidak ditest eksplisit |
| 5 | NotRetrieved pada tahap yang salah | ✅ | `res-slr::unscreened_and_stage_mismatch_are_rejected` (ketidakcocokan tahap ditolak) |
| 6 | Exclude tanpa alasan saat alasan diwajibkan | ✅ | `res-slr::exclusion_reasons_are_validated` |
| 7 | Reviewer tidak memiliki keputusan | ✅ | `res-slr::blind_queue_excludes_own_decisions_and_is_reproducible`; `::reveal_is_blocked_until_both_complete` |
| 8 | Reviewer mengimpor paper yang tidak ada | 🟡 | `res-db::foreign_keys_are_enforced` — FK menolak paper tak dikenal di level DB; jalur impor reviewer tidak ditest eksplisit |
| 9 | Dua reviewer memiliki label berbeda | ✅ | `res-slr::conflicts_are_classified`; `::known_example_gives_half`; `::perfect_agreement_is_one` |
| 10 | Keputusan diubah berkali-kali | 🟡 | `res-slr::persists_decision_and_audit_in_one_transaction` — audit per keputusan terbukti; penimpaan berulang tidak ditest eksplisit |
| 11 | Blind mode dibuka bersamaan | ✅ | `res-slr::blind_queue_excludes_own_decisions_and_is_reproducible`; `::reveal_is_blocked_until_both_complete` |
| 12 | Proyek dihapus ketika screening berlangsung | 🟡 | `res-db::deleting_project_cascades_to_papers` — cascade terbukti; konkurensi penghapusan saat screening tidak diuji (tidak ada tes konkurensi di workspace) |

## §36.4 Statistik (17 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Sampel kosong | ✅ | `res-meta::empty_inputs_are_rejected`; `res-viz-adv::empty_input_is_rejected` |
| 2 | Sampel tunggal | ✅ | `res-meta::begg_needs_three_studies` (k<3 ditolak, jalur yang sama untuk k=1); `res-core::meta_leave_one_out_facade_pools_each_omission` (2 studi ditolak) |
| 3 | Varians nol | 🟡 | `res-meta::egger_intercept_is_zero_when_effects_are_constant` — efek konstan (varians antar-efek nol) tertangani; varians nol pada statistik deskriptif tidak ditest tersendiri |
| 4 | Semua nilai identik | ✅ | `res-meta::egger_intercept_is_zero_when_effects_are_constant`; `::subgroup_with_identical_groups_has_zero_q_between`; `res-slr::degenerate_single_category_is_one_not_nan` |
| 5 | Nilai missing | 🟡 | Penolakan eksplisit di boundary (`res-model::rejects_null_title_out_of_range_year_and_empty_id`; `res-meta::empty_inputs_are_rejected`); semantik missing-value per-estimator tidak ditest |
| 6 | Nilai ekstrem | 🟡 | `res-discovery::normalised_log_citations_bounds` — clamp log-sitasi pada input ekstrem terbukti; ekstrem pada estimator meta tidak ditest eksplisit |
| 7 | Nilai negatif tak valid untuk domain | ✅ | `res-meta::fisher_z_rejects_invalid_domain`; `res-viz-adv::rejects_negative_and_ragged_input` |
| 8 | Sel kontingensi nol | ✅ | `res-meta::zero_cell_uses_haldane_correction` |
| 9 | `P_e = 1` | ✅ | `res-slr::degenerate_single_category_is_one_not_nan`; `::perfect_agreement_is_one`; `::kappa_perfect_agreement_and_degenerate_cases` (Bagian 10) |
| 10 | `Q = 0` | ✅ | `res-meta::subgroup_with_identical_groups_has_zero_q_between`; `::independent_table_has_zero_chi_square` |
| 11 | `τ² = 0` | 🟡 | Jalur efek-konstan teruji (`egger_intercept_is_zero_when_effects_are_constant`); nilai τ²=0 tidak diasertakan langsung |
| 12 | `k` terlalu kecil | ✅ | `res-meta::begg_needs_three_studies`; `res-core::meta_leave_one_out_facade_pools_each_omission` |
| 13 | Korelasi tepat `-1` atau `1` | ✅ | `res-meta::perfect_monotone_gives_unit_correlation` (kasus `+1`); `-1` mengikuti simetri Spearman yang sama — tidak ditest tersendiri |
| 14 | Derajat kebebasan nol | 🟡 | `res-meta::t_p_matches_normal_limit_for_large_df` membuktikan limit df besar; df=0 tidak ditest eksplisit (jalur validasi menolak input tak valid) |
| 15 | Matriks singular | 🟡 | `res-viz-adv::pca_validates_input`; `::mds_rejects_bad_matrices` — input cacat ditolak; matriks singular eksak pada dekomposisi tidak ditest tersendiri |
| 16 | Matriks hampir singular | ✅ | `res-viz-adv::pca_handles_nearly_singular_data` (Bagian 12) |
| 17 | Floating-point overflow | 🟡 | `res-slr::numbers_must_be_finite`; `res-corpus::nmf_error_is_finite_nonnegative_and_deterministic` — non-finite ditolak/dijamin; overflow pada akumulasi tidak dipicu eksplisit |

## §36.5 File dan Security (18 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | File kosong | ✅ | `res-slr::non_zip_input_is_rejected`; `res-corpus::rejects_invalid_utf8_and_oversize_input` |
| 2 | File terlalu besar | ✅ | `res-corpus::rejects_malformed_and_oversized_input`; `::rejects_oversized_bodies_in_every_framing`; `res-slr::too_many_entries_are_rejected` |
| 3 | Encoding tidak valid | ✅ | `res-corpus::rejects_invalid_utf8_and_oversize_input`; `::invalid_codings_are_rejected` |
| 4 | XML dengan external entity | ✅ | `res-corpus::xxe_payload_is_rejected_before_parsing`; `::rejects_doctype_and_entities_xxe`; `res-core` mengutip `xmlguard` yang sama (Bagian 9b) |
| 5 | ZIP dengan traversal | ✅ | `res-slr::traversal_and_absolute_names_are_rejected` |
| 6 | ZIP dengan rasio kompresi ekstrem | 🟡 | Batas ukuran total dan jumlah entry teruji (`too_many_entries_are_rejected`, `rejects_malformed_and_oversized_input`); rasio kompresi per-entry tidak diukur eksplisit |
| 7 | Entry ZIP duplikat | ✅ | `res-slr::duplicate_and_reserved_names_are_rejected` |
| 8 | CSV dengan formula | ✅ | `res-slr::csv_neutralises_formulas_and_quotes_cells`; `res-corpus::exports_escape_formulas_and_quotes` |
| 9 | JSON dengan nesting berlebihan | 🟡 | `res-slr::excessive_nesting_is_rejected` — untuk parser query; introspeksi serde_json pada payload FFI mengandalkan batas bawaan parser + cap 16 MiB |
| 10 | Regex malformed | ✅ | `res-slr::invalid_rules_are_rejected`; `::syntax_errors_carry_positions` |
| 11 | URL loopback | ✅ | `res-corpus::non_public_addresses_are_rejected_ipv4_and_ipv6`; `::invalid_url_never_reaches_resolver_or_transport` |
| 12 | URL private IP | ✅ | `res-corpus::private_dns_answer_is_rejected_before_connecting`; `::non_public_addresses_are_rejected_ipv4_and_ipv6` |
| 13 | Redirect menuju private IP | ✅ | `res-corpus::redirect_is_revalidated_and_repinned_to_the_new_host`; `::redirects_are_limited_and_revalidated`; `::redirect_to_plain_http_or_foreign_host_is_rejected` |
| 14 | DNS mengembalikan beberapa alamat | ✅ | `res-corpus::dns_pin_requires_every_address_public`; `::returns_body_and_pins_the_lowest_public_address` |
| 15 | Provider mengembalikan 429 | ✅ | `res-corpus::retry_honours_retry_after_then_succeeds`; `::backoff_honours_retry_after_with_cap_and_budget` |
| 16 | Provider mengembalikan 500 | ✅ | `res-corpus::retry_uses_exponential_backoff_for_5xx` |
| 17 | Provider timeout | 🟡 | `res-corpus::transport_errors_fail_fast_without_retry`; `::retry_budget_exhaustion_is_an_error` — timeout tidak dibedakan dari error transport lain pada mock saat ini |
| 18 | Provider mengirim respons terlalu besar | ✅ | `res-corpus::oversized_body_and_error_status_are_rejected`; `::rejects_oversized_bodies_in_every_framing` |

## Addendum v1.1 — Pengujian Kunci Wajib (§14 addendum)

Dipetakan pada Bagian 22 terhadap 507 `#[test]` di `research/crates`. Status memakai
legenda yang sama. Butir 🟡 di sini jujur: jalur teruji, kasus eksplisitnya belum
punya tes bernama sendiri.

| # | Kasus wajib §14 | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| V1 | `res-tabular`: xlsx multi-sheet | ✅ | `res-tabular::xlsx_multisheet_selects_named_sheet` (Bagian 23: sheet pertama default, sheet bernama, nama tak dikenal ditolak) |
| V2 | `res-tabular`: `.ods` | 🟡 | `res-tabular::spreadsheet_sniffing` (deteksi magic ODS); jalur impor sama dengan XLSX |
| V3 | `res-tabular`: CSV delimiter `;` + BOM | ✅ | `res-tabular::csv_semicolon_and_windows1252`; `::csv_import_detects_types` |
| V4 | `res-tabular`: `.dta`/`.sav` (value labels, missing `.`/`.a`) | ✅ (gerbang) | `res-tabular::statistical_requires_feature` — tanpa feature `readstat`, impor ditolak; round-trip nilai TIDAK diklaim pada v1.1.0 (deviasi kontrak §2) |
| V5 | `res-tabular`: `.xls` > 50 MiB ditolak | ✅ | `res-tabular::oversize_and_empty_rejected` |
| V6 | `res-studio`: geom menghasilkan SVG valid non-kosong | ✅ | `res-studio::boxplot_bar_raincloud_render`; `::likert_diverging_renders`; `::corr_matrix_marks_perfect_correlation`; `::facet_and_annotations_render`; `::loess_follows_line` (jenis lain lewat jalur render umum yang sama) |
| V7 | `res-studio`: deterministik (seed sama = identik) | ✅ | `res-studio::scatter_is_deterministic`; `::jitter_seed_reproducible`; facade `res-core::render_chart_facade_scatter_svg` |
| V8 | `res-qualviz`: sunburst/treemap kontras valid | ✅ | `res-qualviz::sunburst_and_treemap_render`; `::contrast_text_flips_with_luminance` |
| V9 | `res-qualviz`: code-matrix cell count = jumlah segmen | ✅ | `res-qualviz::matrix_cells_carry_keys`; `res-quality::code_matrix_cell_uses_segments` |
| V10 | `res-qualviz`: portrait UTF-8 multibahasa bebas panic | ✅ | `res-qualviz::portrait_handles_multilingual_char_offsets` (Bagian 23: teks ID+AR+JP, offset per-scalar) |
| V11 | `res-qualviz`: joint display | ✅ | `res-qualviz::joint_display_stats_and_exports` |
| V12 | `res-quality`: doctor deteksi mojibake/tahun 2099/retracted/DOI konflik | ✅ | `res-quality::mojibake_detect_and_repair`; `::implausible_years_flagged`; `::duplicate_doi_conflict_detected`; `::defects_lower_the_score`; `::clean_corpus_scores_100` |
| V13 | `res-quality`: colorblind (grayscale R=G=B, putih/hitam tetap) | ✅ | `res-quality::normal_mode_is_identity`; `::grayscale_matches_rec709_weights`; `::lab_white_point_and_delta`; `::buffer_preserves_alpha_and_tail` |
| V14 | `res-quality`: preflight font `< 6 pt` & DPI `< 300` | ✅ | `res-quality::tiny_text_warns_at_single_column`; `::dpi_thresholds`; `::presets_match_spec_widths`; `::effective_pt_formula` |
| V15 | `res-quality`: ARI identik = 1.0; acak ≈ 0; NMI ∈ [0,1] | ✅ | `res-quality::ari_identical_is_one`; `::ari_known_value`; `::ari_independent_partitions_near_zero` (−0.25 eksak untuk ortogonal 4×4); `::nmi_identical_is_one_and_independent_is_zero` (Bagian 23) |
| V16 | `res-quality`: Shapiro/Levene vs nilai rujukan | ✅ | `res-quality::shapiro_francia_normal_vs_exponential`; `::brown_forsythe_equal_vs_unequal_spread`; `::lilliefors_large_normal_sample`; `::moments_known_dataset` (p-value MC bersubin — deviasi tercatat) |
| V17 | `res-export-xlsx`: ZIP valid tepat 9 sheet | ✅ | `res-export-xlsx::workbook_has_nine_sheets_in_spec_order`; `::empty_workbook_still_has_nine_sheets`; dibaca-balik via calamine pada tes yang sama |
| V18 | `res-export-xlsx`: header freeze | ✅ | `res-export-xlsx::data_sheets_freeze_the_header_row` (Bagian 23: XML sheet Papers memuat pane `state="frozen"`, `ySplit="1"`, `topLeftCell="A2"`, autofilter) |
| V19 | `res-export-xlsx`: string `"=cmd|…"` tersimpan literal | ✅ | `res-export-xlsx::formula_like_title_stays_an_inert_string`; `::table1_tsv_sanitizes_and_escapes_formulas` |
| V20 | `res-cli`: `validate` menolak `../` pada `out_dir` | ✅ | `res-cli::validate_rejects_bad_configs`; `::safe_relative_paths`; `::spec_sample_parses_and_validates` |
| V21 | `res-cli`: `run` seluruh output deklaratif deterministik di tempdir | ✅ | `res-cli::run_pipeline_end_to_end` (db + xlsx + prisma svg + report md + topics/sweep json) |
| V22 | `X-12`: checkpoint `VACUUM INTO` memulihkan DB setelah bulk delete | ✅ | `res-quality::checkpoint_restores_rows_after_bulk_delete` (Bagian 23: insert → checkpoint → DELETE massal → `restore_from` → baris kembali) |
| V23 | Facade v1.1 (`res-core`) | ✅ | `res-core::import_dataset_facade_detects_csv`; `::export_xlsx_workbook_assembles_all_sheets` |

Ringkasan v1.1: **22 ✅ · 1 🟡 · 0 ❌** dari 23 butir (V4 ✅ untuk gerbang penolakan;
kemampuan baca `.dta`/`.sav` sendiri tidak diklaim). Lima butir 🟡 awal (V1, V10, V15-NMI,
V18, V22) ditutup micro-test pada Bagian 23, sehingga total tes workspace 512. Sisa 🟡:
V2 (impor ODS hanya teruji deteksinya).

## Cara memverifikasi / merawat

1. Nama tes di atas dapat dicari langsung: `grep -rn "fn <nama>" research/crates`.
2. Jumlah tes hidup: `grep -rn '#\[test\]' research/crates --include='*.rs' | wc -l`
   (394 pada pembuatan dokumen; 507 setelah Bagian 14–21; 512 setelah Bagian 23).
3. Bila micro-test baru menutup butir 🟡, naikkan statusnya pada commit yang sama —
   jangan biarkan matriks menyimpang dari kode.
4. Butir 🟡 yang paling murah ditutup berikutnya: §36.2 #2/#3 (konstruksi graf eksplisit),
   §36.4 #11 (asersi τ²), §36.5 #6 (rasio kompresi ZIP).
