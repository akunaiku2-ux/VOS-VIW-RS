//! Native statistical-package reader (T4-02): Stata `.dta` format 118.
//!
//! Format reference: StataCorp, "[P] File formats .dta" (format 118,
//! Stata 14 and later; the primary .dta format through Stata 19).
//! Only release 118 is supported: older releases (113-117) and the
//! >32,767-variable variant (119) are rejected with a typed parse
//! error naming the release instead of being misread.
//!
//! SPSS formats: native `.sav` reading is not yet implemented and
//! SPSS portable `.por` is not supported; both fail with the precise
//! typed errors in [`SAV_MESSAGE`] / [`POR_MESSAGE`] rather than
//! falling through to text parsing. (This replaces the former
//! `readstat` C-library feature, which was never enabled in any
//! build; the reader below is dependency-free.)
//!
//! Caps mirror the rest of the crate: the 50 MiB source cap is
//! enforced by `import_bytes` before dispatch, kept columns are
//! limited to [`super::MAX_COLS`] and kept rows to
//! [`super::MAX_ROWS`], while the whole file is still parsed and
//! validated. Stata missing codes `.` / `.a`-`.z` become
//! [`super::Cell::Missing`]. Variable labels are carried in
//! [`super::Table::variable_labels`] under the plain variable name;
//! value-label sets are carried under `"{variable}={value}"` keys
//! (numeric values stay numeric in the cells — labels are metadata,
//! exactly as in Stata's own data matrix, so number-crunching
//! consumers never see text where a number belongs).

use super::{
    dedupe_names, detect_type, Cell, Column, ColumnType, Kind, Table, TabularError,
    CATEGORICAL_MAX_DISTINCT, DISTINCT_SAMPLE_CAP, MAX_COLS, MAX_ROWS,
};
use std::collections::BTreeMap;

/// Precise error for SPSS system files (native reader pending).
pub(super) const SAV_MESSAGE: &str =
    "SPSS .sav native reading is not yet implemented (Stata .dta format 118 is supported)";

/// Precise error for SPSS portable files (unsupported format).
pub(super) const POR_MESSAGE: &str =
    "SPSS portable (.por) files are not supported (Stata .dta format 118 is supported)";

/// Detect a statistical-package source from its leading magic bytes:
/// `<stata_dta>` for Stata, `$FL2` for SPSS system files.
pub(super) fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"<stata_dta>") {
        Some("dta")
    } else if bytes.starts_with(b"$FL2") {
        Some("sav")
    } else {
        None
    }
}

fn parse_err(message: &str) -> TabularError {
    TabularError::Parse(message.to_string())
}

/// Bounds-checked little/big-endian cursor over the source bytes.
/// Every read is checked; malformed input yields [`TabularError::Parse`]
/// and never panics.
struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
    big_endian: bool,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            big_endian: true,
        }
    }

    fn take(&mut self, count: usize) -> Result<&'a [u8], TabularError> {
        let end = self
            .pos
            .checked_add(count)
            .ok_or_else(|| parse_err("field size overflow"))?;
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| parse_err("unexpected end of file"))?;
        self.pos = end;
        Ok(slice)
    }

    fn skip(&mut self, count: usize) -> Result<(), TabularError> {
        self.take(count).map(|_| ())
    }

    fn starts_with(&self, tag: &[u8]) -> bool {
        self.bytes
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(tag))
    }

    fn expect(&mut self, tag: &str) -> Result<(), TabularError> {
        if self.starts_with(tag.as_bytes()) {
            if let Some(end) = self.pos.checked_add(tag.len()) {
                self.pos = end;
                return Ok(());
            }
        }
        Err(parse_err(&format!(
            "expected '{tag}' at offset {}",
            self.pos
        )))
    }

    fn u8(&mut self) -> Result<u8, TabularError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, TabularError> {
        let b = self.take(2)?;
        Ok(if self.big_endian {
            u16::from_be_bytes([b[0], b[1]])
        } else {
            u16::from_le_bytes([b[0], b[1]])
        })
    }

    fn u32(&mut self) -> Result<u32, TabularError> {
        let b = self.take(4)?;
        Ok(if self.big_endian {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    }

    fn i32(&mut self) -> Result<i32, TabularError> {
        Ok(self.u32()? as i32)
    }

    fn u64(&mut self) -> Result<u64, TabularError> {
        let b = self.take(8)?;
        Ok(if self.big_endian {
            u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        } else {
            u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
        })
    }

    /// Six-byte unsigned integer (the `o` half of a strL `(v, o)` pair,
    /// spec section 5.11).
    fn u6(&mut self) -> Result<u64, TabularError> {
        let b = self.take(6)?;
        let mut value: u64 = 0;
        if self.big_endian {
            for &byte in b {
                value = (value << 8) | u64::from(byte);
            }
        } else {
            for &byte in b.iter().rev() {
                value = (value << 8) | u64::from(byte);
            }
        }
        Ok(value)
    }

    fn f32(&mut self) -> Result<f32, TabularError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn f64(&mut self) -> Result<f64, TabularError> {
        Ok(f64::from_bits(self.u64()?))
    }

    /// Fixed-width NUL-terminated UTF-8 field (lossy).
    fn cstr(&mut self, field_len: usize) -> Result<String, TabularError> {
        let b = self.take(field_len)?;
        let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
        Ok(String::from_utf8_lossy(&b[..end]).into_owned())
    }
}

/// One variable's storage type (spec section 5.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VarType {
    Byte,
    Int,
    Long,
    Float,
    Double,
    Str(u16),
    StrL,
}

