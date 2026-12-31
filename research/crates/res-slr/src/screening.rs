//! T2-01 / T2-05: screening decisions with a validated state machine and a
//! transactional audit log (every change = one SQLite transaction).
//!
//! Concurrency model (Bagian 27, closes the §14.6 audit note): single-writer
//! by construction. [`set_screening_decision`] takes `&mut Connection` and
//! `&mut ScreeningState`, so hosts must serialize writers (e.g. one lock
//! around the screening workspace). The per-call transaction guarantees
//! decision+audit atomicity, and SQLite locking rejects a second writer
//! instead of corrupting state. Multi-process concurrent screening is
//! deliberately out of scope for this API; the evidence suite exercises the
//! sequential contract (repeated decisions, cascade delete, rollback).

use crate::{SlrResult, invalid};
use rusqlite::{Connection, params};
use std::collections::{BTreeMap, BTreeSet};

/// Screening stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// Title and abstract screening.
    TitleAbstract,
    /// Full-text screening (T2-05).
    FullText,
}

impl Stage {
    /// Database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::TitleAbstract => "title_abstract",
            Stage::FullText => "full_text",
        }
    }

    /// Parse the database representation.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "title_abstract" => Ok(Stage::TitleAbstract),
            "full_text" => Ok(Stage::FullText),
            other => invalid(format!("unknown stage '{other}'")),
        }
    }
}

/// Screening decision status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Implicit default; never stored explicitly.
    Unscreened,
    /// Record passes this stage.
    Include,
    /// Undecided; needs discussion.
    Maybe,
    /// Record fails this stage (needs a reason code).
    Exclude,
    /// Full text could not be retrieved (full-text stage only).
    NotRetrieved,
}

impl Decision {
    /// Database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Unscreened => "unscreened",
            Decision::Include => "include",
            Decision::Maybe => "maybe",
            Decision::Exclude => "exclude",
            Decision::NotRetrieved => "not_retrieved",
        }
    }

    /// Parse the database representation.
    pub fn parse(text: &str) -> SlrResult<Self> {
        match text {
            "unscreened" => Ok(Decision::Unscreened),
            "include" => Ok(Decision::Include),
            "maybe" => Ok(Decision::Maybe),
            "exclude" => Ok(Decision::Exclude),
            "not_retrieved" => Ok(Decision::NotRetrieved),
            other => invalid(format!("unknown decision '{other}'")),
        }
    }
}

/// A requested decision change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionInput {
    /// Paper identifier (`res_papers.id`).
    pub paper_id: String,
    /// Reviewer identifier (`primary`, `consensus`, or a reviewer id).
    pub reviewer_id: String,
    /// Stage the decision belongs to.
    pub stage: Stage,
    /// New decision.
    pub decision: Decision,
    /// Exclusion reason code (kept only for `Exclude`).
    pub reason_code: Option<String>,
    /// Free-text note.
    pub note: Option<String>,
    /// Change timestamp (Unix ms).
    pub changed_at_ms: i64,
}

/// One row of the audit trail (`screening_audit_log`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// Paper identifier.
    pub paper_id: String,
    /// Reviewer identifier.
    pub reviewer_id: String,
    /// Stage.
    pub stage: Stage,
    /// Previous decision, `None` for the first explicit decision.
    pub old_decision: Option<Decision>,
    /// New decision.
    pub new_decision: Decision,
    /// Stored reason code.
    pub reason_code: Option<String>,
    /// Stored note.
    pub note: Option<String>,
    /// Change timestamp (Unix ms).
    pub changed_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stored {
    decision: Decision,
}

/// In-memory screening state with validation rules.
#[derive(Debug, Clone, Default)]
pub struct ScreeningState {
    decisions: BTreeMap<(String, String, Stage), Stored>,
    reasons: BTreeMap<Stage, BTreeSet<String>>,
    require_reason_on_exclude: bool,
}

impl ScreeningState {
    /// Create an empty state. `require_reason_on_exclude` mirrors the project setting.
    pub fn new(require_reason_on_exclude: bool) -> Self {
        Self {
            require_reason_on_exclude,
            ..Self::default()
        }
    }

