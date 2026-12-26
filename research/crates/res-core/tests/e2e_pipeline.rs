//! End-to-end pipeline across crates, offline: citation graph → shortest path,
//! derivative works, topic clusters, circle packing, vertical SVG, and a watch
//! whose alerts are persisted and reported as an event.

use res_db::watch::{AlertItem, add_watch, record_check, unread_alerts};
use res_discovery::bubble::{circle_pack, kmeans_cosine};
use res_discovery::derivative::{CitingCandidate, derivative_works};
use res_discovery::tree::{DrillState, vertical_svg};
use res_discovery::{
    Adjacency, PaperId, shortest_paths, symmetric_closure, tfidf_vectors, tokenize, watch_event,
};
use std::collections::BTreeMap;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn citation_dag() -> Adjacency {
    let mut dag: Adjacency = BTreeMap::new();
    dag.entry("A".to_string())
        .or_default()
        .insert("B".to_string());
    dag.entry("B".to_string())
        .or_default()
        .insert("C".to_string());
    dag
}

#[test]
fn citation_graph_yields_path_tree_and_svg() -> TestResult {
    let dag = citation_dag();
    let undirected = symmetric_closure(&dag);
    let paths = shortest_paths(&undirected, "A", "C", 3)?;
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0], ["A", "B", "C"]);

    let years: BTreeMap<PaperId, i32> = [("A", 2020), ("B", 2018), ("C", 2015)]
        .into_iter()
        .map(|(id, y)| (id.to_string(), y))
        .collect();
    let svg = vertical_svg(&dag, &years, &DrillState::default(), "E2E")?;
    assert_eq!(svg.matches("<circle").count(), 3);
    Ok(())
}

#[test]
fn derivative_works_respect_overlap_threshold() -> TestResult {
    let candidate = |id: &str, overlap: usize| CitingCandidate {
        id: id.to_string(),
        year: 2021,
        cited_by: 5,
        seed_overlap: overlap,
        in_local_corpus: false,
        oa_url: None,
        is_retracted: false,
    };
    let list = [candidate("W1", 2), candidate("W2", 1)];
    let strict = derivative_works(&list, 2)?;
    assert_eq!(strict.len(), 1);
    assert_eq!(strict[0].id, "W1");
    Ok(())
}

#[test]
fn topic_clusters_group_related_documents() -> TestResult {
    let docs: Vec<(PaperId, Vec<String>)> = vec![
        ("A".into(), tokenize("graph clustering")),
        ("B".into(), tokenize("graph topics")),
        ("C".into(), tokenize("protein folding")),
    ];
    let vectors = tfidf_vectors(&docs);
    for seed in [1_u64, 2, 3] {
        let labels = kmeans_cosine(&vectors, 2, seed)?;
        assert_eq!(labels["A"], labels["B"]);
        assert_ne!(labels["C"], labels["A"]);
    }
    let centres = circle_pack(&[2.0, 1.0, 1.0])?;
    assert_eq!(centres.len(), 3);
    Ok(())
}

#[test]
fn watch_persists_alerts_and_emits_event() -> TestResult {
    let mut conn = res_db::open_in_memory()?;
    res_db::migrate(&mut conn, 0)?;
    conn.execute(
        "INSERT INTO res_projects (id, title, created_at_ms, updated_at_ms) \
         VALUES ('p', 'E2E', 0, 0)",
        [],
    )?;
    let watch = add_watch(&conn, "p", "paper", "W123", "Seed paper", 1)?;
    let item = AlertItem {
        openalex_id: "W999".into(),
        title: "New citing work".into(),
        pub_date: Some("2026-06-01".into()),
        authors_summary: None,
    };
    let new_items = record_check(&mut conn, &watch, std::slice::from_ref(&item), 10)?;
    assert_eq!(new_items, 1);
    assert_eq!(
        watch_event(&watch, new_items),
        Some(res_discovery::ResearchEvent::NewAlertsDetected {
            watch_id: watch.clone(),
            new_items: 1,
        })
    );
    // A second identical check stores nothing new and emits no event.
    assert_eq!(
        record_check(&mut conn, &watch, std::slice::from_ref(&item), 20)?,
        0
    );
    assert_eq!(watch_event(&watch, 0), None);
    assert_eq!(unread_alerts(&conn, &watch)?.len(), 1);
    Ok(())
}
