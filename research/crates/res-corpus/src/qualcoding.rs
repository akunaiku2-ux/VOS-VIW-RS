//! T3-12 — Qualitative text coding and memoing.
//!
//! Spans are stored as Unicode scalar indices (`chars()`), never as UTF-8 byte
//! offsets, so Indonesian, Arabic, other scripts and mathematical symbols can
//! never be split inside a code point (master prompt §11, T3-12).

use std::collections::{BTreeMap, BTreeSet};

use res_model::{ModelError, ModelResult};

/// A text unit that codings refer to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Excerpt {
    /// Stable document identifier.
    pub doc_id: String,
    /// Publication year, when known.
    pub year: Option<i32>,
    /// Source name, when known.
    pub source: Option<String>,
    /// Full text of the unit.
    pub text: String,
}

/// Half-open span `[start, end)` over Unicode scalar values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    /// Index of the first scalar value.
    pub start: usize,
    /// Index one past the last scalar value.
    pub end: usize,
}

/// One coding of a span with a code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coding {
    /// Monotonic identifier within the book.
    pub id: u64,
    /// Code name.
    pub code: String,
    /// Document the span belongs to.
    pub doc_id: String,
    /// Span over Unicode scalar values.
    pub span: Span,
    /// Analytic memo attached to this coding.
    pub memo: String,
}

/// Codebook with codings and memos.
#[derive(Debug, Default)]
pub struct CodingBook {
    codes: BTreeSet<String>,
    code_memos: BTreeMap<String, String>,
    codings: Vec<Coding>,
    next_id: u64,
}

/// Extract the text of a span. Returns `None` when the span is empty or out of range.
pub fn span_text(text: &str, span: Span) -> Option<String> {
    if span.start >= span.end {
        return None;
    }
    let wanted = span.end - span.start;
    let out: String = text.chars().skip(span.start).take(wanted).collect();
    if out.chars().count() == wanted {
        Some(out)
    } else {
        None
    }
}

/// Dense code × column frequency table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreqTable {
    /// Row labels (codes), sorted.
    pub rows: Vec<String>,
    /// Column labels (e.g. years or sources), sorted.
    pub cols: Vec<String>,
    /// `counts[row][col]` number of codings.
    pub counts: Vec<Vec<usize>>,
}

/// Render one CSV field with formula-injection neutralisation and
/// RFC-4180 quoting (shared with the reproducibility-package export).
pub fn csv_field(raw: &str) -> String {
    // Neutralise spreadsheet formula injection (OWASP CSV injection).
    let starts_risky = raw
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let body = if starts_risky {
        format!("'{raw}")
    } else {
        raw.to_string()
    };
    if body.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", body.replace('"', "\"\""))
    } else {
        body
    }
}

