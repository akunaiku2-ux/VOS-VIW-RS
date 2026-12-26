use bibsna_core::{BibSnaEngine, BipartiteEdge, CoreError, EngineConfig, ProjectionMode};
use bibsna_model::{CancellationToken, ModelError, ProgressCallback, ResourceLimits};
use std::sync::{Arc, Mutex};

fn projection_edges() -> Vec<BipartiteEdge> {
    vec![
        BipartiteEdge {
            left: "a".into(),
            right: "x".into(),
            weight: 1.0,
        },
        BipartiteEdge {
            left: "a".into(),
            right: "y".into(),
            weight: 1.0,
        },
        BipartiteEdge {
            left: "b".into(),
            right: "x".into(),
            weight: 1.0,
        },
        BipartiteEdge {
            left: "b".into(),
            right: "z".into(),
            weight: 1.0,
        },
    ]
}

fn engine_with_limits(limits: ResourceLimits) -> BibSnaEngine {
    BibSnaEngine::with_config(EngineConfig {
        limits,
        ..EngineConfig::default()
    })
    .expect("engine configuration")
}

#[test]
fn facade_exposes_all_projection_modes_as_graph_json_compatible_values() {
    let engine = BibSnaEngine::new();
    let edges = projection_edges();
    for (mode, expected) in [
        (ProjectionMode::Raw, 1.0),
        (ProjectionMode::Jaccard, 1.0 / 3.0),
        (ProjectionMode::Cosine, 0.5),
    ] {
        let graph = engine
            .bipartite_projection(&edges, mode, &CancellationToken::new())
            .expect("projection");
        assert!(!graph.directed);
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.edges.len(), 1);
        assert_eq!(graph.nodes[0].id, "a");
        assert_eq!(graph.nodes[1].id, "b");
        assert_eq!(graph.nodes[0].number_attr("bipartite_degree"), Some(2.0));
        assert_eq!(graph.nodes[1].number_attr("bipartite_degree"), Some(2.0));
        assert!((graph.edges[0].weight - expected).abs() < 1e-12);

        let json = serde_json::to_string(&graph).expect("graph JSON");
        let decoded: serde_json::Value = serde_json::from_str(&json).expect("graph JSON value");
        assert!(decoded.get("nodes").is_some());
        assert!(decoded.get("edges").is_some());
        assert!(decoded.get("directed").is_some());
    }
}

#[test]
fn facade_enforces_input_and_graph_limits() {
    let edges = projection_edges();
    let token = CancellationToken::new();

    let records = engine_with_limits(ResourceLimits {
        max_records: 3,
        ..ResourceLimits::default()
    });
    assert!(matches!(
        records.bipartite_projection(&edges, ProjectionMode::Raw, &token),
        Err(CoreError::Model(ModelError::LimitExceeded(_)))
    ));

    let nodes = engine_with_limits(ResourceLimits {
        max_nodes: 1,
        ..ResourceLimits::default()
    });
    assert!(matches!(
        nodes.bipartite_projection(&edges, ProjectionMode::Raw, &token),
        Err(CoreError::Model(ModelError::LimitExceeded(_)))
    ));

    let edges_limit = engine_with_limits(ResourceLimits {
        max_edges: 0,
        ..ResourceLimits::default()
    });
    assert!(matches!(
        edges_limit.bipartite_projection(&edges, ProjectionMode::Raw, &token),
        Err(CoreError::Model(ModelError::LimitExceeded(_)))
    ));

    let duplicate_only = vec![
        BipartiteEdge {
            left: "a".into(),
            right: "x".into(),
            weight: 1.0,
        },
        BipartiteEdge {
            left: "a".into(),
            right: "x".into(),
            weight: 2.0,
        },
    ];
    assert!(edges_limit
        .bipartite_projection(&duplicate_only, ProjectionMode::Raw, &token)
        .is_ok());

    let fields = engine_with_limits(ResourceLimits {
        max_field_chars: 3,
        ..ResourceLimits::default()
    });
    let long_id = vec![BipartiteEdge {
        left: "alpha".into(),
        right: "x".into(),
        weight: 1.0,
    }];
    assert!(matches!(
        fields.bipartite_projection(&long_id, ProjectionMode::Raw, &token),
        Err(CoreError::Model(ModelError::LimitExceeded(_)))
    ));
}

#[test]
fn facade_checks_cancellation_even_for_empty_input() {
    let engine = BibSnaEngine::new();
    let token = CancellationToken::new();
    token.cancel();
    assert!(matches!(
        engine.bipartite_projection(&[], ProjectionMode::Raw, &token),
        Err(CoreError::Model(ModelError::Cancelled))
    ));

    let graph = engine
        .bipartite_projection(&[], ProjectionMode::Raw, &CancellationToken::new())
        .expect("empty projection");
    assert!(graph.nodes.is_empty());
    assert!(graph.edges.is_empty());
}

#[test]
fn facade_reports_boundary_progress_and_honors_callback_cancellation() {
    let engine = BibSnaEngine::new();
    let edges = projection_edges();
    let events = Arc::new(Mutex::new(Vec::new()));
    let callback_events = Arc::clone(&events);
    let progress: ProgressCallback = Arc::new(move |event| {
        callback_events
            .lock()
            .expect("events")
            .push((event.job_id, event.stage, event.fraction));
    });
    engine
        .bipartite_projection_with_progress(
            &edges,
            ProjectionMode::Cosine,
            &CancellationToken::new(),
            &Some(progress),
        )
        .expect("projection with progress");

    let events = events.lock().expect("events");
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].2, 0.0);
    assert_eq!(events[1].2, 1.0);
    assert!(events
        .iter()
        .all(|(job, stage, _)| job == "network" && stage == "bipartite-projection"));
    drop(events);

    let token = CancellationToken::new();
    let callback_token = token.clone();
    let cancelling_progress: ProgressCallback = Arc::new(move |event| {
        if event.fraction == 0.0 {
            callback_token.cancel();
        }
    });
    assert!(matches!(
        engine.bipartite_projection_with_progress(
            &edges,
            ProjectionMode::Raw,
            &token,
            &Some(cancelling_progress),
        ),
        Err(CoreError::Model(ModelError::Cancelled))
    ));
}

#[test]
fn facade_rejects_non_finite_weights_as_structured_errors() {
    let engine = BibSnaEngine::new();
    let edges = vec![BipartiteEdge {
        left: "a".into(),
        right: "x".into(),
        weight: f64::NAN,
    }];
    assert!(matches!(
        engine.bipartite_projection(&edges, ProjectionMode::Raw, &CancellationToken::new()),
        Err(CoreError::Netgen(bibsna_netgen::NetgenError::InvalidInput(
            _
        )))
    ));
}