fn decode_type(code: u16) -> Result<VarType, TabularError> {
    match code {
        65530 => Ok(VarType::Byte),
        65529 => Ok(VarType::Int),
        65528 => Ok(VarType::Long),
        65527 => Ok(VarType::Float),
        65526 => Ok(VarType::Double),
        32768 => Ok(VarType::StrL),
        1..=2045 => Ok(VarType::Str(code)),
        other => Err(parse_err(&format!("unknown variable type code {other}"))),
    }
}

/// Stata missing bounds (spec section 4.6): values outside the
/// nonmissing range are `.` / `.a`-`.z` codes.
fn byte_cell(value: i8) -> Cell {
    let v = i32::from(value);
    if (-127..=100).contains(&v) {
        Cell::Integer(i64::from(value))
    } else {
        Cell::Missing
    }
}

fn int_cell(value: i16) -> Cell {
    let v = i32::from(value);
    if (-32767..=32740).contains(&v) {
        Cell::Integer(i64::from(value))
    } else {
        Cell::Missing
    }
}

fn long_cell(value: i32) -> Cell {
    if (-2147483647..=2147483620).contains(&value) {
        Cell::Integer(i64::from(value))
    } else {
        Cell::Missing
    }
}

const FLOAT_MIN_NONMISSING: f32 = f32::from_bits(0xFEFF_FFFF);
const FLOAT_MAX_NONMISSING: f32 = f32::from_bits(0x7EFF_FFFF);
const DOUBLE_MIN_NONMISSING: f64 = f64::from_bits(0xFFEF_FFFF_FFFF_FFFF);
const DOUBLE_MAX_NONMISSING: f64 = f64::from_bits(0x7FDF_FFFF_FFFF_FFFF);

fn float_cell(value: f32) -> Cell {
    if (FLOAT_MIN_NONMISSING..=FLOAT_MAX_NONMISSING).contains(&value) {
        Cell::Numeric(f64::from(value))
    } else {
        Cell::Missing
    }
}

fn double_cell(value: f64) -> Cell {
    if (DOUBLE_MIN_NONMISSING..=DOUBLE_MAX_NONMISSING).contains(&value) {
        Cell::Numeric(value)
    } else {
        Cell::Missing
    }
}

/// Fixed-length string field: text up to the first NUL; empty text is
/// missing (parity with the delimited import path).
fn str_cell(bytes: &[u8]) -> Cell {
    let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
    let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
    if text.is_empty() {
        Cell::Missing
    } else {
        Cell::Text(text)
    }
}

/// A data-section cell before strL resolution.
enum RawCell {
    Ready(Cell),
    /// `(v, o)` reference into the `<strls>` table (spec section 5.11).
    StrL(u32, u64),
}

fn kind_of(cell: &Cell) -> Kind {
    match cell {
        Cell::Missing => Kind::Missing,
        Cell::Integer(_) => Kind::Integer,
        Cell::Numeric(_) => Kind::Numeric,
        Cell::Date(_) => Kind::Text,
        Cell::Boolean(_) => Kind::Boolean,
        Cell::Text(_) => Kind::Text,
    }
}

