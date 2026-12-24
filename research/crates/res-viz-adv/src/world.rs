//! World collaboration map (spec T3-02): country normalisation, SCP/MCP
//! statistics, top collaboration pairs and an equirectangular SVG.
//!
//! **Not yet implemented:** the Natural Earth `110m` CC0 polygon layer
//! (`assets/world_110m_cc0.json`). The asset is not bundled and cannot be
//! fetched within the sandbox's allowed hosts, so the map draws country
//! centroids and great-circle-style arcs over an equirectangular frame. The
//! data layer (aliases, SCP/MCP, pairs) is complete.

use crate::{VizError, VizResult, palette};
use res_svg::SvgDoc;
use std::collections::{BTreeMap, BTreeSet};

/// A country with an ISO 3166-1 alpha-2 code and an approximate centroid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Country {
    /// ISO 3166-1 alpha-2 code.
    pub code: &'static str,
    /// Canonical English name.
    pub name: &'static str,
    /// Centroid latitude.
    pub lat: f64,
    /// Centroid longitude.
    pub lon: f64,
}

/// Canonical countries known to the module.
pub static COUNTRIES: &[Country] = &[
    Country {
        code: "US",
        name: "United States",
        lat: 39.8,
        lon: -98.6,
    },
    Country {
        code: "GB",
        name: "United Kingdom",
        lat: 54.0,
        lon: -2.0,
    },
    Country {
        code: "CN",
        name: "China",
        lat: 35.9,
        lon: 104.2,
    },
    Country {
        code: "ID",
        name: "Indonesia",
        lat: -2.5,
        lon: 118.0,
    },
    Country {
        code: "DE",
        name: "Germany",
        lat: 51.2,
        lon: 10.4,
    },
    Country {
        code: "FR",
        name: "France",
        lat: 46.2,
        lon: 2.2,
    },
    Country {
        code: "JP",
        name: "Japan",
        lat: 36.2,
        lon: 138.3,
    },
    Country {
        code: "IN",
        name: "India",
        lat: 20.6,
        lon: 78.9,
    },
    Country {
        code: "BR",
        name: "Brazil",
        lat: -14.2,
        lon: -51.9,
    },
    Country {
        code: "AU",
        name: "Australia",
        lat: -25.3,
        lon: 133.8,
    },
    Country {
        code: "CA",
        name: "Canada",
        lat: 56.1,
        lon: -106.3,
    },
    Country {
        code: "IT",
        name: "Italy",
        lat: 41.9,
        lon: 12.6,
    },
    Country {
        code: "ES",
        name: "Spain",
        lat: 40.5,
        lon: -3.7,
    },
    Country {
        code: "NL",
        name: "Netherlands",
        lat: 52.1,
        lon: 5.3,
    },
    Country {
        code: "KR",
        name: "South Korea",
        lat: 35.9,
        lon: 127.8,
    },
    Country {
        code: "MY",
        name: "Malaysia",
        lat: 4.2,
        lon: 101.9,
    },
    Country {
        code: "SG",
        name: "Singapore",
        lat: 1.35,
        lon: 103.8,
    },
    Country {
        code: "TH",
        name: "Thailand",
        lat: 15.9,
        lon: 100.9,
    },
    Country {
        code: "VN",
        name: "Vietnam",
        lat: 14.1,
        lon: 108.3,
    },
    Country {
        code: "RU",
        name: "Russia",
        lat: 61.5,
        lon: 105.3,
    },
    Country {
        code: "ZA",
        name: "South Africa",
        lat: -30.6,
        lon: 22.9,
    },
    Country {
        code: "NG",
        name: "Nigeria",
        lat: 9.1,
        lon: 8.7,
    },
    Country {
        code: "EG",
        name: "Egypt",
        lat: 26.8,
        lon: 30.8,
    },
    Country {
        code: "MX",
        name: "Mexico",
        lat: 23.6,
        lon: -102.6,
    },
    Country {
        code: "SE",
        name: "Sweden",
        lat: 60.1,
        lon: 18.6,
    },
    Country {
        code: "CH",
        name: "Switzerland",
        lat: 46.8,
        lon: 8.2,
    },
];

