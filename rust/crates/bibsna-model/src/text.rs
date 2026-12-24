//! Text normalization, identifier normalization, and string similarity.
//!
//! These helpers are intentionally dependency-free and deterministic. They
//! implement the normalization policies of master §8.6: the original values
//! are always kept by callers; these functions only produce comparison keys.

/// FNV-1a (64-bit) hash of `data`, rendered as 16 lowercase hex digits.
///
/// Used to derive stable internal record ids from source identifiers when a
/// canonical identifier exists. Deterministic across runs and platforms.
pub fn fnv1a_hex(data: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Remove common Latin diacritics by mapping precomposed Latin-1 letters to
/// their base letters. Characters outside the covered set are kept as-is.
pub fn strip_accents(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        out.push(match c {
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' => 'A',
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'Ç' | 'Ć' => 'C',
            'ç' | 'ć' => 'c',
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' => 'E',
            'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => 'I',
            'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
            'Ñ' => 'N',
            'ñ' => 'n',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'O',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' => 'U',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
            'Ý' => 'Y',
            'ý' | 'ÿ' => 'y',
            'Æ' => 'A',
            'æ' => 'a',
            'Œ' => 'O',
            'œ' => 'o',
            'ß' => 's',
            'Đ' => 'D',
            'đ' => 'd',
            'Ł' => 'L',
            'ł' => 'l',
            'Š' => 'S',
            'š' => 's',
            'Č' => 'C',
            'č' => 'c',
            'Ž' => 'Z',
            'ž' => 'z',
            _ => c,
        });
    }
    out
}

