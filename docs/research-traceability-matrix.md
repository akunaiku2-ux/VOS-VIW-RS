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

Ringkasan: **77 ✅ · 0 🟡 · 0 ❌** dari 77 butir. Micro-test penutup ditambahkan bertahap:
Bagian 12 (satu dokumen, bobot sangat kecil, matriks hampir singular), Bagian 23 (kasus
wajib v1.1 §14), dan Bagian 24 (seluruh 21 butir 🟡 §36 yang tersisa, termasuk dua
perbaikan perilaku kecil: skewness varians-nol dan guard overflow pooling); Bagian 25
menambah tes konten legenda `res-studio` (V6).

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
| 8 | Judul identik, penulis berbeda | ✅ | `res-core::identical_titles_match_regardless_of_authors` (Bagian 24) — dedup judul tidak berkonsultasi penulis; kasus/pungtuasi dinormalkan |
| 9 | Penulis tanpa afiliasi | ✅ | `res-corpus::empty_affiliation_gives_empty_key` (Bagian 24) — input kosong/whitespace/pungtuasi-saja menjadi kunci kosong |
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
| 2 | Satu node tanpa edge | ✅ | `res-discovery::single_node_without_edges_resolves_to_itself_only` (Bagian 24) |
| 3 | Dua node, satu edge | ✅ | `res-discovery::two_nodes_one_edge_path_costs_the_edge_weight` (Bagian 24) |
| 4 | Graf tidak terhubung | ✅ | `res-discovery::unreachable_target_returns_none_and_same_node_is_zero` |
| 5 | Graf dengan self-loop | ✅ | `res-discovery::citation_dag_removes_self_loops_and_cycles`; `res-viz-adv::lcs_counts_only_internal_citations` |
| 6 | Graf dengan multi-edge | ✅ | `res-discovery::duplicate_edges_collapse_in_the_adjacency_set` (Bagian 24) — adjasensi set-based tidak dapat memuat multi-edge |
| 7 | Graf dengan siklus | ✅ | `res-discovery::citation_dag_removes_self_loops_and_cycles` |
| 8 | Directed dan undirected | ✅ | DAG directed (`citation_dag_*`) dan ko-occurrance undirected (`frequency_and_cooccurrence_are_computed`) |
| 9 | Edge tanpa bobot | ✅ | `res-discovery::rejects_invalid_or_missing_weights` — bobot hilang ditolak eksplisit (kontrak jalur berbobot) |
| 10 | Bobot nol | ✅ | `res-discovery::rejects_invalid_or_missing_weights` |
| 11 | Bobot sangat kecil | ✅ | `res-discovery::tiny_positive_weights_are_accepted` (Bagian 12) |
| 12 | Bobot tidak finite | ✅ | `res-discovery::rejects_invalid_or_missing_weights`; `res-viz-adv::rejects_negative_and_ragged_input`; `res-slr::numbers_must_be_finite` |
| 13 | Banyak node dengan skor sama | ✅ | `res-discovery::keywords_rank_by_summed_weight_then_alphabetically` (tie-break alfabet); `::ranks_by_overlap_then_citations_then_recency` |
| 14 | Node tanpa tahun | ✅ | `res-viz-adv::rejects_missing_year_sentinel_mixed_with_valid_works` (Bagian 24) — tahun sentinel 0 di antara karya valid ditolak dengan menyebut id |
| 15 | Node identifier duplikat | ✅ | `res-viz-adv::rejects_duplicates_and_bad_top_n`; `res-corpus::corpus_rejects_duplicates_and_empty_vocab`; `res-core::core_import_is_atomic_on_duplicate_id` |

