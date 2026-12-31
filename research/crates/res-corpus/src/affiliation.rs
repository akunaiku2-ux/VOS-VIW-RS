//! M4 item 8 — Affiliation normalisation.
//!
//! Deterministic, offline string normalisation so that the same institution
//! written in different ways yields the same key:
//!
//! 1. Lower-case (Unicode-aware) and `&` → `and`.
//! 2. Every non-alphanumeric character becomes a space.
//! 3. Known abbreviations and Indonesian/English synonyms are expanded
//!    (`univ`, `universitas` → `university`, `dept`, `departemen` →
//!    `department`, …).
//! 4. Function words (`the`, `of`, `and`, `at`) are dropped.
//!
//! The output is a space-separated key, not a display name. It does not
//! consult any external authority list (no ROR lookup; no network).

/// Abbreviation and synonym table (lower-case keys).
const SYNONYMS: [(&str, &str); 10] = [
    ("univ", "university"),
    ("universitas", "university"),
    ("uni", "university"),
    ("dept", "department"),
    ("departemen", "department"),
    ("inst", "institute"),
    ("institut", "institute"),
    ("fak", "faculty"),
    ("fakultas", "faculty"),
    ("lab", "laboratory"),
];

/// Function words removed from the key.
const STOPWORDS: [&str; 4] = ["the", "of", "and", "at"];

/// Normalise an affiliation string into a matching key. Returns an empty
/// string when nothing alphanumeric remains.
pub fn normalise_affiliation(raw: &str) -> String {
    let lowered = raw.to_lowercase().replace('&', " and ");
    let cleaned: String = lowered
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    cleaned
        .split_whitespace()
        .map(|tok| {
            SYNONYMS
                .iter()
                .find(|(from, _)| *from == tok)
                .map_or(tok, |(_, to)| *to)
        })
        .filter(|tok| !STOPWORDS.contains(tok))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_computed_example_matches_expected_key() {
        // "Univ. of Sumatera Utara, Dept. of Physics"
        //  -> univ, of, sumatera, utara, dept, of, physics
        //  -> university, (of), sumatera, utara, department, (of), physics
        assert_eq!(
            normalise_affiliation("Univ. of Sumatera Utara, Dept. of Physics"),
            "university sumatera utara department physics"
        );
    }

    #[test]
    fn indonesian_and_english_forms_share_a_key() {
        assert_eq!(
            normalise_affiliation("Universitas Sumatera Utara"),
            normalise_affiliation("University of Sumatera Utara")
        );
    }

    #[test]
    fn ampersand_and_punctuation_are_normalised() {
        assert_eq!(
            normalise_affiliation("Dept. Physics & Astronomy"),
            "department physics astronomy"
        );
        // "&" -> "and", then "and" is a stopword and is dropped.
        assert_eq!(normalise_affiliation("  --  "), "");
    }

    #[test]
    fn is_idempotent() {
        let once = normalise_affiliation("Fakultas Teknik, Univ. Sumatera Utara");
        assert_eq!(normalise_affiliation(&once), once);
    }

    #[test]
    fn empty_affiliation_gives_empty_key() {
        // Authors without an affiliation (empty / whitespace / punctuation
        // only) normalise to the empty key instead of panicking.
        assert_eq!(normalise_affiliation(""), "");
        assert_eq!(normalise_affiliation("   "), "");
        assert_eq!(normalise_affiliation("\u{2014} \u{2014}"), "");
        assert_eq!(normalise_affiliation("  \u{00B7}  "), "");
    }
}
