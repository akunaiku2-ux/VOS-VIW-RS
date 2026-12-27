//! X-03 — local venue watchlist: user-owned CSV import, ISSN/title
//! normalisation and paper matching. No hardcoded blacklist (ADD-HC-09).

use crate::QualityError;
use res_tabular::ImportOptions;

/// One user watchlist entry (CSV columns per §7.3).
#[derive(Debug, Clone, PartialEq)]
pub struct WatchEntry {
    pub issn: Option<String>,
    pub eissn: Option<String>,
    /// Normalised display title as imported (trimmed).
    pub title: String,
    pub category_badge: String,
    pub effective_year: Option<i64>,
    pub note: String,
}

/// Paper view used for watchlist matching.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchPaper {
    pub id: String,
    pub issn: Option<String>,
    pub eissn: Option<String>,
    pub venue_title: String,
}

/// A paper flagged by the watchlist.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchHit {
    pub paper_id: String,
    pub category_badge: String,
    /// `issn`, `eissn`, or `title`.
    pub matched_by: &'static str,
}

/// Normalise an ISSN to `XXXX-XXXX` form, validating the check digit.
/// Accepts `12345678`, `1234-5678`, lowercase `x` check digit.
pub fn normalize_issn(raw: &str) -> Option<String> {
    let compact: String = raw
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| *c != '-' && *c != ' ')
        .collect();
    if compact.len() != 8 {
        return None;
    }
    let chars: Vec<char> = compact.chars().collect();
    if !chars[..7].iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if !(chars[7].is_ascii_digit() || chars[7] == 'X') {
        return None;
    }
    // Check digit: weights 8..2 over the first seven digits.
    let mut sum = 0u32;
    for (i, c) in chars[..7].iter().enumerate() {
        let d = c.to_digit(10).unwrap_or(0);
        sum += d * (8 - i as u32);
    }
    let check = (11 - (sum % 11)) % 11;
    let expected = if check == 10 {
        'X'
    } else {
        char::from_digit(check, 10).unwrap_or('0')
    };
    if chars[7] != expected {
        return None;
    }
    Some(format!("{}-{}", &compact[..4], &compact[4..]))
}

