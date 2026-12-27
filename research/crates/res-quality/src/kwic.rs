//! X-09 — KWIC concordance (keyword-in-context with ±5..12 word
//! windows) and the bilingual ID↔EN alias helper with VOSviewer
//! thesaurus export.

use crate::QualityError;
use crate::drilldown::find_offsets;

/// One document searchable for KWIC.
#[derive(Debug, Clone, PartialEq)]
pub struct KwicDoc {
    pub id: String,
    pub title: String,
    pub abstract_text: Option<String>,
    pub note: Option<String>,
}

/// One keyword-in-context hit.
#[derive(Debug, Clone, PartialEq)]
pub struct KwicHit {
    pub doc_id: String,
    /// `title`, `abstract`, or `note`.
    pub field: &'static str,
    pub char_start: usize,
    pub char_end: usize,
    pub left: String,
    pub matched: String,
    pub right: String,
}

/// Whitespace word spans as char ranges (punctuation stays attached).
fn word_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.chars().enumerate() {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                spans.push((s, i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        spans.push((s, text.chars().count()));
    }
    spans
}

fn char_slice(text: &str, start: usize, end: usize) -> String {
    text.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

/// Concordance search: every occurrence of `phrase` (case-insensitive)
/// with `window_words` of context on each side (clamped to 5..=12).
pub fn kwic_search(docs: &[KwicDoc], phrase: &str, window_words: usize) -> Vec<KwicHit> {
    let window = window_words.clamp(5, 12);
    let mut hits = Vec::new();
    for doc in docs {
        let fields: [(&'static str, Option<&str>); 3] = [
            ("title", Some(doc.title.as_str())),
            ("abstract", doc.abstract_text.as_deref()),
            ("note", doc.note.as_deref()),
        ];
        for (field, text_opt) in fields {
            let Some(text) = text_opt else { continue };
            let spans = word_spans(text);
            for (mstart, mend) in find_offsets(text, phrase) {
                // Word range overlapping the match.
                let first_word = spans.iter().position(|&(_, e)| e > mstart);
                let last_word = spans.iter().rposition(|&(s, _)| s < mend);
                let (Some(wi), Some(wj)) = (first_word, last_word) else {
                    continue;
                };
                let left_from = spans[wi.saturating_sub(window)].0;
                let left_to = spans[wi].0;
                let right_to = spans[(wj + window).min(spans.len().saturating_sub(1))].1;
                hits.push(KwicHit {
                    doc_id: doc.id.clone(),
                    field,
                    char_start: mstart,
                    char_end: mend,
                    left: char_slice(text, left_from, left_to).trim().to_string(),
                    matched: char_slice(text, mstart, mend),
                    right: char_slice(text, mend, right_to).trim().to_string(),
                });
            }
        }
    }
    hits
}

/// One bilingual term pair (`term_id` Indonesian, `term_en` English).
#[derive(Debug, Clone, PartialEq)]
pub struct AliasPair {
    pub term_id: String,
    pub term_en: String,
}

/// Export pairs as a VOSviewer thesaurus file (`label\treplace by`).
///
/// `preferred = "en"`: Indonesian labels map onto English replacements
/// (`term_id \t term_en`). `preferred = "id"`: the reverse direction.
pub fn thesaurus_export(pairs: &[AliasPair], preferred: &str) -> Result<String, QualityError> {
    let dir = preferred.trim().to_ascii_lowercase();
    if dir != "en" && dir != "id" {
        return Err(QualityError::InvalidInput(format!(
            "preferred must be 'en' or 'id', got '{preferred}'"
        )));
    }
    let mut out = String::from("label\treplace by\n");
    for pair in pairs {
        let (label, replace) = if dir == "en" {
            (pair.term_id.trim(), pair.term_en.trim())
        } else {
            (pair.term_en.trim(), pair.term_id.trim())
        };
        if label.is_empty() || replace.is_empty() || label == replace {
            continue;
        }
        out.push_str(&format!("{label}\t{replace}\n"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> KwicDoc {
        KwicDoc {
            id: "d1".to_string(),
            title: "Pembelajaran mesin untuk pendidikan".to_string(),
            abstract_text: Some(
                "machine learning models improve adaptive learning systems in schools today"
                    .to_string(),
            ),
            note: None,
        }
    }

    #[test]
    fn kwic_finds_context_window() {
        let hits = kwic_search(&[doc()], "machine learning", 5);
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.field, "abstract");
        assert_eq!(hit.matched, "machine learning");
        assert!(hit.right.starts_with("models"));
        assert!(hit.left.is_empty());
        let title_hits = kwic_search(&[doc()], "pembelajaran", 5);
        assert_eq!(title_hits.len(), 1);
        assert_eq!(title_hits[0].field, "title");
    }

    #[test]
    fn kwic_window_is_clamped() {
        // window=100 must clamp to 12; window=0 must clamp to 5.
        let long = KwicDoc {
            id: "d2".to_string(),
            title: "x".to_string(),
            abstract_text: Some(
                (0..40)
                    .map(|i| format!("w{i}"))
                    .collect::<Vec<_>>()
                    .join(" ")
                    + " target "
                    + &(0..40)
                        .map(|i| format!("z{i}"))
                        .collect::<Vec<_>>()
                        .join(" "),
            ),
            note: None,
        };
        let hits = kwic_search(&[long], "target", 100);
        assert_eq!(hits.len(), 1);
        let left_words = hits[0].left.split_whitespace().count();
        assert_eq!(left_words, 12, "left={}", hits[0].left);
        let right_words = hits[0].right.split_whitespace().count();
        assert_eq!(right_words, 12);
    }

    #[test]
    fn thesaurus_export_directions() {
        let pairs = vec![
            AliasPair {
                term_id: "pembelajaran mesin".to_string(),
                term_en: "machine learning".to_string(),
            },
            AliasPair {
                term_id: "kecerdasan buatan".to_string(),
                term_en: "artificial intelligence".to_string(),
            },
        ];
        let en = thesaurus_export(&pairs, "en").expect("en");
        assert!(en.starts_with("label\treplace by\n"));
        assert!(en.contains("pembelajaran mesin\tmachine learning\n"));
        let id = thesaurus_export(&pairs, "id").expect("id");
        assert!(id.contains("machine learning\tpembelajaran mesin\n"));
        assert!(thesaurus_export(&pairs, "fr").is_err());
    }
}
