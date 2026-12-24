//! Text normalization and tokenization (master §11.2).
//!
//! Policy:
//! - Unicode lowercase folding (Rust `to_lowercase`).
//! - HTML tags stripped (`<...>`), light LaTeX commands (`\cmd{arg}` keeps
//!   `arg`; bare `\cmd` removed) handled best-effort.
//! - Tokens are runs of Unicode alphanumeric characters. Hyphenated words
//!   yield both the joined form and the parts (`state-of-the-art` →
//!   `state-of-the-art`, `state`, `of`, `the`, `art`) so phrase mining can
//!   see compounds while unigram counting stays sane.
//! - Apostrophes inside words are kept (`don't` → `don't`) but leading/
//!   trailing apostrophes are trimmed.
//! - Pure numbers are kept only when they look meaningful (4-digit years or
//!   decimals/alphanumeric mixes); bare short numbers are dropped by
//!   tokenization option. See [`TokenizeOptions`].

use bibsna_model::text::strip_accents;

/// Tokenization switches.
#[derive(Debug, Clone, Copy)]
pub struct TokenizeOptions {
    /// Keep pure-number tokens (default false for bare numbers < 1000 that
    /// are not 4-digit years; see tokenize()).
    pub keep_bare_numbers: bool,
    /// Strip accents to ASCII base letters (default false; comparison keys
    /// elsewhere handle accents).
    pub strip_accents: bool,
}

impl Default for TokenizeOptions {
    fn default() -> Self {
        Self {
            keep_bare_numbers: false,
            strip_accents: false,
        }
    }
}

/// Remove HTML tags and simple LaTeX markup; collapse whitespace.
pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '<' => {
                // Skip to '>' (tag). Unterminated '<' is dropped as markup.
                for next in chars.by_ref() {
                    if next == '>' {
                        break;
                    }
                }
                out.push(' ');
            }
            '\\' => {
                // LaTeX: \command{arg} -> arg ; \command -> removed.
                let mut cmd = String::new();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        cmd.push(next);
                    } else {
                        if next == '{' {
                            // keep braced argument content via main loop flag
                            let _ = cmd;
                            // consume until matching brace, pushing content
                            let mut depth = 1i32;
                            for inner in chars.by_ref() {
                                if inner == '{' {
                                    depth += 1;
                                    out.push(inner);
                                } else if inner == '}' {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                    out.push(inner);
                                } else {
                                    out.push(inner);
                                }
                            }
                        }
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    bibsna_model::text::collapse_whitespace(&out)
}

fn is_number_token(token: &str) -> bool {
    !token.is_empty() && token.chars().all(|c| c.is_ascii_digit())
}

/// Tokenize with default options.
pub fn tokenize(text: &str) -> Vec<String> {
    tokenize_with(text, &TokenizeOptions::default())
}

/// Tokenize normalized text into term tokens (including hyphen-joined forms
/// followed by their parts, in reading order).
pub fn tokenize_with(text: &str, options: &TokenizeOptions) -> Vec<String> {
    let normalized = normalize_text(text);
    let lowered = if options.strip_accents {
        strip_accents(&normalized.to_lowercase())
    } else {
        normalized.to_lowercase()
    };
    let mut tokens = Vec::new();
    for raw in lowered.split_whitespace() {
        let trimmed = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-');
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.contains('-') {
            let parts: Vec<&str> = trimmed.split('-').filter(|p| !p.is_empty()).collect();
            if parts.len() > 1 {
                tokens.push(trimmed.to_string());
            }
            for part in parts {
                push_token(&mut tokens, part, options);
            }
        } else {
            push_token(&mut tokens, trimmed, options);
        }
    }
    tokens
}

fn push_token(tokens: &mut Vec<String>, raw: &str, options: &TokenizeOptions) {
    let token = raw.trim_matches('\'');
    if token.is_empty() {
        return;
    }
    if !options.keep_bare_numbers && is_number_token(token) {
        // Keep 4-digit years (meaningful), drop other bare numbers.
        let is_year = token.len() == 4;
        if !is_year {
            return;
        }
    }
    tokens.push(token.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyphenated_and_apostrophe_tokens() {
        let toks = tokenize("State-of-the-art methods don't fade.");
        assert!(toks.contains(&"state-of-the-art".to_string()), "{toks:?}");
        assert!(toks.contains(&"state".to_string()));
        assert!(toks.contains(&"don't".to_string()));
    }

    #[test]
    fn html_and_latex_stripped() {
        let toks = tokenize("<p>Deep \\textbf{neural} nets</p> 2024");
        assert!(toks.contains(&"deep".to_string()), "{toks:?}");
        assert!(toks.contains(&"neural".to_string()));
        assert!(toks.contains(&"2024".to_string()), "year kept: {toks:?}");
    }

    #[test]
    fn bare_numbers_dropped() {
        let toks = tokenize("value 42 and 3.14 things");
        assert!(!toks.iter().any(|t| t == "42"), "{toks:?}");
    }
}