    /// Register an exclusion reason. `stage` is `title_abstract`, `full_text` or `both`
    /// (the `exclusion_reasons` table semantics).
    pub fn register_reason(&mut self, stage: &str, code: &str) -> SlrResult<()> {
        if code.trim().is_empty() {
            return invalid("reason code must not be empty");
        }
        let stages: &[Stage] = match stage {
            "title_abstract" => &[Stage::TitleAbstract],
            "full_text" => &[Stage::FullText],
            "both" => &[Stage::TitleAbstract, Stage::FullText],
            other => return invalid(format!("unknown reason stage '{other}'")),
        };
        for s in stages {
            self.reasons.entry(*s).or_default().insert(code.to_string());
        }
        Ok(())
    }

    /// Current decision for a paper, reviewer and stage.
    pub fn decision(&self, paper_id: &str, reviewer_id: &str, stage: Stage) -> Option<Decision> {
        self.decisions
            .get(&(paper_id.to_string(), reviewer_id.to_string(), stage))
            .map(|s| s.decision)
    }

    fn validate(&self, input: &DecisionInput) -> SlrResult<Option<Decision>> {
        if input.paper_id.trim().is_empty() || input.reviewer_id.trim().is_empty() {
            return invalid("paper_id and reviewer_id are required");
        }
        match (input.stage, input.decision) {
            (_, Decision::Unscreened) => {
                return invalid("'unscreened' is the implicit default and cannot be set");
            }
            (Stage::TitleAbstract, Decision::NotRetrieved) => {
                return invalid("'not_retrieved' applies only to the full_text stage");
            }
            (Stage::FullText, _)
                if self.decision(&input.paper_id, &input.reviewer_id, Stage::TitleAbstract)
                    != Some(Decision::Include) =>
            {
                return invalid(
                    "full-text decision requires an 'include' title/abstract decision by the same reviewer",
                );
            }
            _ => {}
        }
        if input.decision == Decision::Exclude {
            match input.reason_code.as_deref() {
                None if self.require_reason_on_exclude => {
                    return invalid("exclusion requires a reason_code");
                }
                Some(code) => {
                    let registered = self
                        .reasons
                        .get(&input.stage)
                        .is_some_and(|set| set.contains(code));
                    if !registered {
                        return invalid(format!(
                            "reason_code '{code}' is not registered for stage {}",
                            input.stage.as_str()
                        ));
                    }
                }
                None => {}
            }
        }
        Ok(self.decision(&input.paper_id, &input.reviewer_id, input.stage))
    }

    /// Validate and apply a decision in memory; returns the audit row it implies.
    pub fn apply(&mut self, input: DecisionInput) -> SlrResult<AuditEntry> {
        let old = self.validate(&input)?;
        let reason_code = if input.decision == Decision::Exclude {
            input.reason_code.clone()
        } else {
            None
        };
        let key = (
            input.paper_id.clone(),
            input.reviewer_id.clone(),
            input.stage,
        );
        self.decisions.insert(
            key,
            Stored {
                decision: input.decision,
            },
        );
        Ok(AuditEntry {
            paper_id: input.paper_id,
            reviewer_id: input.reviewer_id,
            stage: input.stage,
            old_decision: old,
            new_decision: input.decision,
            reason_code,
            note: input.note,
            changed_at_ms: input.changed_at_ms,
        })
    }
}

