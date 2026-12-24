//! T2-09: quality appraisal (risk of bias). Built-in RoB 2 and ROBINS-I domain
//! templates, a simplified overall-judgement rule, and two SVG outputs:
//! a traffic-light plot and a weighted summary bar chart.
//! CASP and JBI checklists are not implemented yet (their answers are not
//! Low/Some concerns/High).

use crate::{SlrResult, invalid};
use res_svg::SvgDoc;

/// Risk-of-bias judgement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgement {
    /// Low risk of bias.
    Low,
    /// Some concerns.
    SomeConcerns,
    /// High risk of bias.
    High,
}

impl Judgement {
    /// Canonical label.
    pub fn as_str(self) -> &'static str {
        match self {
            Judgement::Low => "low",
            Judgement::SomeConcerns => "some_concerns",
            Judgement::High => "high",
        }
    }

    /// Parse a canonical label.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "low" => Ok(Judgement::Low),
            "some_concerns" => Ok(Judgement::SomeConcerns),
            "high" => Ok(Judgement::High),
            other => invalid(format!("unknown judgement '{other}'")),
        }
    }

    /// Traffic-light colour (print-safe shades plus symbol, see `symbol`).
    pub fn colour(self) -> &'static str {
        match self {
            Judgement::Low => "#2e7d32",
            Judgement::SomeConcerns => "#f9a825",
            Judgement::High => "#c62828",
        }
    }

    /// Symbol drawn inside the marker, so the plot works in black and white.
    pub fn symbol(self) -> &'static str {
        match self {
            Judgement::Low => "+",
            Judgement::SomeConcerns => "-",
            Judgement::High => "×",
        }
    }
}

