//! T2-08: extraction matrix — typed validation of each field, CSV export with
//! spreadsheet formula-injection neutralisation, and JSON export.

use crate::{SlrError, SlrResult};

/// Declared type of an extraction field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKind {
    /// Finite decimal number.
    Number,
    /// ISO date `YYYY-MM-DD`, calendar-checked.
    Date,
    /// Exactly one of the options.
    SingleSelect(Vec<String>),
    /// Semicolon-separated subset of the options.
    MultiSelect(Vec<String>),
    /// `true`/`false` (also `yes`/`no`, `1`/`0`), stored canonically.
    Bool,
}

/// One extraction field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSpec {
    /// Column name.
    pub name: String,
    /// Declared type.
    pub kind: FieldKind,
}

fn err(spec: &FieldSpec, message: &str) -> SlrError {
    SlrError::InvalidInput(format!("field '{}': {message}", spec.name))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) {
                29
            } else {
                28
            }
        }
    }
}

fn valid_iso_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return false;
    };
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return false;
    }
    if !y
        .chars()
        .chain(m.chars())
        .chain(d.chars())
        .all(|c| c.is_ascii_digit())
    {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<u32>(), m.parse::<u32>(), d.parse::<u32>())
    else {
        return false;
    };
    (1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day)
}

/// Validate one raw cell and return its canonical form.
pub fn validate_value(spec: &FieldSpec, raw: &str) -> SlrResult<String> {
    let value = raw.trim();
    match &spec.kind {
        FieldKind::Number => match value.parse::<f64>() {
            Ok(n) if n.is_finite() => Ok(value.to_string()),
            _ => Err(err(spec, "expected a finite number")),
        },
        FieldKind::Date => {
            if valid_iso_date(value) {
                Ok(value.to_string())
            } else {
                Err(err(spec, "expected a calendar date as YYYY-MM-DD"))
            }
        }
        FieldKind::SingleSelect(options) => {
            if options.iter().any(|o| o == value) {
                Ok(value.to_string())
            } else {
                Err(err(spec, "value is not one of the declared options"))
            }
        }
        FieldKind::MultiSelect(options) => {
            let mut chosen = Vec::new();
            for part in value.split(';').map(str::trim).filter(|p| !p.is_empty()) {
                if !options.iter().any(|o| o == part) {
                    return Err(err(spec, &format!("'{part}' is not a declared option")));
                }
                chosen.push(part);
            }
            Ok(chosen.join("; "))
        }
        FieldKind::Bool => match value.to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" => Ok("true".to_string()),
            "false" | "no" | "0" => Ok("false".to_string()),
            _ => Err(err(spec, "expected true/false")),
        },
    }
}

/// Neutralise spreadsheet formula injection (OWASP): a leading `=`, `+`, `-`, `@`,
/// TAB or CR gets a single quote in front. Known trade-off: negative numbers
/// exported this way start with `'`.
pub fn csv_escape(value: &str) -> String {
    let neutralised = match value.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{value}"),
        _ => value.to_string(),
    };
    if neutralised.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", neutralised.replace('"', "\"\""))
    } else {
        neutralised
    }
}

fn check_shape(headers: &[&str], rows: &[Vec<String>]) -> SlrResult<()> {
    if rows.iter().any(|r| r.len() != headers.len()) {
        return Err(SlrError::InvalidInput(
            "every row must match the header width".into(),
        ));
    }
    Ok(())
}

/// CSV with formula-injection escaping on every cell.
pub fn to_csv(headers: &[&str], rows: &[Vec<String>]) -> SlrResult<String> {
    check_shape(headers, rows)?;
    let mut out = String::new();
    out.push_str(
        &headers
            .iter()
            .map(|h| csv_escape(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|c| csv_escape(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    Ok(out)
}

/// JSON array of objects, one per row.
pub fn to_json(headers: &[&str], rows: &[Vec<String>]) -> SlrResult<String> {
    check_shape(headers, rows)?;
    let objects: Vec<serde_json::Value> = rows
        .iter()
        .map(|row| {
            let mut map = serde_json::Map::new();
            for (h, v) in headers.iter().zip(row) {
                map.insert((*h).to_string(), serde_json::Value::String(v.clone()));
            }
            serde_json::Value::Object(map)
        })
        .collect();
    serde_json::to_string_pretty(&objects).map_err(|e| SlrError::InvalidInput(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: FieldKind) -> FieldSpec {
        FieldSpec {
            name: "f".into(),
            kind,
        }
    }

    #[test]
    fn numbers_must_be_finite() {
        let s = spec(FieldKind::Number);
        assert!(validate_value(&s, " 3.5 ").is_ok());
        assert!(validate_value(&s, "NaN").is_err());
        assert!(validate_value(&s, "inf").is_err());
    }

    #[test]
    fn dates_are_calendar_checked() {
        let s = spec(FieldKind::Date);
        assert!(validate_value(&s, "2024-02-29").is_ok());
        assert!(validate_value(&s, "2023-02-29").is_err());
        assert!(validate_value(&s, "2024-13-01").is_err());
        assert!(validate_value(&s, "24-01-01").is_err());
    }

    #[test]
    fn select_fields_respect_options() -> SlrResult<()> {
        let options = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let single = spec(FieldKind::SingleSelect(options.clone()));
        assert!(validate_value(&single, "b").is_ok());
        assert!(validate_value(&single, "z").is_err());
        let multi = spec(FieldKind::MultiSelect(options));
        assert_eq!(validate_value(&multi, "a ; c")?, "a; c");
        assert!(validate_value(&multi, "a;z").is_err());
        Ok(())
    }

    #[test]
    fn booleans_are_canonical() -> SlrResult<()> {
        let s = spec(FieldKind::Bool);
        assert_eq!(validate_value(&s, "Yes")?, "true");
        assert_eq!(validate_value(&s, "0")?, "false");
        assert!(validate_value(&s, "maybe").is_err());
        Ok(())
    }

    #[test]
    fn csv_neutralises_formulas_and_quotes_cells() {
        assert_eq!(
            csv_escape("=HYPERLINK(\"x\")"),
            "\"'=HYPERLINK(\"\"x\"\")\""
        );
        assert_eq!(csv_escape("+1"), "'+1");
        assert_eq!(csv_escape("a,b"), "\"a,b\"");
        assert_eq!(csv_escape("plain"), "plain");
    }

    #[test]
    fn exports_have_matching_shape() -> SlrResult<()> {
        let rows = vec![vec!["@sum".to_string(), "x".to_string()]];
        let csv = to_csv(&["a", "b"], &rows)?;
        assert_eq!(csv, "a,b\n'@sum,x\n");
        let json = to_json(&["a", "b"], &rows)?;
        assert!(json.contains("\"a\": \"@sum\""));
        assert!(to_csv(&["a"], &rows).is_err());
        Ok(())
    }
}
