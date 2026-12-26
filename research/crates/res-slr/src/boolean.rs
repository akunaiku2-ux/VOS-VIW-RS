//! T2-07: Boolean search-string lexer, recursive-descent parser and translator
//! for Scopus, Web of Science, PubMed, Dimensions and OpenAlex.
//! Translations are syntax-level: each one must be validated by running it in
//! the target database (the warnings say where behaviour is version-dependent).

use crate::{SlrError, SlrResult};

/// Maximum nesting depth (parentheses / NOT chains), to bound recursion.
pub const MAX_DEPTH: usize = 32;
/// Maximum length of a single term.
pub const MAX_TERM_LEN: usize = 256;

/// Field tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// Title only (`ti:`).
    Title,
    /// Abstract only (`ab:`).
    Abstract,
    /// Title or abstract (`tiab:`).
    TitleAbs,
    /// Title, abstract or keywords (`tak:`).
    TitleAbsKey,
    /// Author (`au:`).
    Author,
    /// Source / journal (`so:`).
    Source,
    /// Publication year (`py:`).
    Year,
    /// All fields (`all:`).
    All,
}

impl Field {
    fn from_prefix(prefix: &str) -> Option<Self> {
        match prefix.to_ascii_lowercase().as_str() {
            "ti" => Some(Field::Title),
            "ab" => Some(Field::Abstract),
            "tiab" => Some(Field::TitleAbs),
            "tak" => Some(Field::TitleAbsKey),
            "au" => Some(Field::Author),
            "so" => Some(Field::Source),
            "py" => Some(Field::Year),
            "all" => Some(Field::All),
            _ => None,
        }
    }
}

/// A search term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// Quoted phrase.
    Phrase(String),
    /// Bare word.
    Word(String),
    /// Word with `*` (truncation) or `?` (single character).
    Wildcard(String),
}

/// Boolean AST.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// Conjunction.
    And(Vec<Expr>),
    /// Disjunction.
    Or(Vec<Expr>),
    /// Negation.
    Not(Box<Expr>),
    /// A term restricted to one field.
    FieldClause {
        /// Field tag.
        field: Field,
        /// The term.
        term: Term,
    },
    /// A term in the default field.
    Term(Term),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    LParen,
    RParen,
    And,
    Or,
    Not,
    Prox(String),
    Field(Field),
    Term(Term),
}

/// Parse output: the AST plus portability warnings found while parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedQuery {
    /// Parsed expression.
    pub expr: Expr,
    /// Warnings (e.g. proximity operators approximated as AND).
    pub warnings: Vec<String>,
}

fn is_proximity(upper: &str) -> bool {
    ["NEAR/", "W/", "PRE/"].iter().any(|prefix| {
        upper
            .strip_prefix(prefix)
            .is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    })
}

fn make_term(text: &str, position: usize) -> SlrResult<Term> {
    if text.chars().count() > MAX_TERM_LEN {
        return Err(SlrError::BooleanSyntax {
            position,
            message: format!("term exceeds {MAX_TERM_LEN} characters"),
        });
    }
    if text.chars().any(char::is_control) {
        return Err(SlrError::BooleanSyntax {
            position,
            message: "control characters are not allowed".into(),
        });
    }
    if text.chars().all(|c| c == '*' || c == '?') {
        return Err(SlrError::BooleanSyntax {
            position,
            message: "a wildcard needs at least one letter".into(),
        });
    }
    if text.contains('*') || text.contains('?') {
        Ok(Term::Wildcard(text.to_string()))
    } else {
        Ok(Term::Word(text.to_string()))
    }
}

fn lex_word(word: &str, start: usize, out: &mut Vec<(usize, Tok)>) -> SlrResult<()> {
    let upper = word.to_ascii_uppercase();
    match upper.as_str() {
        "AND" => out.push((start, Tok::And)),
        "OR" => out.push((start, Tok::Or)),
        "NOT" => out.push((start, Tok::Not)),
        _ if is_proximity(&upper) => out.push((start, Tok::Prox(word.to_string()))),
        _ => {
            if let Some((field, prefix, rest)) = word
                .split_once(':')
                .and_then(|(p, r)| Field::from_prefix(p).map(|f| (f, p, r)))
            {
                out.push((start, Tok::Field(field)));
                if !rest.is_empty() {
                    let term = make_term(rest, start + prefix.chars().count() + 1)?;
                    out.push((start + prefix.chars().count() + 1, Tok::Term(term)));
                }
            } else {
                out.push((start, Tok::Term(make_term(word, start)?)));
            }
        }
    }
    Ok(())
}

