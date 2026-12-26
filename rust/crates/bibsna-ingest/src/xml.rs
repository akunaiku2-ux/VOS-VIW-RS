//! Minimal secure XML parser for the subset used by PubMed XML, EndNote XML,
//! GEXF, and GraphML (master §10.8).
//!
//! Security posture:
//! - `<!DOCTYPE` is rejected outright (no external entities, no internal
//!   entity definitions — hence no XXE and no entity-expansion bomb).
//! - Only the five predefined entities plus numeric character references are
//!   decoded; unknown named entities are preserved literally.
//! - Nesting depth, element count, and text size are bounded by
//!   [`ResourceLimits`]; malformed nesting is an error, never a guess.
//!
//! The parser is iterative (explicit stack) so hostile nesting cannot
//! overflow the call stack.

use crate::error::{IngestError, Result};
use bibsna_model::{CancellationToken, ResourceLimits};

/// One parsed XML element.
#[derive(Debug, Clone, Default)]
pub struct XmlNode {
    /// Full element name as written (may contain a namespace prefix).
    pub name: String,
    /// Local name after the last `:` (namespace-agnostic matching).
    pub local: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
    /// Direct character data of this element (concatenated text segments).
    pub text: String,
}

impl XmlNode {
    /// Attribute by full name or by local name.
    pub fn attr(&self, key: &str) -> Option<&str> {
        for (name, value) in &self.attributes {
            if name == key {
                return Some(value.as_str());
            }
        }
        for (name, value) in &self.attributes {
            let local = name.rsplit(':').next().unwrap_or(name);
            if local == key {
                return Some(value.as_str());
            }
        }
        None
    }

    /// First direct child with the given local name.
    pub fn first_child(&self, local: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.local == local)
    }

    /// All direct children with the given local name.
    pub fn children_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a XmlNode> + 'a {
        self.children.iter().filter(move |c| c.local == local)
    }

    /// Text of the first direct child (trimmed), or empty string.
    pub fn child_text(&self, local: &str) -> String {
        self.first_child(local)
            .map(|c| c.deep_text().trim().to_string())
            .unwrap_or_default()
    }

    /// All text in this subtree, depth-first, joined with single spaces.
    pub fn deep_text(&self) -> String {
        let mut out = self.text.clone();
        for child in &self.children {
            let t = child.deep_text();
            if !t.is_empty() {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(&t);
            }
        }
        out
    }

    /// Collect this node and all descendants with the given local name.
    pub fn find_all<'a>(&'a self, local: &str, out: &mut Vec<&'a XmlNode>) {
        if self.local == local {
            out.push(self);
        }
        for child in &self.children {
            child.find_all(local, out);
        }
    }
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn decode_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let Some(semi) = after.find(';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let entity = &after[..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                if let Some(num) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    if let Ok(cp) = u32::from_str_radix(num, 16) {
                        match char::from_u32(cp) {
                            Some(c) => out.push(c),
                            None => out.push('\u{fffd}'),
                        }
                    } else {
                        out.push('&');
                        out.push_str(entity);
                        out.push(';');
                    }
                } else if let Some(num) = entity.strip_prefix('#') {
                    if let Ok(cp) = num.parse::<u32>() {
                        match char::from_u32(cp) {
                            Some(c) => out.push(c),
                            None => out.push('\u{fffd}'),
                        }
                    } else {
                        out.push('&');
                        out.push_str(entity);
                        out.push(';');
                    }
                } else {
                    // Unknown named entity: preserve literally (safe).
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
        }
        rest = &after[semi + 1..];
    }
    out.push_str(rest);
    out
}

struct Parser<'a, 't> {
    chars: Vec<char>,
    pos: usize,
    source: &'a str,
    element_count: usize,
    token: &'t CancellationToken,
}

impl<'a, 't> Parser<'a, 't> {
    fn checkpoint(&self) -> Result<()> {
        if self.pos.is_multiple_of(4096) {
            self.token.check()?;
        }
        Ok(())
    }

    fn line_at(&self, pos: usize) -> usize {
        self.source[..self
            .source
            .char_indices()
            .nth(pos)
            .map(|(i, _)| i)
            .unwrap_or(self.source.len())]
            .matches('\n')
            .count()
            + 1
    }

    fn err(&self, message: impl Into<String>) -> IngestError {
        IngestError::at_line(self.line_at(self.pos), message)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn starts_with(&self, pat: &str) -> bool {
        let pat_chars: Vec<char> = pat.chars().collect();
        self.chars.len() - self.pos >= pat_chars.len()
            && self.chars[self.pos..self.pos + pat_chars.len()] == pat_chars[..]
    }

    fn skip_until(&mut self, terminator: &str) -> Result<()> {
        while self.pos < self.chars.len() {
            self.checkpoint()?;
            if self.starts_with(terminator) {
                self.pos += terminator.chars().count();
                return Ok(());
            }
            self.pos += 1;
        }
        Err(self.err("unterminated markup declaration"))
    }

    fn skip_ws(&mut self) -> Result<()> {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
            self.checkpoint()?;
        }
        Ok(())
    }