/// Collapse every run of whitespace to a single space and trim both ends.
pub fn collapse_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_was_space = true; // also trims leading whitespace
    for c in input.chars() {
        if c.is_whitespace() {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(c);
            last_was_space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Normalized comparison key for a title (master §8.6):
/// lowercase, accents stripped, punctuation replaced by spaces, whitespace
/// collapsed. The original title is never modified by callers.
pub fn title_key(input: &str) -> String {
    let lowered = strip_accents(&input.to_lowercase());
    let mapped: String = lowered
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    collapse_whitespace(&mapped)
}

/// Normalize a DOI: lowercase, trim, strip known resolver prefixes and a
/// trailing `doi:` label. Returns `None` for empty input.
pub fn normalize_doi(raw: &str) -> Option<String> {
    let mut s = raw.trim().to_lowercase();
    for prefix in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi.org/",
        "doi:",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim().to_string();
            break;
        }
    }
    let s = s.trim().trim_end_matches(['.', ',', ';']).trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

/// Normalize a PMID to its bare digit string. Letters other than a `pmid:`
/// prefix make the value invalid (`None`) rather than silently mangling it.
pub fn normalize_pmid(raw: &str) -> Option<String> {
    let t = raw.trim().to_lowercase();
    let t = t.strip_prefix("pmid:").unwrap_or(&t).trim();
    if t.is_empty() || t.chars().any(|c| c.is_alphabetic()) {
        return None;
    }
    let digits: String = t.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

/// Normalize a PMCID to the form `PMC<digits>`.
pub fn normalize_pmcid(raw: &str) -> Option<String> {
    let t = raw.trim().to_lowercase();
    let mut rest = t.as_str();
    for prefix in [
        "https://www.ncbi.nlm.nih.gov/pmc/articles/pmc",
        "http://www.ncbi.nlm.nih.gov/pmc/articles/pmc",
    ] {
        if let Some(r) = rest.strip_prefix(prefix) {
            rest = r;
            break;
        }
    }
    for prefix in ["pmcid:", "pmc:"] {
        if let Some(r) = rest.strip_prefix(prefix) {
            rest = r;
            break;
        }
    }
    if let Some(r) = rest.strip_prefix("pmc") {
        rest = r;
    }
    let rest = rest.trim();
    if rest.is_empty() || rest.chars().any(|c| c.is_alphabetic()) {
        return None;
    }
    let digits: String = rest.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(format!("PMC{digits}"))
    }
}

/// Normalize an OpenAlex id (`W123...`, `A123...`, ...) removing resolver
/// prefixes. Case of the id itself is preserved. Returns `None` when the
/// shape is not `<letter><digits>`.
pub fn normalize_openalex_id(raw: &str) -> Option<String> {
    let t = raw.trim();
    let candidate = if t.contains("://") {
        t.rsplit('/').next().unwrap_or(t)
    } else {
        t.strip_prefix("openalex.org/").unwrap_or(t)
    };
    let mut chars = candidate.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let rest = chars.as_str();
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(candidate.to_string())
}

/// Surname comparison key: last whitespace-separated token of the name,
/// passed through [`title_key`]. Deliberately naive; multi-part surnames
/// such as "van der Berg" yield `berg` (documented behaviour).
pub fn surname_key(name: &str) -> String {
    match name.split_whitespace().last() {
        Some(token) => title_key(token),
        None => String::new(),
    }
}

/// Jaro similarity in `0.0..=1.0` (Jaro, 1989).
pub fn jaro(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let match_distance = (a.len().max(b.len()) / 2).saturating_sub(1);
    let mut a_matched = vec![false; a.len()];
    let mut b_matched = vec![false; b.len()];
    let mut matches = 0usize;
    for i in 0..a.len() {
        let start = i.saturating_sub(match_distance);
        let end = (i + match_distance + 1).min(b.len());
        for j in start..end {
            if !b_matched[j] && a[i] == b[j] {
                a_matched[i] = true;
                b_matched[j] = true;
                matches += 1;
                break;
            }
        }
    }
    if matches == 0 {
        return 0.0;
    }
    let mut transpositions = 0usize;
    let mut j = 0usize;
    for i in 0..a.len() {
        if a_matched[i] {
            while !b_matched[j] {
                j += 1;
            }
            if a[i] != b[j] {
                transpositions += 1;
            }
            j += 1;
        }
    }
    let m = matches as f64;
    (m / a.len() as f64 + m / b.len() as f64 + (m - transpositions as f64 / 2.0) / m) / 3.0
}

/// Jaro-Winkler similarity (Winkler, 1990): Jaro boosted by the common
/// prefix (max 4 chars, factor 0.1) when Jaro exceeds 0.7.
pub fn jaro_winkler(a: &str, b: &str) -> f64 {
    let sim = jaro(a, b);
    if sim <= 0.7 {
        return sim;
    }
    let prefix_len = a
        .chars()
        .zip(b.chars())
        .take_while(|(x, y)| x == y)
        .take(4)
        .count();
    sim + (prefix_len as f64 * 0.1 * (1.0 - sim))
}

/// Normalized Levenshtein similarity: `1 - dist / max(len)`.
pub fn normalized_levenshtein_similarity(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    let dist = prev[b.len()] as f64;
    1.0 - dist / (a.len().max(b.len()) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jaro_known_values() {
        let j = jaro("MARTHA", "MARHTA");
        assert!((j - 0.9444).abs() < 0.001, "jaro={j}");
        let jw = jaro_winkler("MARTHA", "MARHTA");
        assert!((jw - 0.9611).abs() < 0.001, "jw={jw}");
        assert_eq!(jaro("", ""), 1.0);
        assert_eq!(jaro("abc", ""), 0.0);
    }

    #[test]
    fn levenshtein_similarity_known() {
        let s = normalized_levenshtein_similarity("kitten", "sitting");
        assert!((s - (1.0 - 3.0 / 7.0)).abs() < 1e-9, "s={s}");
        assert_eq!(normalized_levenshtein_similarity("same", "same"), 1.0);
    }

    #[test]
    fn doi_normalization() {
        assert_eq!(
            normalize_doi("  https://doi.org/10.1000/XYZ123. ").as_deref(),
            Some("10.1000/xyz123")
        );
        assert_eq!(normalize_doi("doi:10.1/ABC").as_deref(), Some("10.1/abc"));
        assert_eq!(normalize_doi("  "), None);
    }

    #[test]
    fn pmid_pmcid_openalex_normalization() {
        assert_eq!(normalize_pmid("PMID: 12345").as_deref(), Some("12345"));
        assert_eq!(normalize_pmid("12a45"), None);
        assert_eq!(normalize_pmcid("PMC12345").as_deref(), Some("PMC12345"));
        assert_eq!(normalize_pmcid("pmcid:PMC678").as_deref(), Some("PMC678"));
        assert_eq!(
            normalize_openalex_id("https://openalex.org/W2741809807").as_deref(),
            Some("W2741809807")
        );
        assert_eq!(
            normalize_openalex_id("openalex.org/A123").as_deref(),
            Some("A123")
        );
        assert_eq!(normalize_openalex_id("not-an-id"), None);
    }

    #[test]
    fn title_key_and_surname() {
        assert_eq!(
            title_key("  Café   Networks: A Study! "),
            "cafe networks a study"
        );
        assert_eq!(surname_key("Ludwig van Beethoven"), "beethoven");
        assert_eq!(surname_key(""), "");
    }
}