fn lex(query: &str) -> SlrResult<Vec<(usize, Tok)>> {
    let chars: Vec<char> = query.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(&c) = chars.get(i) {
        if c.is_whitespace() {
            i += 1;
        } else if c == '(' {
            out.push((i, Tok::LParen));
            i += 1;
        } else if c == ')' {
            out.push((i, Tok::RParen));
            i += 1;
        } else if c == '"' {
            let start = i;
            i += 1;
            let mut phrase = String::new();
            while let Some(&ch) = chars.get(i) {
                if ch == '"' {
                    break;
                }
                phrase.push(ch);
                i += 1;
            }
            if chars.get(i).is_none() {
                return Err(SlrError::BooleanSyntax {
                    position: start,
                    message: "unterminated phrase".into(),
                });
            }
            i += 1;
            let phrase = phrase.trim().to_string();
            if phrase.is_empty() {
                return Err(SlrError::BooleanSyntax {
                    position: start,
                    message: "empty phrase".into(),
                });
            }
            if phrase.chars().count() > MAX_TERM_LEN {
                return Err(SlrError::BooleanSyntax {
                    position: start,
                    message: format!("phrase exceeds {MAX_TERM_LEN} characters"),
                });
            }
            out.push((start, Tok::Term(Term::Phrase(phrase))));
        } else {
            let start = i;
            let mut word = String::new();
            while let Some(&ch) = chars.get(i) {
                if ch.is_whitespace() || ch == '(' || ch == ')' || ch == '"' {
                    break;
                }
                word.push(ch);
                i += 1;
            }
            lex_word(&word, start, &mut out)?;
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<(usize, Tok)>,
    pos: usize,
    depth: usize,
    end: usize,
    warnings: Vec<String>,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|(_, t)| t)
    }

    fn bump(&mut self) -> Option<(usize, Tok)> {
        let item = self.toks.get(self.pos).cloned();
        if item.is_some() {
            self.pos += 1;
        }
        item
    }

    fn here(&self) -> usize {
        self.toks.get(self.pos).map_or(self.end, |(p, _)| *p)
    }

    fn fail<T>(&self, message: &str) -> SlrResult<T> {
        Err(SlrError::BooleanSyntax {
            position: self.here(),
            message: message.to_string(),
        })
    }

    fn enter(&mut self) -> SlrResult<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.fail("nesting is too deep");
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    fn parse_or(&mut self) -> SlrResult<Expr> {
        self.enter()?;
        let mut items = vec![self.parse_and()?];
        while self.peek() == Some(&Tok::Or) {
            self.pos += 1;
            items.push(self.parse_and()?);
        }
        self.leave();
        Ok(if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::Or(items)
        })
    }

    fn parse_and(&mut self) -> SlrResult<Expr> {
        let mut items = vec![self.parse_unary()?];
        loop {
            match self.peek().cloned() {
                Some(Tok::And) => {
                    self.pos += 1;
                    items.push(self.parse_unary()?);
                }
                Some(Tok::Prox(op)) => {
                    self.pos += 1;
                    self.warnings.push(format!(
                        "proximity operator {op} is not portable; it was approximated as AND"
                    ));
                    items.push(self.parse_unary()?);
                }
                Some(Tok::Not) => {
                    self.pos += 1;
                    let inner = self.parse_unary()?;
                    items.push(Expr::Not(Box::new(inner)));
                }
                Some(Tok::LParen) | Some(Tok::Term(_)) | Some(Tok::Field(_)) => {
                    items.push(self.parse_unary()?);
                }
                _ => break,
            }
        }
        Ok(if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::And(items)
        })
    }

    fn parse_unary(&mut self) -> SlrResult<Expr> {
        if self.peek() == Some(&Tok::Not) {
            self.pos += 1;
            self.enter()?;
            let inner = self.parse_unary()?;
            self.leave();
            return Ok(Expr::Not(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> SlrResult<Expr> {
        match self.bump() {
            Some((pos, Tok::LParen)) => {
                let inner = self.parse_or()?;
                match self.bump() {
                    Some((_, Tok::RParen)) => Ok(inner),
                    _ => Err(SlrError::BooleanSyntax {
                        position: pos,
                        message: "unclosed parenthesis".into(),
                    }),
                }
            }
            Some((_, Tok::Term(term))) => Ok(Expr::Term(term)),
            Some((_, Tok::Field(field))) => match self.bump() {
                Some((_, Tok::Term(term))) => Ok(Expr::FieldClause { field, term }),
                _ => self.fail("a field tag must be followed by a term"),
            },
            Some((pos, other)) => Err(SlrError::BooleanSyntax {
                position: pos,
                message: format!("unexpected token {other:?}"),
            }),
            None => self.fail("unexpected end of query"),
        }
    }
}

/// Parse a Boolean search string.
pub fn parse_query(query: &str) -> SlrResult<ParsedQuery> {
    if query.trim().is_empty() {
        return Err(SlrError::InvalidInput("query is empty".into()));
    }
    let toks = lex(query)?;
    let mut parser = Parser {
        toks,
        pos: 0,
        depth: 0,
        end: query.chars().count(),
        warnings: Vec::new(),
    };
    let expr = parser.parse_or()?;
    if parser.pos < parser.toks.len() {
        return parser.fail("unexpected token after the complete expression");
    }
    Ok(ParsedQuery {
        expr,
        warnings: parser.warnings,
    })
}

/// Target database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Database {
    /// Scopus.
    Scopus,
    /// Web of Science.
    WebOfScience,
    /// PubMed / MEDLINE.
    PubMed,
    /// Dimensions.
    Dimensions,
    /// OpenAlex (OQL filter syntax).
    OpenAlex,
}

impl Database {
    /// All five supported targets.
    pub const ALL: [Database; 5] = [
        Database::Scopus,
        Database::WebOfScience,
        Database::PubMed,
        Database::Dimensions,
        Database::OpenAlex,
    ];

    /// Display label.
    pub fn label(self) -> &'static str {
        match self {
            Database::Scopus => "Scopus",
            Database::WebOfScience => "Web of Science",
            Database::PubMed => "PubMed",
            Database::Dimensions => "Dimensions",
            Database::OpenAlex => "OpenAlex",
        }
    }
}

/// A translated query with its portability warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    /// Target database.
    pub database: Database,
    /// Translated query string.
    pub query: String,
    /// Warnings for the user.
    pub warnings: Vec<String>,
}

