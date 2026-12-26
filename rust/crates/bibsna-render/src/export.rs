//! Graph exporters: GEXF, GraphML, GML, Pajek `.net`, edge CSV, and
//! VOSviewer JSON/`.map`. See `docs/formats.md`. All output is deterministic
//! (graph order preserved).

use crate::error::{RenderError, Result};
use crate::svg::escape_xml;
use bibsna_model::{AttrValue, CancellationToken, Graph, GraphNode};
use std::collections::{BTreeMap, BTreeSet};

/// Supported graph export formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphExportFormat {
    Gexf,
    Graphml,
    Gml,
    Pajek,
    EdgeCsv,
    VosJson,
}

impl GraphExportFormat {
    /// File extension without a dot.
    pub fn extension(&self) -> &'static str {
        match self {
            GraphExportFormat::Gexf => "gexf",
            GraphExportFormat::Graphml => "graphml",
            GraphExportFormat::Gml => "gml",
            GraphExportFormat::Pajek => "net",
            GraphExportFormat::EdgeCsv => "csv",
            GraphExportFormat::VosJson => "json",
        }
    }
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    if v.fract() == 0.0 && v.abs() < 1.0e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.6}");
        let trimmed = s.trim_end_matches('0').trim_end_matches('.');
        if trimmed.is_empty() || trimmed == "-" {
            "0".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn gml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

fn pajek_label(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push('\''),
            '\n' | '\r' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

fn incident_strength(graph: &Graph, node_id: &str) -> f64 {
    let mut sum = 0.0f64;
    for e in &graph.edges {
        if e.source == node_id {
            sum += e.weight;
        }
        if e.target == node_id && e.target != e.source {
            sum += e.weight;
        }
    }
    sum
}

/// Compute incident strengths in one edge pass for the `.map` writer. The
/// per-node addition order remains graph edge order, matching the legacy
/// VOS JSON helper above.
fn incident_strengths(graph: &Graph, token: &CancellationToken) -> Result<BTreeMap<String, f64>> {
    check_vos_map_cancellation(token)?;
    let mut strengths = BTreeMap::new();
    for (index, edge) in graph.edges.iter().enumerate() {
        if index % 256 == 0 {
            check_vos_map_cancellation(token)?;
        }
        *strengths.entry(edge.source.clone()).or_insert(0.0) += edge.weight;
        if edge.target != edge.source {
            *strengths.entry(edge.target.clone()).or_insert(0.0) += edge.weight;
        }
    }
    check_vos_map_cancellation(token)?;
    Ok(strengths)
}

fn export_gexf(graph: &Graph) -> String {
    let edge_type = if graph.directed {
        "directed"
    } else {
        "undirected"
    };
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<gexf xmlns=\"http://www.gexf.net/1.2draft\" version=\"1.2\">\n");
    out.push_str(&format!(
        "<graph mode=\"static\" defaultedgetype=\"{edge_type}\">\n"
    ));
    out.push_str("<nodes>\n");
    for n in &graph.nodes {
        out.push_str(&format!(
            "<node id=\"{}\" label=\"{}\"/>\n",
            escape_xml(&n.id),
            escape_xml(&n.label)
        ));
    }
    out.push_str("</nodes>\n<edges>\n");
    for (i, e) in graph.edges.iter().enumerate() {
        out.push_str(&format!(
            "<edge id=\"{}\" source=\"{}\" target=\"{}\" weight=\"{}\"/>\n",
            i,
            escape_xml(&e.source),
            escape_xml(&e.target),
            fmt_num(e.weight)
        ));
    }
    out.push_str("</edges>\n</graph>\n</gexf>\n");
    out
}

fn export_graphml(graph: &Graph) -> String {
    let edge_type = if graph.directed {
        "directed"
    } else {
        "undirected"
    };
    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str("<graphml xmlns=\"http://graphml.graphdrawing.org/xmlns\">\n");
    out.push_str("<key id=\"label\" for=\"node\" attr.name=\"label\" attr.type=\"string\"/>\n");
    out.push_str("<key id=\"w\" for=\"edge\" attr.name=\"weight\" attr.type=\"double\"/>\n");
    out.push_str(&format!("<graph edgedefault=\"{edge_type}\">\n"));
    for n in &graph.nodes {
        out.push_str(&format!(
            "<node id=\"{}\"><data key=\"label\">{}</data></node>\n",
            escape_xml(&n.id),
            escape_xml(&n.label)
        ));
    }
    for e in &graph.edges {
        out.push_str(&format!(
            "<edge source=\"{}\" target=\"{}\"><data key=\"w\">{}</data></edge>\n",
            escape_xml(&e.source),
            escape_xml(&e.target),
            fmt_num(e.weight)
        ));
    }
    out.push_str("</graph>\n</graphml>\n");
    out
}

fn export_gml(graph: &Graph) -> String {
    let index = graph.index_map();
    let mut out = String::new();
    out.push_str("graph [\n");
    out.push_str(&format!(
        "  directed {}\n",
        if graph.directed { 1 } else { 0 }
    ));
    for (i, n) in graph.nodes.iter().enumerate() {
        out.push_str("  node [\n");
        out.push_str(&format!("    id {i}\n"));
        out.push_str(&format!("    label \"{}\"\n", gml_escape(&n.label)));
        out.push_str("  ]\n");
    }
    for e in &graph.edges {
        let (Some(&u), Some(&v)) = (index.get(&e.source), index.get(&e.target)) else {
            continue;
        };
        out.push_str("  edge [\n");
        out.push_str(&format!("    source {u}\n"));
        out.push_str(&format!("    target {v}\n"));
        out.push_str(&format!("    weight {}\n", fmt_num(e.weight)));
        out.push_str("  ]\n");
    }
    out.push_str("]\n");
    out
}

fn export_pajek(graph: &Graph) -> String {
    let index = graph.index_map();
    let mut out = String::new();
    out.push_str(&format!("*Vertices {}\n", graph.nodes.len()));
    for (i, n) in graph.nodes.iter().enumerate() {
        let x = n.attributes.get("x").and_then(|a| a.as_number());
        let y = n.attributes.get("y").and_then(|a| a.as_number());
        match (x, y) {
            (Some(xv), Some(yv)) => out.push_str(&format!(
                "{} \"{}\" {} {}\n",
                i + 1,
                pajek_label(&n.label),
                fmt_num(xv),
                fmt_num(yv)
            )),
            _ => out.push_str(&format!("{} \"{}\"\n", i + 1, pajek_label(&n.label))),
        }
    }
    out.push_str(if graph.directed {
        "*Arcs\n"
    } else {
        "*Edges\n"
    });
    for e in &graph.edges {
        let (Some(&u), Some(&v)) = (index.get(&e.source), index.get(&e.target)) else {
            continue;
        };
        out.push_str(&format!("{} {} {}\n", u + 1, v + 1, fmt_num(e.weight)));
    }
    out
}

fn export_edge_csv(graph: &Graph) -> String {
    let mut out = String::from("source,target,weight\n");
    for e in &graph.edges {
        out.push_str(&format!(
            "{},{},{}\n",
            csv_escape(&e.source),
            csv_escape(&e.target),
            fmt_num(e.weight)
        ));
    }
    out
}

const VOS_MAP_STANDARD_COLUMNS: [&str; 6] = ["id", "label", "x", "y", "cluster", "weight"];

fn validate_vos_map_text(value: &str, field: &str) -> Result<()> {
    if value.contains('\t') || value.contains('\n') || value.contains('\r') {
        return Err(RenderError::InvalidInput(format!(
            "VOSviewer .map {field} contains a tab or newline"
        )));
    }
    Ok(())
}

fn vos_map_number(value: f64, field: &str) -> Result<String> {
    if !value.is_finite() {
        return Err(RenderError::InvalidInput(format!(
            "VOSviewer .map {field} must be finite"
        )));
    }
    Ok(fmt_num(value))
}

fn vos_map_attribute_number(node: &GraphNode, key: &str) -> Result<Option<f64>> {
    let Some(value) = node.attributes.get(key) else {
        return Ok(None);
    };
    match value.as_number() {
        Some(number) if number.is_finite() => Ok(Some(number)),
        _ => Err(RenderError::InvalidInput(format!(
            "VOSviewer .map attribute '{key}' must be a finite number"
        ))),
    }
}

fn check_vos_map_cancellation(token: &CancellationToken) -> Result<()> {
    token.check().map_err(|error| match error {
        bibsna_model::ModelError::Cancelled => RenderError::Cancelled,
        other => RenderError::from(other),
    })
}

fn collect_vos_map_columns(graph: &Graph) -> Result<Vec<String>> {
    let mut columns = BTreeSet::new();
    let mut normalized_columns: BTreeSet<String> = VOS_MAP_STANDARD_COLUMNS
        .iter()
        .map(|column| (*column).to_string())
        .collect();
    for node in &graph.nodes {
        for column in node.attributes.keys() {
            if VOS_MAP_STANDARD_COLUMNS.contains(&column.as_str()) || columns.contains(column) {
                continue;
            }
            validate_vos_map_text(column, "attribute name")?;
            let normalized = column.trim().to_ascii_lowercase();
            if normalized.is_empty()
                || column.trim() != column
                || !normalized_columns.insert(normalized.clone())
            {
                return Err(RenderError::InvalidInput(format!(
                    "VOSviewer .map attribute name '{column}' is empty, ambiguous, or reserved"
                )));
            }
            columns.insert(column.clone());
        }
    }
    Ok(columns.into_iter().collect())
}

/// Export the node items of a graph as a VOSviewer `.map` document.
///
/// The writer uses numeric `x`, `y`, `cluster`, and `weight` node attributes
/// when present. Missing weights are computed as incident edge strength. The
/// format stores items only; edges remain available through VOSviewer JSON or
/// Pajek `.net` export.
pub fn export_vosviewer_map(graph: &Graph) -> Result<String> {
    export_vosviewer_map_with_layout(graph, None, None)
}

/// Export VOSviewer `.map` items with optional analysis layout and clusters.
/// Explicit positions/clusters override the corresponding node attributes and
/// must be aligned with `graph.nodes`.
pub fn export_vosviewer_map_with_layout(
    graph: &Graph,
    positions: Option<&[(f64, f64)]>,
    clusters: Option<&[u32]>,
) -> Result<String> {
    export_vosviewer_map_cancellable(graph, positions, clusters, &CancellationToken::new())
}

/// Cancellable VOSviewer `.map` export. Cancellation is checked at the entry,
/// at bounded node strides, and before returning the completed document.
pub fn export_vosviewer_map_cancellable(
    graph: &Graph,
    positions: Option<&[(f64, f64)]>,
    clusters: Option<&[u32]>,
    token: &CancellationToken,
) -> Result<String> {
    check_vos_map_cancellation(token)?;
    graph.validate()?;
    if let Some(values) = positions {
        if values.len() != graph.nodes.len() {
            return Err(RenderError::InvalidInput(format!(
                "VOSviewer .map positions length {} does not match graph node count {}",
                values.len(),
                graph.nodes.len()
            )));
        }
        for (x, y) in values {
            if !x.is_finite() || !y.is_finite() {
                return Err(RenderError::InvalidInput(
                    "VOSviewer .map positions must be finite".to_string(),
                ));
            }
        }
    }
    if let Some(values) = clusters {
        if values.len() != graph.nodes.len() {
            return Err(RenderError::InvalidInput(format!(
                "VOSviewer .map clusters length {} does not match graph node count {}",
                values.len(),
                graph.nodes.len()
            )));
        }
    }
    let custom_columns = collect_vos_map_columns(graph)?;
    let incident_strength_by_node = incident_strengths(graph, token)?;
    let mut out = String::from("id\tlabel\tx\ty\tcluster\tweight");
    for column in &custom_columns {
        out.push('\t');
        out.push_str(column);
    }
    out.push('\n');

    for (index, node) in graph.nodes.iter().enumerate() {
        if index % 256 == 0 {
            check_vos_map_cancellation(token)?;
        }
        if node.id.is_empty() {
            return Err(RenderError::InvalidInput(
                "VOSviewer .map node id must not be empty".to_string(),
            ));
        }
        validate_vos_map_text(&node.id, "node id")?;
        validate_vos_map_text(&node.label, "node label")?;
        let label = if node.label.is_empty() {
            node.id.as_str()
        } else {
            node.label.as_str()
        };
        let x = match positions {
            Some(values) => Some(values[index].0),
            None => vos_map_attribute_number(node, "x")?,
        };
        let y = match positions {
            Some(values) => Some(values[index].1),
            None => vos_map_attribute_number(node, "y")?,
        };
        let cluster = match clusters {
            Some(values) => Some(f64::from(values[index])),
            None => vos_map_attribute_number(node, "cluster")?,
        };
        let weight = match vos_map_attribute_number(node, "weight")? {
            Some(value) => value,
            None => {
                let value = incident_strength_by_node
                    .get(&node.id)
                    .copied()
                    .unwrap_or(0.0);
                if !value.is_finite() {
                    return Err(RenderError::InvalidInput(
                        "VOSviewer .map incident weight must be finite".to_string(),
                    ));
                }
                value
            }
        };
        let mut cells = Vec::with_capacity(VOS_MAP_STANDARD_COLUMNS.len() + custom_columns.len());
        cells.push(node.id.clone());
        cells.push(label.to_string());
        cells.push(match x {
            Some(value) => vos_map_number(value, "x")?,
            None => String::new(),
        });
        cells.push(match y {
            Some(value) => vos_map_number(value, "y")?,
            None => String::new(),
        });
        cells.push(match cluster {
            Some(value) => vos_map_number(value, "cluster")?,
            None => String::new(),
        });
        cells.push(vos_map_number(weight, "weight")?);
        for column in &custom_columns {
            let value = match node.attributes.get(column) {
                Some(AttrValue::Text(text)) => {
                    validate_vos_map_text(text, &format!("attribute '{column}'"))?;
                    text.clone()
                }
                Some(AttrValue::Bool(value)) => value.to_string(),
                Some(AttrValue::Number(value)) => vos_map_number(*value, column)?,
                None => String::new(),
            };
            cells.push(value);
        }
        out.push_str(&cells.join("\t"));
        out.push('\n');
    }
    check_vos_map_cancellation(token)?;
    Ok(out)
}

fn export_vos_json(graph: &Graph) -> Result<String> {
    let mut items: Vec<serde_json::Value> = Vec::with_capacity(graph.nodes.len());
    for n in &graph.nodes {
        let mut weights: BTreeMap<String, f64> = BTreeMap::new();
        let mut entry = serde_json::json!({
            "id": n.id,
            "label": n.label,
        });
        for (k, v) in &n.attributes {
            if let Some(num) = v.as_number() {
                match k.as_str() {
                    "x" | "y" | "cluster" => {
                        entry[k.as_str()] = serde_json::json!(num);
                    }
                    _ => {
                        weights.insert(k.clone(), num);
                    }
                }
            }
        }
        weights
            .entry("weight".to_string())
            .or_insert_with(|| incident_strength(graph, &n.id));
        let weights_obj: serde_json::Map<String, serde_json::Value> = weights
            .into_iter()
            .map(|(k, v)| (k, serde_json::json!(v)))
            .collect();
        entry["weights"] = serde_json::Value::Object(weights_obj);
        items.push(entry);
    }
    let links: Vec<serde_json::Value> = graph
        .edges
        .iter()
        .map(|e| {
            serde_json::json!({
                "source": e.source,
                "target": e.target,
                "weight": e.weight,
            })
        })
        .collect();
    let doc = serde_json::json!({
        "network": {
            "items": items,
            "links": links,
        }
    });
    serde_json::to_string_pretty(&doc)
        .map_err(|e| crate::error::RenderError::ExportFailed(e.to_string()))
}

/// Export a graph in the requested format.
pub fn export_graph(graph: &Graph, format: GraphExportFormat) -> Result<String> {
    graph.validate()?;
    Ok(match format {
        GraphExportFormat::Gexf => export_gexf(graph),
        GraphExportFormat::Graphml => export_graphml(graph),
        GraphExportFormat::Gml => export_gml(graph),
        GraphExportFormat::Pajek => export_pajek(graph),
        GraphExportFormat::EdgeCsv => export_edge_csv(graph),
        GraphExportFormat::VosJson => export_vos_json(graph)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bibsna_model::{GraphBuilder, GraphEdge};

    fn sample() -> Graph {
        let mut b = GraphBuilder::new(false);
        b.add_node("a", "Alpha & Co");
        b.add_node("b", "Beta");
        b.add_edge(GraphEdge::new("a", "b", 2.5)).expect("e");
        b.build()
    }

    #[test]
    fn gexf_and_graphml_escape() {
        let g = sample();
        let gexf = export_graph(&g, GraphExportFormat::Gexf).expect("gexf");
        assert!(gexf.contains("Alpha &amp; Co"));
        assert!(gexf.contains("weight=\"2.5\""));
        let graphml = export_graph(&g, GraphExportFormat::Graphml).expect("graphml");
        assert!(graphml.contains("edgedefault=\"undirected\""));
        assert!(graphml.contains("&amp;"));
        // Keys declared before nodes.
        let key_pos = graphml.find("attr.name=\"label\"").expect("key");
        let node_pos = graphml.find("<node").expect("node");
        assert!(key_pos < node_pos);
    }

    #[test]
    fn gml_pajek_csv_formats() {
        let g = sample();
        let gml = export_graph(&g, GraphExportFormat::Gml).expect("gml");
        assert!(gml.starts_with("graph ["));
        assert!(gml.contains("label \"Alpha & Co\""));
        let pajek = export_graph(&g, GraphExportFormat::Pajek).expect("pajek");
        assert!(pajek.contains("*Vertices 2"));
        assert!(pajek.contains("*Edges"));
        assert!(pajek.contains("1 2 2.5"));
        let csv = export_graph(&g, GraphExportFormat::EdgeCsv).expect("csv");
        assert_eq!(csv, "source,target,weight\na,b,2.5\n");
    }

    #[test]
    fn vos_json_structure() {
        let g = sample();
        let json = export_graph(&g, GraphExportFormat::VosJson).expect("json");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("parse");
        let items = parsed["network"]["items"].as_array().expect("items");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], "a");
        assert_eq!(items[0]["label"], "Alpha & Co");
        let links = parsed["network"]["links"].as_array().expect("links");
        assert_eq!(links[0]["source"], "a");
        assert_eq!(links[0]["target"], "b");
        assert_eq!(links[0]["weight"], 2.5);
    }

    #[test]
    fn vos_map_export_supports_layout_and_shared_custom_columns() {
        let mut graph = Graph::new(false);
        let mut first = bibsna_model::GraphNode::new("a", "Alpha");
        first.attributes.insert(
            "note".to_string(),
            bibsna_model::AttrValue::Text("hello".to_string()),
        );
        first.attributes.insert(
            "occurrences".to_string(),
            bibsna_model::AttrValue::Number(5.0),
        );
        graph.nodes.push(first);
        let mut second = bibsna_model::GraphNode::new("b", "Beta");
        second.attributes.insert(
            "occurrences".to_string(),
            bibsna_model::AttrValue::Number(2.0),
        );
        graph.nodes.push(second);
        graph.edges.push(GraphEdge::new("a", "b", 2.5));
        let positions = [(10.0, 20.0), (30.0, 40.0)];
        let clusters = [1, 2];
        let text = export_vosviewer_map_with_layout(&graph, Some(&positions), Some(&clusters))
            .expect("VOS map");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "id\tlabel\tx\ty\tcluster\tweight\tnote\toccurrences"
        );
        assert_eq!(lines[1], "a\tAlpha\t10\t20\t1\t2.5\thello\t5");
        assert_eq!(lines[2], "b\tBeta\t30\t40\t2\t2.5\t\t2");
    }

    #[test]
    fn vos_map_export_counts_self_loops_once_in_incident_weight() {
        let mut graph = Graph::new(false);
        graph.nodes.push(GraphNode::new("a", "A"));
        graph.nodes.push(GraphNode::new("b", "B"));
        graph.edges.push(GraphEdge::new("a", "b", 2.5));
        graph.edges.push(GraphEdge::new("a", "a", 1.0));
        let text = export_vosviewer_map(&graph).expect("VOS map");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[1], "a\tA\t\t\t\t3.5");
        assert_eq!(lines[2], "b\tB\t\t\t\t2.5");
    }

    #[test]
    fn vos_map_export_validates_layout_and_cancellation() {
        let graph = sample();
        let error = export_vosviewer_map_with_layout(&graph, Some(&[(0.0, 0.0)]), None)
            .expect_err("short positions must fail");
        assert!(error.to_string().contains("positions length"));

        let token = bibsna_model::CancellationToken::new();
        token.cancel();
        let error = export_vosviewer_map_cancellable(&graph, None, None, &token)
            .expect_err("pre-cancelled export must fail");
        assert!(matches!(error, crate::error::RenderError::Cancelled));
        let converted = crate::error::RenderError::from(bibsna_model::ModelError::Cancelled);
        assert!(matches!(converted, crate::error::RenderError::Cancelled));
    }

    #[test]
    fn extensions() {
        assert_eq!(GraphExportFormat::Gexf.extension(), "gexf");
        assert_eq!(GraphExportFormat::Pajek.extension(), "net");
        assert_eq!(GraphExportFormat::VosJson.extension(), "json");
    }
}
