//! T2-06: PRISMA 2020 flow counts with RES-HC-09 balance invariants and an SVG layout.
//! PDF/PNG export lives in `export_pdf` / `export_png` (via `res-svg`).

use crate::screening::{Decision, Stage};
use crate::{SlrError, SlrResult};
use res_model::CancellationToken;
use res_svg::SvgDoc;
use rusqlite::{Connection, params};

/// Raw counts supplied by the caller (or derived from the database).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrismaInput {
    /// Records identified per `source_db`.
    pub identified_by_source: Vec<(String, u64)>,
    /// Duplicates removed.
    pub duplicates_removed: u64,
    /// Records removed by automation tools.
    pub removed_automation: u64,
    /// Records removed for other reasons.
    pub removed_other: u64,
    /// Title/abstract exclusions.
    pub excluded_ta: u64,
    /// Title/abstract records still unscreened or `maybe` (makes the draft incomplete).
    pub pending_ta: u64,
    /// Full texts that could not be retrieved.
    pub not_retrieved: u64,
    /// Full-text exclusions per reason code.
    pub excluded_ft_reasons: Vec<(String, u64)>,
    /// Full-text records still unscreened (makes the draft incomplete).
    pub pending_ft: u64,
}

/// Computed PRISMA 2020 flow. Every field is derived, never typed in by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismaFlow {
    /// Identified per source.
    pub identified_by_source: Vec<(String, u64)>,
    /// Sum over all sources.
    pub identified_total: u64,
    /// Duplicates removed.
    pub duplicates_removed: u64,
    /// Removed by automation.
    pub removed_automation: u64,
    /// Removed for other reasons.
    pub removed_other: u64,
    /// Records screened at title/abstract.
    pub screened_ta: u64,
    /// Title/abstract exclusions.
    pub excluded_ta: u64,
    /// Title/abstract records still pending.
    pub pending_ta: u64,
    /// Reports sought for retrieval.
    pub sought_ft: u64,
    /// Reports not retrieved.
    pub not_retrieved: u64,
    /// Reports assessed for eligibility.
    pub assessed_ft: u64,
    /// Full-text exclusions per reason.
    pub excluded_ft_reasons: Vec<(String, u64)>,
    /// Full-text exclusions total.
    pub excluded_ft: u64,
    /// Full-text records pending.
    pub pending_ft: u64,
    /// Studies included in the review.
    pub included_final: u64,
    /// True when any record is still pending (numbers are a draft, not final).
    pub draft_incomplete: bool,
    /// Human-readable warnings for the UI.
    pub warnings: Vec<String>,
}

fn add(a: u64, b: u64, what: &str) -> SlrResult<u64> {
    a.checked_add(b)
        .ok_or_else(|| SlrError::PrismaBalance(format!("{what} overflows")))
}

fn sub(a: u64, b: u64, what: &str) -> SlrResult<u64> {
    a.checked_sub(b)
        .ok_or_else(|| SlrError::PrismaBalance(format!("{what}: {b} exceeds available {a}")))
}

impl PrismaFlow {
    /// Derive the flow and enforce the balance equations. Numbers are never faked:
    /// pending records keep the diagram marked as a draft.
    pub fn compute(input: &PrismaInput) -> SlrResult<Self> {
        let identified_total = input
            .identified_by_source
            .iter()
            .try_fold(0u64, |acc, (_, n)| add(acc, *n, "identified total"))?;
        let removed = add(
            add(
                input.duplicates_removed,
                input.removed_automation,
                "removals",
            )?,
            input.removed_other,
            "removals",
        )?;
        let screened_ta = sub(
            identified_total,
            removed,
            "records removed before screening",
        )?;
        let after_ta = add(
            input.excluded_ta,
            input.pending_ta,
            "title/abstract outcomes",
        )?;
        let sought_ft = sub(screened_ta, after_ta, "title/abstract exclusions")?;
        let assessed_ft = sub(sought_ft, input.not_retrieved, "not-retrieved reports")?;
        let excluded_ft = input
            .excluded_ft_reasons
            .iter()
            .try_fold(0u64, |acc, (_, n)| add(acc, *n, "full-text exclusions"))?;
        let after_ft = add(excluded_ft, input.pending_ft, "full-text outcomes")?;
        let included_final = sub(assessed_ft, after_ft, "full-text exclusions")?;

        let mut warnings = Vec::new();
        if input.pending_ta > 0 {
            warnings.push(format!(
                "{} record(s) still unscreened or maybe at title/abstract; draft is incomplete",
                input.pending_ta
            ));
        }
        if input.pending_ft > 0 {
            warnings.push(format!(
                "{} full-text record(s) still unscreened; draft is incomplete",
                input.pending_ft
            ));
        }
        let flow = Self {
            identified_by_source: input.identified_by_source.clone(),
            identified_total,
            duplicates_removed: input.duplicates_removed,
            removed_automation: input.removed_automation,
            removed_other: input.removed_other,
            screened_ta,
            excluded_ta: input.excluded_ta,
            pending_ta: input.pending_ta,
            sought_ft,
            not_retrieved: input.not_retrieved,
            assessed_ft,
            excluded_ft_reasons: input.excluded_ft_reasons.clone(),
            excluded_ft,
            pending_ft: input.pending_ft,
            included_final,
            draft_incomplete: input.pending_ta > 0 || input.pending_ft > 0,
            warnings,
        };
        flow.check_balance()?;
        Ok(flow)
    }