/// Apply a decision and persist it together with its audit row in ONE SQLite
/// transaction (T2-01). The in-memory state is only replaced after the commit
/// succeeds, so a failed write leaves both the database and `state` unchanged.
pub fn set_screening_decision(
    conn: &mut Connection,
    project_id: &str,
    state: &mut ScreeningState,
    input: DecisionInput,
) -> SlrResult<AuditEntry> {
    let mut candidate = state.clone();
    let audit = candidate.apply(input)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO screening_decisions \
         (project_id, paper_id, reviewer_id, stage, decision, reason_code, note, decided_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
         ON CONFLICT(project_id, paper_id, reviewer_id, stage) DO UPDATE SET \
         decision = excluded.decision, reason_code = excluded.reason_code, \
         note = excluded.note, decided_at_ms = excluded.decided_at_ms",
        params![
            project_id,
            audit.paper_id,
            audit.reviewer_id,
            audit.stage.as_str(),
            audit.new_decision.as_str(),
            audit.reason_code,
            audit.note,
            audit.changed_at_ms
        ],
    )?;
    tx.execute(
        "INSERT INTO screening_audit_log \
         (project_id, paper_id, reviewer_id, stage, old_decision, new_decision, \
          reason_code, note, changed_at_ms) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            project_id,
            audit.paper_id,
            audit.reviewer_id,
            audit.stage.as_str(),
            audit.old_decision.map(Decision::as_str),
            audit.new_decision.as_str(),
            audit.reason_code,
            audit.note,
            audit.changed_at_ms
        ],
    )?;
    tx.commit()?;
    *state = candidate;
    Ok(audit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_db() -> SlrResult<Connection> {
        let mut conn = res_db::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        res_db::migrate(&mut conn, 0)?;
        conn.execute(
            "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) VALUES ('p1','T',0,0)",
            [],
        )?;
        conn.execute(
            "INSERT INTO res_papers (id, project_id, source_db, title, imported_at_ms) \
             VALUES ('a1','p1','manual','Paper A',0)",
            [],
        )?;
        Ok(conn)
    }

    fn input(paper: &str, stage: Stage, decision: Decision, reason: Option<&str>) -> DecisionInput {
        DecisionInput {
            paper_id: paper.into(),
            reviewer_id: "primary".into(),
            stage,
            decision,
            reason_code: reason.map(str::to_string),
            note: None,
            changed_at_ms: 1,
        }
    }

    #[test]
    fn full_text_requires_title_abstract_include() -> SlrResult<()> {
        let mut state = ScreeningState::new(true);
        state.register_reason("both", "wrong_population")?;
        assert!(
            state
                .apply(input("a1", Stage::FullText, Decision::Include, None))
                .is_err()
        );
        state.apply(input("a1", Stage::TitleAbstract, Decision::Include, None))?;
        let audit = state.apply(input("a1", Stage::FullText, Decision::NotRetrieved, None))?;
        assert_eq!(audit.old_decision, None);
        Ok(())
    }

    #[test]
    fn exclusion_reasons_are_validated() -> SlrResult<()> {
        let mut state = ScreeningState::new(true);
        state.register_reason("title_abstract", "wrong_population")?;
        assert!(
            state
                .apply(input("a1", Stage::TitleAbstract, Decision::Exclude, None))
                .is_err()
        );
        assert!(
            state
                .apply(input(
                    "a1",
                    Stage::TitleAbstract,
                    Decision::Exclude,
                    Some("unknown_code")
                ))
                .is_err()
        );
        state.apply(input(
            "a1",
            Stage::TitleAbstract,
            Decision::Exclude,
            Some("wrong_population"),
        ))?;
        Ok(())
    }

    #[test]
    fn unscreened_and_stage_mismatch_are_rejected() {
        let mut state = ScreeningState::new(false);
        assert!(
            state
                .apply(input(
                    "a1",
                    Stage::TitleAbstract,
                    Decision::Unscreened,
                    None
                ))
                .is_err()
        );
        assert!(
            state
                .apply(input(
                    "a1",
                    Stage::TitleAbstract,
                    Decision::NotRetrieved,
                    None
                ))
                .is_err()
        );
    }

    #[test]
    fn persists_decision_and_audit_in_one_transaction() -> SlrResult<()> {
        let mut conn = seed_db()?;
        let mut state = ScreeningState::new(false);
        set_screening_decision(
            &mut conn,
            "p1",
            &mut state,
            input("a1", Stage::TitleAbstract, Decision::Maybe, None),
        )?;
        let second = set_screening_decision(
            &mut conn,
            "p1",
            &mut state,
            input("a1", Stage::TitleAbstract, Decision::Include, None),
        )?;
        assert_eq!(second.old_decision, Some(Decision::Maybe));
        let audit_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_audit_log", [], |r| r.get(0))?;
        let decision_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_decisions", [], |r| r.get(0))?;
        assert_eq!(audit_rows, 2);
        assert_eq!(decision_rows, 1);
        Ok(())
    }

    #[test]
    fn failed_write_rolls_back_and_keeps_state() -> SlrResult<()> {
        let mut conn = seed_db()?;
        let mut state = ScreeningState::new(false);
        let result = set_screening_decision(
            &mut conn,
            "p1",
            &mut state,
            input(
                "missing-paper",
                Stage::TitleAbstract,
                Decision::Include,
                None,
            ),
        );
        assert!(result.is_err());
        assert_eq!(
            state.decision("missing-paper", "primary", Stage::TitleAbstract),
            None
        );
        let audit_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_audit_log", [], |r| r.get(0))?;
        assert_eq!(audit_rows, 0);
        Ok(())
    }

    #[test]
    fn decision_for_unknown_paper_is_rejected_without_audit() -> SlrResult<()> {
        // §36.3 case 8: a reviewer decision naming a paper that does
        // not exist fails on the foreign key and writes no audit row.
        let mut conn = seed_db()?;
        let mut state = ScreeningState::new(false);
        let result = set_screening_decision(
            &mut conn,
            "ghost",
            &mut state,
            input("ghost", Stage::TitleAbstract, Decision::Include, None),
        );
        assert!(result.is_err(), "unknown paper must be rejected");
        let audit_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_audit_log", [], |r| r.get(0))?;
        assert_eq!(audit_rows, 0);
        Ok(())
    }

    #[test]
    fn repeated_decision_changes_keep_the_full_audit_trail() -> SlrResult<()> {
        // §36.3 case 10: the same reviewer flips the same paper
        // repeatedly; every change is audited and the chain of
        // old_decision values is exact.
        let mut conn = seed_db()?;
        let mut state = ScreeningState::new(false);
        let set = |conn: &mut Connection,
                   state: &mut ScreeningState,
                   decision: Decision|
         -> SlrResult<AuditEntry> {
            set_screening_decision(
                conn,
                "p1",
                state,
                input("a1", Stage::TitleAbstract, decision, None),
            )
        };
        set(&mut conn, &mut state, Decision::Include)?;
        let second = set(&mut conn, &mut state, Decision::Exclude)?;
        let third = set(&mut conn, &mut state, Decision::Maybe)?;
        let fourth = set(&mut conn, &mut state, Decision::Include)?;
        assert_eq!(second.old_decision, Some(Decision::Include));
        assert_eq!(third.old_decision, Some(Decision::Exclude));
        assert_eq!(fourth.old_decision, Some(Decision::Maybe));
        let audit_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_audit_log", [], |r| r.get(0))?;
        let decision_rows: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_decisions", [], |r| r.get(0))?;
        assert_eq!(audit_rows, 4);
        assert_eq!(decision_rows, 1);
        Ok(())
    }

    #[test]
    fn deleting_project_mid_screening_cascades_and_blocks_further_decisions() -> SlrResult<()> {
        // §36.3 case 12 (sequential interleaving; the workspace has no
        // concurrency harness): screening starts, the project is deleted,
        // its decisions cascade away and later decisions fail instead of
        // resurrecting rows.
        let mut conn = seed_db()?;
        let mut state = ScreeningState::new(false);
        set_screening_decision(
            &mut conn,
            "p1",
            &mut state,
            input("a1", Stage::TitleAbstract, Decision::Include, None),
        )?;
        conn.execute("DELETE FROM res_projects WHERE id = 'p1'", [])?;
        let decisions: i64 =
            conn.query_row("SELECT COUNT(*) FROM screening_decisions", [], |r| r.get(0))?;
        assert_eq!(decisions, 0, "decisions cascade with the project");
        let result = set_screening_decision(
            &mut conn,
            "p1",
            &mut state,
            input("a1", Stage::TitleAbstract, Decision::Exclude, None),
        );
        assert!(
            result.is_err(),
            "decisions cannot resurrect a deleted project"
        );
        Ok(())
    }
}
