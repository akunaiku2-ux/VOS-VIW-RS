//! T2-09: quality appraisal (risk of bias). Built-in RoB 2 and ROBINS-I domain
//! templates, a simplified overall-judgement rule, and two SVG outputs:
//! a traffic-light plot and a weighted summary bar chart.
//! The CASP qualitative checklist and the JBI critical-appraisal checklists
//! (analytical cross-sectional, cohort, qualitative) use their official
//! question wording and answer scales (CASP: Yes / No / Can't tell; JBI:
//! Yes / No / Unclear / Not applicable). Their answers are *not* risk-of-bias
//! judgements, so they live in [`ChecklistAppraisal`] instead of
//! [`StudyAppraisal`]: CASP has no overall score (the first two screening
//! questions decide whether appraisal proceeds), and JBI forbids summed
//! scores — the reviewer records an overall decision (include / exclude /
//! seek further information) instead.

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

/// CASP qualitative checklist: the ten official questions (CASP UK),
/// in checklist order (Section A: validity, questions 1-6; Section B:
/// results, questions 7-10).
pub fn casp_questions() -> Vec<String> {
    [
        "Was there a clear statement of the aims of the research?",
        "Is a qualitative methodology appropriate?",
        "Was the research design appropriate to address the aims of the research?",
        "Was the recruitment strategy appropriate to the aims of the research?",
        "Was the data collected in a way that addressed the research issues?",
        "Has the relationship between researcher and participants been adequately considered?",
        "Have ethical issues been taken into consideration?",
        "Was the data analysis sufficiently rigorous?",
        "Is there a clear statement of findings?",
        "How valuable is the research?",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// CASP template labels for domain-keyed storage: the official questions.
pub fn casp_domains() -> Vec<String> {
    casp_questions()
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

    /// Canonical label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CrossSectional => "cross_sectional",
            Self::Cohort => "cohort",
            Self::Qualitative => "qualitative",
        }
    }

    /// Parse a canonical label.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "cross_sectional" => Ok(Self::CrossSectional),
            "cohort" => Ok(Self::Cohort),
            "qualitative" => Ok(Self::Qualitative),
            other => invalid(format!("unknown JBI design '{other}'")),
        }
    }
}

/// JBI critical-appraisal questions for one design, official wording in
/// checklist order (analytical cross-sectional 8, cohort 11, qualitative 10).
pub fn jbi_questions(design: JbiDesign) -> Vec<String> {
    let items: &[&str] = match design {
        JbiDesign::CrossSectional => &[
            "Were the criteria for inclusion in the sample clearly defined?",
            "Were the study subjects and the setting described in detail?",
            "Was the exposure measured in a valid and reliable way?",
            "Were objective, standard criteria used for measurement of the condition?",
            "Were confounding factors identified?",
            "Were strategies to deal with confounding factors stated?",
            "Were the outcomes measured in a valid and reliable way?",
            "Was appropriate statistical analysis used?",
        ],
        JbiDesign::Cohort => &[
            "Were the two groups similar and recruited from the same population?",
            "Were the exposures measured similarly to assign people to both exposed and unexposed groups?",
            "Was the exposure measured in a valid and reliable way?",
            "Were confounding factors identified?",
            "Were strategies to deal with confounding factors stated?",
            "Were the groups/participants free of the outcome at the start of the study (or at the moment of exposure)?",
            "Were the outcomes measured in a valid and reliable way?",
            "Was the follow up time reported and sufficient to be long enough for outcomes to occur?",
            "Was follow up complete, and if not, were the reasons to loss to follow up described and explored?",
            "Were strategies to address incomplete follow up utilized?",
            "Was appropriate statistical analysis used?",
        ],
        JbiDesign::Qualitative => &[
            "Is there congruity between the stated philosophical perspective and the research methodology?",
            "Is there congruity between the research methodology and the research question or objectives?",
            "Is there congruity between the research methodology and the methods used to collect data?",
            "Is there congruity between the research methodology and the representation and analysis of data?",
            "Is there congruity between the research methodology and the interpretation of results?",
            "Is there a statement locating the researcher culturally or theoretically?",
            "Is the influence of the researcher on the research, and vice-versa, addressed?",
            "Are participants, and their voices, adequately represented?",
            "Is the research ethical according to current criteria or, for recent studies, and is there evidence of ethical approval by an appropriate body?",
            "Do the conclusions drawn in the research report flow from the analysis, or interpretation, of the data?",
        ],
    };
    items.iter().map(|s| s.to_string()).collect()
}

