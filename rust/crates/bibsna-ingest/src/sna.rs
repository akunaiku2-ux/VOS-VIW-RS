//! Universal SNA importers (master §10): edge/node CSV-TSV, GML, Pajek
//! `.net`, GEXF, GraphML, VOSviewer JSON and `.map`.
//!
//! XML formats go through the secure parser in [`crate::xml`]. Unsupported
//! constructs produce diagnostics in the returned warnings rather than being
//! silently dropped.

use crate::csv_parse::{normalize_header, parse_csv_table};
use crate::error::{IngestError, Result};
use crate::xml::parse_xml_document;
use bibsna_model::{AttrValue, Graph, GraphBuilder, GraphEdge, GraphNode, ResourceLimits};
use serde_json::Value;
use std::collections::BTreeMap;

/// Manual column mapping for edge-list import (header names as exported).
#[derive(Debug, Clone, Default)]
pub struct EdgeColumnMapping {
    pub source: Option<String>,
    pub target: Option<String>,
    pub weight: Option<String>,
    pub directed: Option<String>,
    pub timestamp: Option<String>,
    pub sign: Option<String>,
    pub relation_type: Option<String>,
}

fn truthy(value: &str) -> bool {
    matches!(
        value.trim().to_lowercase().as_str(),
        "true" | "1" | "yes" | "y" | "directed"
    )
}

fn column_index(headers: &[String], wanted: &[&str]) -> Option<usize> {
    let normalized: Vec<String> = headers.iter().map(|h| normalize_header(h)).collect();
    wanted.iter().find_map(|w| {
        let wn = normalize_header(w);
        normalized.iter().position(|h| *h == wn)
    })
}