/// Lower-case alias → alpha-2 code (`USA`, `UK`, `England`, `Peoples R China`, …).
static ALIASES: &[(&str, &str)] = &[
    ("usa", "US"),
    ("us", "US"),
    ("united states", "US"),
    ("united states of america", "US"),
    ("uk", "GB"),
    ("england", "GB"),
    ("scotland", "GB"),
    ("wales", "GB"),
    ("northern ireland", "GB"),
    ("great britain", "GB"),
    ("united kingdom", "GB"),
    ("peoples r china", "CN"),
    ("people's republic of china", "CN"),
    ("prc", "CN"),
    ("china", "CN"),
    ("indonesia", "ID"),
    ("germany", "DE"),
    ("deutschland", "DE"),
    ("france", "FR"),
    ("japan", "JP"),
    ("india", "IN"),
    ("brazil", "BR"),
    ("australia", "AU"),
    ("canada", "CA"),
    ("italy", "IT"),
    ("spain", "ES"),
    ("netherlands", "NL"),
    ("the netherlands", "NL"),
    ("republic of korea", "KR"),
    ("south korea", "KR"),
    ("malaysia", "MY"),
    ("singapore", "SG"),
    ("thailand", "TH"),
    ("viet nam", "VN"),
    ("vietnam", "VN"),
    ("russia", "RU"),
    ("russian federation", "RU"),
    ("south africa", "ZA"),
    ("nigeria", "NG"),
    ("egypt", "EG"),
    ("mexico", "MX"),
    ("sweden", "SE"),
    ("switzerland", "CH"),
];

/// Normalise a free-text country name to a known country, case-insensitively.
pub fn normalise(name: &str) -> Option<&'static Country> {
    let key = name.trim().to_lowercase();
    if let Some(c) = COUNTRIES.iter().find(|c| c.name.to_lowercase() == key) {
        return Some(c);
    }
    let (_, code) = ALIASES.iter().find(|(alias, _)| *alias == key)?;
    COUNTRIES.iter().find(|c| c.code == *code)
}

/// Per-country collaboration counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryStat {
    /// Alpha-2 code.
    pub code: &'static str,
    /// Canonical name.
    pub name: &'static str,
    /// Single-country papers (SCP).
    pub scp: u64,
    /// Multi-country papers (MCP).
    pub mcp: u64,
}

impl CountryStat {
    /// Share of the country's papers that are multi-country, in percent.
    pub fn mcp_pct(&self) -> f64 {
        let total = self.scp + self.mcp;
        if total == 0 {
            0.0
        } else {
            self.mcp as f64 / total as f64 * 100.0
        }
    }
}

/// A collaboration pair and the number of papers joining both countries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    /// First code (alphabetically smaller).
    pub a: &'static str,
    /// Second code.
    pub b: &'static str,
    /// Shared papers.
    pub count: u64,
}

/// Collaboration analysis result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collaboration {
    /// Countries with at least one paper, most active first.
    pub countries: Vec<CountryStat>,
    /// Top `M` pairs, most frequent first.
    pub pairs: Vec<Pair>,
    /// Papers with at least one recognised country.
    pub papers_used: usize,
}

/// Each paper is a list of country names (as written in the record).
pub fn analyse<P: AsRef<[String]>>(papers: &[P], top_m: usize) -> VizResult<Collaboration> {
    if !(1..=100).contains(&top_m) {
        return Err(VizError::InvalidInput(
            "top_m must be between 1 and 100".into(),
        ));
    }
    let mut scp: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut mcp: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut pair_counts: BTreeMap<(&'static str, &'static str), u64> = BTreeMap::new();
    let mut papers_used = 0;
    for paper in papers {
        let codes: BTreeSet<&'static str> = paper
            .as_ref()
            .iter()
            .filter_map(|name| normalise(name).map(|c| c.code))
            .collect();
        if codes.is_empty() {
            continue;
        }
        papers_used += 1;
        if codes.len() == 1 {
            for code in &codes {
                *scp.entry(*code).or_insert(0) += 1;
            }
            continue;
        }
        let list: Vec<&'static str> = codes.iter().copied().collect();
        for code in &list {
            *mcp.entry(*code).or_insert(0) += 1;
        }
        for (i, a) in list.iter().enumerate() {
            for b in &list[i + 1..] {
                *pair_counts.entry((*a, *b)).or_insert(0) += 1;
            }
        }
    }
    if papers_used == 0 {
        return Err(VizError::InvalidInput("no recognised countries".into()));
    }
    let mut countries: Vec<CountryStat> = COUNTRIES
        .iter()
        .filter_map(|c| {
            let s = scp.get(c.code).copied().unwrap_or(0);
            let m = mcp.get(c.code).copied().unwrap_or(0);
            (s + m > 0).then_some(CountryStat {
                code: c.code,
                name: c.name,
                scp: s,
                mcp: m,
            })
        })
        .collect();
    countries.sort_by(|x, y| {
        (y.scp + y.mcp)
            .cmp(&(x.scp + x.mcp))
            .then(x.code.cmp(y.code))
    });
    let mut pairs: Vec<Pair> = pair_counts
        .into_iter()
        .map(|((a, b), count)| Pair { a, b, count })
        .collect();
    pairs.sort_by(|x, y| y.count.cmp(&x.count).then(x.a.cmp(y.a)).then(x.b.cmp(y.b)));
    pairs.truncate(top_m);
    Ok(Collaboration {
        countries,
        pairs,
        papers_used,
    })
}