/// JBI template labels for one design: the official questions.
pub fn jbi_domains(design: JbiDesign) -> Vec<String> {
    jbi_questions(design)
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

/// One answer on a CASP or JBI checklist. Their scales are not risk-of-bias
/// judgements, so they are kept separate from [`Judgement`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistAnswer {
    /// "Yes" — the criterion is met (both scales).
    Yes,
    /// "No" — the criterion is not met (both scales).
    No,
    /// JBI "Unclear" — the report does not allow a judgement.
    Unclear,
    /// CASP "Can't tell" — the report is not explicit enough to tell.
    CantTell,
    /// JBI "Not applicable" — the item does not apply to this study.
    NotApplicable,
}

impl ChecklistAnswer {
    /// Canonical label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Unclear => "unclear",
            Self::CantTell => "cant_tell",
            Self::NotApplicable => "not_applicable",
        }
    }

    /// Parse a canonical label.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "yes" => Ok(Self::Yes),
            "no" => Ok(Self::No),
            "unclear" => Ok(Self::Unclear),
            "cant_tell" => Ok(Self::CantTell),
            "not_applicable" => Ok(Self::NotApplicable),
            other => invalid(format!("unknown checklist answer '{other}'")),
        }
    }

    /// Whether the answer counts as meeting the criterion.
    pub fn is_yes(self) -> bool {
        matches!(self, Self::Yes)
    }

    /// Bar colour for the checklist summary chart.
    pub fn colour(self) -> &'static str {
        match self {
            Self::Yes => "#2e7d32",
            Self::No => "#c62828",
            Self::Unclear | Self::CantTell => "#f9a825",
            Self::NotApplicable => "#757575",
        }
    }
}

/// Reviewer's overall decision after a JBI appraisal. JBI assigns no numeric
/// score; this decision is the reviewer's judgement and must be recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JbiDecision {
    /// Include the study.
    Include,
    /// Exclude the study.
    Exclude,
    /// Seek further information before deciding.
    SeekFurtherInfo,
}

impl JbiDecision {
    /// Canonical label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Include => "include",
            Self::Exclude => "exclude",
            Self::SeekFurtherInfo => "seek_further_info",
        }
    }

    /// Parse a canonical label.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "include" => Ok(Self::Include),
            "exclude" => Ok(Self::Exclude),
            "seek_further_info" => Ok(Self::SeekFurtherInfo),
            other => invalid(format!("unknown JBI decision '{other}'")),
        }
    }
}

/// Which built-in checklist a [`ChecklistAppraisal`] used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecklistTool {
    /// CASP qualitative checklist (10 questions).
    Casp,
    /// JBI checklist for one study design.
    Jbi(JbiDesign),
}

impl ChecklistTool {
    /// Parse a canonical tool label: `casp`, `jbi_cross_sectional`,
    /// `jbi_cohort`, or `jbi_qualitative`.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "casp" => Ok(Self::Casp),
            "jbi_cross_sectional" => Ok(Self::Jbi(JbiDesign::CrossSectional)),
            "jbi_cohort" => Ok(Self::Jbi(JbiDesign::Cohort)),
            "jbi_qualitative" => Ok(Self::Jbi(JbiDesign::Qualitative)),
            other => invalid(format!("unknown checklist tool '{other}'")),
        }
    }

    /// Canonical label (inverse of [`ChecklistTool::parse`]).
    pub fn label(self) -> String {
        match self {
            Self::Casp => "casp".to_string(),
            Self::Jbi(design) => format!("jbi_{}", design.as_str()),
        }
    }

    /// `appraisal_assessments.instrument` value (`casp` or `jbi`).
    pub fn instrument(self) -> &'static str {
        match self {
            Self::Casp => "casp",
            Self::Jbi(_) => "jbi",
        }
    }

    /// Official question wording, in checklist order.
    pub fn questions(self) -> Vec<String> {
        match self {
            Self::Casp => casp_questions(),
            Self::Jbi(design) => jbi_questions(design),
        }
    }
}