    /// Re-check every RES-HC-09 identity. Returns an error naming the first broken one.
    pub fn check_balance(&self) -> SlrResult<()> {
        let sources: u64 = self.identified_by_source.iter().map(|(_, n)| n).sum();
        if sources != self.identified_total {
            return Err(SlrError::PrismaBalance(
                "identified_total != sum of sources".into(),
            ));
        }
        if self.identified_total
            != self.duplicates_removed
                + self.removed_automation
                + self.removed_other
                + self.screened_ta
        {
            return Err(SlrError::PrismaBalance(
                "identified != removed + screened".into(),
            ));
        }
        if self.screened_ta != self.excluded_ta + self.pending_ta + self.sought_ft {
            return Err(SlrError::PrismaBalance(
                "screened != excluded + pending + sought".into(),
            ));
        }
        if self.sought_ft != self.not_retrieved + self.assessed_ft {
            return Err(SlrError::PrismaBalance(
                "sought != not retrieved + assessed".into(),
            ));
        }
        let reasons: u64 = self.excluded_ft_reasons.iter().map(|(_, n)| n).sum();
        if reasons != self.excluded_ft {
            return Err(SlrError::PrismaBalance(
                "full-text reasons do not sum to total".into(),
            ));
        }
        if self.assessed_ft != self.excluded_ft + self.pending_ft + self.included_final {
            return Err(SlrError::PrismaBalance(
                "assessed != excluded + pending + included".into(),
            ));
        }
        Ok(())
    }
}

/// Render the flow as a vector PDF (T2-06). Re-checks RES-HC-09 before rendering.
pub fn export_pdf(
    flow: &PrismaFlow,
    token: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> SlrResult<Vec<u8>> {
    flow.check_balance()?;
    let svg = render_svg(flow)?;
    Ok(res_svg::render::svg_to_pdf(&svg, token, progress)?)
}

/// Render the flow as a white-background PNG at `dpi` (72..=600). Re-checks RES-HC-09.
pub fn export_png(
    flow: &PrismaFlow,
    dpi: u32,
    token: &CancellationToken,
    progress: &mut dyn FnMut(f64),
) -> SlrResult<Vec<u8>> {
    flow.check_balance()?;
    let svg = render_svg(flow)?;
    Ok(res_svg::render::svg_to_png(&svg, dpi, token, progress)?)
}

/// Count decisions for one reviewer, stage and status (from `screening_decisions`).
pub fn count_decisions(
    conn: &Connection,
    project_id: &str,
    reviewer_id: &str,
    stage: Stage,
    decision: Decision,
) -> SlrResult<u64> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM screening_decisions \
         WHERE project_id = ?1 AND reviewer_id = ?2 AND stage = ?3 AND decision = ?4",
        params![project_id, reviewer_id, stage.as_str(), decision.as_str()],
        |row| row.get(0),
    )?;
    u64::try_from(n).map_err(|_| SlrError::PrismaBalance("negative count".into()))
}

fn boxed(doc: &mut SvgDoc, x: f64, y: f64, w: f64, h: f64, lines: &[String]) -> SlrResult<()> {
    doc.rect(x, y, w, h, "#f7f9fc")?;
    for (i, line) in lines.iter().enumerate() {
        doc.text(x + 12.0, y + 24.0 + 22.0 * i as f64, line)?;
    }
    Ok(())
}