    fn read_name(&mut self) -> Result<String> {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':') {
                self.pos += 1;
                self.checkpoint()?;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(self.err("expected element/attribute name"));
        }
        Ok(self.chars[start..self.pos].iter().collect())
    }

    fn read_quoted(&mut self) -> Result<String> {
        let quote = self
            .bump()
            .ok_or_else(|| self.err("unexpected end of input"))?;
        if quote != '"' && quote != '\'' {
            return Err(self.err(format!("expected quote, got '{quote}'")));
        }
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == quote {
                break;
            }
            if c == '<' {
                return Err(self.err("'<' is not allowed in attribute values"));
            }
            self.pos += 1;
            self.checkpoint()?;
        }
        if self.peek().is_none() {
            return Err(self.err("unterminated attribute value"));
        }
        let raw: String = self.chars[start..self.pos].iter().collect();
        self.pos += 1; // closing quote
        Ok(decode_entities(&raw))
    }
}

/// Parse a complete XML document. Limits are enforced before allocation of
/// large structures per node where practical.
pub fn parse_xml_document(content: &str, limits: &ResourceLimits) -> Result<XmlNode> {
    parse_xml_document_cancellable(content, limits, &CancellationToken::new())
}

/// Parse a complete XML document with cooperative cancellation checkpoints.
pub fn parse_xml_document_cancellable(
    content: &str,
    limits: &ResourceLimits,
    token: &CancellationToken,
) -> Result<XmlNode> {
    token.check()?;
    let mut parser = Parser {
        chars: content.chars().collect(),
        pos: 0,
        source: content,
        element_count: 0,
        token,
    };
    token.check()?;
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    while parser.pos < parser.chars.len() {
        parser.checkpoint()?;
        if parser.starts_with("<!--") {
            parser.pos += 4;
            parser.skip_until("-->")?;
        } else if parser.starts_with("<![CDATA[") {
            parser.pos += 9;
            let start = parser.pos;
            let mut found = false;
            while parser.pos < parser.chars.len() {
                parser.checkpoint()?;
                if parser.starts_with("]]>") {
                    found = true;
                    break;
                }
                parser.pos += 1;
            }
            if !found {
                return Err(parser.err("unterminated CDATA section"));
            }
            let raw: String = parser.chars[start..parser.pos].iter().collect();
            parser.pos += 3;
            push_text(&mut stack, &root, &raw);
        } else if parser.starts_with("<!DOCTYPE") || parser.starts_with("<!doctype") {
            return Err(parser.err("DOCTYPE is forbidden (XXE protection)"));
        } else if parser.starts_with("<!") {
            parser.pos += 2;
            parser.skip_until(">")?;
        } else if parser.starts_with("<?") {
            parser.pos += 2;
            parser.skip_until("?>")?;
        } else if parser.starts_with("</") {
            parser.pos += 2;
            let name = parser.read_name()?;
            parser.skip_ws()?;
            if parser.bump() != Some('>') {
                return Err(parser.err("expected '>' after closing tag"));
            }
            let Some(finished) = stack.pop() else {
                return Err(parser.err(format!("unexpected closing tag </{name}>")));
            };
            if finished.name != name {
                return Err(parser.err(format!(
                    "mismatched closing tag </{name}> for <{}>",
                    finished.name
                )));
            }
            attach(&mut stack, &mut root, finished);
        } else if parser.peek() == Some('<') {
            parser.pos += 1;
            let name = parser.read_name()?;
            parser.element_count += 1;
            if parser.element_count > limits.max_xml_elements {
                return Err(IngestError::LimitExceeded(format!(
                    "xml element count exceeds limit {}",
                    limits.max_xml_elements
                )));
            }
            if stack.len() >= limits.max_xml_depth {
                return Err(IngestError::LimitExceeded(format!(
                    "xml nesting depth exceeds limit {}",
                    limits.max_xml_depth
                )));
            }
            let mut node = XmlNode {
                local: local_name(&name),
                name,
                ..XmlNode::default()
            };
            let mut self_closing = false;
            loop {
                parser.skip_ws()?;
                match parser.peek() {
                    Some('>') => {
                        parser.pos += 1;
                        break;
                    }
                    Some('/') => {
                        parser.pos += 1;
                        if parser.bump() != Some('>') {
                            return Err(parser.err("expected '>' after '/'"));
                        }
                        self_closing = true;
                        break;
                    }
                    Some(_) => {
                        let attr_name = parser.read_name()?;
                        parser.skip_ws()?;
                        let value = if parser.peek() == Some('=') {
                            parser.pos += 1;
                            parser.skip_ws()?;
                            parser.read_quoted()?
                        } else {
                            String::new()
                        };
                        if value.chars().count() > limits.max_field_chars {
                            return Err(IngestError::LimitExceeded(format!(
                                "xml attribute '{attr_name}' exceeds field length limit"
                            )));
                        }
                        node.attributes.push((attr_name, value));
                    }
                    None => return Err(parser.err("unexpected end of input inside tag")),
                }
            }
            if self_closing {
                attach(&mut stack, &mut root, node);
            } else {
                stack.push(node);
            }
        } else {
            // Character data until the next '<'.
            let start = parser.pos;
            while parser.pos < parser.chars.len() && parser.peek() != Some('<') {
                parser.pos += 1;
                parser.checkpoint()?;
            }
            let raw: String = parser.chars[start..parser.pos].iter().collect();
            push_text(&mut stack, &root, &decode_entities(&raw));
        }
    }
    if !stack.is_empty() {
        return Err(parser.err(format!(
            "unclosed element <{}>",
            stack.last().map(|n| n.name.as_str()).unwrap_or("")
        )));
    }
    token.check()?;
    root.ok_or_else(|| parser.err("empty XML document"))
}