/// Parse an edge-list CSV/TSV into a graph. Nodes referenced by edges are
/// created automatically (counted in the returned diagnostics).
pub fn parse_edge_list_csv(
    content: &str,
    mapping: Option<&EdgeColumnMapping>,
    limits: &ResourceLimits,
) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let table = parse_csv_table(content.strip_prefix('\u{feff}').unwrap_or(content), limits)?;
    let headers = &table.headers;
    let pick = |manual: &Option<String>, aliases: &[&str]| -> Option<usize> {
        if let Some(name) = manual {
            if let Some(idx) = headers.iter().position(|h| h == name) {
                return Some(idx);
            }
        }
        column_index(headers, aliases)
    };
    let m = mapping.cloned().unwrap_or_default();
    let src_i = pick(&m.source, &["source", "src", "from", "sourceid", "id1"])
        .ok_or_else(|| IngestError::InvalidInput("edge list: source column not found".into()))?;
    let tgt_i = pick(&m.target, &["target", "tgt", "to", "targetid", "id2"])
        .ok_or_else(|| IngestError::InvalidInput("edge list: target column not found".into()))?;
    let weight_i = pick(&m.weight, &["weight", "w", "value", "strength"]);
    let directed_i = pick(&m.directed, &["directed", "direction"]);
    let timestamp_i = pick(&m.timestamp, &["timestamp", "time", "year", "date"]);
    let sign_i = pick(&m.sign, &["sign", "polarity"]);
    let relation_i = pick(
        &m.relation_type,
        &["relation_type", "relation", "type", "label"],
    );

    let mut warnings = Vec::new();
    let mut builder = GraphBuilder::new(false);
    let mut directed_any = false;
    let mut known_nodes: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut nodes_created = 0usize;
    for (idx, row) in table.rows.iter().enumerate() {
        let cell = |i: Option<usize>| -> &str {
            i.and_then(|i| row.get(i)).map(|s| s.trim()).unwrap_or("")
        };
        let source = cell(Some(src_i)).to_string();
        let target = cell(Some(tgt_i)).to_string();
        if source.is_empty() || target.is_empty() {
            warnings.push(format!("edge row {}: empty source/target skipped", idx + 2));
            continue;
        }
        let weight_text = cell(weight_i);
        let weight: f64 = if weight_text.is_empty() {
            1.0
        } else {
            match weight_text.parse::<f64>() {
                Ok(w) if w.is_finite() => w,
                _ => {
                    warnings.push(format!(
                        "edge row {}: invalid weight '{weight_text}' skipped",
                        idx + 2
                    ));
                    continue;
                }
            }
        };
        for endpoint in [&source, &target] {
            if known_nodes.insert(endpoint.clone()) {
                nodes_created += 1;
            }
        }
        let mut edge = GraphEdge::new(source.clone(), target.clone(), weight);
        let dir_text = cell(directed_i);
        if !dir_text.is_empty() {
            let d = truthy(dir_text);
            edge.directed = Some(d);
            directed_any = directed_any || d;
        }
        let ts = cell(timestamp_i);
        if !ts.is_empty() {
            edge.timestamp = Some(ts.to_string());
        }
        let sign_text = cell(sign_i);
        if !sign_text.is_empty() {
            if let Ok(s) = sign_text.parse::<f64>() {
                edge.sign = Some(s);
            }
        }
        let rel = cell(relation_i);
        if !rel.is_empty() {
            edge.relation_type = rel.to_string();
        }
        builder.add_edge_auto(edge)?;
    }
    let mut graph = builder.build();
    graph.directed = directed_any;
    if nodes_created > 0 {
        warnings.push(format!(
            "{nodes_created} node(s) were created automatically from edge endpoints"
        ));
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

/// One node-list entry with typed attributes.
#[derive(Debug, Clone)]
pub struct NodeListEntry {
    pub id: String,
    pub label: String,
    pub attributes: BTreeMap<String, AttrValue>,
}

/// Parse a node-list CSV/TSV. `id` is required; `label` defaults to the id.
/// Numeric-looking custom columns become [`AttrValue::Number`].
pub fn parse_node_list_csv(
    content: &str,
    limits: &ResourceLimits,
) -> Result<(Vec<NodeListEntry>, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let table = parse_csv_table(content.strip_prefix('\u{feff}').unwrap_or(content), limits)?;
    let headers = &table.headers;
    let id_i = column_index(headers, &["id", "node", "name", "index"])
        .ok_or_else(|| IngestError::InvalidInput("node list: id column not found".into()))?;
    let label_i = column_index(headers, &["label", "title"]);
    let mut warnings = Vec::new();
    let mut entries = Vec::new();
    for (idx, row) in table.rows.iter().enumerate() {
        let id = row
            .get(id_i)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if id.is_empty() {
            warnings.push(format!("node row {}: empty id skipped", idx + 2));
            continue;
        }
        let label = label_i
            .and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        let mut attributes = BTreeMap::new();
        for (col, header) in headers.iter().enumerate() {
            if col == id_i || Some(col) == label_i {
                continue;
            }
            let raw = row
                .get(col)
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            if raw.is_empty() {
                continue;
            }
            let value = if let Ok(n) = raw.parse::<f64>() {
                AttrValue::Number(n)
            } else if raw.eq_ignore_ascii_case("true") || raw.eq_ignore_ascii_case("false") {
                AttrValue::Bool(raw.eq_ignore_ascii_case("true"))
            } else {
                AttrValue::Text(raw)
            };
            attributes.insert(header.clone(), value);
        }
        entries.push(NodeListEntry {
            id,
            label,
            attributes,
        });
    }
    Ok((entries, warnings))
}

/// Build a graph from node-list entries plus an edge list (convenience).
/// Node attributes are preserved; edge endpoints missing from the node list
/// are created with their id as label.
pub fn graph_from_nodes_and_edges(
    nodes: Vec<NodeListEntry>,
    edges: Vec<GraphEdge>,
    directed: bool,
) -> Result<Graph> {
    let mut graph = Graph {
        directed,
        ..Graph::default()
    };
    let mut known: std::collections::HashSet<String> = std::collections::HashSet::new();
    for n in nodes {
        if known.insert(n.id.clone()) {
            graph.nodes.push(GraphNode {
                id: n.id,
                label: n.label,
                attributes: n.attributes,
            });
        }
    }
    for edge in &edges {
        for endpoint in [&edge.source, &edge.target] {
            if known.insert(endpoint.clone()) {
                graph
                    .nodes
                    .push(GraphNode::new(endpoint.clone(), endpoint.clone()));
            }
        }
    }
    graph.edges = edges;
    graph.validate()?;
    Ok(graph)
}

// ---------------------------------------------------------------------------
// GML subset parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum GmlValue {
    Number(f64),
    Text(String),
    List(Vec<(String, GmlValue)>),
}

#[derive(Debug, Clone, PartialEq)]
enum GmlToken {
    Ident(String),
    Number(f64),
    Str(String),
    Open,
    Close,
}

fn tokenize_gml(content: &str) -> Result<Vec<GmlToken>> {
    let mut tokens = Vec::new();
    let mut chars = content.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => {}
            '[' => tokens.push(GmlToken::Open),
            ']' => tokens.push(GmlToken::Close),
            '"' => {
                let mut s = String::new();
                let mut closed = false;
                while let Some(ch) = chars.next() {
                    match ch {
                        '\\' => {
                            if let Some(esc) = chars.next() {
                                s.push(match esc {
                                    'n' => '\n',
                                    't' => '\t',
                                    other => other,
                                });
                            }
                        }
                        '"' => {
                            closed = true;
                            break;
                        }
                        _ => s.push(ch),
                    }
                }
                if !closed {
                    return Err(IngestError::parse("unterminated GML string"));
                }
                tokens.push(GmlToken::Str(s));
            }
            '#' => {
                for ch in chars.by_ref() {
                    if ch == '\n' {
                        break;
                    }
                }
            }
            _ => {
                let mut word = String::new();
                word.push(c);
                while let Some(&next) = chars.peek() {
                    if next.is_whitespace() || matches!(next, '[' | ']' | '"' | '#') {
                        break;
                    }
                    word.push(next);
                    chars.next();
                }
                if let Ok(n) = word.parse::<f64>() {
                    tokens.push(GmlToken::Number(n));
                } else {
                    tokens.push(GmlToken::Ident(word));
                }
            }
        }
    }
    Ok(tokens)
}

