//! Built-in English and Indonesian stopword lists (master §11.3).
//!
//! The lists are conventional function-word sets compiled for this project
//! (not claimed "complete" for any domain). Custom/project stopwords can be
//! layered via [`StopwordSet::with_custom`]. All entries are stored
//! lowercase; matching is on normalized tokens from `tokenize` (which
//! lowercases).

use std::collections::BTreeSet;

/// A stopword set with audit-friendly add/remove of custom terms.
#[derive(Debug, Clone, Default)]
pub struct StopwordSet {
    words: BTreeSet<String>,
    /// Custom additions/removals applied on top of a base list, for audit.
    pub custom_added: Vec<String>,
    pub custom_removed: Vec<String>,
}

impl StopwordSet {
    /// Start from an explicit word list (normalized to lowercase).
    pub fn from_words<I: IntoIterator<Item = String>>(words: I) -> Self {
        Self {
            words: words.into_iter().map(|w| w.to_lowercase()).collect(),
            custom_added: Vec::new(),
            custom_removed: Vec::new(),
        }
    }

    /// Built-in English set.
    pub fn english() -> Self {
        Self::from_words(english_stopwords())
    }

    /// Built-in Indonesian set.
    pub fn indonesian() -> Self {
        Self::from_words(indonesian_stopwords())
    }

    /// Union of a base set with extra custom words (recorded for audit).
    pub fn with_custom(mut self, extra: &[String]) -> Self {
        for w in extra {
            let w = w.to_lowercase();
            if self.words.insert(w.clone()) {
                self.custom_added.push(w);
            }
        }
        self
    }

    /// Remove words from the set (recorded for audit).
    pub fn without(mut self, remove: &[String]) -> Self {
        for w in remove {
            let w = w.to_lowercase();
            if self.words.remove(&w) {
                self.custom_removed.push(w);
            }
        }
        self
    }

    /// Whether a (lowercase) token is a stopword.
    pub fn contains(&self, token: &str) -> bool {
        self.words.contains(token)
    }