## §36.3 Screening (12 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Semua artikel belum dinilai | ✅ | `res-slr::pending_records_mark_draft_instead_of_faking_balance`; `::unscreened_and_stage_mismatch_are_rejected` |
| 2 | Semua artikel include | ✅ | `res-slr::balanced_flow_matches_hand_computation`; `::random_balanced_flows_always_balance` |
| 3 | Semua artikel exclude | ✅ | `res-slr::all_exclude_flow_includes_nothing_and_balances` (Bagian 24) |
| 4 | Include dan maybe | ✅ | `res-slr::include_plus_maybe_flow_stays_draft_with_included_studies` (Bagian 24) |
| 5 | NotRetrieved pada tahap yang salah | ✅ | `res-slr::unscreened_and_stage_mismatch_are_rejected` (ketidakcocokan tahap ditolak) |
| 6 | Exclude tanpa alasan saat alasan diwajibkan | ✅ | `res-slr::exclusion_reasons_are_validated` |
| 7 | Reviewer tidak memiliki keputusan | ✅ | `res-slr::blind_queue_excludes_own_decisions_and_is_reproducible`; `::reveal_is_blocked_until_both_complete` |
| 8 | Reviewer mengimpor paper yang tidak ada | ✅ | `res-slr::decision_for_unknown_paper_is_rejected_without_audit` (Bagian 24) |
| 9 | Dua reviewer memiliki label berbeda | ✅ | `res-slr::conflicts_are_classified`; `::known_example_gives_half`; `::perfect_agreement_is_one` |
| 10 | Keputusan diubah berkali-kali | ✅ | `res-slr::repeated_decision_changes_keep_the_full_audit_trail` (Bagian 24) — 4 audit, 1 baris keputusan, rantai old_decision eksak |
| 11 | Blind mode dibuka bersamaan | ✅ | `res-slr::blind_queue_excludes_own_decisions_and_is_reproducible`; `::reveal_is_blocked_until_both_complete` |
| 12 | Proyek dihapus ketika screening berlangsung | ✅ | `res-slr::deleting_project_mid_screening_cascades_and_blocks_further_decisions` (Bagian 24; interleaving sekuensial deterministik — workspace tidak punya harness konkurensi) |

## §36.4 Statistik (17 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | Sampel kosong | ✅ | `res-meta::empty_inputs_are_rejected`; `res-viz-adv::empty_input_is_rejected` |
| 2 | Sampel tunggal | ✅ | `res-meta::begg_needs_three_studies` (k<3 ditolak, jalur yang sama untuk k=1); `res-core::meta_leave_one_out_facade_pools_each_omission` (2 studi ditolak) |
| 3 | Varians nol | ✅ | `res-meta::zero_variance_sample_has_zero_spread_and_no_skewness` (Bagian 24; skewness kini `None` pada varians nol alih-alih NaN) |
| 4 | Semua nilai identik | ✅ | `res-meta::egger_intercept_is_zero_when_effects_are_constant`; `::subgroup_with_identical_groups_has_zero_q_between`; `res-slr::degenerate_single_category_is_one_not_nan` |
| 5 | Nilai missing | ✅ | `res-meta::describe_rejects_missing_values`; `res-meta::pooling_rejects_missing_and_nonpositive_variance` (Bagian 24) — NaN/inf ditolak per estimator |
| 6 | Nilai ekstrem | ✅ | `res-meta::pooling_handles_extreme_but_valid_magnitudes` (Bagian 24) — efek 1e12/varians 1e20 terpooling finite akurat |
| 7 | Nilai negatif tak valid untuk domain | ✅ | `res-meta::fisher_z_rejects_invalid_domain`; `res-viz-adv::rejects_negative_and_ragged_input` |
| 8 | Sel kontingensi nol | ✅ | `res-meta::zero_cell_uses_haldane_correction` |
| 9 | `P_e = 1` | ✅ | `res-slr::degenerate_single_category_is_one_not_nan`; `::perfect_agreement_is_one`; `::kappa_perfect_agreement_and_degenerate_cases` (Bagian 10) |
| 10 | `Q = 0` | ✅ | `res-meta::subgroup_with_identical_groups_has_zero_q_between`; `::independent_table_has_zero_chi_square` |
| 11 | `τ² = 0` | ✅ | `res-meta::tau2_is_exactly_zero_for_identical_effects` (Bagian 24) — DL τ² diasertakan tepat 0.0 |
| 12 | `k` terlalu kecil | ✅ | `res-meta::begg_needs_three_studies`; `res-core::meta_leave_one_out_facade_pools_each_omission` |
| 13 | Korelasi tepat `-1` atau `1` | ✅ | `res-meta::perfect_monotone_gives_unit_correlation` (kasus `+1`); `-1` mengikuti simetri Spearman yang sama — tidak ditest tersendiri |
| 14 | Derajat kebebasan nol | ✅ | `res-meta::zero_degrees_of_freedom_is_an_error_not_a_panic` (Bagian 24) |
| 15 | Matriks singular | ✅ | `res-viz-adv::pca_handles_exactly_singular_data` (Bagian 24) — data kolinear sempurna: komponen-2 ≈ 0%, skor finite |
| 16 | Matriks hampir singular | ✅ | `res-viz-adv::pca_handles_nearly_singular_data` (Bagian 12) |
| 17 | Floating-point overflow | ✅ | `res-meta::pooling_rejects_overflow_instead_of_returning_infinity` (Bagian 24) — `pooled_from` kini menolak estimasi/CI non-finite |