/// Coerce one typed cell to its column type, mirroring `to_cell`
/// semantics of the text import path.
fn coerce(cell: Cell, column_type: ColumnType) -> Cell {
    match column_type {
        ColumnType::Integer => match cell {
            Cell::Integer(v) => Cell::Integer(v),
            Cell::Numeric(v) if v.fract() == 0.0 && v.abs() < 9.0e18 => {
                Cell::Integer(v as i64)
            }
            _ => Cell::Missing,
        },
        ColumnType::Numeric => match cell {
            Cell::Integer(v) => Cell::Numeric(v as f64),
            other => other,
        },
        ColumnType::Text | ColumnType::Categorical | ColumnType::Missing => match cell {
            Cell::Text(_) | Cell::Missing => cell,
            other => Cell::Text(other.display()),
        },
        ColumnType::Date | ColumnType::Boolean => cell,
    }
}

/// Assemble a [`Table`] from typed cells, applying the same column
/// typing, caps, and categorical promotion as the text path
/// (`build_table`).
fn typed_table(
    source_format: &str,
    names: &[String],
    rows: Vec<Vec<Cell>>,
    variable_labels: BTreeMap<String, String>,
) -> Result<Table, TabularError> {
    let width = names.len().min(MAX_COLS);
    if width == 0 {
        return Err(parse_err("no variables found"));
    }
    let names = dedupe_names(names, width);
    let truncated = rows.len() > MAX_ROWS;
    let kept: &[Vec<Cell>] = &rows[..rows.len().min(MAX_ROWS)];

    let kind_rows: Vec<Vec<Kind>> = kept
        .iter()
        .map(|row| {
            let mut kinds: Vec<Kind> = row.iter().map(kind_of).collect();
            kinds.resize(width, Kind::Missing);
            kinds.truncate(width);
            kinds
        })
        .collect();

    let mut columns: Vec<Column> = Vec::with_capacity(width);
    for (index, name) in names.iter().enumerate() {
        columns.push(Column {
            name: name.clone(),
            column_type: detect_type(&kind_rows, index),
            missing_count: 0,
            distinct_count: 0,
        });
    }

    let mut out_rows: Vec<Vec<Cell>> = Vec::with_capacity(kept.len());
    for row in kept {
        let mut cells = Vec::with_capacity(width);
        for (index, cell) in row.iter().take(width).enumerate() {
            let cell = coerce(cell.clone(), columns[index].column_type);
            if cell == Cell::Missing {
                columns[index].missing_count += 1;
            }
            cells.push(cell);
        }
        while cells.len() < width {
            cells.push(Cell::Missing);
        }
        out_rows.push(cells);
    }

    for index in 0..width {
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for row in &out_rows {
            if seen.len() >= DISTINCT_SAMPLE_CAP {
                break;
            }
            let cell = &row[index];
            if cell != &Cell::Missing {
                seen.insert(cell.display());
            }
        }
        columns[index].distinct_count = seen.len();
        if columns[index].column_type == ColumnType::Text
            && columns[index].distinct_count > 0
            && columns[index].distinct_count <= CATEGORICAL_MAX_DISTINCT
        {
            columns[index].column_type = ColumnType::Categorical;
        }
    }

    Ok(Table {
        source_format: source_format.to_string(),
        sheet_name: None,
        columns,
        rows: out_rows,
        truncated,
        variable_labels,
    })
}

/// One parsed `<lbl>` value-label definition (spec section 5.12).
struct LabelSet {
    name: String,
    entries: Vec<(i32, String)>,
}

