//! World collaboration map (spec T3-02): country normalisation, SCP/MCP
//! statistics, top collaboration pairs and an Equal Earth (equal-area) SVG.
//!
//! The country outlines come from `research/assets/world_110m_cc0.json`, a
//! Natural Earth 110m countries layer (public domain) in TopoJSON, embedded at
//! compile time (ADR-0204). Outlines are decoded here; countries that have
//! collaboration statistics are shaded by their share of papers. Arcs and
//! centroid markers are drawn on top. Great-circle arcs are approximated by
//! quadratic curves in the projected frame.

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

/// Embedded Natural Earth 110m countries layer (TopoJSON, public domain).
const WORLD_TOPOJSON: &str = include_str!("../../../assets/world_110m_cc0.json");

/// One country outline: rings of (longitude, latitude) in decimal degrees.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// Name as stored in the asset (Natural Earth English name).
    pub name: String,
    /// Exterior and interior rings.
    pub rings: Vec<Vec<(f64, f64)>>,
}

fn bad_asset(what: &str) -> VizError {
    VizError::InvalidInput(format!("embedded world asset: {what}"))
}

fn number_pair(value: &res_model::serde_json::Value) -> VizResult<(f64, f64)> {
    let items = value
        .as_array()
        .ok_or_else(|| bad_asset("expected a pair"))?;
    match items.as_slice() {
        [a, b] => Ok((
            a.as_f64().ok_or_else(|| bad_asset("non-numeric pair"))?,
            b.as_f64().ok_or_else(|| bad_asset("non-numeric pair"))?,
        )),
        _ => Err(bad_asset("expected exactly two numbers")),
    }
}

/// Join arc references (negative index = reversed arc `!i`) into one ring.
fn assemble_ring(
    arcs: &[Vec<(f64, f64)>],
    refs: &[res_model::serde_json::Value],
) -> VizResult<Vec<(f64, f64)>> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for reference in refs {
        let index = reference
            .as_i64()
            .ok_or_else(|| bad_asset("arc index is not an integer"))?;
        let (position, reverse) = if index >= 0 {
            (index as usize, false)
        } else {
            ((!index) as usize, true)
        };
        let arc = arcs
            .get(position)
            .ok_or_else(|| bad_asset("arc index out of range"))?;
        let mut points = arc.clone();
        if reverse {
            points.reverse();
        }
        // The first point of every arc after the first repeats the previous end.
        let skip = usize::from(!out.is_empty());
        out.extend(points.into_iter().skip(skip));
    }
    Ok(out)
}