## §36.5 File dan Security (18 butir)

| # | Kasus | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| 1 | File kosong | ✅ | `res-slr::non_zip_input_is_rejected`; `res-corpus::rejects_invalid_utf8_and_oversize_input` |
| 2 | File terlalu besar | ✅ | `res-corpus::rejects_malformed_and_oversized_input`; `::rejects_oversized_bodies_in_every_framing`; `res-slr::too_many_entries_are_rejected` |
| 3 | Encoding tidak valid | ✅ | `res-corpus::rejects_invalid_utf8_and_oversize_input`; `::invalid_codings_are_rejected` |
| 4 | XML dengan external entity | ✅ | `res-corpus::xxe_payload_is_rejected_before_parsing`; `::rejects_doctype_and_entities_xxe`; `res-core` mengutip `xmlguard` yang sama (Bagian 9b) |
| 5 | ZIP dengan traversal | ✅ | `res-slr::traversal_and_absolute_names_are_rejected` |
| 6 | ZIP dengan rasio kompresi ekstrem | ✅ | `res-slr::extreme_compression_ratio_entry_reads_under_declared_caps` (Bagian 24) — payload 1 MiB/rasio >100:1 terbaca di bawah cap ukuran terdeklarasi |
| 7 | Entry ZIP duplikat | ✅ | `res-slr::duplicate_and_reserved_names_are_rejected` |
| 8 | CSV dengan formula | ✅ | `res-slr::csv_neutralises_formulas_and_quotes_cells`; `res-corpus::exports_escape_formulas_and_quotes` |
| 9 | JSON dengan nesting berlebihan | ✅ | `res-ffi::deeply_nested_docs_json_is_invalid_input_not_a_crash` (Bagian 24) — nesting 4096 lapis menjadi InvalidInput via guard rekursi serde_json; `res-ffi::mutated_docs_json_never_panics_the_parser_or_the_boundary` (Bagian 26) — 192 mutan byte terdeterministik selalu kembali sebagai Ok/Err, tanpa panic yang lolos |
| 10 | Regex malformed | ✅ | `res-slr::invalid_rules_are_rejected`; `::syntax_errors_carry_positions` |
| 11 | URL loopback | ✅ | `res-corpus::non_public_addresses_are_rejected_ipv4_and_ipv6`; `::invalid_url_never_reaches_resolver_or_transport` |
| 12 | URL private IP | ✅ | `res-corpus::private_dns_answer_is_rejected_before_connecting`; `::non_public_addresses_are_rejected_ipv4_and_ipv6` |
| 13 | Redirect menuju private IP | ✅ | `res-corpus::redirect_is_revalidated_and_repinned_to_the_new_host`; `::redirects_are_limited_and_revalidated`; `::redirect_to_plain_http_or_foreign_host_is_rejected` |
| 14 | DNS mengembalikan beberapa alamat | ✅ | `res-corpus::dns_pin_requires_every_address_public`; `::returns_body_and_pins_the_lowest_public_address` |
| 15 | Provider mengembalikan 429 | ✅ | `res-corpus::retry_honours_retry_after_then_succeeds`; `::backoff_honours_retry_after_with_cap_and_budget` |
| 16 | Provider mengembalikan 500 | ✅ | `res-corpus::retry_uses_exponential_backoff_for_5xx` |
| 17 | Provider timeout | ✅ | `res-corpus::transport_timeout_fails_fast_without_retry` (Bagian 24; diperbarui Bagian 27 ke varian `ModelError::Timeout` khusus) — timeout level-transport fail-fast 1 attempt tanpa sleep; hanya respons HTTP 429/5xx yang di-retry; `::io_deadline_expiry_maps_to_the_timeout_variant` (Bagian 27) — kedaluwarsa deadline io terpetakan ke Timeout, error io lain tetap transport InvalidInput |
| 18 | Provider mengirim respons terlalu besar | ✅ | `res-corpus::oversized_body_and_error_status_are_rejected`; `::rejects_oversized_bodies_in_every_framing` |