/// Read one `<lbl>` definition body (spec section 5.12) at the cursor:
/// positioned just after `<lbl>`, consumes through `</lbl>`, and
/// returns the set name plus its `(value, text)` entries.
fn read_label_set(cursor: &mut Cursor<'_>) -> Result<LabelSet, TabularError> {
    let table_len = cursor.u32()? as usize;
    let name = cursor.cstr(129)?;
    cursor.skip(3)?;
    let table = cursor.take(table_len)?;
    let mut tc = Cursor::new(table);
    tc.big_endian = cursor.big_endian;
    let n = tc.u32()? as usize;
    let txtlen = tc.u32()? as usize;
    if n > 65_536 {
        return Err(parse_err("value-label table name count out of range"));
    }
    let needed = 8usize
        .checked_add(n.checked_mul(8).ok_or_else(|| parse_err("overflow"))?)
        .and_then(|v| v.checked_add(txtlen))
        .ok_or_else(|| parse_err("value-label table size overflow"))?;
    if needed > table.len() {
        return Err(parse_err("value-label table truncated"));
    }
    let mut offsets = Vec::with_capacity(n);
    for _ in 0..n {
        offsets.push(tc.u32()? as usize);
    }
    let mut values = Vec::with_capacity(n);
    for _ in 0..n {
        values.push(tc.i32()?);
    }
    let txt = tc.take(txtlen)?;
    let mut entries = Vec::with_capacity(n);
    for (value, offset) in values.iter().zip(offsets.iter()) {
        let slice = txt
            .get(*offset..)
            .ok_or_else(|| parse_err("value-label text offset out of range"))?;
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        entries.push((*value, String::from_utf8_lossy(&slice[..end]).into_owned()));
    }
    cursor.expect("</lbl>")?;
    Ok(LabelSet { name, entries })
}