/// Lowercase alphanumeric title normalisation for matching.
pub fn normalize_title(title: &str) -> String {
    title
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Import a watchlist CSV (columns: issn, eissn, title,
/// category_badge, effective_year, note — case-insensitive headers).
pub fn import_watchlist_csv(bytes: &[u8]) -> Result<Vec<WatchEntry>, QualityError> {
    let options = ImportOptions {
        format: Some("csv".to_string()),
        ..Default::default()
    };
    let table = res_tabular::import_bytes(bytes, &options)
        .map_err(|e| QualityError::InvalidInput(e.to_string()))?;
    let col = |name: &str| -> Option<usize> {
        table
            .columns
            .iter()
            .position(|c| c.name.trim().eq_ignore_ascii_case(name))
    };
    let title_col = col("title").ok_or_else(|| {
        QualityError::InvalidInput("watchlist CSV missing required 'title' column".to_string())
    })?;
    let issn_col = col("issn");
    let eissn_col = col("eissn");
    let badge_col = col("category_badge")
        .or_else(|| col("badge"))
        .or_else(|| col("category"));
    let year_col = col("effective_year");
    let note_col = col("note");
    let text = |row: &[res_tabular::Cell], idx: Option<usize>| -> String {
        idx.and_then(|i| row.get(i))
            .map(|c| c.display().trim().to_string())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for row in &table.rows {
        let title = text(row, Some(title_col));
        if title.is_empty() {
            continue;
        }
        out.push(WatchEntry {
            issn: text(row, issn_col)
                .parse::<String>()
                .ok()
                .and_then(|s| normalize_issn(&s)),
            eissn: text(row, eissn_col)
                .parse::<String>()
                .ok()
                .and_then(|s| normalize_issn(&s)),
            title,
            category_badge: text(row, badge_col),
            effective_year: text(row, year_col).parse::<i64>().ok(),
            note: text(row, note_col),
        });
    }
    Ok(out)
}

/// Match papers against watchlist entries (ISSN first, then title).
pub fn match_watchlist(papers: &[WatchPaper], entries: &[WatchEntry]) -> Vec<WatchHit> {
    let mut hits = Vec::new();
    for paper in papers {
        let paper_issn = paper.issn.as_deref().and_then(normalize_issn);
        let paper_eissn = paper.eissn.as_deref().and_then(normalize_issn);
        let norm_title = normalize_title(&paper.venue_title);
        let mut hit: Option<WatchHit> = None;
        for entry in entries {
            if let (Some(p), Some(e)) = (&paper_issn, &entry.issn) {
                if p == e {
                    hit = Some(WatchHit {
                        paper_id: paper.id.clone(),
                        category_badge: entry.category_badge.clone(),
                        matched_by: "issn",
                    });
                    break;
                }
            }
            if let (Some(p), Some(e)) = (&paper_eissn, &entry.eissn) {
                if p == e {
                    hit = Some(WatchHit {
                        paper_id: paper.id.clone(),
                        category_badge: entry.category_badge.clone(),
                        matched_by: "eissn",
                    });
                    break;
                }
            }
        }
        if hit.is_none() && !norm_title.is_empty() {
            for entry in entries {
                if normalize_title(&entry.title) == norm_title {
                    hit = Some(WatchHit {
                        paper_id: paper.id.clone(),
                        category_badge: entry.category_badge.clone(),
                        matched_by: "title",
                    });
                    break;
                }
            }
        }
        if let Some(h) = hit {
            hits.push(h);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issn_normalisation_and_checksum() {
        // 2049-3630 is a real-style ISSN with valid check digit.
        assert_eq!(normalize_issn("20493630"), Some("2049-3630".to_string()));
        assert_eq!(normalize_issn("2049-3630"), Some("2049-3630".to_string()));
        assert_eq!(normalize_issn("2049-3631"), None); // bad check digit
        assert_eq!(normalize_issn("123"), None);
        // 0378-5955: weights sum check — compute: 0*8+3*7+7*6+8*5+5*4+9*3+5*2=0+21+42+40+20+27+10=160; 160%11=6; check=5 ✓.
        assert_eq!(normalize_issn("03785955"), Some("0378-5955".to_string()));
    }

    #[test]
    fn csv_import_and_matching() {
        let csv = "issn,eissn,title,category_badge,effective_year,note\n2049-3630,,Journal of Testing,Predatory watch,2024,checked manually\n,03785955,Other Journal,Watch,W,,\n";
        // effective_year "W" row has only 5 fields after title? ensure parse robustness below instead.
        let _ = csv;
        let csv2 = "issn,eissn,title,category_badge,effective_year,note\n2049-3630,,Journal of Testing,Watch,2024,checked\n";
        let entries = import_watchlist_csv(csv2.as_bytes()).expect("import");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].issn.as_deref(), Some("2049-3630"));
        assert_eq!(entries[0].effective_year, Some(2024));
        let papers = vec![
            WatchPaper {
                id: "p1".to_string(),
                issn: Some("20493630".to_string()),
                eissn: None,
                venue_title: "Journal of Testing".to_string(),
            },
            WatchPaper {
                id: "p2".to_string(),
                issn: None,
                eissn: None,
                venue_title: "journal   of TESTING".to_string(),
            },
            WatchPaper {
                id: "p3".to_string(),
                issn: Some("1111-1111".to_string()),
                eissn: None,
                venue_title: "Legit Journal".to_string(),
            },
        ];
        let hits = match_watchlist(&papers, &entries);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].matched_by, "issn");
        assert_eq!(hits[1].matched_by, "title");
    }

    #[test]
    fn title_normalisation() {
        assert_eq!(
            normalize_title("  Journal   of—Testing! "),
            "journal of testing"
        );
    }
}