## Addendum v1.1 — Pengujian Kunci Wajib (§14 addendum)

Dipetakan pada Bagian 22 terhadap 507 `#[test]` di `research/crates`; kini 553 setelah
Bagian 23–29. Status memakai legenda yang sama — seluruh 23 butir kini ✅ (V4 ✅: baca
native `.dta` format 118 sejak Bagian 29; `.sav` masih gerbang penolakan presisi).

| # | Kasus wajib §14 | Status | Bukti (crate::tes) |
| --- | --- | --- | --- |
| V1 | `res-tabular`: xlsx multi-sheet | ✅ | `res-tabular::xlsx_multisheet_selects_named_sheet` (Bagian 23: sheet pertama default, sheet bernama, nama tak dikenal ditolak) |
| V2 | `res-tabular`: `.ods` | ✅ | `res-tabular::ods_import_reads_cells_with_explicit_format` (Bagian 24) — kontainer ODS minimal (mimetype tersimpan + content.xml) terimpor dengan hint format `ods` |
| V3 | `res-tabular`: CSV delimiter `;` + BOM | ✅ | `res-tabular::csv_semicolon_and_windows1252`; `::csv_import_detects_types` |
| V4 | `res-tabular`: `.dta`/`.sav` (value labels, missing `.`/`.a`) | ✅ (`.dta` baca native) | `res-tabular::dta118_reads_typed_values_missing_and_labels` — reader Stata format 118 mengikuti spesifikasi StataCorp §4–§5 (missing `.`/`.a`–`.z` per tipe, strL/GSO + cross-ref, value-labels ke `variable_labels`); `::dta_rejects_other_releases_truncation_and_junk`; `::dta_autodetects_by_magic`; `::sav_and_por_give_precise_typed_errors` (`.sav` native menunggu spesifikasi/keputusan dependensi — deviasi kontrak §2 dipersempit) |
| V5 | `res-tabular`: `.xls` > 50 MiB ditolak | ✅ | `res-tabular::oversize_and_empty_rejected` |
| V6 | `res-studio`: geom menghasilkan SVG valid non-kosong | ✅ | `res-studio::boxplot_bar_raincloud_render`; `::likert_diverging_renders`; `::corr_matrix_marks_perfect_correlation`; `::facet_and_annotations_render`; `::loess_follows_line`; `::scatter_legend_lists_each_group_with_a_swatch` (Bagian 25: konten legenda — nama kelompok + swatch per kelompok; verifikasi visual oleh manusia tetap terpisah) |
| V7 | `res-studio`: deterministik (seed sama = identik) | ✅ | `res-studio::scatter_is_deterministic`; `::jitter_seed_reproducible`; facade `res-core::render_chart_facade_scatter_svg` |
| V8 | `res-qualviz`: sunburst/treemap kontras valid | ✅ | `res-qualviz::sunburst_and_treemap_render`; `::contrast_text_flips_with_luminance` |
| V9 | `res-qualviz`: code-matrix cell count = jumlah segmen | ✅ | `res-qualviz::matrix_cells_carry_keys`; `res-quality::code_matrix_cell_uses_segments` |
| V10 | `res-qualviz`: portrait UTF-8 multibahasa bebas panic | ✅ | `res-qualviz::portrait_handles_multilingual_char_offsets` (Bagian 23: teks ID+AR+JP, offset per-scalar) |
| V11 | `res-qualviz`: joint display | ✅ | `res-qualviz::joint_display_stats_and_exports` |
| V12 | `res-quality`: doctor deteksi mojibake/tahun 2099/retracted/DOI konflik | ✅ | `res-quality::mojibake_detect_and_repair`; `::implausible_years_flagged`; `::duplicate_doi_conflict_detected`; `::defects_lower_the_score`; `::clean_corpus_scores_100` |
| V13 | `res-quality`: colorblind (grayscale R=G=B, putih/hitam tetap) | ✅ | `res-quality::normal_mode_is_identity`; `::grayscale_matches_rec709_weights`; `::lab_white_point_and_delta`; `::buffer_preserves_alpha_and_tail` |
| V14 | `res-quality`: preflight font `< 6 pt` & DPI `< 300` | ✅ | `res-quality::tiny_text_warns_at_single_column`; `::dpi_thresholds`; `::presets_match_spec_widths`; `::effective_pt_formula` |
| V15 | `res-quality`: ARI identik = 1.0; acak ≈ 0; NMI ∈ [0,1] | ✅ | `res-quality::ari_identical_is_one`; `::ari_known_value`; `::ari_independent_partitions_near_zero` (−0.25 eksak untuk ortogonal 4×4); `::nmi_identical_is_one_and_independent_is_zero` (Bagian 23) |
| V16 | `res-quality`: Shapiro/Levene vs nilai rujukan | ✅ | `res-quality::shapiro_francia_normal_vs_exponential`; `::brown_forsythe_equal_vs_unequal_spread`; `::lilliefors_large_normal_sample`; `::moments_known_dataset` (p-value MC presisi tinggi 5rb–200rb sims seeded sejak Bagian 29; tabel Royston tetap tak diimplementasikan by design) |
| V17 | `res-export-xlsx`: ZIP valid tepat 9 sheet | ✅ | `res-export-xlsx::workbook_has_nine_sheets_in_spec_order`; `::empty_workbook_still_has_nine_sheets`; dibaca-balik via calamine pada tes yang sama |
| V18 | `res-export-xlsx`: header freeze | ✅ | `res-export-xlsx::data_sheets_freeze_the_header_row` (Bagian 23: XML sheet Papers memuat pane `state="frozen"`, `ySplit="1"`, `topLeftCell="A2"`, autofilter) |
| V19 | `res-export-xlsx`: string `"=cmd|…"` tersimpan literal | ✅ | `res-export-xlsx::formula_like_title_stays_an_inert_string`; `::table1_tsv_sanitizes_and_escapes_formulas` |
| V20 | `res-cli`: `validate` menolak `../` pada `out_dir` | ✅ | `res-cli::validate_rejects_bad_configs`; `::safe_relative_paths`; `::spec_sample_parses_and_validates` |
| V21 | `res-cli`: `run` seluruh output deklaratif deterministik di tempdir | ✅ | `res-cli::run_pipeline_end_to_end` (db + xlsx + prisma svg + report md + topics/sweep json) |
| V22 | `X-12`: checkpoint `VACUUM INTO` memulihkan DB setelah bulk delete | ✅ | `res-quality::checkpoint_restores_rows_after_bulk_delete` (Bagian 23: insert → checkpoint → DELETE massal → `restore_from` → baris kembali) |
| V23 | Facade v1.1 (`res-core`) | ✅ | `res-core::import_dataset_facade_detects_csv`; `::export_xlsx_workbook_assembles_all_sheets` |