/// Import a Stata `.dta` file (format 118) into a typed [`Table`].
pub(super) fn import_dta(bytes: &[u8]) -> Result<Table, TabularError> {
    let mut cursor = Cursor::new(bytes);
    cursor.expect("<stata_dta>")?;
    cursor.expect("<header>")?;
    cursor.expect("<release>")?;
    let release = cursor.u8()?;
    if release != 118 {
        return Err(parse_err(&format!(
            "unsupported .dta release {release} (only format 118 is supported)"
        )));
    }
    cursor.expect("</release>")?;
    cursor.expect("<byteorder>")?;
    cursor.big_endian = match cursor.u8()? {
        1 => true,
        2 => false,
        other => return Err(parse_err(&format!("invalid .dta byteorder {other}"))),
    };
    cursor.expect("</byteorder>")?;
    cursor.expect("<K>")?;
    let var_count = cursor.u16()? as usize;
    cursor.expect("</K>")?;
    cursor.expect("<N>")?;
    let obs_count = cursor.u64()?;
    cursor.expect("</N>")?;
    cursor.expect("<label>")?;
    let label_len = cursor.u16()? as usize;
    cursor.skip(label_len)?;
    cursor.expect("</label>")?;
    cursor.expect("<timestamp>")?;
    let stamp_len = cursor.u8()? as usize;
    cursor.skip(stamp_len)?;
    cursor.expect("</timestamp>")?;
    cursor.expect("</header>")?;

    cursor.expect("<map>")?;
    cursor.skip(14 * 8)?;
    cursor.expect("</map>")?;

    cursor.expect("<variable_types>")?;
    let mut types = Vec::with_capacity(var_count);
    for _ in 0..var_count {
        types.push(decode_type(cursor.u16()?)?);
    }
    cursor.expect("</variable_types>")?;
    if var_count == 0 {
        return Err(parse_err("dataset declares no variables"));
    }

    cursor.expect("<varnames>")?;
    let mut names = Vec::with_capacity(var_count);
    for _ in 0..var_count {
        names.push(cursor.cstr(129)?);
    }
    cursor.expect("</varnames>")?;

    cursor.expect("<sortlist>")?;
    cursor.skip((var_count + 1) * 2)?;
    cursor.expect("</sortlist>")?;

    cursor.expect("<formats>")?;
    cursor.skip(var_count * 57)?;
    cursor.expect("</formats>")?;

    cursor.expect("<value_label_names>")?;
    let mut label_names = Vec::with_capacity(var_count);
    for _ in 0..var_count {
        label_names.push(cursor.cstr(129)?);
    }
    cursor.expect("</value_label_names>")?;

    cursor.expect("<variable_labels>")?;
    let mut var_labels = Vec::with_capacity(var_count);
    for _ in 0..var_count {
        var_labels.push(cursor.cstr(321)?);
    }
    cursor.expect("</variable_labels>")?;

    // Characteristics: length-prefixed records, skipped structurally
    // (spec section 5.9 warns the body may contain the close marker).
    cursor.expect("<characteristics>")?;
    loop {
        if cursor.starts_with(b"</characteristics>") {
            cursor.expect("</characteristics>")?;
            break;
        }
        cursor.expect("<ch>")?;
        let len = cursor.u32()? as usize;
        cursor.skip(len)?;
        cursor.expect("</ch>")?;
    }

    let width = var_count.min(MAX_COLS);
    let mut raw_rows: Vec<Vec<RawCell>> = Vec::new();
    cursor.expect("<data>")?;
    for obs in 0..obs_count {
        let keep_row = obs < MAX_ROWS as u64;
        let mut row: Vec<RawCell> = Vec::new();
        for (index, var_type) in types.iter().enumerate() {
            let cell = match var_type {
                VarType::Byte => RawCell::Ready(byte_cell(cursor.u8()? as i8)),
                VarType::Int => RawCell::Ready(int_cell(cursor.u16()? as i16)),
                VarType::Long => RawCell::Ready(long_cell(cursor.i32()?)),
                VarType::Float => RawCell::Ready(float_cell(cursor.f32()?)),
                VarType::Double => RawCell::Ready(double_cell(cursor.f64()?)),
                VarType::Str(len) => RawCell::Ready(str_cell(cursor.take(*len as usize)?)),
                VarType::StrL => {
                    let v = u32::from(cursor.u16()?);
                    let o = cursor.u6()?;
                    RawCell::StrL(v, o)
                }
            };
            if keep_row && index < width {
                row.push(cell);
            }
        }
        if keep_row {
            raw_rows.push(row);
        }
    }
    cursor.expect("</data>")?;

    // Generic string objects (spec section 5.11.2): type 130 is ASCII
    // text whose length includes the trailing NUL; type 129 is binary
    // data taken as-is.
    cursor.expect("<strls>")?;
    let mut gsos: BTreeMap<(u32, u64), String> = BTreeMap::new();
    while !cursor.starts_with(b"</strls>") {
        cursor.expect("GSO")?;
        let v = cursor.u32()?;
        let o = cursor.u64()?;
        let kind = cursor.u8()?;
        let len = cursor.u32()? as usize;
        let contents = cursor.take(len)?;
        let text = match kind {
            130 => {
                let body = if contents.last() == Some(&0) {
                    &contents[..contents.len() - 1]
                } else {
                    contents
                };
                String::from_utf8_lossy(body).into_owned()
            }
            129 => String::from_utf8_lossy(contents).into_owned(),
            other => return Err(parse_err(&format!("unknown GSO type {other}"))),
        };
        gsos.insert((v, o), text);
    }
    cursor.expect("</strls>")?;

    // Resolve strL references; (0, 0) is the predefined empty string.
    let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(raw_rows.len());
    for raw_row in raw_rows {
        let mut row = Vec::with_capacity(raw_row.len());
        for cell in raw_row {
            row.push(match cell {
                RawCell::Ready(ready) => ready,
                RawCell::StrL(0, 0) => Cell::Missing,
                RawCell::StrL(v, o) => match gsos.get(&(v, o)) {
                    Some(text) if text.is_empty() => Cell::Missing,
                    Some(text) => Cell::Text(text.clone()),
                    None => {
                        return Err(parse_err(&format!(
                            "strL reference ({v}, {o}) is not defined"
                        )));
                    }
                },
            });
        }
        rows.push(row);
    }

    cursor.expect("<value_labels>")?;
    let mut label_sets: BTreeMap<String, Vec<(i32, String)>> = BTreeMap::new();
    while !cursor.starts_with(b"</value_labels>") {
        cursor.expect("<lbl>")?;
        let set = read_label_set(&mut cursor)?;
        label_sets.insert(set.name, set.entries);
    }
    cursor.expect("</value_labels>")?;
    cursor.expect("</stata_dta>")?;

    let mut variable_labels: BTreeMap<String, String> = BTreeMap::new();
    for index in 0..width {
        let name = &names[index];
        if !var_labels[index].is_empty() {
            variable_labels.insert(name.clone(), var_labels[index].clone());
        }
        let set_name = &label_names[index];
        if !set_name.is_empty() {
            if let Some(entries) = label_sets.get(set_name) {
                for (value, text) in entries {
                    variable_labels
                        .entry(format!("{name}={value}"))
                        .or_insert_with(|| text.clone());
                }
            }
        }
    }

    typed_table("dta", &names, rows, variable_labels)
}

