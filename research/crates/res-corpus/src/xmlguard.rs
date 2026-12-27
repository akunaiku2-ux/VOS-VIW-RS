//! RES-HC-11 (anti-XXE, anti-XML-bomb): a structural guard for XML input.
//!
//! No XML parser is used in the research crates. Any future XML importer must
//! call [`check_xml`] before parsing. The guard performs no I/O and rejects:
//! * inputs larger than [`MAX_XML_BYTES`];
//! * non-UTF-8 input;
//! * any DTD or entity declaration (`<!DOCTYPE`, `<!ENTITY`, other `<!` markup),
//!   which removes external entity (XXE) and entity-expansion attacks;
//! * element nesting deeper than [`MAX_XML_DEPTH`];
//! * unbalanced or unterminated markup.
//!
//! Comments, CDATA sections, and processing instructions are skipped as opaque
//! text, so markup-like content inside them is not misread.

use res_model::{ModelError, ModelResult};

/// Maximum accepted XML input in bytes (16 MiB, same as the JSON limits).
pub const MAX_XML_BYTES: usize = 16 * 1024 * 1024;

/// Maximum element nesting depth.
pub const MAX_XML_DEPTH: usize = 64;

fn rejected(reason: &str) -> ModelError {
    ModelError::InvalidInput(format!("xml rejected: {reason}"))
}

/// Check XML input structurally before it is parsed. See the module docs.
pub fn check_xml(input: &[u8]) -> ModelResult<()> {
    if input.len() > MAX_XML_BYTES {
        return Err(rejected("input exceeds 16 MiB"));
    }
    let text = std::str::from_utf8(input).map_err(|_| rejected("input is not UTF-8"))?;
    let mut depth: usize = 0;
    let mut rest = text;
    while let Some(pos) = rest.find('<') {
        rest = &rest[pos..];
        if let Some(body) = rest.strip_prefix("<!--") {
            rest = skip_past(body, "-->", "comment")?;
        } else if let Some(body) = rest.strip_prefix("<![CDATA[") {
            rest = skip_past(body, "]]>", "CDATA section")?;
        } else if let Some(body) = rest.strip_prefix("<?") {
            rest = skip_past(body, "?>", "processing instruction")?;
        } else if rest.starts_with("<!") {
            return Err(rejected("DTD or entity declarations are not allowed"));
        } else if let Some(body) = rest.strip_prefix("</") {
            let end = body
                .find('>')
                .ok_or_else(|| rejected("unterminated end tag"))?;
            if depth == 0 {
                return Err(rejected("end tag without start tag"));
            }
            depth -= 1;
            rest = &body[end + 1..];
        } else {
            let (self_closing, next) = scan_start_tag(rest)?;
            if !self_closing {
                depth += 1;
                if depth > MAX_XML_DEPTH {
                    return Err(rejected("element nesting exceeds 64 levels"));
                }
            }
            rest = next;
        }
    }
    if depth != 0 {
        return Err(rejected("unclosed elements"));
    }
    Ok(())
}

/// Skip to just after `terminator`, failing when it is missing.
fn skip_past<'a>(body: &'a str, terminator: &str, what: &str) -> ModelResult<&'a str> {
    match body.find(terminator) {
        Some(idx) => Ok(&body[idx + terminator.len()..]),
        None => Err(rejected(&format!("unterminated {what}"))),
    }
}

/// Scan a start tag beginning at `<`. Quoted attribute values may contain `>`.
/// Returns whether the tag is self-closing and the text after it.
fn scan_start_tag(tag: &str) -> ModelResult<(bool, &str)> {
    let mut quote: Option<char> = None;
    let mut prev = '\0';
    for (idx, c) in tag.char_indices().skip(1) {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' => quote = Some(c),
                '>' => return Ok((prev == '/', &tag[idx + 1..])),
                '<' => return Err(rejected("'<' inside a tag")),
                _ => {}
            },
        }
        prev = c;
    }
    Err(rejected("unterminated start tag"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted(xml: &str) -> bool {
        check_xml(xml.as_bytes()).is_ok()
    }

    #[test]
    fn accepts_well_formed_documents() {
        assert!(accepted(
            "<?xml version=\"1.0\"?><root><a x=\"1\"/><b>t</b></root>"
        ));
        assert!(accepted(
            "<r><!-- <!DOCTYPE x> --><![CDATA[<!ENTITY y>]]></r>"
        ));
        assert!(accepted("<r title=\"a > b\"></r>"));
        assert!(accepted("<r>Indonesia: Jakarta, 日本語, العربية</r>"));
    }

    #[test]
    fn rejects_doctype_and_entities_xxe() {
        assert!(!accepted(
            "<!DOCTYPE r [<!ENTITY x SYSTEM \"file:///etc/passwd\">]><r>&x;</r>"
        ));
        assert!(!accepted("<!ENTITY a \"b\"><r/>"));
    }

    #[test]
    fn rejects_unbalanced_and_unterminated_markup() {
        assert!(!accepted("<r><a></r>"));
        assert!(!accepted("</r>"));
        assert!(!accepted("<r>"));
        assert!(!accepted("<r><!-- open"));
        assert!(!accepted("<r a=\"x></r>"));
        assert!(!accepted("<r <a/>"));
    }

    #[test]
    fn enforces_depth_limit_exactly() {
        let ok = format!(
            "{}{}",
            "<a>".repeat(MAX_XML_DEPTH),
            "</a>".repeat(MAX_XML_DEPTH)
        );
        assert!(accepted(&ok));
        let deep = format!(
            "{}{}",
            "<a>".repeat(MAX_XML_DEPTH + 1),
            "</a>".repeat(MAX_XML_DEPTH + 1)
        );
        assert!(!accepted(&deep));
    }

    #[test]
    fn rejects_invalid_utf8_and_oversize_input() {
        assert!(check_xml(&[0x3c, 0x72, 0x3e, 0xff, 0x3c, 0x2f, 0x72, 0x3e]).is_err());
        let big = vec![b' '; MAX_XML_BYTES + 1];
        assert!(check_xml(&big).is_err());
    }
}