fn centroid(code: &str) -> Option<(f64, f64)> {
    COUNTRIES
        .iter()
        .find(|c| c.code == code)
        .map(|c| (c.lat, c.lon))
}

/// Equirectangular projection of a centroid into the map frame.
fn project(lat: f64, lon: f64) -> (f64, f64) {
    const MX0: f64 = 40.0;
    const MX1: f64 = 1160.0;
    const MY0: f64 = 90.0;
    const MY1: f64 = 530.0;
    let x = MX0 + (lon + 180.0) / 360.0 * (MX1 - MX0);
    let y = MY0 + (85.0 - lat) / 145.0 * (MY1 - MY0);
    (x, y)
}

/// SVG: country markers, arcs for the top pairs, and an SCP/MCP table.
pub fn to_svg(c: &Collaboration, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 760.0;
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    doc.rect(40.0, 90.0, 1120.0, 440.0, "#eef4f8")?;

    let max_pair = c.pairs.first().map_or(1, |p| p.count) as f64;
    for pair in &c.pairs {
        let (Some((la, oa)), Some((lb, ob))) = (centroid(pair.a), centroid(pair.b)) else {
            continue;
        };
        let (x1, y1) = project(la, oa);
        let (x2, y2) = project(lb, ob);
        let (mx, my) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
        let bow = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt() * 0.25;
        let d = format!(
            "M {x1:.2} {y1:.2} Q {mx:.2} {:.2} {x2:.2} {y2:.2}",
            my - bow
        );
        let opacity = (0.2 + 0.8 * pair.count as f64 / max_pair).min(1.0);
        doc.path(&d, "none", "#0072B2", opacity)?;
    }

    for stat in &c.countries {
        if let Some((lat, lon)) = centroid(stat.code) {
            let (x, y) = project(lat, lon);
            let total = (stat.scp + stat.mcp) as f64;
            doc.circle(x, y, 3.0 + total.sqrt() * 2.0, palette(0))?;
            doc.text(x + 6.0, y - 6.0, stat.code)?;
        }
    }

    doc.text(40.0, 560.0, "Country            SCP    MCP    %MCP")?;
    for (i, stat) in c.countries.iter().take(12).enumerate() {
        let y = 582.0 + i as f64 * 15.0;
        let line = format!(
            "{:<18} {:>4}   {:>4}   {:>5.1}",
            stat.name,
            stat.scp,
            stat.mcp,
            stat.mcp_pct()
        );
        doc.text(40.0, y, &line)?;
    }
    doc.text(
        640.0,
        582.0,
        "Map: country centroids on an equirectangular frame (polygon layer pending).",
    )?;
    doc.text(
        640.0,
        600.0,
        &format!("Papers with a recognised country: {}", c.papers_used),
    )?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn aliases_normalise_to_canonical_codes() {
        assert_eq!(normalise("USA").map(|c| c.code), Some("US"));
        assert_eq!(normalise("Peoples R China").map(|c| c.code), Some("CN"));
        assert_eq!(normalise("England").map(|c| c.code), Some("GB"));
        assert_eq!(normalise("  indonesia ").map(|c| c.code), Some("ID"));
        assert!(normalise("Atlantis").is_none());
    }

    #[test]
    fn scp_mcp_and_pairs_are_counted() -> VizResult<()> {
        let papers: [Vec<String>; 3] = [
            paper(&["Indonesia", "USA"]),
            paper(&["Indonesia"]),
            paper(&["Atlantis"]),
        ];
        let c = analyse(&papers, 5)?;
        assert_eq!(c.papers_used, 2);
        assert_eq!(
            c.pairs,
            vec![Pair {
                a: "ID",
                b: "US",
                count: 1
            }]
        );
        let id = c.countries.iter().find(|s| s.code == "ID");
        assert_eq!(id.map(|s| (s.scp, s.mcp)), Some((1, 1)));
        assert!((id.map_or(0.0, CountryStat::mcp_pct) - 50.0).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn rejects_bad_top_m() {
        let papers: [Vec<String>; 1] = [paper(&["Indonesia"])];
        assert!(analyse(&papers, 0).is_err());
        assert!(analyse(&papers, 101).is_err());
    }

    #[test]
    fn svg_renders() -> VizResult<()> {
        let papers: [Vec<String>; 2] = [paper(&["Indonesia", "Japan"]), paper(&["Japan"])];
        let c = analyse(&papers, 3)?;
        let svg = to_svg(&c, "Collaboration")?;
        assert!(svg.contains("<path"));
        assert!(svg.contains("Indonesia") || svg.contains("ID"));
        Ok(())
    }
}