fn parse_gml_block(tokens: &[GmlToken], pos: &mut usize) -> Result<Vec<(String, GmlValue)>> {
    let mut items = Vec::new();
    while *pos < tokens.len() {
        match &tokens[*pos] {
            GmlToken::Close => {
                *pos += 1;
                return Ok(items);
            }
            GmlToken::Ident(key) => {
                let key = key.clone();
                *pos += 1;
                if *pos < tokens.len() && tokens[*pos] == GmlToken::Open {
                    *pos += 1;
                    let inner = parse_gml_block(tokens, pos)?;
                    items.push((key, GmlValue::List(inner)));
                } else if *pos < tokens.len() {
                    let value = match tokens[*pos].clone() {
                        GmlToken::Number(n) => GmlValue::Number(n),
                        GmlToken::Str(s) => GmlValue::Text(s),
                        GmlToken::Ident(s) => GmlValue::Text(s),
                        _ => return Err(IngestError::parse("unexpected GML token")),
                    };
                    *pos += 1;
                    items.push((key, value));
                }
            }
            _ => return Err(IngestError::parse("unexpected GML token")),
        }
    }
    Ok(items)
}

fn gml_scalar<'a>(items: &'a [(String, GmlValue)], key: &str) -> Option<&'a GmlValue> {
    items
        .iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v)
}

fn gml_blocks<'a>(items: &'a [(String, GmlValue)], key: &str) -> Vec<&'a Vec<(String, GmlValue)>> {
    items
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case(key))
        .filter_map(|(_, v)| match v {
            GmlValue::List(list) => Some(list),
            _ => None,
        })
        .collect()
}

/// Parse the documented GML subset.
pub fn parse_gml(content: &str, limits: &ResourceLimits) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let tokens = tokenize_gml(content)?;
    let mut pos = 0usize;
    let top = parse_gml_block(&tokens, &mut pos)?;
    let graph_block = gml_blocks(&top, "graph")
        .into_iter()
        .next()
        .cloned()
        .unwrap_or(top);
    let mut warnings = Vec::new();
    let directed = matches!(
        gml_scalar(&graph_block, "directed"),
        Some(GmlValue::Number(n)) if *n != 0.0
    );
    let mut builder = GraphBuilder::new(directed);
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();
    for node in gml_blocks(&graph_block, "node") {
        let id_value = gml_scalar(node, "id")
            .cloned()
            .unwrap_or(GmlValue::Text(String::new()));
        let id = match &id_value {
            GmlValue::Number(n) => {
                if n.fract() == 0.0 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }
            }
            GmlValue::Text(s) => s.clone(),
            GmlValue::List(_) => String::new(),
        };
        if id.is_empty() {
            warnings.push("GML node without id skipped".to_string());
            continue;
        }
        let label = match gml_scalar(node, "label") {
            Some(GmlValue::Text(s)) => s.clone(),
            Some(GmlValue::Number(n)) => n.to_string(),
            _ => id.clone(),
        };
        builder.add_node(id.clone(), label);
        id_map.insert(id.clone(), id);
    }
    for edge in gml_blocks(&graph_block, "edge") {
        let endpoint = |key: &str| -> Option<String> {
            match gml_scalar(edge, key) {
                Some(GmlValue::Number(n)) => Some(if n.fract() == 0.0 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }),
                Some(GmlValue::Text(s)) => Some(s.clone()),
                _ => None,
            }
        };
        let (Some(source), Some(target)) = (endpoint("source"), endpoint("target")) else {
            warnings.push("GML edge without source/target skipped".to_string());
            continue;
        };
        let weight = match gml_scalar(edge, "weight") {
            Some(GmlValue::Number(n)) => *n,
            _ => 1.0,
        };
        if !id_map.contains_key(&source) || !id_map.contains_key(&target) {
            warnings.push(format!(
                "GML edge {source}->{target} references unknown node; endpoints created"
            ));
        }
        builder.add_edge_auto(GraphEdge::new(source, target, weight))?;
    }
    let graph = builder.build();
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

// ---------------------------------------------------------------------------
// Pajek .net
// ---------------------------------------------------------------------------