    /// Number of stopwords.
    pub fn len(&self) -> usize {
        self.words.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// Sorted snapshot of all stopwords (for export/audit).
    pub fn words(&self) -> Vec<String> {
        self.words.iter().cloned().collect()
    }
}

/// Conventional English function words (articles, pronouns, prepositions,
/// auxiliaries, and common academic connectors).
pub fn english_stopwords() -> Vec<String> {
    const WORDS: &[&str] = &[
        "a",
        "an",
        "the",
        "and",
        "or",
        "but",
        "if",
        "while",
        "although",
        "though",
        "because",
        "since",
        "so",
        "as",
        "at",
        "by",
        "for",
        "from",
        "in",
        "into",
        "of",
        "on",
        "to",
        "with",
        "without",
        "within",
        "between",
        "through",
        "during",
        "before",
        "after",
        "above",
        "below",
        "under",
        "over",
        "against",
        "among",
        "per",
        "via",
        "is",
        "are",
        "was",
        "were",
        "be",
        "been",
        "being",
        "am",
        "do",
        "does",
        "did",
        "done",
        "have",
        "has",
        "had",
        "having",
        "can",
        "could",
        "may",
        "might",
        "must",
        "shall",
        "should",
        "will",
        "would",
        "i",
        "you",
        "he",
        "she",
        "it",
        "we",
        "they",
        "me",
        "him",
        "her",
        "us",
        "them",
        "my",
        "your",
        "his",
        "its",
        "our",
        "their",
        "this",
        "that",
        "these",
        "those",
        "there",
        "here",
        "what",
        "which",
        "who",
        "whom",
        "whose",
        "when",
        "where",
        "why",
        "how",
        "all",
        "any",
        "both",
        "each",
        "few",
        "more",
        "most",
        "other",
        "some",
        "such",
        "no",
        "nor",
        "not",
        "only",
        "own",
        "same",
        "than",
        "too",
        "very",
        "just",
        "also",
        "now",
        "then",
        "once",
        "again",
        "further",
        "once",
        "hereby",
        "whereby",
        "thereby",
        "about",
        "up",
        "down",
        "out",
        "off",
        "again",
        "further",
        "then",
        "once",
        "both",
        "each",
        "few",
        "more",
        "most",
        "other",
        "some",
        "such",
        "only",
        "own",
        "same",
        "so",
        "than",
        "too",
        "very",
        "can",
        "will",
        "just",
        "should",
        "now",
        "study",
        "studies",
        "paper",
        "result",
        "results",
        "show",
        "shows",
        "shown",
        "using",
        "used",
        "use",
        "based",
        "one",
        "two",
        "first",
        "second",
        "however",
        "therefore",
        "thus",
        "hence",
        "moreover",
        "furthermore",
        "nevertheless",
        "nonetheless",
        "instead",
        "otherwise",
        "finally",
        "recently",
        "currently",
        "previously",
    ];
    let unique: std::collections::BTreeSet<&str> = WORDS.iter().copied().collect();
    unique.into_iter().map(|s| s.to_string()).collect()
}

/// Conventional Indonesian function words (termasuk kata tugas umum dan
/// penghubung akademik umum). Tidak diklaim lengkap untuk domain tertentu.
pub fn indonesian_stopwords() -> Vec<String> {
    const WORDS: &[&str] = &[
        "yang",
        "dan",
        "di",
        "ke",
        "dari",
        "untuk",
        "dengan",
        "pada",
        "adalah",
        "ini",
        "itu",
        "sebagai",
        "dalam",
        "tidak",
        "akan",
        "juga",
        "atau",
        "karena",
        "oleh",
        "dapat",
        "memiliki",
        "telah",
        "sudah",
        "belum",
        "sangat",
        "lebih",
        "paling",
        "semua",
        "setiap",
        "suatu",
        "suara",
        "suatu",
        "para",
        "nya",
        "kami",
        "kita",
        "mereka",
        "dia",
        "ia",
        "saya",
        "kamu",
        "aku",
        "anda",
        "beliau",
        "hal",
        "tersebut",
        "tersebut",
        "bahwa",
        "agar",
        "supaya",
        "sehingga",
        "namun",
        "tetapi",
        "melainkan",
        "sedangkan",
        "sementara",
        "ketika",
        "saat",
        "waktu",
        "sebelum",
        "sesudah",
        "setelah",
        "selama",
        "antara",
        "terhadap",
        "tentang",
        "mengenai",
        "berdasarkan",
        "menurut",
        "melalui",
        "dengan",
        "tanpa",
        "beserta",
        "bersama",
        "dalam",
        "atas",
        "bawah",
        "melalui",
        "menjadi",
        "merupakan",
        "termasuk",
        "yaitu",
        "yakni",
        "antara",
        "lain",
        "lainnya",
        "satu",
        "dua",
        "pertama",
        "kedua",
        "ketiga",
        "banyak",
        "sedikit",
        "beberapa",
        "bukan",
        "bukanlah",
        "hanya",
        "saja",
        "pun",
        "juga",
        "pula",
        "sekali",
        "sangat",
        "terlalu",
        "cukup",
        "agak",
        "kurang",
        "lebih",
        "paling",
        "semakin",
        "makin",
        "kini",
        "sekarang",
        "saat",
        "ini",
        "kemudian",
        "selanjutnya",
        "akhirnya",
        "awal",
        "akhir",
        "mula",
        "sejak",
        "hingga",
        "sampai",
        "selalu",
        "sering",
        "kadang",
        "pernah",
        "belum",
        "masih",
        "sudah",
        "telah",
        "sedang",
        "akan",
        "hendak",
        "ingin",
        "dapat",
        "bisa",
        "mungkin",
        "harus",
        "perlu",
        "wajib",
        "boleh",
        "dimungkinkan",
        "seharusnya",
        "penelitian",
        "studi",
        "hasil",
        "menunjukkan",
        "terlihat",
        "bahwa",
        "oleh",
        "karena",
        "itu",
        "sebab",
        "akibat",
        "dengan",
        "demikian",
        "olehnya",
        "kepadanya",
        "darinya",
        "padanya",
        "tentangnya",
        "sebagainya",
        "selanjutnya",
        "sebelumnya",
        "tersebut",
        "tersebut",
        "inilah",
        "itulah",
        "adalah",
        "ialah",
        "merupakan",
        "menjadi",
        "terdapat",
        "adanya",
        "keberadaan",
        "hal",
        "tersebut",
        "halaman",
        "bab",
        "bagian",
        "umum",
        "khusus",
        "terutama",
        "khususnya",
        "termasuk",
        "meliputi",
        "mencakup",
        "terdiri",
        "atas",
        "dari",
        "sampai",
        "dengan",
        "tanpa",
        "serta",
        "maupun",
        "ataupun",
        "baik",
        "buruk",
        "positif",
        "negatif",
    ];
    let unique: std::collections::BTreeSet<&str> = WORDS.iter().copied().collect();
    unique.into_iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_contain_core_words() {
        assert!(StopwordSet::english().contains("the"));
        assert!(StopwordSet::english().contains("and"));
        assert!(StopwordSet::indonesian().contains("yang"));
        assert!(StopwordSet::indonesian().contains("dan"));
        assert!(!StopwordSet::english().contains("network"));
    }

    #[test]
    fn custom_add_remove_audited() {
        let set = StopwordSet::english()
            .with_custom(&["bibliometric".to_string()])
            .without(&["the".to_string()]);
        assert!(set.contains("bibliometric"));
        assert!(!set.contains("the"));
        assert_eq!(set.custom_added, vec!["bibliometric".to_string()]);
        assert_eq!(set.custom_removed, vec!["the".to_string()]);
    }
}