fn push_warning(warnings: &mut Vec<String>, message: &str) {
    if !warnings.iter().any(|w| w == message) {
        warnings.push(message.to_string());
    }
}

fn value_text(term: &Term) -> &str {
    match term {
        Term::Phrase(s) | Term::Word(s) | Term::Wildcard(s) => s,
    }
}

fn term_text(term: &Term, db: Database, warnings: &mut Vec<String>) -> String {
    match term {
        Term::Phrase(p) => {
            if db == Database::PubMed && (p.contains('*') || p.contains('?')) {
                push_warning(warnings, "PubMed does not truncate inside quotation marks");
            }
            format!("\"{p}\"")
        }
        Term::Word(w) => w.clone(),
        Term::Wildcard(w) => {
            if db == Database::PubMed && w.contains('?') {
                push_warning(
                    warnings,
                    "PubMed does not support the '?' single-character wildcard",
                );
            }
            if db == Database::OpenAlex {
                push_warning(
                    warnings,
                    "OpenAlex search does not reliably support '*' truncation or '?' wildcards",
                );
            }
            w.clone()
        }
    }
}

fn field_clause(
    field: Option<Field>,
    term: &Term,
    db: Database,
    warnings: &mut Vec<String>,
) -> String {
    let text = term_text(term, db, warnings);
    match db {
        Database::Scopus => match field.unwrap_or(Field::TitleAbsKey) {
            Field::Year => format!("PUBYEAR IS {}", value_text(term)),
            Field::Title => format!("TITLE({text})"),
            Field::Abstract => format!("ABS({text})"),
            Field::TitleAbs => format!("TITLE-ABS({text})"),
            Field::TitleAbsKey => format!("TITLE-ABS-KEY({text})"),
            Field::Author => format!("AUTH({text})"),
            Field::Source => format!("SRCTITLE({text})"),
            Field::All => format!("ALL({text})"),
        },
        Database::WebOfScience => {
            let tag = match field.unwrap_or(Field::TitleAbsKey) {
                Field::Title => "TI",
                Field::Abstract => "AB",
                Field::TitleAbs | Field::TitleAbsKey => "TS",
                Field::Author => "AU",
                Field::Source => "SO",
                Field::Year => "PY",
                Field::All => "ALL",
            };
            format!("{tag}=({text})")
        }
        Database::PubMed => match field.unwrap_or(Field::TitleAbs) {
            Field::Title => format!("{text}[ti]"),
            Field::Abstract => format!("{text}[ab]"),
            Field::TitleAbs => format!("{text}[Title/Abstract]"),
            Field::TitleAbsKey => {
                push_warning(
                    warnings,
                    "PubMed has no keyword tag; TITLE-ABS-KEY was mapped to [Title/Abstract]",
                );
                format!("{text}[Title/Abstract]")
            }
            Field::Author => format!("{text}[au]"),
            Field::Source => format!("{text}[ta]"),
            Field::Year => format!("\"{}\"[dp]", value_text(term)),
            Field::All => text,
        },
        Database::Dimensions => match field {
            Some(Field::Title) => format!("title:({text})"),
            Some(Field::Abstract) => format!("abstract:({text})"),
            Some(Field::Author) => format!("author:({text})"),
            Some(Field::Source) => format!("journal:({text})"),
            Some(Field::Year) => format!("year:{}", value_text(term)),
            Some(Field::TitleAbsKey) | Some(Field::All) => {
                push_warning(
                    warnings,
                    "Dimensions default search covers title and abstract only; keyword/all-field scope was not applied",
                );
                text
            }
            Some(Field::TitleAbs) | None => text,
        },
        Database::OpenAlex => match field.unwrap_or(Field::TitleAbs) {
            Field::Title => format!("title.search:{text}"),
            Field::Abstract => format!("abstract.search:{text}"),
            Field::TitleAbs => format!("title_and_abstract.search:{text}"),
            Field::TitleAbsKey | Field::All => {
                push_warning(
                    warnings,
                    "OpenAlex has no keyword/all-field filter here; title and abstract were searched",
                );
                format!("title_and_abstract.search:{text}")
            }
            Field::Author => format!("raw_author_name.search:{text}"),
            Field::Source => format!("primary_location.source.display_name.search:{text}"),
            Field::Year => format!("publication_year:{}", value_text(term)),
        },
    }
}

