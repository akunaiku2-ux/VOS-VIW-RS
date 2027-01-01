use bibsna_core::{BibSnaEngine, CoreError, LayoutPreset, LayoutRequest, RadialParams};
use bibsna_model::{CancellationToken, Graph, GraphBuilder, GraphEdge};

fn graph() -> Graph {
    let mut builder = GraphBuilder::new(false);
    for id in ["a", "b", "c", "d", "x"] {
        builder.add_node(id, id);
    }
    for (source, target) in [("a", "b"), ("a", "c"), ("c", "d")] {
        builder
            .add_edge(GraphEdge::new(source, target, 1.0))
            .expect("edge");
    }
    builder.build()
}

#[test]
fn layout_request_json_uses_defaults_and_preserves_explicit_override() {
    let request: LayoutRequest = serde_json::from_str(
        r#"{"layout":"circular","parameters":{"radius":2.0,"start_angle":0.0}}"#,
    )
    .expect("circular request JSON");
    let outcome = BibSnaEngine::new()
        .layout_graph(&graph(), &request, &CancellationToken::new(), &None)
        .expect("circular facade");
    assert_eq!(outcome.selected_preset, LayoutPreset::Circular);
    assert!(outcome.selection_reason.is_none());
    assert_eq!(outcome.layout.positions.len(), 5);

    let auto: LayoutRequest = serde_json::from_str(
        r#"{"layout":"auto","parameters":{"bibliometric_mapping":true,"seed":7}}"#,
    )
    .expect("auto request JSON");
    let selected = BibSnaEngine::new()
        .layout_graph(&graph(), &auto, &CancellationToken::new(), &None)
        .expect("auto facade");
    assert_eq!(selected.selected_preset, LayoutPreset::Vos);
    assert!(selected.selection_reason.is_some());

    let explicit = LayoutRequest::Radial(RadialParams {
        center_node: Some("a".to_string()),
        ..Default::default()
    });
    let overridden = BibSnaEngine::new()
        .layout_graph(&graph(), &explicit, &CancellationToken::new(), &None)
        .expect("explicit override");
    assert_eq!(overridden.selected_preset, LayoutPreset::Radial);
    assert!(overridden.selection_reason.is_none());
}

#[test]
fn radial_facade_returns_display_edges_without_mutating_graph() {
    let graph = graph();
    let edge_count = graph.edges.len();
    let request = LayoutRequest::Radial(RadialParams {
        center_node: Some("a".to_string()),
        include_alter_alter_edges: true,
        ..Default::default()
    });
    let outcome = BibSnaEngine::new()
        .layout_graph(&graph, &request, &CancellationToken::new(), &None)
        .expect("radial facade");
    assert_eq!(outcome.selected_preset, LayoutPreset::Radial);
    assert_eq!(outcome.alter_alter_edges, vec![(1, 2)]);
    assert_eq!(graph.edges.len(), edge_count);
}

#[test]
fn layout_facade_honours_pre_cancellation() {
    let token = CancellationToken::new();
    token.cancel();
    let error = BibSnaEngine::new()
        .layout_graph(
            &graph(),
            &LayoutRequest::Circular(Default::default()),
            &token,
            &None,
        )
        .expect_err("cancelled layout");
    assert!(matches!(
        error,
        CoreError::Model(bibsna_model::ModelError::Cancelled)
    ));
}