/// One study's completed CASP or JBI checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecklistAppraisal {
    /// Study identifier.
    pub study_id: String,
    /// Checklist that was used.
    pub tool: ChecklistTool,
    /// Answers in question order.
    pub answers: Vec<ChecklistAnswer>,
    /// Reviewer's overall decision (JBI only; always `None` for CASP).
    pub decision: Option<JbiDecision>,
}

impl ChecklistAppraisal {
    /// CASP screening rule: proceed only when questions 1 and 2 are both
    /// "yes". Returns `None` for JBI appraisals.
    pub fn casp_screening_pass(&self) -> Option<bool> {
        match self.tool {
            ChecklistTool::Casp => Some(
                self.answers.first().is_some_and(|a| a.is_yes())
                    && self.answers.get(1).is_some_and(|a| a.is_yes()),
            ),
            ChecklistTool::Jbi(_) => None,
        }
    }

    /// Overall label stored with the appraisal: the CASP screening outcome
    /// (`proceed` / `stop`) or the JBI decision label.
    pub fn overall_label(&self) -> String {
        match self.tool {
            ChecklistTool::Casp => {
                if self.casp_screening_pass() == Some(true) {
                    "proceed".to_string()
                } else {
                    "stop".to_string()
                }
            }
            ChecklistTool::Jbi(_) => self
                .decision
                .map_or_else(|| "undecided".to_string(), |d| d.as_str().to_string()),
        }
    }

    /// Number of "yes" answers.
    pub fn yes_count(&self) -> usize {
        self.answers.iter().filter(|a| a.is_yes()).count()
    }

    /// Number of "no" answers.
    pub fn no_count(&self) -> usize {
        self.answers
            .iter()
            .filter(|a| matches!(a, ChecklistAnswer::No))
            .count()
    }

    /// Number of indeterminate answers (JBI "unclear" or CASP "can't tell").
    pub fn unclear_count(&self) -> usize {
        self.answers
            .iter()
            .filter(|a| matches!(a, ChecklistAnswer::Unclear | ChecklistAnswer::CantTell))
            .count()
    }
}

/// Validate and build a checklist appraisal against its tool's template and
/// answer scale. CASP accepts Yes / No / Can't tell and carries no overall
/// decision; JBI accepts Yes / No / Unclear / Not applicable and requires
/// the reviewer's overall decision.
pub fn appraise_checklist(
    study_id: &str,
    tool: ChecklistTool,
    answers: Vec<ChecklistAnswer>,
    decision: Option<JbiDecision>,
) -> SlrResult<ChecklistAppraisal> {
    if study_id.trim().is_empty() {
        return invalid("study_id is required");
    }
    let expected = tool.questions().len();
    if answers.len() != expected {
        return invalid(format!(
            "study {study_id}: expected {expected} answers for {}, got {}",
            tool.label(),
            answers.len()
        ));
    }
    match tool {
        ChecklistTool::Casp => {
            if decision.is_some() {
                return invalid(
                    "CASP appraisal has no overall decision; questions 1-2 are the screening rule",
                );
            }
            if answers
                .iter()
                .any(|a| matches!(a, ChecklistAnswer::Unclear | ChecklistAnswer::NotApplicable))
            {
                return invalid("CASP answers must be yes, no, or cant_tell");
            }
        }
        ChecklistTool::Jbi(_) => {
            if decision.is_none() {
                return invalid(
                    "JBI appraisal requires an overall decision (include, exclude, or seek_further_info)",
                );
            }
            if answers
                .iter()
                .any(|a| matches!(a, ChecklistAnswer::CantTell))
            {
                return invalid("JBI answers must be yes, no, unclear, or not_applicable");
            }
        }
    }
    Ok(ChecklistAppraisal {
        study_id: study_id.to_string(),
        tool,
        answers,
        decision,
    })
}