fn wrap(expr: &Expr, db: Database, warnings: &mut Vec<String>) -> String {
    match expr {
        Expr::And(_) | Expr::Or(_) => format!("({})", render(expr, db, warnings)),
        _ => render(expr, db, warnings),
    }
}

fn join(items: &[Expr], sep: &str, db: Database, warnings: &mut Vec<String>) -> String {
    items
        .iter()
        .map(|e| wrap(e, db, warnings))
        .collect::<Vec<String>>()
        .join(sep)
}

fn render(expr: &Expr, db: Database, warnings: &mut Vec<String>) -> String {
    match expr {
        Expr::And(items) => join(items, " AND ", db, warnings),
        Expr::Or(items) => join(items, " OR ", db, warnings),
        Expr::Not(inner) => format!("NOT {}", wrap(inner, db, warnings)),
        Expr::Term(term) => field_clause(None, term, db, warnings),
        Expr::FieldClause { field, term } => field_clause(Some(*field), term, db, warnings),
    }
}

/// Translate one parsed query for one database.
pub fn translate(parsed: &ParsedQuery, database: Database) -> Translation {
    let mut warnings = parsed.warnings.clone();
    let query = render(&parsed.expr, database, &mut warnings);
    if database == Database::Dimensions {
        push_warning(
            &mut warnings,
            "Dimensions field tags and proximity support vary by version; verify the translated query in Dimensions before use",
        );
    }
    Translation {
        database,
        query,
        warnings,
    }
}