#[cfg(test)]
mod tests {
    use super::super::{import_bytes, Cell, ColumnType, ImportOptions, TabularError};

    /// Raw datum for the fixture builder (LSF / little-endian files).
    enum Datum {
        Byte(i8),
        Int(i16),
        Long(i32),
        Float(f32),
        Double(f64),
        Str(String),
        StrL(u32, u64),
    }

    /// Minimal format-118 writer producing spec-shaped fixtures.
    struct Fixture {
        release: u8,
        types: Vec<u16>,
        names: Vec<String>,
        label_names: Vec<String>,
        var_labels: Vec<String>,
        rows: Vec<Vec<Datum>>,
        gsos: Vec<(u32, u64, String)>,
        label_sets: Vec<(String, Vec<(i32, String)>)>,
    }

    fn field(text: &str, width: usize) -> Vec<u8> {
        let mut out = text.as_bytes().to_vec();
        assert!(out.len() < width, "fixture field too long");
        out.resize(width, 0);
        out
    }

    impl Fixture {
        fn one_var(release: u8) -> Self {
            Self {
                release,
                types: vec![65530],
                names: vec!["v".to_string()],
                label_names: vec![String::new()],
                var_labels: vec![String::new()],
                rows: vec![vec![Datum::Byte(7)]],
                gsos: Vec::new(),
                label_sets: Vec::new(),
            }
        }