/// Checklist summary chart: per question, the share of Yes / No /
/// Unclear-or-Can't-tell / Not-applicable answers across studies.
/// All appraisals must use the same tool.
pub fn checklist_summary_svg(appraisals: &[ChecklistAppraisal]) -> SlrResult<String> {
    let Some(first) = appraisals.first() else {
        return invalid("checklist summary needs at least one appraisal");
    };
    if appraisals.iter().any(|a| a.tool != first.tool) {
        return invalid("checklist summary needs appraisals from one tool only");
    }
    let questions = first.tool.questions();
    if appraisals
        .iter()
        .any(|a| a.answers.len() != questions.len())
    {
        return invalid("checklist appraisal answer count does not match its template");
    }
    let bar_w = 520.0;
    let width = 460.0 + bar_w + 40.0;
    let height = 60.0 + 44.0 * questions.len() as f64;
    let mut doc = SvgDoc::new(width, height)?;
    doc.rect(0.0, 0.0, width, height, "#ffffff")?;
    let n = appraisals.len() as f64;
    // Segment key: JBI "unclear" and CASP "can't tell" share one segment.
    fn segment_of(answer: ChecklistAnswer) -> ChecklistAnswer {
        match answer {
            ChecklistAnswer::Unclear | ChecklistAnswer::CantTell => ChecklistAnswer::Unclear,
            other => other,
        }
    }
    for (i, question) in questions.iter().enumerate() {
        let y = 50.0 + 44.0 * i as f64;
        doc.text(
            10.0,
            y + 18.0,
            &truncate(&format!("Q{}: {question}", i + 1), 58),
        )?;
        let mut x = 460.0;
        for kind in [
            ChecklistAnswer::Yes,
            ChecklistAnswer::No,
            ChecklistAnswer::Unclear,
            ChecklistAnswer::NotApplicable,
        ] {
            let count = appraisals
                .iter()
                .filter(|a| segment_of(a.answers[i]) == kind)
                .count() as f64;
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
        assert!(casp_domains()[0].contains("clear statement of the aims"));
        assert!(jbi_domains(JbiDesign::Cohort)[0].contains("two groups similar"));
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

    #[test]
    fn casp_questions_use_official_wording() {
        let q = casp_questions();
        assert_eq!(q.len(), 10);
        assert!(q[0].contains("clear statement of the aims"));
        assert!(q[1].contains("qualitative methodology appropriate"));
        assert!(q[3].contains("recruitment strategy appropriate"));
        assert!(q[5].contains("relationship between researcher and participants"));
        assert!(q[9].contains("How valuable is the research"));
    }

    #[test]
    fn jbi_questions_use_official_wording() {
        let cross = jbi_questions(JbiDesign::CrossSectional);
        assert_eq!(cross.len(), 8);
        assert!(cross[0].contains("inclusion in the sample clearly defined"));
        assert!(cross[4].contains("confounding factors identified"));
        let cohort = jbi_questions(JbiDesign::Cohort);
        assert_eq!(cohort.len(), 11);
        assert!(cohort[0].contains("two groups similar"));
        assert!(cohort[10].contains("appropriate statistical analysis"));
        let qual = jbi_questions(JbiDesign::Qualitative);
        assert_eq!(qual.len(), 10);
        assert!(qual[0].contains("congruity between the stated philosophical perspective"));
        assert!(qual[5].contains("culturally or theoretically"));
        assert!(qual[9].contains("flow from the analysis"));
    }

    #[test]
    fn checklist_answer_and_tool_labels_roundtrip() {
        for a in [
            ChecklistAnswer::Yes,
            ChecklistAnswer::No,
            ChecklistAnswer::Unclear,
            ChecklistAnswer::CantTell,
            ChecklistAnswer::NotApplicable,
        ] {
            assert_eq!(ChecklistAnswer::parse(a.as_str()).expect("roundtrip"), a);
        }
        assert!(ChecklistAnswer::parse("maybe").is_err());
        assert!(ChecklistAnswer::Yes.is_yes() && !ChecklistAnswer::No.is_yes());
        for tool in [
            ChecklistTool::Casp,
            ChecklistTool::Jbi(JbiDesign::CrossSectional),
            ChecklistTool::Jbi(JbiDesign::Cohort),
            ChecklistTool::Jbi(JbiDesign::Qualitative),
        ] {
            assert_eq!(
                ChecklistTool::parse(&tool.label()).expect("roundtrip"),
                tool
            );
            let expected = match tool {
                ChecklistTool::Casp => 10,
                ChecklistTool::Jbi(d) => d.item_count(),
            };
            assert_eq!(tool.questions().len(), expected);
        }
        assert_eq!(ChecklistTool::Casp.instrument(), "casp");
        assert_eq!(ChecklistTool::Jbi(JbiDesign::Cohort).instrument(), "jbi");
        assert_eq!(
            JbiDesign::parse("cohort").expect("cohort"),
            JbiDesign::Cohort
        );
        assert!(JbiDesign::parse("rct").is_err());
        assert_eq!(
            JbiDecision::parse("seek_further_info").expect("decision"),
            JbiDecision::SeekFurtherInfo
        );
        assert!(JbiDecision::parse("maybe").is_err());
    }

    #[test]
    fn appraise_checklist_validates_scale_screening_and_decision() {
        use ChecklistAnswer::*;
        let casp_ok = appraise_checklist(
            "s1",
            ChecklistTool::Casp,
            vec![Yes, Yes, No, Yes, Yes, CantTell, Yes, Yes, No, Yes],
            None,
        )
        .expect("valid CASP");
        assert_eq!(casp_ok.casp_screening_pass(), Some(true));
        assert_eq!(casp_ok.overall_label(), "proceed");
        assert_eq!(casp_ok.yes_count(), 7);
        assert_eq!(casp_ok.no_count(), 2);
        assert_eq!(casp_ok.unclear_count(), 1);

        let casp_stop = appraise_checklist(
            "s2",
            ChecklistTool::Casp,
            vec![No, Yes, Yes, Yes, Yes, Yes, Yes, Yes, Yes, Yes],
            None,
        )
        .expect("valid CASP stop");
        assert_eq!(casp_stop.casp_screening_pass(), Some(false));
        assert_eq!(casp_stop.overall_label(), "stop");

        // CASP scale rejects JBI-only answers and any overall decision.
        assert!(
            appraise_checklist(
                "s3",
                ChecklistTool::Casp,
                vec![Yes; 9].into_iter().chain([NotApplicable]).collect(),
                None,
            )
            .is_err()
        );
        assert!(
            appraise_checklist(
                "s3",
                ChecklistTool::Casp,
                vec![Yes; 10],
                Some(JbiDecision::Include),
            )
            .is_err()
        );
        // Wrong answer count and empty study id are rejected.
        assert!(appraise_checklist("s3", ChecklistTool::Casp, vec![Yes; 9], None).is_err());
        assert!(appraise_checklist(" ", ChecklistTool::Casp, vec![Yes; 10], None).is_err());

        // JBI requires the reviewer's decision and rejects cant_tell.
        let jbi = appraise_checklist(
            "s4",
            ChecklistTool::Jbi(JbiDesign::Cohort),
            vec![Yes; 11],
            Some(JbiDecision::Include),
        )
        .expect("valid JBI");
        assert_eq!(jbi.casp_screening_pass(), None);
        assert_eq!(jbi.overall_label(), "include");
        assert!(
            appraise_checklist(
                "s4",
                ChecklistTool::Jbi(JbiDesign::Cohort),
                vec![Yes; 11],
                None,
            )
            .is_err()
        );
        assert!(
            appraise_checklist(
                "s4",
                ChecklistTool::Jbi(JbiDesign::Cohort),
                vec![Yes; 10].into_iter().chain([CantTell]).collect(),
                Some(JbiDecision::Include),
            )
            .is_err()
        );
    }

    #[test]
    fn checklist_summary_svg_renders_and_validates() {
        use ChecklistAnswer::*;
        let a1 = appraise_checklist("a", ChecklistTool::Casp, vec![Yes; 10], None).expect("a1");
        let a2 = appraise_checklist("b", ChecklistTool::Casp, vec![No; 10], None).expect("a2");
        let svg = checklist_summary_svg(&[a1.clone(), a2]).expect("svg");
        assert!(svg.contains("<rect"));
        assert!(svg.contains("50%"));
        assert!(checklist_summary_svg(&[]).is_err());
        let jbi = appraise_checklist(
            "c",
            ChecklistTool::Jbi(JbiDesign::Qualitative),
            vec![Yes; 10],
            Some(JbiDecision::Exclude),
        )
        .expect("jbi");
        assert!(checklist_summary_svg(&[a1, jbi]).is_err());
    }
}