fn push_text(stack: &mut [XmlNode], root: &Option<XmlNode>, text: &str) {
    let _ = root;
    if let Some(top) = stack.last_mut() {
        top.text.push_str(text);
    }
}

fn attach(stack: &mut [XmlNode], root: &mut Option<XmlNode>, node: XmlNode) {
    if let Some(parent) = stack.last_mut() {
        parent.children.push(node);
    } else {
        *root = Some(node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> ResourceLimits {
        ResourceLimits::default()
    }

    #[test]
    fn parses_nested_and_entities() {
        let doc = r#"<root a="1&amp;2"><child>Fish &amp; Chips</child><empty/></root>"#;
        let root = parse_xml_document(doc, &limits()).expect("parse");
        assert_eq!(root.local, "root");
        assert_eq!(root.attr("a"), Some("1&2"));
        assert_eq!(root.child_text("child"), "Fish & Chips");
        assert!(root.first_child("empty").is_some());
    }

    #[test]
    fn rejects_doctype_xxe() {
        let doc = r#"<?xml version="1.0"?><!DOCTYPE r [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><r>&xxe;</r>"#;
        assert!(parse_xml_document(doc, &limits()).is_err());
    }

    #[test]
    fn rejects_mismatched_tags() {
        assert!(parse_xml_document("<a><b></a></b>", &limits()).is_err());
        assert!(parse_xml_document("<a>", &limits()).is_err());
    }

    #[test]
    fn cancellable_parser_checks_token_before_empty_input() {
        let token = CancellationToken::new();
        token.cancel();
        let result = parse_xml_document_cancellable("", &limits(), &token);
        assert!(matches!(result, Err(IngestError::Cancelled)));
    }

    #[test]
    fn depth_limit_enforced() {
        let mut doc = String::new();
        for _ in 0..100 {
            doc.push_str("<a>");
        }
        for _ in 0..100 {
            doc.push_str("</a>");
        }
        let mut lim = limits();
        lim.max_xml_depth = 10;
        assert!(parse_xml_document(&doc, &lim).is_err());
    }

    #[test]
    fn cdata_and_numeric_entities() {
        let doc = "<r><![CDATA[a < b]]> &#65;&#x42;</r>";
        let root = parse_xml_document(doc, &limits()).expect("parse");
        assert!(root.deep_text().contains("a < b"));
        assert!(root.deep_text().contains("AB"));
    }

    /// Deterministic robustness sweep (M5 hardening, fuzz-lite): every
    /// truncation and seeded mutations of a representative document
    /// must return Ok/Err, never panic (the XML parser feeds PubMed,
    /// EndNote, GEXF and GraphML on untrusted files).
    #[test]
    fn parser_survives_truncations_and_mutations() {
        use bibsna_model::Rng;
        let limits = limits();
        let sample = r#"<root a="1&amp;2"><child id="x">Fish &amp; Chips</child><empty/><![CDATA[raw <text>]]></root>"#;
        let chars: Vec<char> = sample.chars().collect();
        for end in 0..=chars.len() {
            let prefix: String = chars[..end].iter().collect();
            let _ = parse_xml_document(&prefix, &limits);
        }
        let alphabet: Vec<char> = "<>/=&\"'abz019 ;#[]!".chars().collect();
        let mut rng = Rng::new(0x5eed);
        for _ in 0..256 {
            let mut mutated = chars.clone();
            let edits = 1 + rng.next_usize(4);
            for _ in 0..edits {
                if mutated.is_empty() {
                    break;
                }
                let idx = rng.next_usize(mutated.len());
                match rng.next_u64() % 3 {
                    0 => {
                        mutated[idx] = alphabet[rng.next_usize(alphabet.len())];
                    }
                    1 => {
                        mutated.remove(idx);
                    }
                    _ => {
                        let ch = alphabet[rng.next_usize(alphabet.len())];
                        mutated.insert(idx, ch);
                    }
                }
            }
            let text: String = mutated.iter().collect();
            let _ = parse_xml_document(&text, &limits);
        }
    }
}