        fn build(&self) -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();
            let mut tag = |out: &mut Vec<u8>, text: &str| out.extend_from_slice(text.as_bytes());
            tag(&mut out, "<stata_dta><header><release>");
            out.push(self.release);
            tag(&mut out, "</release><byteorder>");
            out.push(2); // LSF
            tag(&mut out, "</byteorder><K>");
            out.extend_from_slice(&(self.types.len() as u16).to_le_bytes());
            tag(&mut out, "</K><N>");
            out.extend_from_slice(&(self.rows.len() as u64).to_le_bytes());
            tag(&mut out, "</N><label>");
            out.extend_from_slice(&0u16.to_le_bytes());
            tag(&mut out, "</label><timestamp>");
            out.push(0);
            tag(&mut out, "</timestamp></header><map>");
            for _ in 0..14 {
                out.extend_from_slice(&0u64.to_le_bytes());
            }
            tag(&mut out, "</map><variable_types>");
            for t in &self.types {
                out.extend_from_slice(&t.to_le_bytes());
            }
            tag(&mut out, "</variable_types><varnames>");
            for name in &self.names {
                out.extend_from_slice(&field(name, 129));
            }
            tag(&mut out, "</varnames><sortlist>");
            for _ in 0..=self.types.len() {
                out.extend_from_slice(&0u16.to_le_bytes());
            }
            tag(&mut out, "</sortlist><formats>");
            for _ in &self.types {
                out.resize(out.len() + 57, 0);
            }
            tag(&mut out, "</formats><value_label_names>");
            for name in &self.label_names {
                out.extend_from_slice(&field(name, 129));
            }
            tag(&mut out, "</value_label_names><variable_labels>");
            for label in &self.var_labels {
                out.extend_from_slice(&field(label, 321));
            }
            tag(&mut out, "</variable_labels><characteristics></characteristics><data>");
            for row in &self.rows {
                assert_eq!(row.len(), self.types.len());
                for (datum, ty) in row.iter().zip(self.types.iter()) {
                    match datum {
                        Datum::Byte(v) => out.push(*v as u8),
                        Datum::Int(v) => out.extend_from_slice(&v.to_le_bytes()),
                        Datum::Long(v) => out.extend_from_slice(&v.to_le_bytes()),
                        Datum::Float(v) => out.extend_from_slice(&v.to_le_bytes()),
                        Datum::Double(v) => out.extend_from_slice(&v.to_le_bytes()),
                        Datum::Str(s) => {
                            let width = *ty as usize;
                            let bytes = s.as_bytes();
                            assert!(bytes.len() <= width, "fixture string too wide");
                            out.extend_from_slice(bytes);
                            out.resize(out.len() + (width - bytes.len()), 0);
                        }
                        Datum::StrL(v, o) => {
                            out.extend_from_slice(&(*v as u16).to_le_bytes());
                            out.extend_from_slice(&o.to_le_bytes()[..6]);
                        }
                    }
                }
            }
            tag(&mut out, "</data><strls>");
            for (v, o, text) in &self.gsos {
                tag(&mut out, "GSO");
                out.extend_from_slice(&v.to_le_bytes());
                out.extend_from_slice(&o.to_le_bytes());
                out.push(130);
                out.extend_from_slice(&((text.len() + 1) as u32).to_le_bytes());
                out.extend_from_slice(text.as_bytes());
                out.push(0);
            }
            tag(&mut out, "</strls><value_labels>");
            for (name, entries) in &self.label_sets {
                tag(&mut out, "<lbl>");
                let mut txt: Vec<u8> = Vec::new();
                let mut offsets: Vec<u32> = Vec::new();
                for (_, text) in entries {
                    offsets.push(txt.len() as u32);
                    txt.extend_from_slice(text.as_bytes());
                    txt.push(0);
                }
                let mut table: Vec<u8> = Vec::new();
                table.extend_from_slice(&(entries.len() as u32).to_le_bytes());
                table.extend_from_slice(&(txt.len() as u32).to_le_bytes());
                for off in &offsets {
                    table.extend_from_slice(&off.to_le_bytes());
                }
                for (value, _) in entries {
                    table.extend_from_slice(&value.to_le_bytes());
                }
                table.extend_from_slice(&txt);
                out.extend_from_slice(&(table.len() as u32).to_le_bytes());
                out.extend_from_slice(&field(name, 129));
                out.extend_from_slice(&[0, 0, 0]);
                out.extend_from_slice(&table);
                tag(&mut out, "</lbl>");
            }
            tag(&mut out, "</value_labels></stata_dta>");
            out
        }
    }

    fn hinted_dta() -> ImportOptions {
        ImportOptions {
            format: Some("dta".to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn dta118_reads_typed_values_missing_and_labels() {
        let fixture = Fixture {
            release: 118,
            // byte, int, long, float, double, str6, strL, byte(gender)
            types: vec![65530, 65529, 65528, 65527, 65526, 6, 32768, 65530],
            names: ["b", "i", "l", "f", "d", "s", "t", "g"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            label_names: vec![
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "gender".to_string(),
            ],
            var_labels: vec![
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "respondent id".to_string(),
                String::new(),
                String::new(),
            ],
            rows: vec![
                vec![
                    Datum::Byte(5),
                    Datum::Int(1000),
                    Datum::Long(70000),
                    Datum::Float(1.5),
                    Datum::Double(1.5),
                    Datum::Str("Mary".to_string()),
                    Datum::StrL(7, 1),
                    Datum::Byte(1),
                ],
                vec![
                    Datum::Byte(101), // .
                    Datum::Int(32742), // .a
                    Datum::Long(2147483621), // .
                    Datum::Float(f32::from_bits(0x7F00_0000)), // .
                    Datum::Double(f64::from_bits(0x7FE0_1A00_0000_0000)), // .z
                    Datum::Str("007".to_string()),
                    Datum::StrL(0, 0),
                    Datum::Byte(2),
                ],
                vec![
                    Datum::Byte(-128), // below nonmissing range -> missing
                    Datum::Int(-32767),
                    Datum::Long(42),
                    Datum::Float(-2.25),
                    Datum::Double(3.25),
                    Datum::Str(String::new()),
                    Datum::StrL(7, 1), // cross-reference to row 1
                    Datum::Byte(1),
                ],
            ],
            gsos: vec![(7, 1, "third".to_string())],
            label_sets: vec![(
                "gender".to_string(),
                vec![(1, "male".to_string()), (2, "female".to_string())],
            )],
        };
        let bytes = fixture.build();
        let table = import_bytes(&bytes, &hinted_dta()).expect("dta import");
        assert_eq!(table.source_format, "dta");
        assert_eq!(table.rows.len(), 3);
        assert_eq!(table.columns[0].column_type, ColumnType::Integer);
        assert_eq!(table.columns[3].column_type, ColumnType::Numeric);
        assert_eq!(table.columns[4].column_type, ColumnType::Numeric);
        // "007" stays text; two distinct values promote to categorical.
        assert_eq!(table.columns[5].column_type, ColumnType::Categorical);
        assert_eq!(table.columns[0].missing_count, 2);

        assert_eq!(table.rows[0][0], Cell::Integer(5));
        assert_eq!(table.rows[0][1], Cell::Integer(1000));
        assert_eq!(table.rows[0][2], Cell::Integer(70000));
        assert_eq!(table.rows[0][3], Cell::Numeric(1.5));
        assert_eq!(table.rows[0][4], Cell::Numeric(1.5));
        assert_eq!(table.rows[0][5], Cell::Text("Mary".to_string()));
        assert_eq!(table.rows[0][6], Cell::Text("third".to_string()));
        assert_eq!(table.rows[0][7], Cell::Integer(1));

        for idx in 0..5 {
            assert_eq!(table.rows[1][idx], Cell::Missing, "col {idx}");
        }
        assert_eq!(table.rows[1][5], Cell::Text("007".to_string()));
        assert_eq!(table.rows[1][6], Cell::Missing);
        assert_eq!(table.rows[1][7], Cell::Integer(2));

        assert_eq!(table.rows[2][0], Cell::Missing);
        assert_eq!(table.rows[2][1], Cell::Integer(-32767));
        assert_eq!(table.rows[2][2], Cell::Integer(42));
        assert_eq!(table.rows[2][3], Cell::Numeric(-2.25));
        assert_eq!(table.rows[2][4], Cell::Numeric(3.25));
        assert_eq!(table.rows[2][5], Cell::Missing);
        assert_eq!(table.rows[2][6], Cell::Text("third".to_string()));

        assert_eq!(
            table.variable_labels.get("s").map(String::as_str),
            Some("respondent id")
        );
        assert_eq!(
            table.variable_labels.get("g=1").map(String::as_str),
            Some("male")
        );
        assert_eq!(
            table.variable_labels.get("g=2").map(String::as_str),
            Some("female")
        );
    }

    #[test]
    fn dta_rejects_other_releases_truncation_and_junk() {
        // Release 117 (Stata 13) is a different layout: typed rejection.
        let old = Fixture::one_var(117).build();
        let error = import_bytes(&old, &hinted_dta()).expect_err("release 117");
        assert!(
            matches!(error, TabularError::Parse(ref m) if m.contains("118")),
            "{error:?}"
        );

        // Truncated mid-data: parse error, never a panic.
        let mut cut = Fixture::one_var(118).build();
        cut.truncate(cut.len() - 20);
        let error = import_bytes(&cut, &hinted_dta()).expect_err("truncated");
        assert!(matches!(error, TabularError::Parse(_)), "{error:?}");

        // Junk with a .dta hint.
        let error = import_bytes(b"junk", &hinted_dta()).expect_err("junk");
        assert!(matches!(error, TabularError::Parse(_)), "{error:?}");
    }

    #[test]
    fn dta_autodetects_by_magic() {
        let bytes = Fixture::one_var(118).build();
        let table = import_bytes(&bytes, &ImportOptions::default()).expect("autodetect");
        assert_eq!(table.source_format, "dta");
        assert_eq!(table.rows[0][0], Cell::Integer(7));
    }

    #[test]
    fn sav_and_por_give_precise_typed_errors() {
        let sav = ImportOptions {
            format: Some("sav".to_string()),
            ..Default::default()
        };
        let error = import_bytes(b"$FL2junk", &sav).expect_err("sav hint");
        assert!(
            matches!(error, TabularError::InvalidInput(ref m) if m.contains("not yet implemented")),
            "{error:?}"
        );
        // Autodetect by $FL2 magic gives the same precise error instead
        // of garbage text parsing.
        let error = import_bytes(b"$FL2junk", &ImportOptions::default()).expect_err("sav sniff");
        assert!(
            matches!(error, TabularError::InvalidInput(ref m) if m.contains("not yet implemented")),
            "{error:?}"
        );
        let por = ImportOptions {
            format: Some("por".to_string()),
            ..Default::default()
        };
        let error = import_bytes(b"junk", &por).expect_err("por hint");
        assert!(
            matches!(error, TabularError::InvalidInput(ref m) if m.contains("not supported")),
            "{error:?}"
        );
    }
}
ault::default()
        };
        let error = import_bytes(b"junk", &por).expect_err("por hint");
        assert!(
            matches!(error, TabularError::InvalidInput(ref m) if m.contains("not supported")),
            "{error:?}"
        );
    }
}