/// Decode the embedded TopoJSON `countries` object into outlines.
pub fn outlines() -> VizResult<Vec<Outline>> {
    use res_model::serde_json::{Value, from_str};
    let topo: Value = from_str(WORLD_TOPOJSON).map_err(|_| bad_asset("invalid JSON"))?;
    let scale = number_pair(&topo["transform"]["scale"])?;
    let translate = number_pair(&topo["transform"]["translate"])?;
    let raw_arcs = topo["arcs"]
        .as_array()
        .ok_or_else(|| bad_asset("no arcs"))?;

    // Quantised arcs are delta-encoded: accumulate, then apply the transform.
    let mut arcs: Vec<Vec<(f64, f64)>> = Vec::with_capacity(raw_arcs.len());
    for arc in raw_arcs {
        let deltas = arc
            .as_array()
            .ok_or_else(|| bad_asset("arc is not a list"))?;
        let (mut qx, mut qy) = (0.0_f64, 0.0_f64);
        let mut points = Vec::with_capacity(deltas.len());
        for delta in deltas {
            let (dx, dy) = number_pair(delta)?;
            qx += dx;
            qy += dy;
            points.push((qx * scale.0 + translate.0, qy * scale.1 + translate.1));
        }
        arcs.push(points);
    }

    let geometries = topo["objects"]["countries"]["geometries"]
        .as_array()
        .ok_or_else(|| bad_asset("no countries object"))?;
    let mut out = Vec::with_capacity(geometries.len());
    for geometry in geometries {
        // Polygon: arcs = [ring, ...]; MultiPolygon: arcs = [polygon, ...].
        let polygons: Vec<&Value> = match geometry["type"].as_str() {
            Some("Polygon") => vec![&geometry["arcs"]],
            Some("MultiPolygon") => geometry["arcs"]
                .as_array()
                .ok_or_else(|| bad_asset("multipolygon arcs"))?
                .iter()
                .collect(),
            _ => continue,
        };
        let mut rings = Vec::new();
        for polygon in polygons {
            let ring_refs = polygon
                .as_array()
                .ok_or_else(|| bad_asset("polygon is not a list"))?;
            for refs in ring_refs {
                let refs = refs
                    .as_array()
                    .ok_or_else(|| bad_asset("ring is not a list"))?;
                let ring = assemble_ring(&arcs, refs)?;
                if ring.len() >= 3 {
                    rings.push(ring);
                }
            }
        }
        let name = geometry["properties"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        out.push(Outline { name, rings });
    }
    Ok(out)
}

/// Map colour for a share `t` of the largest country total (0..=1).
///
/// Countries with any collaboration get at least 25% of the blue, so they
/// stay visible against the grey base layer. The result is an opaque hex
/// colour (blue mixed with white) so the legend and map agree exactly.
fn shade(t: f64) -> String {
    const BLUE: (f64, f64, f64) = (0.0, 114.0, 178.0); // #0072B2
    let t = (0.25 + 0.75 * t.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let channel = |c: f64| (255.0 * (1.0 - t) + c * t).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(BLUE.0),
        channel(BLUE.1),
        channel(BLUE.2)
    )
}

/// Append one ring as SVG path commands. Jumps wider than half the frame
/// (antimeridian crossings) start a new subpath instead of a long chord.
fn push_ring(d: &mut String, ring: &[(f64, f64)]) {
    const HALF_WIDTH: f64 = 560.0;
    let mut previous_x: Option<f64> = None;
    for &(lon, lat) in ring {
        // Antarctica and the Arctic edge are clipped to the frame's latitude band.
        let (x, y) = project(lat.clamp(-60.0, 85.0), lon.clamp(-180.0, 180.0));
        let command = match previous_x {
            Some(px) if (x - px).abs() < HALF_WIDTH => "L",
            _ => "M",
        };
        d.push_str(&format!("{command} {x:.2} {y:.2} "));
        previous_x = Some(x);
    }
    if previous_x.is_some() {
        d.push_str("Z ");
    }
}

fn centroid(code: &str) -> Option<(f64, f64)> {
    COUNTRIES
        .iter()
        .find(|c| c.code == code)
        .map(|c| (c.lat, c.lon))
}

/// Equal Earth projection (Šavrič, Jenny & Patterson 2018) of a geographic
/// coordinate in degrees, returned in normalised units (unit sphere).
///
/// With φ the latitude and λ the longitude in radians and the auxiliary
/// latitude θ defined by `sin θ = (√3/2)·sin φ`:
///
/// ```text
/// y = θ·(A1 + A2·θ² + θ⁶·(A3 + A4·θ²))
/// x = (2√3/3)·λ·cos θ / (A1 + 3·A2·θ² + θ⁶·(7·A3 + 9·A4·θ²))
/// ```
///
/// with `A1 = 1.340264`, `A2 = -0.081106`, `A3 = 0.000893`,
/// `A4 = 0.003796`. The denominator of `x` is the derivative of `y`, which
/// makes the projection exactly equal-area: its Jacobian determinant equals
/// `cos φ`, the spherical area element factor (verified numerically in the
/// tests). The whole earth spans `x ∈ [-2.70663, 2.70663]` and
/// `y ∈ [-1.31737, 1.31737]`.
pub fn equal_earth(lat_deg: f64, lon_deg: f64) -> (f64, f64) {
    const A1: f64 = 1.340264;
    const A2: f64 = -0.081106;
    const A3: f64 = 0.000893;
    const A4: f64 = 0.003796;
    let phi = lat_deg.to_radians();
    let lambda = lon_deg.to_radians();
    let theta = ((3.0_f64.sqrt() / 2.0) * phi.sin()).clamp(-1.0, 1.0).asin();
    let t2 = theta * theta;
    let t6 = t2 * t2 * t2;
    let y = theta * (A1 + A2 * t2 + t6 * (A3 + A4 * t2));
    let derivative = A1 + 3.0 * A2 * t2 + t6 * (7.0 * A3 + 9.0 * A4 * t2);
    let x = (2.0 * 3.0_f64.sqrt() / 3.0) * lambda * theta.cos() / derivative;
    (x, y)
}

/// Equal Earth projection of a coordinate into the map frame. The latitude
/// band is clipped to `[-60, 85]` (Antarctica/Arctic edge) and a single
/// uniform scale fits the band, so country areas stay honest (spec §10:
/// "Equal Earth atau Robinson ringan agar luas wilayah jujur").
fn project(lat: f64, lon: f64) -> (f64, f64) {
    const MX0: f64 = 40.0;
    const MX1: f64 = 1160.0;
    const MY0: f64 = 90.0;
    const MY1: f64 = 530.0;
    // Normalised extremes of the clipped band: |x| peaks at the equator
    // (lon ±180), y at lat 85 / lat -60.
    const X_BOUND: f64 = 2.7066299836960743;
    const Y_TOP: f64 = 1.3099478794260733;
    const Y_BOTTOM: f64 = -1.0883008355053196;
    let scale = ((MX1 - MX0) / (2.0 * X_BOUND)).min((MY1 - MY0) / (Y_TOP - Y_BOTTOM));
    let centre_x = (MX0 + MX1) / 2.0;
    let centre_y = (MY0 + MY1) / 2.0 - (Y_TOP + Y_BOTTOM) / 2.0 * scale;
    let (x, y) = equal_earth(lat.clamp(-60.0, 85.0), lon.clamp(-180.0, 180.0));
    (centre_x + x * scale, centre_y - y * scale)
}

/// SVG: country markers, arcs for the top pairs, and an SCP/MCP table.
pub fn to_svg(c: &Collaboration, title: &str) -> VizResult<String> {
    const W: f64 = 1200.0;
    const H: f64 = 760.0;
    let mut doc = SvgDoc::new(W, H)?;
    doc.rect(0.0, 0.0, W, H, "#ffffff")?;
    doc.text(20.0, 40.0, title)?;
    doc.rect(40.0, 90.0, 1120.0, 440.0, "#eef4f8")?;

    let totals: BTreeMap<String, f64> = c
        .countries
        .iter()
        .map(|s| (s.code.to_string(), (s.scp + s.mcp) as f64))
        .collect();
    let max_total = totals.values().copied().fold(1.0, f64::max);
    for outline in outlines()? {
        let code = normalise(&outline.name).map(|k| k.code);
        let fill = match code.and_then(|k| totals.get(k)) {
            Some(total) => shade(total / max_total),
            None => "#d6dee6".to_string(),
        };
        let mut d = String::new();
        for ring in &outline.rings {
            push_ring(&mut d, ring);
        }
        if !d.is_empty() {
            doc.path(d.trim_end(), &fill, "#ffffff", 1.0)?;
        }
    }

    // Legend: the same `shade` function as the map, so swatches match exactly.
    doc.text(
        60.0,
        108.0,
        "Shading: papers with the country (SCP + MCP). Circles: same count.",
    )?;
    doc.rect(60.0, 116.0, 56.0, 12.0, "#d6dee6")?;
    doc.text(122.0, 126.0, "no data")?;
    for i in 1..=4 {
        let t = f64::from(i) / 4.0;
        let x = 200.0 + f64::from(i - 1) * 90.0;
        doc.rect(x, 116.0, 56.0, 12.0, &shade(t))?;
        let value = (max_total * t).round() as u64;
        doc.text(x + 62.0, 126.0, &format!("up to {value}"))?;
    }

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
        "Map: Natural Earth 110m countries (public domain), Equal Earth projection (equal-area).",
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
    fn embedded_outlines_decode_within_coordinate_bounds() -> VizResult<()> {
        let shapes = outlines()?;
        assert!(shapes.len() >= 170, "got {}", shapes.len());
        for shape in &shapes {
            for ring in &shape.rings {
                for &(lon, lat) in ring {
                    assert!((-180.0..=180.0).contains(&lon), "{} lon {lon}", shape.name);
                    assert!((-90.0..=90.0).contains(&lat), "{} lat {lat}", shape.name);
                }
            }
        }
        let us = shapes.iter().find(|s| s.name == "United States of America");
        assert!(us.is_some_and(|s| !s.rings.is_empty()));
        assert_eq!(
            normalise("United States of America").map(|c| c.code),
            Some("US")
        );
        Ok(())
    }

    #[test]
    fn map_svg_draws_outlines_and_shades_collaborators() -> VizResult<()> {
        let papers: [Vec<String>; 2] = [
            paper(&["Indonesia", "USA"]),
            paper(&["Indonesia", "Peoples R China"]),
        ];
        let c = analyse(&papers, 5)?;
        let svg = to_svg(&c, "Test")?;
        assert!(svg.matches("<path").count() > 150);
        assert!(svg.contains("Natural Earth 110m"));
        assert!(svg.contains("Shading: papers"));
        assert!(svg.contains("up to "));
        Ok(())
    }

    #[test]
    fn shade_is_opaque_hex_and_monotone() {
        let lo = shade(0.0);
        let hi = shade(1.0);
        assert_eq!(hi, "#0072b2");
        assert_eq!(lo.len(), 7);
        assert!(lo.starts_with('#'));
        // Stronger share means a darker (smaller) red channel.
        let red = |c: &str| u8::from_str_radix(&c[1..3], 16).unwrap_or(255);
        let mid = shade(0.5);
        assert!(red(hi.as_str()) < red(lo.as_str()));
        assert!(red(mid.as_str()) < red(lo.as_str()));
        assert!(red(mid.as_str()) > red(hi.as_str()));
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

#[cfg(test)]
mod iso_tests {
    use super::WORLD_TOPOJSON;

    /// ADR-0204: every country is keyed by ISO 3166-1 alpha-2 and alpha-3.
    /// Three geometries have no ISO code (N. Cyprus, Somaliland, Kosovo) and
    /// are documented exceptions in `NOTICE-RESEARCH.md`.
    #[test]
    fn iso_codes_cover_every_geometry_except_three_documented_areas() {
        let root: res_model::serde_json::Value =
            res_model::serde_json::from_str(WORLD_TOPOJSON).expect("valid JSON");
        let geoms = root["objects"]["countries"]["geometries"]
            .as_array()
            .expect("geometries");
        assert_eq!(geoms.len(), 177);
        let missing = geoms
            .iter()
            .filter(|g| g["properties"]["iso_a3"].is_null())
            .count();
        assert_eq!(missing, 3);
        assert!(geoms.iter().any(|g| g["properties"]["iso_a3"] == "USA"));
        assert!(geoms.iter().any(|g| g["properties"]["iso_a2"] == "ID"));
    }
}

#[cfg(test)]
mod equal_earth_tests {
    use super::{equal_earth, project};

    #[test]
    fn equal_earth_known_points_and_symmetries() {
        let (x, y) = equal_earth(0.0, 0.0);
        assert!(x.abs() < 1e-12 && y.abs() < 1e-12);
        let (x, y) = equal_earth(0.0, 180.0);
        assert!((x - 2.7066299836960743).abs() < 1e-9, "x={x}");
        assert!(y.abs() < 1e-12);
        let (x, y) = equal_earth(90.0, 0.0);
        assert!(x.abs() < 1e-12);
        assert!((y - 1.3173627591574133).abs() < 1e-9, "y={y}");
        // Odd symmetry in both coordinates.
        let (a, b) = equal_earth(37.0, 122.0);
        let (c, d) = equal_earth(-37.0, -122.0);
        assert!((a + c).abs() < 1e-12 && (b + d).abs() < 1e-12);
        // The whole globe fits the published bounds.
        for lat in [-90.0, -60.0, -23.5, 0.0, 51.5, 85.0, 90.0] {
            for lon in [-180.0, -90.0, 0.0, 90.0, 180.0] {
                let (x, y) = equal_earth(lat, lon);
                assert!(x.abs() <= 2.70663 + 1e-9, "x out of bounds at {lat},{lon}");
                assert!(y.abs() <= 1.31737 + 1e-9, "y out of bounds at {lat},{lon}");
            }
        }
    }

    #[test]
    fn equal_earth_is_equal_area_jacobian_equals_cos_latitude() {
        // Finite-difference Jacobian determinant must equal cos(phi):
        // that identity is exactly what "equal-area" means (spec §10).
        let h = 1e-4_f64; // degrees
        for (lat, lon) in [
            (0.0, 0.0),
            (45.0, 100.0),
            (-30.0, -70.0),
            (70.0, 179.0),
            (-59.0, -179.0),
        ] {
            let dx_dlon = (equal_earth(lat, lon + h).0 - equal_earth(lat, lon - h).0)
                / (2.0 * h.to_radians());
            let dx_dlat = (equal_earth(lat + h, lon).0 - equal_earth(lat - h, lon).0)
                / (2.0 * h.to_radians());
            let dy_dlon = (equal_earth(lat, lon + h).1 - equal_earth(lat, lon - h).1)
                / (2.0 * h.to_radians());
            let dy_dlat = (equal_earth(lat + h, lon).1 - equal_earth(lat - h, lon).1)
                / (2.0 * h.to_radians());
            let det = dx_dlon * dy_dlat - dx_dlat * dy_dlon;
            let expected = lat.to_radians().cos();
            assert!(
                (det - expected).abs() < 1e-6,
                "at ({lat},{lon}): det={det} cos={expected}"
            );
        }
    }

    #[test]
    fn map_frame_contains_the_whole_clipped_band() {
        for lat in [-60.0, -30.0, 0.0, 40.0, 85.0] {
            for lon in [-180.0, -90.0, 0.0, 90.0, 180.0] {
                let (x, y) = project(lat, lon);
                assert!((40.0..=1160.0).contains(&x), "x={x} at {lat},{lon}");
                assert!((90.0..=530.0).contains(&y), "y={y} at {lat},{lon}");
            }
        }
        // Uniform scale: one degree of longitude at the equator spans the
        // same x-distance as one degree of normalised area-preserving grid;
        // the prime meridian is the frame centre.
        assert!((project(0.0, 0.0).0 - 600.0).abs() < 1e-9);
    }
}