/// RoB 2 (Sterne et al., 2019) — five standard domains.
pub fn rob2_domains() -> Vec<String> {
    [
        "D1 Randomisation process",
        "D2 Deviations from intended interventions",
        "D3 Missing outcome data",
        "D4 Measurement of the outcome",
        "D5 Selection of the reported result",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// ROBINS-I (Sterne et al., 2016) — seven standard domains.
pub fn robins_i_domains() -> Vec<String> {
    [
        "D1 Confounding",
        "D2 Selection of participants",
        "D3 Classification of interventions",
        "D4 Deviations from intended interventions",
        "D5 Missing data",
        "D6 Measurement of outcomes",
        "D7 Selection of the reported result",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// CASP checklist template: ten questions (generic labels).
///
/// Question wording must be copied from the official CASP checklist by the
/// reviewer. Labels here are positional so no wording is invented.
pub fn casp_domains() -> Vec<String> {
    (1..=10).map(|i| format!("CASP Q{i}")).collect()
}

/// JBI critical-appraisal design families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JbiDesign {
    /// Cross-sectional studies (8 items).
    CrossSectional,
    /// Cohort studies (11 items).
    Cohort,
    /// Qualitative studies (10 items).
    Qualitative,
}

impl JbiDesign {
    /// Number of appraisal items for this design.
    pub fn item_count(self) -> usize {
        match self {
            Self::CrossSectional => 8,
            Self::Cohort => 11,
            Self::Qualitative => 10,
        }
    }
}

/// JBI checklist template for one design. Item wording comes from the JBI tool.
pub fn jbi_domains(design: JbiDesign) -> Vec<String> {
    (1..=design.item_count())
        .map(|i| format!("JBI Q{i}"))
        .collect()
}

/// One study's appraisal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudyAppraisal {
    /// Study identifier.
    pub study_id: String,
    /// Domain judgements, in template order.
    pub domains: Vec<Judgement>,
    /// Overall judgement.
    pub overall: Judgement,
}

/// Simplified overall rule: any High domain gives High; otherwise any Some concerns
/// gives Some concerns; otherwise Low. Reviewers must confirm the overall judgement
/// against the full RoB 2 / ROBINS-I algorithm.
pub fn overall_judgement(domains: &[Judgement]) -> Judgement {
    if domains.contains(&Judgement::High) {
        Judgement::High
    } else if domains.contains(&Judgement::SomeConcerns) {
        Judgement::SomeConcerns
    } else {
        Judgement::Low
    }
}

/// Validate an appraisal against its template and derive the overall judgement.
pub fn appraise(
    template: &[String],
    study_id: &str,
    domains: Vec<Judgement>,
) -> SlrResult<StudyAppraisal> {
    if study_id.trim().is_empty() {
        return invalid("study_id is required");
    }
    if domains.len() != template.len() {
        return invalid(format!(
            "study {study_id}: expected {} domain judgements, got {}",
            template.len(),
            domains.len()
        ));
    }
    let overall = overall_judgement(&domains);
    Ok(StudyAppraisal {
        study_id: study_id.to_string(),
        domains,
        overall,
    })
}

const LEFT: f64 = 200.0;
const COL: f64 = 90.0;
const ROW: f64 = 40.0;
const TOP: f64 = 70.0;

/// Traffic-light plot: rows are studies, columns are domains plus overall.
pub fn traffic_light_svg(template: &[String], studies: &[StudyAppraisal]) -> SlrResult<String> {
    let columns = template.len() + 1;
    let width = LEFT + COL * columns as f64 + 20.0;
    let height = TOP + ROW * studies.len() as f64 + 20.0;
    let mut doc = SvgDoc::new(width, height)?;
    doc.rect(0.0, 0.0, width, height, "#ffffff")?;
    for (c, name) in template
        .iter()
        .chain(std::iter::once(&"Overall".to_string()))
        .enumerate()
    {
        let x = LEFT + COL * c as f64 + 10.0;
        doc.text(x, 30.0, &truncate(name, 14))?;
    }
    for (r, study) in studies.iter().enumerate() {
        let y = TOP + ROW * r as f64;
        doc.text(10.0, y + 24.0, &truncate(&study.study_id, 28))?;
        let marks = study
            .domains
            .iter()
            .copied()
            .chain(std::iter::once(study.overall));
        for (c, judgement) in marks.enumerate() {
            let cx = LEFT + COL * c as f64 + COL / 2.0 - 10.0;
            let cy = y + ROW / 2.0 - 2.0;
            doc.circle(cx, cy, 12.0, judgement.colour())?;
            doc.text(cx - 4.0, cy + 5.0, judgement.symbol())?;
        }
    }
    Ok(doc.finish())
}

/// Weighted summary: per domain (plus overall), the share of Low, Some concerns and High.
pub fn summary_bar_svg(template: &[String], studies: &[StudyAppraisal]) -> SlrResult<String> {
    if studies.is_empty() {
        return invalid("summary needs at least one study");
    }
    let bar_w = 520.0;
    let rows = template.len() + 1;
    let width = 420.0 + bar_w + 40.0;
    let height = 60.0 + 44.0 * rows as f64;
    let mut doc = SvgDoc::new(width, height)?;
    doc.rect(0.0, 0.0, width, height, "#ffffff")?;
    let n = studies.len() as f64;
    let labels: Vec<String> = template
        .iter()
        .cloned()
        .chain(std::iter::once("Overall".to_string()))
        .collect();
    for (r, label) in labels.iter().enumerate() {
        let y = 50.0 + 44.0 * r as f64;
        doc.text(10.0, y + 18.0, &truncate(label, 52))?;
        let picks: Vec<Judgement> = studies
            .iter()
            .map(|s| {
                if r < template.len() {
                    s.domains[r]
                } else {
                    s.overall
                }
            })
            .collect();
        let mut x = 420.0;
        for kind in [Judgement::Low, Judgement::SomeConcerns, Judgement::High] {
            let count = picks.iter().filter(|&&j| j == kind).count() as f64;
            let w = bar_w * count / n;
            if w > 0.0 {
                doc.rect(x, y, w, 26.0, kind.colour())?;
                doc.text(x + 4.0, y + 17.0, &format!("{:.0}%", 100.0 * count / n))?;
            }
            x += w;
        }
    }
    Ok(doc.finish())
}

fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        let head: String = text.chars().take(max.saturating_sub(1)).collect();
        format!("{head}…")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casp_and_jbi_templates_have_documented_sizes() {
        assert_eq!(casp_domains().len(), 10);
        assert_eq!(casp_domains().first().map(String::as_str), Some("CASP Q1"));
        assert_eq!(jbi_domains(JbiDesign::CrossSectional).len(), 8);
        assert_eq!(jbi_domains(JbiDesign::Cohort).len(), 11);
        assert_eq!(jbi_domains(JbiDesign::Qualitative).len(), 10);
    }

    #[test]
    fn overall_rule_is_worst_domain() {
        use Judgement::*;
        assert_eq!(overall_judgement(&[Low, Low]), Low);
        assert_eq!(overall_judgement(&[Low, SomeConcerns]), SomeConcerns);
        assert_eq!(overall_judgement(&[SomeConcerns, High]), High);
    }

    #[test]
    fn appraisal_checks_domain_count() -> SlrResult<()> {
        let t = rob2_domains();
        assert!(appraise(&t, "s1", vec![Judgement::Low; 4]).is_err());
        let a = appraise(
            &t,
            "s1",
            vec![
                Judgement::Low,
                Judgement::High,
                Judgement::Low,
                Judgement::Low,
                Judgement::Low,
            ],
        )?;
        assert_eq!(a.overall, Judgement::High);
        Ok(())
    }

    #[test]
    fn traffic_light_has_one_marker_per_cell() -> SlrResult<()> {
        let t = rob2_domains();
        let studies = vec![
            appraise(&t, "A 2020", vec![Judgement::Low; 5])?,
            appraise(
                &t,
                "B 2021",
                vec![
                    Judgement::SomeConcerns,
                    Judgement::High,
                    Judgement::Low,
                    Judgement::Low,
                    Judgement::Low,
                ],
            )?,
        ];
        let svg = traffic_light_svg(&t, &studies)?;
        assert_eq!(svg.matches("<circle").count(), 2 * 6);
        assert!(svg.contains("×"));
        Ok(())
    }

    #[test]
    fn summary_percentages_cover_all_studies() -> SlrResult<()> {
        let t = rob2_domains();
        let studies = vec![
            appraise(&t, "A", vec![Judgement::Low; 5])?,
            appraise(&t, "B", vec![Judgement::High; 5])?,
        ];
        let svg = summary_bar_svg(&t, &studies)?;
        assert!(svg.contains("50%"));
        assert!(summary_bar_svg(&t, &[]).is_err());
        Ok(())
    }

    #[test]
    fn labels_are_parsed_strictly() {
        assert_eq!(Judgement::parse("high").ok(), Some(Judgement::High));
        assert!(Judgement::parse("HIGH").is_err());
    }
}
