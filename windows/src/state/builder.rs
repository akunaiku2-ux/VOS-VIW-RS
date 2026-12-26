//! Pengaturan Map Builder (W-04): mode, unit analisis, counting, ambang,
//! NLP EN/ID, dan thesaurus. Modul ini murni: tidak ada I/O dan tidak ada
//! algoritma baru. Pilihan UI hanya diterjemahkan menjadi parameter facade
//! `bibsna-core`/`bibsna-nlp`. Unit bipartit (kata kunci × makalah) memakai
//! proyeksi facade `bipartite_projection`.

use bibsna_core::engine::NetworkKind;
use bibsna_netgen::{
    CoauthorshipEntity, CocitationAspect, CountingMethod, KeywordField, NetworkBuildConfig,
};
use bibsna_nlp::{parse_thesaurus, StopwordSet, TermExtractionConfig, Thesaurus};

/// Mode analisis: bibliometrik atau jaringan sosial (SNA).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Bibliometric,
    Sna,
}

/// Unit analisis yang bisa dibangun.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    KeywordAll,
    KeywordAuthor,
    KeywordIndex,
    /// Istilah hasil ekstraksi NLP (`term_network`), memakai thesaurus.
    Terms,
    /// Bipartit kata kunci × makalah, diproyeksikan ke kata kunci (W-04).
    Bipartite,
    BibCoupling,
    Citation,
    CocitationRefs,
    Coauthorship,
}

impl Unit {
    /// Unit yang valid untuk sebuah mode (urutan = urutan tampilan).
    pub fn available(mode: Mode) -> &'static [Unit] {
        match mode {
            Mode::Bibliometric => &[
                Unit::KeywordAll,
                Unit::KeywordAuthor,
                Unit::KeywordIndex,
                Unit::Terms,
                Unit::Bipartite,
                Unit::BibCoupling,
                Unit::Citation,
                Unit::CocitationRefs,
            ],
            Mode::Sna => &[Unit::Coauthorship],
        }
    }

    /// Kunci i18n untuk label unit.
    pub fn label_key(self) -> &'static str {
        match self {
            Unit::KeywordAll => "builder.unit_keyword_all",
            Unit::KeywordAuthor => "builder.unit_keyword_author",
            Unit::KeywordIndex => "builder.unit_keyword_index",
            Unit::Terms => "builder.unit_terms",
            Unit::Bipartite => "builder.unit_bipartite",
            Unit::BibCoupling => "builder.unit_bib_coupling",
            Unit::Citation => "builder.unit_citation",
            Unit::CocitationRefs => "builder.unit_cocitation",
            Unit::Coauthorship => "builder.unit_coauthorship",
        }
    }

    /// Jenis jaringan facade; `None` untuk `Terms` (jalur `term_network`).
    pub fn network_kind(self) -> Option<NetworkKind> {
        match self {
            Unit::KeywordAll => Some(NetworkKind::KeywordCooccurrence(KeywordField::All)),
            Unit::KeywordAuthor => Some(NetworkKind::KeywordCooccurrence(KeywordField::Author)),
            Unit::KeywordIndex => Some(NetworkKind::KeywordCooccurrence(KeywordField::Index)),
            Unit::Terms | Unit::Bipartite => None,
            Unit::BibCoupling => Some(NetworkKind::BibliographicCoupling),
            Unit::Citation => Some(NetworkKind::Citation),
            Unit::CocitationRefs => Some(NetworkKind::Cocitation(CocitationAspect::References)),
            Unit::Coauthorship => Some(NetworkKind::Coauthorship(CoauthorshipEntity::Authors)),
        }
    }
}

/// Ukuran kemiripan proyeksi bipartit (W-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectionKind {
    Raw,
    Jaccard,
    Cosine,
}

impl ProjectionKind {
    pub const ALL: [ProjectionKind; 3] = [
        ProjectionKind::Raw,
        ProjectionKind::Jaccard,
        ProjectionKind::Cosine,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            ProjectionKind::Raw => "builder.projection_raw",
            ProjectionKind::Jaccard => "builder.projection_jaccard",
            ProjectionKind::Cosine => "builder.projection_cosine",
        }
    }

    pub fn core(self) -> bibsna_core::ProjectionMode {
        match self {
            ProjectionKind::Raw => bibsna_core::ProjectionMode::Raw,
            ProjectionKind::Jaccard => bibsna_core::ProjectionMode::Jaccard,
            ProjectionKind::Cosine => bibsna_core::ProjectionMode::Cosine,
        }
    }
}

