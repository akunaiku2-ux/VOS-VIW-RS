//! T2-01 / T2-02: highlight matching for screening. Literal terms match
//! case-insensitively on word boundaries; regex terms use the `regex` crate,
//! which is linear-time (no catastrophic backtracking, ReDoS-safe).

use crate::{SlrResult, invalid};
use regex::RegexBuilder;

/// Maximum accepted length of a highlight term.
pub const MAX_RULE_LEN: usize = 512;
const REGEX_SIZE_LIMIT: usize = 1 << 20;

/// Highlight polarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    /// Keyword suggests inclusion.
    Include,
    /// Keyword suggests exclusion.
    Exclude,
}

/// A matched range in Unicode character offsets (end exclusive).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    /// Start character offset.
    pub char_start: usize,
    /// End character offset (exclusive).
    pub char_end: usize,
    /// Polarity of the rule that matched.
    pub polarity: Polarity,
    /// Matched rule term.
    pub term: String,
}

#[derive(Debug, Clone)]
enum Matcher {
    Literal(Vec<char>),
    Pattern(regex::Regex),
}

/// One compiled highlight rule.
#[derive(Debug, Clone)]
pub struct HighlightRule {
    polarity: Polarity,
    term: String,
    matcher: Matcher,
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn literal_spans(text: &str, needle: &[char]) -> Vec<(usize, usize)> {
    let hay: Vec<char> = text.chars().map(fold).collect();
    let n = needle.len();
    let mut out = Vec::new();
    if n == 0 {
        return out;
    }
    let mut i = 0usize;
    while i + n <= hay.len() {
        let boundary_before = i == 0 || !hay[i - 1].is_alphanumeric();
        let boundary_after = hay.get(i + n).is_none_or(|c| !c.is_alphanumeric());
        if boundary_before && boundary_after && hay[i..i + n] == *needle {
            out.push((i, i + n));
            i += n;
        } else {
            i += 1;
        }
    }
    out
}

impl HighlightRule {
    /// Compile a rule. Invalid regex or empty/oversized terms are rejected.
    pub fn new(polarity: Polarity, term: &str, is_regex: bool) -> SlrResult<Self> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return invalid("highlight term must not be empty");
        }
        if trimmed.chars().count() > MAX_RULE_LEN {
            return invalid(format!("highlight term exceeds {MAX_RULE_LEN} characters"));
        }
        let matcher = if is_regex {
            Matcher::Pattern(
                RegexBuilder::new(&format!("(?i){trimmed}"))
                    .size_limit(REGEX_SIZE_LIMIT)
                    .build()?,
            )
        } else {
            Matcher::Literal(trimmed.chars().map(fold).collect())
        };
        Ok(Self {
            polarity,
            term: trimmed.to_string(),
            matcher,
        })
    }

    /// All non-overlapping matches in `text`.
    pub fn find(&self, text: &str) -> Vec<HighlightSpan> {
        let make = |start: usize, end: usize| HighlightSpan {
            char_start: start,
            char_end: end,
            polarity: self.polarity,
            term: self.term.clone(),
        };
        match &self.matcher {
            Matcher::Literal(needle) => literal_spans(text, needle)
                .into_iter()
                .map(|(s, e)| make(s, e))
                .collect(),
            Matcher::Pattern(re) => re
                .find_iter(text)
                .filter(|m| m.start() < m.end())
                .map(|m| {
                    make(
                        text[..m.start()].chars().count(),
                        text[..m.end()].chars().count(),
                    )
                })
                .collect(),
        }
    }
}

/// Scan `text` with all rules; spans sorted by start then end.
pub fn scan(rules: &[HighlightRule], text: &str) -> Vec<HighlightSpan> {
    let mut spans: Vec<HighlightSpan> = rules.iter().flat_map(|r| r.find(text)).collect();
    spans.sort_by_key(|s| (s.char_start, s.char_end));
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_match_is_case_insensitive_and_word_bounded() -> SlrResult<()> {
        let rule = HighlightRule::new(Polarity::Include, "cat", false)?;
        let spans = rule.find("Cat catalog cat.");
        let ranges: Vec<(usize, usize)> =
            spans.iter().map(|s| (s.char_start, s.char_end)).collect();
        assert_eq!(ranges, vec![(0, 3), (12, 15)]);
        Ok(())
    }

    #[test]
    fn regex_match_reports_character_offsets() -> SlrResult<()> {
        let rule = HighlightRule::new(Polarity::Exclude, r"colou?r", true)?;
        let ranges: Vec<(usize, usize)> = rule
            .find("Color colour")
            .iter()
            .map(|s| (s.char_start, s.char_end))
            .collect();
        assert_eq!(ranges, vec![(0, 5), (6, 12)]);
        Ok(())
    }

    #[test]
    fn unicode_offsets_are_characters_not_bytes() -> SlrResult<()> {
        let rule = HighlightRule::new(Polarity::Include, "data", false)?;
        let spans = rule.find("é data");
        assert_eq!(spans.first().map(|s| s.char_start), Some(2));
        Ok(())
    }

    #[test]
    fn invalid_rules_are_rejected() {
        assert!(HighlightRule::new(Polarity::Include, "   ", false).is_err());
        assert!(HighlightRule::new(Polarity::Include, "(", true).is_err());
    }
}
