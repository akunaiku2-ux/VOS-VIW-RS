//! Logika tabel data (W-08, master §5.13): filter dan urutan murni.
//!
//! Tanpa UI dan tanpa engine baru. Deterministik: nilai yang hilang
//! selalu di bawah, dan seri diurutkan dengan indeks asli (HC-06).

use bibsna_model::PaperRecord;
use std::cmp::Ordering;

/// Kolom yang bisa ditampilkan dan diurutkan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Authors,
    Year,
    Source,
    Citations,
}

impl Field {
    pub const ALL: [Field; 5] = [
        Field::Title,
        Field::Authors,
        Field::Year,
        Field::Source,
        Field::Citations,
    ];
}

/// Keadaan urutan aktif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortState {
    pub field: Field,
    pub descending: bool,
}

impl Default for SortState {
    fn default() -> Self {
        Self {
            field: Field::Year,
            descending: true,
        }
    }
}

/// Klik header: kolom sama membalik arah; kolom baru mulai naik.
pub fn next_sort(current: SortState, clicked: Field) -> SortState {
    if current.field == clicked {
        SortState {
            field: clicked,
            descending: !current.descending,
        }
    } else {
        SortState {
            field: clicked,
            descending: false,
        }
    }
}

/// Teks sel untuk tampilan. Data pengguna tidak diterjemahkan.
pub fn cell_text(p: &PaperRecord, field: Field) -> String {
    const MISSING: &str = "—";
    match field {
        Field::Title => p.title.clone().unwrap_or_else(|| MISSING.to_string()),
        Field::Authors => match p.authors.first() {
            Some(first) if p.authors.len() > 1 => format!("{first} et al."),
            Some(first) => first.clone(),
            None => MISSING.to_string(),
        },
        Field::Year => p
            .publication_year
            .map_or_else(|| MISSING.to_string(), |y| y.to_string()),
        Field::Source => p.source.clone().unwrap_or_else(|| MISSING.to_string()),
        Field::Citations => p
            .cited_by_count
            .map_or_else(|| MISSING.to_string(), |c| c.to_string()),
    }
}

/// Indeks baris yang lolos filter: substring tanpa peka huruf besar-kecil
/// pada judul, penulis, dan sumber. Kueri kosong meloloskan semua baris.
pub fn filter_indices(papers: &[PaperRecord], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    (0..papers.len())
        .filter(|&i| q.is_empty() || matches_query(&papers[i], &q))
        .collect()
}

fn matches_query(p: &PaperRecord, q: &str) -> bool {
    p.title.as_deref().unwrap_or("").to_lowercase().contains(q)
        || p.authors.iter().any(|a| a.to_lowercase().contains(q))
        || p.source.as_deref().unwrap_or("").to_lowercase().contains(q)
}

#[derive(PartialEq, PartialOrd)]
enum Key {
    Text(String),
    Num(i64),
}

fn key(p: &PaperRecord, field: Field) -> Option<Key> {
    match field {
        Field::Title => p.title.as_ref().map(|t| Key::Text(t.to_lowercase())),
        Field::Authors => p.authors.first().map(|a| Key::Text(a.to_lowercase())),
        Field::Year => p.publication_year.map(|y| Key::Num(i64::from(y))),
        Field::Source => p.source.as_ref().map(|s| Key::Text(s.to_lowercase())),
        Field::Citations => p.cited_by_count.map(Key::Num),
    }
}

/// Urutkan `idx` (indeks ke `papers`) sesuai `sort`. Nilai hilang di bawah
/// untuk kedua arah; seri memakai indeks asli menaik.
pub fn sort_indices(papers: &[PaperRecord], idx: &mut [usize], sort: SortState) {
    idx.sort_by(|&a, &b| {
        let ka = key(&papers[a], sort.field);
        let kb = key(&papers[b], sort.field);
        let ord = match (&ka, &kb) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(x), Some(y)) => {
                let o = x.partial_cmp(y).unwrap_or(Ordering::Equal);
                if sort.descending {
                    o.reverse()
                } else {
                    o
                }
            }
        };
        ord.then(a.cmp(&b))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(title: &str, year: Option<i32>, authors: &[&str], cites: Option<i64>) -> PaperRecord {
        PaperRecord {
            id: title.to_string(),
            title: Some(title.to_string()),
            publication_year: year,
            authors: authors.iter().map(|a| a.to_string()).collect(),
            cited_by_count: cites,
            source: Some("Journal X".to_string()),
            ..PaperRecord::default()
        }
    }

    #[test]
    fn filter_is_case_insensitive_and_empty_passes_all() {
        let ps = vec![
            paper("Graph Theory", Some(2020), &["Ana"], None),
            paper("Bibliometrics", Some(2021), &["Budi"], None),
        ];
        assert_eq!(filter_indices(&ps, ""), vec![0, 1]);
        assert_eq!(filter_indices(&ps, "  GRAPH "), vec![0]);
        assert_eq!(filter_indices(&ps, "budi"), vec![1]);
        assert!(filter_indices(&ps, "zzz").is_empty());
    }

    #[test]
    fn year_descending_puts_missing_last_and_ties_by_index() {
        let ps = vec![
            paper("a", Some(2019), &[], None),
            paper("b", None, &[], None),
            paper("c", Some(2021), &[], None),
            paper("d", Some(2021), &[], None),
        ];
        let mut idx: Vec<usize> = (0..ps.len()).collect();
        sort_indices(
            &ps,
            &mut idx,
            SortState {
                field: Field::Year,
                descending: true,
            },
        );
        assert_eq!(idx, vec![2, 3, 0, 1]);
    }

    #[test]
    fn missing_last_in_ascending_too() {
        let ps = vec![
            paper("a", None, &[], Some(5)),
            paper("b", Some(2000), &[], Some(1)),
        ];
        let mut idx = vec![0, 1];
        sort_indices(
            &ps,
            &mut idx,
            SortState {
                field: Field::Citations,
                descending: false,
            },
        );
        assert_eq!(idx, vec![1, 0]);
        let mut idx = vec![0, 1];
        sort_indices(
            &ps,
            &mut idx,
            SortState {
                field: Field::Year,
                descending: false,
            },
        );
        assert_eq!(idx, vec![1, 0]);
    }

    #[test]
    fn next_sort_toggles_same_field_and_starts_ascending_otherwise() {
        let s = SortState::default();
        assert!(!next_sort(s, Field::Year).descending);
        assert_eq!(
            next_sort(s, Field::Title),
            SortState {
                field: Field::Title,
                descending: false
            }
        );
    }

    #[test]
    fn cell_text_shows_first_author_et_al_and_dash_for_missing() {
        let p = paper("t", None, &["Ana", "Budi"], None);
        assert_eq!(cell_text(&p, Field::Authors), "Ana et al.");
        assert_eq!(cell_text(&p, Field::Year), "—");
        assert_eq!(cell_text(&p, Field::Citations), "—");
    }
}
