use bibsna_ffi::{FfiCancellationToken, FfiEngine, FfiError};
use serde_json::json;
use std::sync::Arc;

fn graph_json() -> String {
    json!({
        "nodes": [
            {"id": "a", "label": "A"},
            {"id": "b", "label": "B"},
            {"id": "c", "label": "C"}
        ],
        "edges": [
            {"source": "a", "target": "b", "weight": 1.0},
            {"source": "b", "target": "c", "weight": 1.0}
        ],
        "directed": false
    })
    .to_string()
}

#[test]
fn layout_graph_json_rejects_a_wholly_empty_request_object() {
    let engine = FfiEngine::new(1);
    let error = engine
        .layout_graph_json(&graph_json(), "{}")
        .expect_err("empty layout request must be rejected");
    assert!(matches!(error, FfiError::InvalidInput(_)));
}

#[test]
fn layout_graph_json_supports_defaults_and_cancellation() {
    let engine = FfiEngine::new(1);
    let output = engine
        .layout_graph_json(&graph_json(), r#"{"layout":"circular","parameters":{}}"#)
        .expect("FFI circular layout");
    let value: serde_json::Value = serde_json::from_str(&output).expect("output JSON");
    assert_eq!(value["selected_preset"], "circular");
    assert_eq!(
        value["layout"]["positions"].as_array().map(Vec::len),
        Some(3)
    );
    assert!(value["selection_reason"].is_null());

    let token = Arc::new(FfiCancellationToken::new());
    token.cancel();
    let error = engine
        .layout_graph_json_cancellable(
            &graph_json(),
            r#"{"layout":"radial","parameters":{}}"#,
            token,
        )
        .expect_err("cancelled FFI layout");
    assert!(matches!(error, FfiError::Cancelled));
}