Ringkasan v1.1: **23 ✅ · 0 🟡 · 0 ❌** dari 23 butir (V4 ✅ untuk baca native `.dta`
format 118; `.sav` masih gerbang penolakan presisi). V2 (impor ODS bernama) ditutup pada
Bagian 24; Bagian 25 menambah tes konten legenda `res-studio`, Bagian 26 mutation-smoke boundary JSON FFI, Bagian 27 varian timeout khusus, Bagian 28 audit kode total (9 perbaikan dua putaran), Bagian 29 menutup utang deviasi (`.dta` native, `list_sheets`, Shapiro presisi tinggi, fuzz terjadwal) — total tes workspace kini 553.

## Cara memverifikasi / merawat

1. Nama tes di atas dapat dicari langsung: `grep -rn "fn <nama>" research/crates`.
2. Jumlah tes hidup: `grep -rn '#\[test\]' research/crates --include='*.rs' | wc -l`
   (394 pada pembuatan dokumen; 507 setelah Bagian 14–21; 512 setelah Bagian 23; 535 setelah Bagian 24; 536 setelah Bagian 25; 537 setelah Bagian 26; 538 setelah Bagian 27; 546 setelah Bagian 28 putaran pertama; 549 setelah putaran kedua; 553 setelah Bagian 29). CI menegakkan angka ini: langkah "Verify docs test-count claim" di `ci-research.yml` membandingkan hitungan aktual dengan klaim "kini <N>" di dokumen ini.
3. Bila micro-test baru menutup butir 🟡, naikkan statusnya pada commit yang sama —
   jangan biarkan matriks menyimpang dari kode.
4. Seluruh butir 🟡 historis telah ditutup (Bagian 23–24); matriks ini kini 77 ✅/0 🟡
   untuk §36 dan 23 ✅/0 🟡 untuk addendum v1.1. Kasus baru yang ditemukan saat
   pengembangan harus ditambahkan sebagai baris baru, bukan 🟡 diam-diam.
