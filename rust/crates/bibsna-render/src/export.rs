//! Graph exporters: GEXF, GraphML, GML, Pajek `.net`, edge CSV, and
//! VOSviewer JSON. See `docs/formats.md`. All output is deterministic
//! (graph order preserved).

use crate::error::Result;
use crate::svg::escape_xml;
use bibsna_model::Graph;
use std::collections::BTreeMap;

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
    fn extensions() {
        assert_eq!(GraphExportFormat::Gexf.extension(), "gexf");
        assert_eq!(GraphExportFormat::Pajek.extension(), "net");
        assert_eq!(GraphExportFormat::VosJson.extension(), "json");
    }
}