fn json_str(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('"');
    for c in raw.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl CodingBook {
    /// Create an empty codebook.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a code name (trimmed, non-empty).
    pub fn add_code(&mut self, name: &str) -> ModelResult<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ModelError::InvalidInput(
                "code name must not be empty".into(),
            ));
        }
        self.codes.insert(name.to_string());
        Ok(())
    }

    /// Sorted code names.
    pub fn code_names(&self) -> Vec<String> {
        self.codes.iter().cloned().collect()
    }

    /// Code a span of a document. Creates the code if it does not exist.
    pub fn add_coding(
        &mut self,
        excerpts: &[Excerpt],
        doc_id: &str,
        span: Span,
        code: &str,
    ) -> ModelResult<u64> {
        let excerpt = excerpts
            .iter()
            .find(|e| e.doc_id == doc_id)
            .ok_or_else(|| ModelError::InvalidInput(format!("unknown doc_id {doc_id}")))?;
        if span.start >= span.end {
            return Err(ModelError::InvalidInput(
                "span.start must be less than span.end".into(),
            ));
        }
        if span.end > excerpt.text.chars().count() {
            return Err(ModelError::InvalidInput(format!(
                "span end {} exceeds document length",
                span.end
            )));
        }
        self.add_code(code)?;
        let id = self.next_id;
        self.next_id += 1;
        self.codings.push(Coding {
            id,
            code: code.trim().to_string(),
            doc_id: doc_id.to_string(),
            span,
            memo: String::new(),
        });
        Ok(id)
    }

    /// Replace the memo of one coding.
    pub fn set_memo(&mut self, coding_id: u64, memo: &str) -> ModelResult<()> {
        let coding = self
            .codings
            .iter_mut()
            .find(|c| c.id == coding_id)
            .ok_or_else(|| ModelError::InvalidInput(format!("unknown coding {coding_id}")))?;
        coding.memo = memo.to_string();
        Ok(())
    }

    /// Replace the memo of a code. The code must already exist.
    pub fn set_code_memo(&mut self, code: &str, memo: &str) -> ModelResult<()> {
        if !self.codes.contains(code.trim()) {
            return Err(ModelError::InvalidInput(format!("unknown code {code}")));
        }
        self.code_memos
            .insert(code.trim().to_string(), memo.to_string());
        Ok(())
    }

    /// All codings in insertion order.
    pub fn codings(&self) -> &[Coding] {
        &self.codings
    }

    /// Code × column frequency table. `key` maps each excerpt to its column label.
    pub fn frequency_table<F>(&self, excerpts: &[Excerpt], key: F) -> FreqTable
    where
        F: Fn(&Excerpt) -> String,
    {
        let rows = self.code_names();
        let by_doc: BTreeMap<&str, String> = excerpts
            .iter()
            .map(|e| (e.doc_id.as_str(), key(e)))
            .collect();
        let cols: Vec<String> = by_doc
            .values()
            .cloned()
            .collect::<BTreeSet<String>>()
            .into_iter()
            .collect();
        let row_idx: BTreeMap<&str, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.as_str(), i))
            .collect();
        let col_idx: BTreeMap<&str, usize> = cols
            .iter()
            .enumerate()
            .map(|(i, c)| (c.as_str(), i))
            .collect();
        let mut counts = vec![vec![0usize; cols.len()]; rows.len()];
        for coding in &self.codings {
            if let Some(label) = by_doc.get(coding.doc_id.as_str()) {
                let r = row_idx[coding.code.as_str()];
                let c = col_idx[label.as_str()];
                counts[r][c] += 1;
            }
        }
        FreqTable { rows, cols, counts }
    }

    /// Pairs of distinct codes whose spans overlap in the same document.
    /// Each overlapping pair of codings counts once. Output is sorted.
    pub fn cooccurrence(&self) -> Vec<(String, String, usize)> {
        let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
        for (i, a) in self.codings.iter().enumerate() {
            for b in &self.codings[i + 1..] {
                if a.doc_id != b.doc_id || a.code == b.code {
                    continue;
                }
                let overlap = a.span.start < b.span.end && b.span.start < a.span.end;
                if overlap {
                    let key = if a.code <= b.code {
                        (a.code.clone(), b.code.clone())
                    } else {
                        (b.code.clone(), a.code.clone())
                    };
                    *pairs.entry(key).or_insert(0) += 1;
                }
            }
        }
        pairs.into_iter().map(|((x, y), n)| (x, y, n)).collect()
    }

    /// Markdown codebook with memos and coded excerpts.
    pub fn codebook_markdown(&self, excerpts: &[Excerpt]) -> String {
        let mut out = String::from("# Codebook\n\n");
        for code in self.code_names() {
            out.push_str(&format!("## {code}\n\n"));
            if let Some(memo) = self.code_memos.get(&code) {
                out.push_str(&format!("Memo: {}\n\n", memo.replace('\n', " ")));
            }
            for coding in self.codings.iter().filter(|c| c.code == code) {
                let text = excerpts
                    .iter()
                    .find(|e| e.doc_id == coding.doc_id)
                    .and_then(|e| span_text(&e.text, coding.span))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "- `{}` [{}..{}]: > {}\n",
                    coding.doc_id,
                    coding.span.start,
                    coding.span.end,
                    text.replace('\n', " ")
                ));
                if !coding.memo.is_empty() {
                    out.push_str(&format!("  - Memo: {}\n", coding.memo.replace('\n', " ")));
                }
            }
            out.push('\n');
        }
        out
    }

    /// CSV of all codings with their excerpt text (formula-injection safe).
    pub fn excerpts_csv(&self, excerpts: &[Excerpt]) -> String {
        let mut out = String::from("coding_id,code,doc_id,char_start,char_end,excerpt,memo\n");
        for coding in &self.codings {
            let text = excerpts
                .iter()
                .find(|e| e.doc_id == coding.doc_id)
                .and_then(|e| span_text(&e.text, coding.span))
                .unwrap_or_default();
            let fields = [
                coding.id.to_string(),
                csv_field(&coding.code),
                csv_field(&coding.doc_id),
                coding.span.start.to_string(),
                coding.span.end.to_string(),
                csv_field(&text),
                csv_field(&coding.memo),
            ];
            out.push_str(&fields.join(","));
            out.push('\n');
        }
        out
    }

    /// JSON document with codes, code memos and codings.
    pub fn to_json(&self) -> String {
        let codes: Vec<String> = self
            .code_names()
            .iter()
            .map(|c| {
                let memo = self.code_memos.get(c).map(String::as_str).unwrap_or("");
                format!("{{\"code\":{},\"memo\":{}}}", json_str(c), json_str(memo))
            })
            .collect();
        let codings: Vec<String> = self
            .codings
            .iter()
            .map(|c| {
                format!(
                    "{{\"id\":{},\"code\":{},\"doc_id\":{},\"char_start\":{},\"char_end\":{},\"memo\":{}}}",
                    c.id,
                    json_str(&c.code),
                    json_str(&c.doc_id),
                    c.span.start,
                    c.span.end,
                    json_str(&c.memo)
                )
            })
            .collect();
        format!(
            "{{\"codes\":[{}],\"codings\":[{}]}}",
            codes.join(","),
            codings.join(",")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs() -> Vec<Excerpt> {
        vec![
            Excerpt {
                doc_id: "d1".into(),
                year: Some(2021),
                source: Some("J A".into()),
                text: "bahasa 🙂 ∑ العربية data".into(),
            },
            Excerpt {
                doc_id: "d2".into(),
                year: Some(2023),
                source: None,
                text: "=HYPERLINK(\"x\") risk, bias".into(),
            },
        ]
    }

    #[test]
    fn spans_use_unicode_scalars_not_bytes() {
        let text = "bahasa 🙂 ∑ العربية";
        // Emoji is one scalar but four UTF-8 bytes; index 7 is the emoji.
        assert_eq!(
            span_text(text, Span { start: 7, end: 8 }).as_deref(),
            Some("🙂")
        );
        // Indices: b0 a1 h2 a3 s4 a5 _6 emoji7 _8 sum9
        assert_eq!(
            span_text(text, Span { start: 9, end: 10 }).as_deref(),
            Some("∑")
        );
        assert_eq!(span_text(text, Span { start: 5, end: 5 }), None);
        assert_eq!(span_text(text, Span { start: 0, end: 999 }), None);
    }

    #[test]
    fn invalid_codings_are_rejected() {
        let ex = docs();
        let mut book = CodingBook::new();
        assert!(
            book.add_coding(&ex, "missing", Span { start: 0, end: 1 }, "c")
                .is_err()
        );
        assert!(
            book.add_coding(&ex, "d1", Span { start: 3, end: 3 }, "c")
                .is_err()
        );
        assert!(
            book.add_coding(&ex, "d1", Span { start: 0, end: 999 }, "c")
                .is_err()
        );
        assert!(
            book.add_coding(&ex, "d1", Span { start: 0, end: 3 }, "  ")
                .is_err()
        );
        assert!(book.codings().is_empty());
    }

    #[test]
    fn frequency_and_cooccurrence_are_computed() -> ModelResult<()> {
        let ex = docs();
        let mut book = CodingBook::new();
        let a = book.add_coding(&ex, "d1", Span { start: 0, end: 6 }, "theme")?;
        book.add_coding(&ex, "d1", Span { start: 4, end: 9 }, "method")?;
        book.add_coding(&ex, "d2", Span { start: 0, end: 4 }, "method")?;
        book.set_memo(a, "first memo")?;
        let table = book.frequency_table(&ex, |e| e.year.map_or("n/a".into(), |y| y.to_string()));
        assert_eq!(table.rows, vec!["method", "theme"]);
        assert_eq!(table.cols, vec!["2021", "2023"]);
        assert_eq!(table.counts, vec![vec![1, 1], vec![1, 0]]);
        assert_eq!(
            book.cooccurrence(),
            vec![("method".to_string(), "theme".to_string(), 1)]
        );
        Ok(())
    }

    #[test]
    fn exports_escape_formulas_and_quotes() -> ModelResult<()> {
        let ex = docs();
        let mut book = CodingBook::new();
        book.add_coding(&ex, "d2", Span { start: 0, end: 10 }, "=cmd")?;
        book.set_code_memo("=cmd", "memo, with comma")?;
        let csv = book.excerpts_csv(&ex);
        assert!(
            csv.contains("0,'=cmd,d2,0,10,"),
            "code formula not neutralised: {csv}"
        );
        assert!(
            csv.contains("'=HYPERLINK"),
            "formula text not neutralised: {csv}"
        );
        let md = book.codebook_markdown(&ex);
        assert!(md.contains("## =cmd"));
        let json = book.to_json();
        assert!(json.starts_with("{\"codes\":[{\"code\":\"=cmd\""));
        Ok(())
    }

    #[test]
    fn memo_on_unknown_code_is_rejected() {
        let mut book = CodingBook::new();
        assert!(book.set_code_memo("nope", "x").is_err());
        assert!(book.set_memo(42, "x").is_err());
    }
}
