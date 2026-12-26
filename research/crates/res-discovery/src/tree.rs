//! T1-05 drill-down and collapse over the direct citation DAG, plus the
//! vertical chronological SVG (oldest paper at the top).
//!
//! The DAG is `citing → cited` (see [`crate::build_citation_dag`]). A view starts
//! at the focus paper, or at every source (paper not cited inside the DAG).
//! Collapsing a branch keeps the paper visible but hides what lies below it.

use crate::{Adjacency, DiscoveryError, DiscoveryResult, IdSet, PaperId};
use res_svg::SvgDoc;
use std::collections::BTreeMap;

/// Largest number of visible nodes the vertical SVG will draw.
pub const MAX_TREE_NODES: usize = 500;
/// Largest publication-year span the vertical SVG will draw.
pub const MAX_YEAR_SPAN: i32 = 300;

/// Interactive view state: the drilled-into focus and the collapsed branches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrillState {
    focus: Option<PaperId>,
    collapsed: IdSet,
}

impl DrillState {
    /// The paper the view is drilled into, when any.
    pub fn focus(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// True when the branch below `paper` is collapsed.
    pub fn is_collapsed(&self, paper: &str) -> bool {
        self.collapsed.contains(paper)
    }

    /// Make `cluster` the root of the view and expand it.
    pub fn drill_down(&mut self, cluster: &str) {
        self.focus = Some(cluster.to_string());
        self.collapsed.remove(cluster);
    }

    /// Hide everything below `paper`. The paper itself stays visible.
    pub fn collapse_branch(&mut self, paper: &str) {
        self.collapsed.insert(paper.to_string());
    }

    /// Re-expand `paper` so its children are shown again.
    pub fn expand_branch(&mut self, paper: &str) {
        self.collapsed.remove(paper);
    }

    /// Return to the full view with every source as a root.
    pub fn clear_focus(&mut self) {
        self.focus = None;
    }
}

fn bad<T>(message: impl Into<String>) -> DiscoveryResult<T> {
    Err(DiscoveryError::InvalidInput(message.into()))
}

fn svg_err(e: res_svg::SvgError) -> DiscoveryError {
    DiscoveryError::InvalidInput(format!("svg: {e}"))
}

/// Papers visible under `state`.
///
/// Walks `dag` from the focus, or from every source when there is no focus.
/// A collapsed paper is included but its children are not walked. Cycles are
/// tolerated, though a valid DAG has none.
pub fn visible_nodes(dag: &Adjacency, state: &DrillState) -> IdSet {
    let roots: Vec<PaperId> = match state.focus() {
        Some(focus) => vec![focus.to_string()],
        None => {
            let mut cited: IdSet = IdSet::new();
            for children in dag.values() {
                cited.extend(children.iter().cloned());
            }
            dag.keys()
                .filter(|paper| !cited.contains(paper.as_str()))
                .cloned()
                .collect()
        }
    };
    let mut seen: IdSet = IdSet::new();
    let mut stack = roots;
    while let Some(node) = stack.pop() {
        if !seen.insert(node.clone()) {
            continue;
        }
        if state.is_collapsed(&node) {
            continue;
        }
        if let Some(children) = dag.get(&node) {
            stack.extend(children.iter().cloned());
        }
    }
    seen
}

/// Vertical chronological SVG of the visible part of the DAG.
///
/// Each row is a publication year (oldest at the top). Papers of the same year
/// share a row and are spread horizontally in identifier order. Lines run from
/// citing to cited paper. Collapsed papers get an orange ring. Every visible
/// paper needs an entry in `years`.
pub fn vertical_svg(
    dag: &Adjacency,
    years: &BTreeMap<PaperId, i32>,
    state: &DrillState,
    title: &str,
) -> DiscoveryResult<String> {
    let visible = visible_nodes(dag, state);
    if visible.is_empty() {
        return bad("nothing visible to draw");
    }
    if visible.len() > MAX_TREE_NODES {
        return bad("too many nodes to draw");
    }
    let mut placed: Vec<(&str, i32)> = Vec::with_capacity(visible.len());
    for id in &visible {
        match years.get(id) {
            Some(&year) => placed.push((id.as_str(), year)),
            None => return bad(format!("missing year for {id}")),
        }
    }
    let ymin = placed.iter().map(|p| p.1).min().unwrap_or(0);
    let ymax = placed.iter().map(|p| p.1).max().unwrap_or(0);
    if ymax - ymin > MAX_YEAR_SPAN {
        return bad("year span too large");
    }

    const X0: f64 = 40.0;
    const Y0: f64 = 80.0;
    const LANE_W: f64 = 110.0;
    const ROW_H: f64 = 56.0;

    let mut lanes: BTreeMap<i32, Vec<&str>> = BTreeMap::new();
    for (id, year) in &placed {
        lanes.entry(*year).or_default().push(*id);
    }
    let widest = lanes.values().map(Vec::len).max().unwrap_or(1).max(1);
    let width = (X0 * 2.0 + widest as f64 * LANE_W).max(400.0);
    let height = Y0 + f64::from(ymax - ymin) * ROW_H + 80.0;

    let mut pos: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for (year, members) in &lanes {
        let y = Y0 + f64::from(year - ymin) * ROW_H;
        for (idx, id) in members.iter().enumerate() {
            let x = X0 + (idx as f64 + 0.5) * LANE_W;
            pos.insert(*id, (x, y));
        }
    }

    let mut doc = SvgDoc::new(width, height).map_err(svg_err)?;
    doc.rect(0.0, 0.0, width, height, "#ffffff")
        .map_err(svg_err)?;
    doc.text(20.0, 36.0, title).map_err(svg_err)?;
    for (citing, cited_set) in dag {
        let Some(&(x1, y1)) = pos.get(citing.as_str()) else {
            continue;
        };
        for cited in cited_set {
            if let Some(&(x2, y2)) = pos.get(cited.as_str()) {
                doc.line(x1, y1, x2, y2, "#999999").map_err(svg_err)?;
            }
        }
    }
    for (id, &(x, y)) in &pos {
        if state.is_collapsed(id) {
            doc.circle(x, y, 9.0, "#D55E00").map_err(svg_err)?;
            doc.circle(x, y, 6.0, "#56B4E9").map_err(svg_err)?;
        } else {
            doc.circle(x, y, 6.0, "#0072B2").map_err(svg_err)?;
        }
        doc.text_sized(x + 10.0, y + 4.0, 10.0, id)
            .map_err(svg_err)?;
    }
    doc.text(
        X0,
        height - 20.0,
        "Vertical axis = publication year (oldest at top). Lines run citing to cited. Orange ring = collapsed branch.",
    )
    .map_err(svg_err)?;
    Ok(doc.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cites B and D; B cites C.
    fn dag() -> Adjacency {
        let mut adj: Adjacency = BTreeMap::new();
        adj.entry("A".into())
            .or_default()
            .extend(["B".to_string(), "D".to_string()]);
        adj.entry("B".into()).or_default().insert("C".into());
        adj
    }

    fn years() -> BTreeMap<PaperId, i32> {
        [("A", 2020), ("B", 2018), ("C", 2015), ("D", 2019)]
            .into_iter()
            .map(|(id, y)| (id.to_string(), y))
            .collect()
    }

    fn ids(set: &IdSet) -> Vec<&str> {
        set.iter().map(String::as_str).collect()
    }

    #[test]
    fn full_view_starts_from_the_source_paper() {
        let state = DrillState::default();
        assert_eq!(ids(&visible_nodes(&dag(), &state)), ["A", "B", "C", "D"]);
    }

    #[test]
    fn collapsing_hides_the_branch_below() {
        let mut state = DrillState::default();
        state.collapse_branch("B");
        assert_eq!(ids(&visible_nodes(&dag(), &state)), ["A", "B", "D"]);
        state.expand_branch("B");
        assert_eq!(ids(&visible_nodes(&dag(), &state)), ["A", "B", "C", "D"]);
    }

    #[test]
    fn drill_down_makes_the_cluster_the_root() {
        let mut state = DrillState::default();
        state.collapse_branch("B");
        state.drill_down("B");
        assert_eq!(state.focus(), Some("B"));
        assert!(!state.is_collapsed("B"));
        assert_eq!(ids(&visible_nodes(&dag(), &state)), ["B", "C"]);
        state.clear_focus();
        assert_eq!(state.focus(), None);
    }

    #[test]
    fn vertical_svg_draws_visible_nodes_and_checks_years() -> DiscoveryResult<()> {
        let mut state = DrillState::default();
        let svg = vertical_svg(&dag(), &years(), &state, "Tree")?;
        assert_eq!(svg.matches("<circle").count(), 4);
        state.collapse_branch("B");
        let collapsed = vertical_svg(&dag(), &years(), &state, "Tree")?;
        assert_eq!(collapsed.matches("<circle").count(), 5);
        let mut partial = years();
        partial.remove("D");
        assert!(vertical_svg(&dag(), &partial, &DrillState::default(), "t").is_err());
        Ok(())
    }
}