/// Render the flow as a 1200 × 980 SVG (vector, black-and-white friendly).
pub fn render_svg(flow: &PrismaFlow) -> SlrResult<String> {
    let mut doc = SvgDoc::new(1200.0, 980.0)?;
    doc.rect(0.0, 0.0, 1200.0, 980.0, "#ffffff")?;
    for (y, h, label, fill) in [
        (0.0, 300.0, "Identification", "#e8eef5"),
        (300.0, 340.0, "Screening", "#eef5e8"),
        (640.0, 340.0, "Included", "#f5ede8"),
    ] {
        doc.rect(0.0, y, 60.0, h, fill)?;
        doc.text_rotated(30.0, y + h / 2.0, -90.0, label)?;
    }

    let mut id_lines = vec![format!(
        "Records identified (n = {})",
        flow.identified_total
    )];
    for (src, n) in flow.identified_by_source.iter().take(8) {
        id_lines.push(format!("{src} (n = {n})"));
    }
    boxed(
        &mut doc,
        120.0,
        20.0,
        520.0,
        40.0 + 22.0 * (id_lines.len() as f64 - 1.0),
        &id_lines,
    )?;

    let removed_lines = vec![
        format!("Duplicates removed (n = {})", flow.duplicates_removed),
        format!("Removed by automation (n = {})", flow.removed_automation),
        format!("Removed for other reasons (n = {})", flow.removed_other),
    ];
    boxed(&mut doc, 720.0, 20.0, 400.0, 100.0, &removed_lines)?;
    boxed(
        &mut doc,
        120.0,
        330.0,
        520.0,
        60.0,
        &[format!("Records screened (n = {})", flow.screened_ta)],
    )?;
    boxed(
        &mut doc,
        720.0,
        330.0,
        400.0,
        80.0,
        &[
            format!("Records excluded (n = {})", flow.excluded_ta),
            format!("Pending / maybe (n = {})", flow.pending_ta),
        ],
    )?;
    boxed(
        &mut doc,
        120.0,
        430.0,
        520.0,
        60.0,
        &[format!(
            "Reports sought for retrieval (n = {})",
            flow.sought_ft
        )],
    )?;
    boxed(
        &mut doc,
        720.0,
        430.0,
        400.0,
        60.0,
        &[format!(
            "Reports not retrieved (n = {})",
            flow.not_retrieved
        )],
    )?;
    boxed(
        &mut doc,
        120.0,
        530.0,
        520.0,
        60.0,
        &[format!(
            "Reports assessed for eligibility (n = {})",
            flow.assessed_ft
        )],
    )?;
    let mut reason_lines = vec![format!("Reports excluded (n = {})", flow.excluded_ft)];
    for (i, (code, n)) in flow.excluded_ft_reasons.iter().take(5).enumerate() {
        reason_lines.push(format!("Reason {} {code} (n = {n})", i + 1));
    }
    boxed(
        &mut doc,
        720.0,
        530.0,
        400.0,
        40.0 + 22.0 * (reason_lines.len() as f64 - 1.0),
        &reason_lines,
    )?;
    let mut final_lines = vec![format!("Studies included (n = {})", flow.included_final)];
    if flow.draft_incomplete {
        final_lines.push("DRAFT: numbers incomplete".to_string());
    }
    boxed(
        &mut doc,
        120.0,
        730.0,
        520.0,
        60.0 + if flow.draft_incomplete { 22.0 } else { 0.0 },
        &final_lines,
    )?;

    // Connectors: thin rectangles keep the SVG free of line-cap quirks.
    doc.rect(378.0, 130.0, 4.0, 200.0, "#333333")?;
    doc.rect(378.0, 390.0, 4.0, 40.0, "#333333")?;
    doc.rect(378.0, 490.0, 4.0, 40.0, "#333333")?;
    doc.rect(378.0, 590.0, 4.0, 140.0, "#333333")?;
    doc.rect(640.0, 355.0, 80.0, 4.0, "#333333")?;
    doc.rect(640.0, 455.0, 80.0, 4.0, "#333333")?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PrismaInput {
        PrismaInput {
            identified_by_source: vec![("scopus".into(), 100), ("wos".into(), 50)],
            duplicates_removed: 30,
            excluded_ta: 80,
            not_retrieved: 10,
            excluded_ft_reasons: vec![
                ("wrong_outcome".into(), 12),
                ("wrong_study_design".into(), 3),
            ],
            ..PrismaInput::default()
        }
    }

    #[test]
    fn balanced_flow_matches_hand_computation() -> SlrResult<()> {
        let flow = PrismaFlow::compute(&sample())?;
        assert_eq!(flow.identified_total, 150);
        assert_eq!(flow.screened_ta, 120);
        assert_eq!(flow.sought_ft, 40);
        assert_eq!(flow.assessed_ft, 30);
        assert_eq!(flow.included_final, 15);
        assert!(!flow.draft_incomplete);
        Ok(())
    }

    #[test]
    fn pending_records_mark_draft_instead_of_faking_balance() -> SlrResult<()> {
        let mut input = sample();
        input.pending_ta = 5;
        let flow = PrismaFlow::compute(&input)?;
        assert!(flow.draft_incomplete);
        assert_eq!(flow.sought_ft, 35);
        assert_eq!(flow.warnings.len(), 1);
        Ok(())
    }

    #[test]
    fn impossible_counts_are_rejected() {
        let mut input = sample();
        input.excluded_ta = 500;
        assert!(PrismaFlow::compute(&input).is_err());
    }

    #[test]
    fn svg_renders_counts_and_is_well_formed() -> SlrResult<()> {
        let flow = PrismaFlow::compute(&sample())?;
        let svg = render_svg(&flow)?;
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("Studies included (n = 15)"));
        assert!(svg.contains("viewBox=\"0 0 1200 980\"") || svg.contains("1200"));
        Ok(())
    }

    #[test]
    fn exports_pdf_and_png_from_balanced_and_draft_flows() -> SlrResult<()> {
        let token = CancellationToken::new();
        let flow = PrismaFlow::compute(&sample())?;
        let pdf = export_pdf(&flow, &token, &mut |_| {})?;
        assert!(pdf.starts_with(b"%PDF-"));
        let png = export_png(&flow, 150, &token, &mut |_| {})?;
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));

        let mut draft_input = sample();
        draft_input.pending_ta = 5;
        let draft = PrismaFlow::compute(&draft_input)?;
        assert!(export_pdf(&draft, &token, &mut |_| {})?.starts_with(b"%PDF-"));
        Ok(())
    }

    #[test]
    fn count_decisions_reads_screening_table() -> SlrResult<()> {
        let mut conn = res_db::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        res_db::migrate(&mut conn, 0)?;
        conn.execute(
            "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) VALUES ('p1','T',0,0)",
            [],
        )?;
        conn.execute(
            "INSERT INTO res_papers (id, project_id, source_db, title, imported_at_ms) \
             VALUES ('a1','p1','manual','A',0)",
            [],
        )?;
        conn.execute(
            "INSERT INTO screening_decisions (project_id, paper_id, reviewer_id, stage, decision, decided_at_ms) \
             VALUES ('p1','a1','primary','title_abstract','exclude',0)",
            [],
        )?;
        let n = count_decisions(
            &conn,
            "p1",
            "primary",
            Stage::TitleAbstract,
            Decision::Exclude,
        )?;
        assert_eq!(n, 1);
        Ok(())
    }
}