/// Parse once and translate for all five databases.
pub fn translate_all(query: &str) -> SlrResult<Vec<Translation>> {
    let parsed = parse_query(query)?;
    Ok(Database::ALL
        .iter()
        .map(|db| translate(&parsed, *db))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_the_spec_example_for_each_database() -> SlrResult<()> {
        let all = translate_all(r#""machine learning" AND health*"#)?;
        let by = |db: Database| {
            all.iter()
                .find(|t| t.database == db)
                .map(|t| t.query.clone())
        };
        assert_eq!(
            by(Database::Scopus).as_deref(),
            Some(r#"TITLE-ABS-KEY("machine learning") AND TITLE-ABS-KEY(health*)"#)
        );
        assert_eq!(
            by(Database::WebOfScience).as_deref(),
            Some(r#"TS=("machine learning") AND TS=(health*)"#)
        );
        assert_eq!(
            by(Database::PubMed).as_deref(),
            Some(r#""machine learning"[Title/Abstract] AND health*[Title/Abstract]"#)
        );
        assert_eq!(
            by(Database::Dimensions).as_deref(),
            Some(r#""machine learning" AND health*"#)
        );
        assert_eq!(
            by(Database::OpenAlex).as_deref(),
            Some(
                r#"title_and_abstract.search:"machine learning" AND title_and_abstract.search:health*"#
            )
        );
        Ok(())
    }

    #[test]
    fn nested_groups_and_not_are_preserved() -> SlrResult<()> {
        let parsed = parse_query("(a OR b) AND NOT c")?;
        let scopus = translate(&parsed, Database::Scopus);
        assert_eq!(
            scopus.query,
            "(TITLE-ABS-KEY(a) OR TITLE-ABS-KEY(b)) AND NOT TITLE-ABS-KEY(c)"
        );
        Ok(())
    }

    #[test]
    fn field_tags_and_years_translate() -> SlrResult<()> {
        let parsed = parse_query(r#"ti:"deep learning" AND py:2020"#)?;
        let scopus = translate(&parsed, Database::Scopus);
        assert_eq!(
            scopus.query,
            r#"TITLE("deep learning") AND PUBYEAR IS 2020"#
        );
        let pubmed = translate(&parsed, Database::PubMed);
        assert_eq!(pubmed.query, r#""deep learning"[ti] AND "2020"[dp]"#);
        Ok(())
    }

    #[test]
    fn proximity_is_approximated_with_a_warning() -> SlrResult<()> {
        let parsed = parse_query("vaccine NEAR/3 children")?;
        assert_eq!(parsed.warnings.len(), 1);
        let scopus = translate(&parsed, Database::Scopus);
        assert_eq!(
            scopus.query,
            "TITLE-ABS-KEY(vaccine) AND TITLE-ABS-KEY(children)"
        );
        Ok(())
    }

    #[test]
    fn wildcard_warnings_appear_for_openalex() -> SlrResult<()> {
        let parsed = parse_query("wom?n")?;
        let oa = translate(&parsed, Database::OpenAlex);
        assert!(oa.warnings.iter().any(|w| w.contains("OpenAlex")));
        Ok(())
    }

    #[test]
    fn syntax_errors_carry_positions() {
        match parse_query("(a AND b") {
            Err(SlrError::BooleanSyntax { position, .. }) => assert_eq!(position, 0),
            other => panic!("unexpected result: {other:?}"),
        }
        match parse_query(r#""open"#) {
            Err(SlrError::BooleanSyntax { position, .. }) => assert_eq!(position, 0),
            other => panic!("unexpected result: {other:?}"),
        }
        assert!(parse_query("   ").is_err());
    }

    #[test]
    fn excessive_nesting_is_rejected() {
        let query = format!("{}a{}", "(".repeat(40), ")".repeat(40));
        assert!(parse_query(&query).is_err());
    }
}