/// Seluruh pilihan Map Builder. `PartialEq` dipakai untuk mendeteksi
/// bahwa peta perlu dibangun ulang.
#[derive(Debug, Clone, PartialEq)]
pub struct BuilderSettings {
    pub mode: Mode,
    pub unit: Unit,
    /// `true` = counting fractional; `false` = full.
    pub fractional: bool,
    /// Kemunculan minimum (ambang), minimal 1.
    pub min_occurrences: usize,
    /// `true` = stopword bahasa Indonesia; `false` = Inggris.
    pub indonesian: bool,
    /// Jumlah kata maksimum per istilah (1..=3).
    pub max_ngram: usize,
    /// Isi thesaurus (TSV `label<TAB>pengganti`); kosong = tanpa thesaurus.
    pub thesaurus_text: String,
    /// Ukuran proyeksi untuk unit bipartit.
    pub projection: ProjectionKind,
}

impl Default for BuilderSettings {
    fn default() -> Self {
        Self {
            mode: Mode::Bibliometric,
            unit: Unit::KeywordAll,
            fractional: false,
            min_occurrences: 2,
            indonesian: false,
            max_ngram: 2,
            thesaurus_text: String::new(),
            projection: ProjectionKind::Jaccard,
        }
    }
}

impl BuilderSettings {
    /// Pastikan unit termasuk dalam mode yang dipilih.
    pub fn normalize(&mut self) {
        let allowed = Unit::available(self.mode);
        if !allowed.contains(&self.unit) {
            self.unit = allowed[0];
        }
    }

    /// Parameter pembangunan jaringan.
    pub fn network_config(&self) -> NetworkBuildConfig {
        NetworkBuildConfig {
            counting: if self.fractional {
                CountingMethod::Fractional
            } else {
                CountingMethod::Full
            },
            min_occurrences: self.min_occurrences.max(1),
            ..NetworkBuildConfig::default()
        }
    }

    /// Parameter ekstraksi istilah NLP (stopword sesuai bahasa).
    pub fn term_config(&self) -> TermExtractionConfig {
        TermExtractionConfig {
            max_ngram: self.max_ngram.clamp(1, 3),
            stopwords: if self.indonesian {
                StopwordSet::indonesian()
            } else {
                StopwordSet::english()
            },
            ..TermExtractionConfig::default()
        }
    }

    /// Thesaurus hasil parse; `Ok(None)` bila teks kosong.
    pub fn thesaurus(&self) -> Result<Option<Thesaurus>, String> {
        if self.thesaurus_text.trim().is_empty() {
            return Ok(None);
        }
        parse_thesaurus(&self.thesaurus_text)
            .map(Some)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sna_mode_offers_only_coauthorship() {
        assert_eq!(Unit::available(Mode::Sna), &[Unit::Coauthorship]);
    }

    #[test]
    fn normalize_moves_unit_into_mode() {
        let mut s = BuilderSettings {
            mode: Mode::Sna,
            unit: Unit::KeywordAll,
            ..BuilderSettings::default()
        };
        s.normalize();
        assert_eq!(s.unit, Unit::Coauthorship);
    }

    #[test]
    fn terms_use_term_path_others_use_network_kind() {
        assert!(Unit::Terms.network_kind().is_none());
        for u in Unit::available(Mode::Bibliometric) {
            if *u != Unit::Terms && *u != Unit::Bipartite {
                assert!(u.network_kind().is_some(), "{u:?}");
            }
        }
    }

    #[test]
    fn bipartite_is_offered_and_uses_projection_path() {
        assert!(Unit::available(Mode::Bibliometric).contains(&Unit::Bipartite));
        assert!(Unit::Bipartite.network_kind().is_none());
        assert_eq!(
            ProjectionKind::Cosine.core(),
            bibsna_core::ProjectionMode::Cosine
        );
    }

    #[test]
    fn counting_and_threshold_map_to_config() {
        let s = BuilderSettings {
            fractional: true,
            min_occurrences: 0,
            ..BuilderSettings::default()
        };
        let c = s.network_config();
        assert_eq!(c.counting, CountingMethod::Fractional);
        assert_eq!(c.min_occurrences, 1, "ambang minimal 1");
    }

    #[test]
    fn ngram_is_clamped_to_one_to_three() {
        let low = BuilderSettings {
            max_ngram: 0,
            ..BuilderSettings::default()
        };
        let high = BuilderSettings {
            max_ngram: 9,
            ..BuilderSettings::default()
        };
        assert_eq!(low.term_config().max_ngram, 1);
        assert_eq!(high.term_config().max_ngram, 3);
    }

    #[test]
    fn empty_thesaurus_is_none() {
        let s = BuilderSettings {
            thesaurus_text: "   \n".to_string(),
            ..BuilderSettings::default()
        };
        assert!(s.thesaurus().unwrap().is_none());
    }

    #[test]
    fn thesaurus_rows_are_parsed() {
        let s = BuilderSettings {
            thesaurus_text: "machine learning\tML\n".to_string(),
            ..BuilderSettings::default()
        };
        let th = s.thesaurus().unwrap().expect("thesaurus");
        assert!(th.resolve("machine learning").is_some());
    }
}