#[cfg(test)]
mod property_tests {
    //! §31.3/§31.4: randomly forward-generated balanced PRISMA flows always
    //! compute, balance, and keep every count at its constructed value;
    //! flows that remove more than was identified are rejected.
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            if n == 0 { 0 } else { self.next() % n }
        }
        /// Uniform in `0..=max`.
        fn upto(&mut self, max: u64) -> u64 {
            self.below(max + 1)
        }
    }

    #[test]
    fn random_balanced_flows_always_balance() {
        let mut rng = Rng(0x5EED_0031);
        for case in 0..300 {
            let n_sources = 1 + rng.below(4) as usize;
            let identified_by_source: Vec<(String, u64)> = (0..n_sources)
                .map(|i| (format!("source{i}"), rng.upto(200)))
                .collect();
            let identified: u64 = identified_by_source.iter().map(|(_, n)| *n).sum();
            let duplicates_removed = rng.upto(identified);
            let after_dup = identified - duplicates_removed;
            let removed_automation = rng.upto(after_dup);
            let after_auto = after_dup - removed_automation;
            let removed_other = rng.upto(after_auto);
            let screened_ta = after_auto - removed_other;
            let excluded_ta = rng.upto(screened_ta);
            let pending_ta = rng.upto(screened_ta - excluded_ta);
            let sought_ft = screened_ta - excluded_ta - pending_ta;
            let not_retrieved = rng.upto(sought_ft);
            let assessed_ft = sought_ft - not_retrieved;
            let excluded_total = rng.upto(assessed_ft);
            // Split the full-text exclusions into 1..=3 reason buckets.
            let buckets = 1 + rng.below(3) as usize;
            let mut reasons: Vec<(String, u64)> = Vec::new();
            let mut remaining = excluded_total;
            for b in 0..buckets {
                let take = if b + 1 == buckets {
                    remaining
                } else {
                    let v = rng.upto(remaining);
                    remaining -= v;
                    v
                };
                reasons.push((format!("reason{b}"), take));
            }
            let pending_ft = rng.upto(assessed_ft - excluded_total);
            let included_final = assessed_ft - excluded_total - pending_ft;

            let input = PrismaInput {
                identified_by_source,
                duplicates_removed,
                removed_automation,
                removed_other,
                excluded_ta,
                pending_ta,
                not_retrieved,
                excluded_ft_reasons: reasons,
                pending_ft,
            };
            let flow = PrismaFlow::compute(&input)
                .unwrap_or_else(|e| panic!("case {case}: balanced flow must compute: {e:?}"));
            flow.check_balance().expect("flow balances");
            assert_eq!(flow.identified_total, identified, "case {case}");
            assert_eq!(flow.screened_ta, screened_ta, "case {case}");
            assert_eq!(flow.sought_ft, sought_ft, "case {case}");
            assert_eq!(flow.assessed_ft, assessed_ft, "case {case}");
            assert_eq!(flow.excluded_ft, excluded_total, "case {case}");
            assert_eq!(flow.included_final, included_final, "case {case}");
            assert_eq!(
                flow.draft_incomplete,
                pending_ta > 0 || pending_ft > 0,
                "case {case}"
            );
        }
    }

    #[test]
    fn removals_beyond_identified_are_rejected() {
        let input = PrismaInput {
            identified_by_source: vec![("scopus".into(), 5)],
            duplicates_removed: 6,
            ..Default::default()
        };
        assert!(PrismaFlow::compute(&input).is_err());
        let input = PrismaInput {
            identified_by_source: vec![("scopus".into(), 5)],
            excluded_ta: 4,
            pending_ta: 2,
            ..Default::default()
        };
        assert!(
            PrismaFlow::compute(&input).is_err(),
            "outcomes beyond screened"
        );
    }

    #[test]
    fn all_exclude_flow_includes_nothing_and_balances() -> SlrResult<()> {
        // \u{a7}36.3 case 3: every record excluded at title/abstract.
        let flow = PrismaFlow::compute(&PrismaInput {
            identified_by_source: vec![("manual".into(), 10)],
            duplicates_removed: 0,
            removed_automation: 0,
            removed_other: 0,
            excluded_ta: 10,
            pending_ta: 0,
            not_retrieved: 0,
            excluded_ft_reasons: vec![],
            pending_ft: 0,
        })?;
        assert_eq!(flow.screened_ta, 10);
        assert_eq!(flow.sought_ft, 0);
        assert_eq!(flow.assessed_ft, 0);
        assert_eq!(flow.included_final, 0);
        assert!(!flow.draft_incomplete);
        flow.check_balance()?;
        Ok(())
    }

    #[test]
    fn include_plus_maybe_flow_stays_draft_with_included_studies() -> SlrResult<()> {
        // \u{a7}36.3 case 4: include and maybe decisions coexist; the maybe
        // records keep the flow a draft while included studies balance.
        let flow = PrismaFlow::compute(&PrismaInput {
            identified_by_source: vec![("manual".into(), 10)],
            duplicates_removed: 0,
            removed_automation: 0,
            removed_other: 0,
            excluded_ta: 5,
            pending_ta: 2,
            not_retrieved: 1,
            excluded_ft_reasons: vec![("wrong-population".into(), 1)],
            pending_ft: 0,
        })?;
        assert_eq!(flow.sought_ft, 3);
        assert_eq!(flow.assessed_ft, 2);
        assert_eq!(flow.included_final, 1);
        assert!(
            flow.draft_incomplete,
            "maybe decisions keep the flow a draft"
        );
        Ok(())
    }
}