fn strip_quotes(value: &str) -> String {
    let v = value.trim();
    if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

/// Parse Pajek `.net` (`*Vertices`, `*Arcs`, `*Edges`).
pub fn parse_pajek_net(content: &str, limits: &ResourceLimits) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let mut warnings = Vec::new();
    let mut builder_nodes = crate::sna::NodeCollector::default();
    let mut arcs: Vec<(String, String, f64)> = Vec::new();
    let mut edges: Vec<(String, String, f64)> = Vec::new();
    #[derive(PartialEq)]
    enum Section {
        None,
        Vertices,
        Arcs,
        Edges,
        Other,
    }
    let mut section = Section::None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('*') {
            let name = rest.split_whitespace().next().unwrap_or("").to_lowercase();
            section = match name.as_str() {
                "vertices" => Section::Vertices,
                "arcs" => Section::Arcs,
                "edges" => Section::Edges,
                _ => Section::Other,
            };
            continue;
        }
        match section {
            Section::Vertices => {
                // format: id "label" [x y ...]
                let mut parts = line.splitn(2, char::is_whitespace);
                let Some(id) = parts.next() else { continue };
                let rest = parts.next().unwrap_or("").trim();
                let mut label = id.to_string();
                let mut xs: Vec<f64> = Vec::new();
                if let Some(inner) = rest.strip_prefix('"') {
                    if let Some(end) = inner.find('"') {
                        label = inner[..end].to_string();
                        for tok in inner[end + 1..].split_whitespace() {
                            if let Ok(n) = tok.parse::<f64>() {
                                xs.push(n);
                            }
                        }
                    } else {
                        label = strip_quotes(rest);
                    }
                } else {
                    let mut toks = rest.split_whitespace();
                    if let Some(first) = toks.next() {
                        label = first.to_string();
                    }
                    for tok in toks {
                        if let Ok(n) = tok.parse::<f64>() {
                            xs.push(n);
                        }
                    }
                }
                let mut attrs = BTreeMap::new();
                if let Some(x) = xs.first() {
                    attrs.insert("x".to_string(), AttrValue::Number(*x));
                }
                if let Some(y) = xs.get(1) {
                    attrs.insert("y".to_string(), AttrValue::Number(*y));
                }
                builder_nodes.push(id.to_string(), label, attrs);
            }
            Section::Arcs | Section::Edges => {
                let toks: Vec<&str> = line.split_whitespace().collect();
                if toks.len() < 2 {
                    warnings.push(format!("Pajek line skipped: {line}"));
                    continue;
                }
                let weight = toks
                    .get(2)
                    .and_then(|t| strip_quotes(t).parse::<f64>().ok())
                    .unwrap_or(1.0);
                let entry = (toks[0].to_string(), toks[1].to_string(), weight);
                if section == Section::Arcs {
                    arcs.push(entry);
                } else {
                    edges.push(entry);
                }
            }
            _ => {}
        }
    }
    let directed = !arcs.is_empty();
    let mut builder = GraphBuilder::new(directed);
    let collected = builder_nodes.into_vec();
    let mut coord_attrs: BTreeMap<String, BTreeMap<String, AttrValue>> = BTreeMap::new();
    for (id, label, attrs) in &collected {
        builder.add_node(id.clone(), label.clone());
        coord_attrs.insert(id.clone(), attrs.clone());
    }
    for (source, target, weight) in arcs.into_iter().chain(edges) {
        builder.add_edge_auto(GraphEdge::new(source, target, weight))?;
    }
    let mut graph = builder.build();
    // Re-attach coordinates captured during vertex parsing.
    for node in &mut graph.nodes {
        if let Some(attrs) = coord_attrs.get(&node.id) {
            node.attributes.extend(attrs.clone());
        }
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

/// Small collector used while parsing Pajek vertices.
#[derive(Default)]
pub(crate) struct NodeCollector {
    items: Vec<(String, String, BTreeMap<String, AttrValue>)>,
}

impl NodeCollector {
    pub(crate) fn push(&mut self, id: String, label: String, attrs: BTreeMap<String, AttrValue>) {
        self.items.push((id, label, attrs));
    }

    pub(crate) fn into_vec(self) -> Vec<(String, String, BTreeMap<String, AttrValue>)> {
        self.items
    }
}

// ---------------------------------------------------------------------------
// GEXF / GraphML (via secure XML parser)
// ---------------------------------------------------------------------------

/// Parse GEXF (static subset documented in formats.md).
pub fn parse_gexf(content: &str, limits: &ResourceLimits) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let mut warnings = Vec::new();
    let root = parse_xml_document(content.strip_prefix('\u{feff}').unwrap_or(content), limits)?;
    // Locate the <graph> element (local name "graph").
    let mut graph_nodes = Vec::new();
    root.find_all("graph", &mut graph_nodes);
    let Some(graph_el) = graph_nodes.first().copied() else {
        return Err(IngestError::parse("GEXF: <graph> element not found"));
    };
    let default_type = graph_el.attr("defaultedgetype").unwrap_or("undirected");
    let directed = default_type.eq_ignore_ascii_case("directed");
    let mut builder = GraphBuilder::new(directed);

    // Attribute declarations: <attributes class="node"><attribute id title type/>
    let mut attr_defs: BTreeMap<String, (String, String)> = BTreeMap::new();
    for attrs_el in graph_el.children_named("attributes") {
        for attr in attrs_el.children_named("attribute") {
            if let (Some(id), Some(title)) = (attr.attr("id"), attr.attr("title")) {
                let ty = attr.attr("type").unwrap_or("string").to_string();
                attr_defs.insert(id.to_string(), (title.to_string(), ty));
            }
        }
    }
    if graph_el.first_child("nodes").is_none() && graph_el.first_child("edges").is_none() {
        warnings.push("GEXF: no <nodes>/<edges> children found".to_string());
    }
    let mut node_attrs: BTreeMap<String, BTreeMap<String, AttrValue>> = BTreeMap::new();
    if let Some(nodes_el) = graph_el.first_child("nodes") {
        for node in nodes_el.children_named("node") {
            let Some(id) = node.attr("id") else {
                warnings.push("GEXF node without id skipped".to_string());
                continue;
            };
            let label = node.attr("label").unwrap_or(id).to_string();
            builder.add_node(id.to_string(), label);
            let mut attrs = BTreeMap::new();
            if let Some(pos) = node.first_child("position") {
                if let Some(x) = pos.attr("x").and_then(|v| v.parse::<f64>().ok()) {
                    attrs.insert("x".to_string(), AttrValue::Number(x));
                }
                if let Some(y) = pos.attr("y").and_then(|v| v.parse::<f64>().ok()) {
                    attrs.insert("y".to_string(), AttrValue::Number(y));
                }
            }
            if let Some(size) = node.first_child("size").and_then(|s| s.attr("size")) {
                if let Ok(v) = size.parse::<f64>() {
                    attrs.insert("size".to_string(), AttrValue::Number(v));
                }
            }
            if let Some(color) = node.first_child("color") {
                for channel in ["r", "g", "b"] {
                    if let Some(v) = color.attr(channel).and_then(|v| v.parse::<f64>().ok()) {
                        attrs.insert(format!("color_{channel}"), AttrValue::Number(v));
                    }
                }
            }
            // The viz namespace children have local names position/color/size
            // regardless of prefix, which first_child matches by local name.
            if let Some(attvalues) = node.first_child("attvalues") {
                for attvalue in attvalues.children_named("attvalue") {
                    let (Some(key_id), Some(value)) =
                        (attvalue.attr("attr"), attvalue.attr("value"))
                    else {
                        continue;
                    };
                    let (title, ty) = attr_defs
                        .get(key_id)
                        .cloned()
                        .unwrap_or_else(|| (key_id.to_string(), "string".to_string()));
                    let parsed = match ty.as_str() {
                        "double" | "float" => value
                            .parse::<f64>()
                            .map(AttrValue::Number)
                            .unwrap_or_else(|_| AttrValue::Text(value.to_string())),
                        "integer" | "long" => value
                            .parse::<f64>()
                            .map(AttrValue::Number)
                            .unwrap_or_else(|_| AttrValue::Text(value.to_string())),
                        "boolean" => {
                            AttrValue::Bool(value.eq_ignore_ascii_case("true") || value == "1")
                        }
                        _ => AttrValue::Text(value.to_string()),
                    };
                    attrs.insert(title, parsed);
                }
            }
            node_attrs.insert(id.to_string(), attrs);
        }
    }
    if let Some(edges_el) = graph_el.first_child("edges") {
        for edge in edges_el.children_named("edge") {
            let (Some(source), Some(target)) = (edge.attr("source"), edge.attr("target")) else {
                warnings.push("GEXF edge without source/target skipped".to_string());
                continue;
            };
            let weight = edge
                .attr("weight")
                .and_then(|w| w.parse::<f64>().ok())
                .unwrap_or(1.0);
            let mut e = GraphEdge::new(source.to_string(), target.to_string(), weight);
            if let Some(ty) = edge.attr("type") {
                e.directed = Some(ty.eq_ignore_ascii_case("directed"));
            }
            builder.add_edge_auto(e)?;
        }
    }
    let mut graph = builder.build();
    for node in &mut graph.nodes {
        if let Some(attrs) = node_attrs.get(&node.id) {
            node.attributes.extend(attrs.clone());
        }
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

/// Parse GraphML (static subset; nested graphs produce a diagnostic).
pub fn parse_graphml(content: &str, limits: &ResourceLimits) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let mut warnings = Vec::new();
    let root = parse_xml_document(content.strip_prefix('\u{feff}').unwrap_or(content), limits)?;
    // Key declarations id -> (name, type, for-domain)
    let mut keys: BTreeMap<String, (String, String, String)> = BTreeMap::new();
    let mut key_nodes = Vec::new();
    root.find_all("key", &mut key_nodes);
    for key in key_nodes {
        if let Some(id) = key.attr("id") {
            let name = key.attr("attr.name").unwrap_or(id).to_string();
            let ty = key.attr("attr.type").unwrap_or("string").to_string();
            let domain = key.attr("for").unwrap_or("all").to_string();
            keys.insert(id.to_string(), (name, ty, domain));
        }
    }
    let mut graph_nodes = Vec::new();
    root.find_all("graph", &mut graph_nodes);
    let Some(graph_el) = graph_nodes.first().copied() else {
        return Err(IngestError::parse("GraphML: <graph> element not found"));
    };
    if graph_nodes.len() > 1 {
        warnings.push(format!(
            "GraphML: {} nested graphs found; only the first is imported",
            graph_nodes.len() - 1
        ));
    }
    let directed = graph_el
        .attr("edgedefault")
        .map(|v| v.eq_ignore_ascii_case("directed"))
        .unwrap_or(false);
    let mut builder = GraphBuilder::new(directed);
    let typed_value = |key_id: &str,
                       raw: &str,
                       keys: &BTreeMap<String, (String, String, String)>|
     -> (String, AttrValue) {
        let (name, ty, _) = keys
            .get(key_id)
            .cloned()
            .unwrap_or_else(|| (key_id.to_string(), "string".to_string(), String::new()));
        let value: AttrValue = match ty.as_str() {
            "int" | "long" | "double" | "float" => match raw.parse::<f64>() {
                Ok(n) => AttrValue::Number(n),
                Err(_) => AttrValue::Text(raw.to_string()),
            },
            "boolean" => AttrValue::Bool(raw.eq_ignore_ascii_case("true") || raw == "1"),
            _ => AttrValue::Text(raw.to_string()),
        };
        (name, value)
    };
    let mut node_attrs: BTreeMap<String, BTreeMap<String, AttrValue>> = BTreeMap::new();
    for node in graph_el.children_named("node") {
        let Some(id) = node.attr("id") else {
            warnings.push("GraphML node without id skipped".to_string());
            continue;
        };
        let mut label = id.to_string();
        let mut attrs = BTreeMap::new();
        for data in node.children_named("data") {
            if let Some(key_id) = data.attr("key") {
                let raw = data.deep_text().trim().to_string();
                let (name, value) = typed_value(key_id, &raw, &keys);
                if name.eq_ignore_ascii_case("label") {
                    label = value.as_text();
                } else {
                    attrs.insert(name, value);
                }
            }
        }
        builder.add_node(id.to_string(), label);
        node_attrs.insert(id.to_string(), attrs);
    }
    for edge in graph_el.children_named("edge") {
        let (Some(source), Some(target)) = (edge.attr("source"), edge.attr("target")) else {
            warnings.push("GraphML edge without source/target skipped".to_string());
            continue;
        };
        let mut weight = 1.0;
        for data in edge.children_named("data") {
            if let Some(key_id) = data.attr("key") {
                let raw = data.deep_text().trim().to_string();
                let (name, value) = typed_value(key_id, &raw, &keys);
                if name.eq_ignore_ascii_case("weight") {
                    if let Some(n) = value.as_number() {
                        weight = n;
                    }
                }
            }
        }
        builder.add_edge_auto(GraphEdge::new(
            source.to_string(),
            target.to_string(),
            weight,
        ))?;
    }
    let mut graph = builder.build();
    for node in &mut graph.nodes {
        if let Some(attrs) = node_attrs.get(&node.id) {
            node.attributes.extend(attrs.clone());
        }
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

// ---------------------------------------------------------------------------
// VOSviewer formats
// ---------------------------------------------------------------------------

fn json_id_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else {
                n.to_string()
            }
        }
        _ => String::new(),
    }
}

