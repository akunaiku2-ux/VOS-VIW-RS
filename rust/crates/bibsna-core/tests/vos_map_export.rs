use bibsna_core::{BibSnaEngine, EngineConfig};
use bibsna_ingest::parse_vosviewer_map;
use bibsna_model::{
    AttrValue, CancellationToken, Graph, GraphEdge, GraphNode, ProgressCallback, ResourceLimits,
};
use std::sync::Arc;

fn graph() -> Graph {
    let mut graph = Graph::new(false);
    let mut first = GraphNode::new("a", "Alpha");
    first
        .attributes
        .insert("note".to_string(), AttrValue::Text("hello".to_string()));
    first
        .attributes
        .insert("occurrences".to_string(), AttrValue::Number(5.0));
    graph.nodes.push(first);
    let mut second = GraphNode::new("b", "Beta");
    second
        .attributes
        .insert("occurrences".to_string(), AttrValue::Number(2.0));
    graph.nodes.push(second);
    graph.edges.push(GraphEdge::new("a", "b", 2.5));
    graph
}

#[test]
fn facade_vos_map_round_trip_preserves_items_and_explicit_layout() {
    let graph = graph();
    let engine = BibSnaEngine::new();
    let positions = [(10.0, 20.0), (30.0, 40.0)];
    let clusters = [1, 2];
    let text = engine
        .export_vosviewer_map_with_layout(
            &graph,
            Some(&positions),
            Some(&clusters),
            &CancellationToken::new(),
            &None,
        )
        .expect("VOS map export");
    let (imported, warnings) =
        parse_vosviewer_map(&text, &ResourceLimits::default()).expect("VOS map import");
    assert!(warnings.is_empty());
    assert_eq!(imported.nodes.len(), 2);
    assert_eq!(imported.nodes[0].label, "Alpha");
    assert_eq!(imported.nodes[0].number_attr("x"), Some(10.0));
    assert_eq!(imported.nodes[0].number_attr("y"), Some(20.0));
    assert_eq!(imported.nodes[0].number_attr("cluster"), Some(1.0));
    assert_eq!(imported.nodes[0].number_attr("weight"), Some(2.5));
    assert_eq!(imported.nodes[0].number_attr("occurrences"), Some(5.0));
    assert_eq!(imported.nodes[0].text_attr("note"), Some("hello"));
    assert_eq!(imported.nodes[1].number_attr("occurrences"), Some(2.0));
    // `.map` is an item format. Relationships require `.net` or VOS JSON.
    assert!(imported.edges.is_empty());
}

#[test]
fn facade_vos_map_enforces_limits_and_pre_cancellation() {
    let graph = graph();
    let limits = ResourceLimits {
        max_nodes: 0,
        ..ResourceLimits::default()
    };
    let engine = BibSnaEngine::with_config(EngineConfig {
        limits,
        ..EngineConfig::default()
    })
    .expect("engine with limits");
    assert!(engine.export_vosviewer_map(&graph).is_err());

    let token = CancellationToken::new();
    token.cancel();
    let error = BibSnaEngine::new()
        .export_vosviewer_map_with_layout(&graph, None, None, &token, &None)
        .expect_err("pre-cancelled export must fail");
    assert!(error.to_string().contains("cancel"));
}

#[test]
fn facade_vos_map_checks_cancellation_after_final_progress() {
    let token = CancellationToken::new();
    let callback_token = token.clone();
    let progress: Option<ProgressCallback> = Some(Arc::new(move |event| {
        if event.fraction == 1.0 {
            callback_token.cancel();
        }
    }));
    let error = BibSnaEngine::new()
        .export_vosviewer_map_with_layout(&graph(), None, None, &token, &progress)
        .expect_err("final progress cancellation must fail");
    assert!(error.to_string().contains("cancel"));
}