/// Parse VOSviewer JSON (`network.items` / `network.links`).
pub fn parse_vosviewer_json(
    content: &str,
    limits: &ResourceLimits,
) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let parsed: Value =
        serde_json::from_str(content).map_err(|e| IngestError::Json(e.to_string()))?;
    let network = parsed
        .get("network")
        .cloned()
        .unwrap_or_else(|| parsed.clone());
    let mut warnings = Vec::new();
    let mut builder = GraphBuilder::new(false);
    let mut node_attrs: BTreeMap<String, BTreeMap<String, AttrValue>> = BTreeMap::new();
    if let Some(items) = network.get("items").and_then(|v| v.as_array()) {
        for item in items {
            let Some(id_value) = item.get("id") else {
                warnings.push("VOSviewer JSON item without id skipped".to_string());
                continue;
            };
            let id = json_id_string(id_value);
            if id.is_empty() {
                continue;
            }
            let label = item
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or(&id)
                .to_string();
            builder.add_node(id.clone(), label);
            let mut attrs = BTreeMap::new();
            for key in ["x", "y", "cluster"] {
                if let Some(n) = item.get(key).and_then(|v| v.as_f64()) {
                    attrs.insert(key.to_string(), AttrValue::Number(n));
                }
            }
            for prefix in ["weights", "scores"] {
                if let Some(obj) = item.get(prefix).and_then(|v| v.as_object()) {
                    for (k, v) in obj {
                        if let Some(n) = v.as_f64() {
                            attrs.insert(
                                format!("{}_{k}", &prefix[..prefix.len() - 1]),
                                AttrValue::Number(n),
                            );
                        }
                    }
                }
            }
            for key in ["description", "url"] {
                if let Some(s) = item.get(key).and_then(|v| v.as_str()) {
                    attrs.insert(key.to_string(), AttrValue::Text(s.to_string()));
                }
            }
            node_attrs.insert(id, attrs);
        }
    }
    if let Some(links) = network.get("links").and_then(|v| v.as_array()) {
        for link in links {
            let (Some(sv), Some(tv)) = (link.get("source"), link.get("target")) else {
                warnings.push("VOSviewer JSON link without source/target skipped".to_string());
                continue;
            };
            let source = json_id_string(sv);
            let target = json_id_string(tv);
            let weight = link.get("weight").and_then(|v| v.as_f64()).unwrap_or(1.0);
            builder.add_edge_auto(GraphEdge::new(source, target, weight))?;
        }
    }
    let mut graph = builder.build();
    for node in &mut graph.nodes {
        if let Some(attrs) = node_attrs.get(&node.id) {
            node.attributes.extend(attrs.clone());
        }
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

/// Parse VOSviewer `.map` (tab-separated with a header row).
pub fn parse_vosviewer_map(content: &str, limits: &ResourceLimits) -> Result<(Graph, Vec<String>)> {
    limits.ensure_file_size(content.len() as u64)?;
    let body = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut lines = body.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Err(IngestError::parse("VOSviewer .map: missing header row"));
    };
    let headers: Vec<String> = header_line
        .split('\t')
        .map(|s| s.trim().to_string())
        .collect();
    let find_col = |names: &[&str]| -> Option<usize> {
        let normalized: Vec<String> = headers.iter().map(|h| normalize_header(h)).collect();
        names.iter().find_map(|n| {
            let wn = normalize_header(n);
            normalized.iter().position(|h| *h == wn)
        })
    };
    let id_i =
        find_col(&["id"]).ok_or_else(|| IngestError::parse("VOSviewer .map: id column missing"))?;
    let label_i = find_col(&["label"]);
    let mut builder = GraphBuilder::new(false);
    let mut warnings = Vec::new();
    let mut node_attrs: BTreeMap<String, BTreeMap<String, AttrValue>> = BTreeMap::new();
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let get = |i: Option<usize>| -> &str {
            i.and_then(|i| cells.get(i)).map(|s| s.trim()).unwrap_or("")
        };
        let id = get(Some(id_i)).to_string();
        if id.is_empty() {
            warnings.push("VOSviewer .map row without id skipped".to_string());
            continue;
        }
        let label_text = get(label_i);
        let label = if label_text.is_empty() {
            id.clone()
        } else {
            label_text.to_string()
        };
        builder.add_node(id.clone(), label);
        let mut attrs = BTreeMap::new();
        for (col, header) in headers.iter().enumerate() {
            if col == id_i || Some(col) == label_i {
                continue;
            }
            let raw = get(Some(col));
            if let Ok(n) = raw.parse::<f64>() {
                attrs.insert(header.clone(), AttrValue::Number(n));
            } else if !raw.is_empty() {
                attrs.insert(header.clone(), AttrValue::Text(raw.to_string()));
            }
        }
        node_attrs.insert(id, attrs);
    }
    let mut graph = builder.build();
    for node in &mut graph.nodes {
        if let Some(attrs) = node_attrs.get(&node.id) {
            node.attributes.extend(attrs.clone());
        }
    }
    graph.validate()?;
    limits.ensure_graph_size(graph.nodes.len(), graph.edges.len())?;
    Ok((graph, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lim() -> ResourceLimits {
        ResourceLimits::default()
    }

    #[test]
    fn edge_list_csv_basic() {
        let csv = "source,target,weight\nA,B,2.5\nB,C,1";
        let (graph, warnings) = parse_edge_list_csv(csv, None, &lim()).expect("edges");
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.edges.len(), 2);
        assert_eq!(graph.edges[0].weight, 2.5);
        assert!(warnings.iter().any(|w| w.contains("created automatically")));
    }

    #[test]
    fn gml_basic() {
        let gml = r#"graph [ directed 1
          node [ id 1 label "Alice" ]
          node [ id 2 label "Bob" ]
          edge [ source 1 target 2 weight 3 ]
        ]"#;
        let (graph, _) = parse_gml(gml, &lim()).expect("gml");
        assert!(graph.directed);
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges[0].weight, 3.0);
    }

    #[test]
    fn pajek_net_basic() {
        let net = "*Vertices 3\n1 \"Alice\" 0.0 1.0\n2 \"Bob\"\n3 \"Carol\"\n*Edges\n1 2 2.0\n*Arcs\n2 3 1.0";
        let (graph, _) = parse_pajek_net(net, &lim()).expect("pajek");
        assert_eq!(graph.nodes.len(), 3);
        assert_eq!(graph.edges.len(), 2);
        assert!(graph.directed);
        assert_eq!(graph.nodes[0].number_attr("x"), Some(0.0));
    }

    #[test]
    fn gexf_and_graphml_basic() {
        let gexf = r#"<?xml version="1.0"?>
        <gexf xmlns="http://gexf.net/1.2draft"><graph defaultedgetype="directed">
          <nodes><node id="a" label="Alice"/><node id="b" label="Bob"/></nodes>
          <edges><edge id="0" source="a" target="b" weight="2"/></edges>
        </graph></gexf>"#;
        let (graph, _) = parse_gexf(gexf, &lim()).expect("gexf");
        assert!(graph.directed);
        assert_eq!(graph.edges.len(), 1);

        let graphml = r#"<graphml>
          <key id="d0" for="node" attr.name="label" attr.type="string"/>
          <key id="d1" for="edge" attr.name="weight" attr.type="double"/>
          <graph edgedefault="undirected">
            <node id="a"><data key="d0">Alice</data></node>
            <node id="b"><data key="d0">Bob</data></node>
            <edge source="a" target="b"><data key="d1">4.5</data></edge>
          </graph></graphml>"#;
        let (graph, _) = parse_graphml(graphml, &lim()).expect("graphml");
        assert_eq!(graph.edges[0].weight, 4.5);
        assert_eq!(graph.nodes[0].label, "Alice");
    }

    #[test]
    fn vosviewer_json_and_map() {
        let json = r#"{"network":{"items":[{"id":0,"label":"Malaria","x":1,"y":2,"cluster":1,"weights":{"occurrences":5}},{"id":1,"label":"Nets"}],"links":[{"source":0,"target":1,"weight":3}]},"config":{},"info":{}}"#;
        let (graph, _) = parse_vosviewer_json(json, &lim()).expect("vos json");
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.nodes[0].id, "0");
        assert_eq!(graph.edges[0].weight, 3.0);

        let map = "id\tlabel\tx\ty\tcluster\tweight\n0\tMalaria\t1\t2\t1\t5\n1\tNets\t0\t0\t1\t2\n";
        let (graph, _) = parse_vosviewer_map(map, &lim()).expect("vos map");
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.nodes[0].label, "Malaria");
        assert_eq!(graph.nodes[0].number_attr("cluster"), Some(1.0));
    }

    #[test]
    fn node_list_typed_attrs() {
        let csv = "id,label,size,active\nn1,Alpha,3.5,true\nn2,Beta,2,false";
        let (entries, _) = parse_node_list_csv(csv, &lim()).expect("nodes");
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].attributes.get("size"),
            Some(&AttrValue::Number(3.5))
        );
        assert_eq!(
            entries[0].attributes.get("active"),
            Some(&AttrValue::Bool(true))
        );
    }

    /// Deterministic robustness sweep (M5 hardening, fuzz-lite): every
    /// truncation and seeded mutations of valid GML/Pajek/GEXF/GraphML
    /// samples must return Ok/Err, never panic.
    #[test]
    fn importers_survive_truncations_and_mutations() {
        use bibsna_model::Rng;
        let limits = lim();
        let gml = "graph [\n directed 0\n node [ id 1 label \"A\" ]\n node [ id 2 label \"B\" ]\n edge [ source 1 target 2 weight 2.5 ]\n]\n";
        let pajek = "*Vertices 2\n1 \"A\"\n2 \"B\"\n*Edges\n1 2 1.5\n";
        let gexf = r#"<?xml version="1.0"?>
        <gexf xmlns="http://gexf.net/1.2draft"><graph defaultedgetype="directed">
          <nodes><node id="a" label="Alice"/><node id="b" label="Bob"/></nodes>
          <edges><edge id="0" source="a" target="b" weight="2"/></edges>
        </graph></gexf>"#;
        let graphml = r#"<graphml>
          <key id="d0" for="node" attr.name="label" attr.type="string"/>
          <key id="d1" for="edge" attr.name="weight" attr.type="double"/>
          <graph edgedefault="undirected">
            <node id="a"><data key="d0">Alice</data></node>
            <node id="b"><data key="d0">Bob</data></node>
            <edge source="a" target="b"><data key="d1">4.5</data></edge>
          </graph></graphml>"#;
        let samples: [(
            &str,
            fn(&str, &ResourceLimits) -> Result<(Graph, Vec<String>)>,
        ); 4] = [
            (gml, parse_gml),
            (pajek, parse_pajek_net),
            (gexf, parse_gexf),
            (graphml, parse_graphml),
        ];
        for (sample, parser) in samples {
            let chars: Vec<char> = sample.chars().collect();
            for end in 0..=chars.len() {
                let prefix: String = chars[..end].iter().collect();
                let _ = parser(&prefix, &limits);
            }
        }
        let alphabet: Vec<char> = "abc019 \n\t<>\"'=/#[]".chars().collect();
        let mut rng = Rng::new(0x5eed);
        for (sample, parser) in samples {
            for _ in 0..128 {
                let mut mutated: Vec<char> = sample.chars().collect();
                let edits = 1 + rng.next_usize(4);
                for _ in 0..edits {
                    if mutated.is_empty() {
                        break;
                    }
                    let idx = rng.next_usize(mutated.len());
                    match rng.next_u64() % 3 {
                        0 => {
                            mutated[idx] = alphabet[rng.next_usize(alphabet.len())];
                        }
                        1 => {
                            mutated.remove(idx);
                        }
                        _ => {
                            let ch = alphabet[rng.next_usize(alphabet.len())];
                            mutated.insert(idx, ch);
                        }
                    }
                }
                let text: String = mutated.iter().collect();
                let _ = parser(&text, &limits);
            }
        }
    }
}
