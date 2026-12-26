//! Port of `utils/connections.test.ts`.

use std::{cell::RefCell, collections::HashSet, sync::Arc};

use gpui_flow_core::*;

type Edge = EdgeBase<&'static str>;

fn edge(id: &str, target: &str) -> Arc<Edge> {
    Arc::new(EdgeBase {
        source_handle: Some("out".into()),
        target_handle: Some("in".into()),
        ..EdgeBase::new(id, "a", target)
    })
}

fn create_lookup(edges: &[Arc<Edge>]) -> (ConnectionLookup, EdgeLookup<&'static str>) {
    let mut connections = ConnectionLookup::new();
    let mut edges_by_id = EdgeLookup::new();
    update_connection_lookup(&mut connections, &mut edges_by_id, edges);
    (connections, edges_by_id)
}

/// `(edge id, source, target)` of the connections that are in `a` but not in `b`.
fn diff(a: &ConnectionMap, b: &ConnectionMap) -> Vec<(String, String, String)> {
    let result = RefCell::new(vec![]);
    handle_connection_change(a, b, |connections| {
        *result.borrow_mut() = connections
            .into_iter()
            .map(|c| (c.edge_id, c.source, c.target))
            .collect();
    });
    result.into_inner()
}

fn connection(edge_id: &str, source: &str, target: &str) -> (String, String, String) {
    (edge_id.into(), source.into(), target.into())
}

#[test]
fn preserves_previous_snapshots_when_adding_or_removing_a_connection() {
    let first = edge("ab", "b");
    let second = edge("ac", "c");
    let (mut connections, mut edges_by_id) = create_lookup(std::slice::from_ref(&first));
    let keys = ["a", "a-source", "a-source-out"];
    let previous = keys.map(|key| connections[key].clone());
    let unchanged = connections["b"].clone();

    update_connection_lookup(&mut connections, &mut edges_by_id, &[first, second.clone()]);
    for (previous, key) in previous.iter().zip(keys) {
        assert_eq!(previous.len(), 1);
        assert_eq!(connections[key].len(), 2);
        assert!(!are_connection_maps_equal(
            Some(previous),
            connections.get(key)
        ));
    }
    assert!(Arc::ptr_eq(&connections["b"], &unchanged));

    let before_removal = connections["a"].clone();
    update_connection_lookup(&mut connections, &mut edges_by_id, &[second]);
    assert_eq!(before_removal.len(), 2);
    assert_eq!(connections["a"].len(), 1);

    let last = connections["a"].clone();
    update_connection_lookup(&mut connections, &mut edges_by_id, &[]);
    assert_eq!(last.len(), 1);
    assert_eq!(connections.len(), 0);
}

#[test]
fn reuses_all_connection_maps_for_data_style_and_selection_changes() {
    let first = edge("ab", "b");
    let (mut connections, mut edges_by_id) = create_lookup(std::slice::from_ref(&first));
    let previous = connections.clone();
    let mut updated = first;
    Arc::make_mut(&mut updated).selected = Some(true);
    Arc::make_mut(&mut updated).data = "updated";

    assert_eq!(
        update_connection_lookup(
            &mut connections,
            &mut edges_by_id,
            std::slice::from_ref(&updated)
        ),
        HashSet::from(["ab".to_owned()])
    );
    for (key, snapshot) in &previous {
        assert!(Arc::ptr_eq(&connections[key], snapshot));
    }
    assert!(Arc::ptr_eq(&edges_by_id["ab"], &updated));
}

#[test]
fn keeps_a_replacement_edge_with_the_same_endpoints_and_reports_its_new_id() {
    let (mut connections, mut edges_by_id) = create_lookup(&[edge("old", "b")]);
    let previous = connections["a"].clone();
    update_connection_lookup(&mut connections, &mut edges_by_id, &[edge("new", "b")]);
    let next = &connections["a"];

    assert_eq!(next.len(), 1);
    assert_eq!(next[0].edge_id, "new");
    assert!(!are_connection_maps_equal(Some(&previous), Some(next)));
    assert_eq!(diff(next, &previous), [connection("new", "a", "b")]);
    assert_eq!(diff(&previous, next), [connection("old", "a", "b")]);
}

#[test]
fn detects_an_edge_reversing_direction_while_keeping_its_id_and_handles() {
    let original = edge("ab", "b");
    let (mut connections, mut edges_by_id) = create_lookup(std::slice::from_ref(&original));
    let previous = connections["a"].clone();

    let reversed = Arc::new(EdgeBase {
        source: "b".into(),
        source_handle: Some("in".into()),
        target: "a".into(),
        target_handle: Some("out".into()),
        ..(*original).clone()
    });
    update_connection_lookup(&mut connections, &mut edges_by_id, &[reversed]);
    let next = &connections["a"];

    assert!(next.keys().eq(previous.keys()));
    assert!(!are_connection_maps_equal(Some(&previous), Some(next)));
    assert_eq!(diff(next, &previous), [connection("ab", "b", "a")]);
    assert_eq!(diff(&previous, next), [connection("ab", "a", "b")]);
}

#[test]
fn removes_all_old_connections_before_reconnecting_edges_to_each_others_endpoints() {
    let (mut connections, mut edges_by_id) =
        create_lookup(&[edge("first", "b"), edge("second", "c")]);
    update_connection_lookup(
        &mut connections,
        &mut edges_by_id,
        &[edge("first", "c"), edge("second", "b")],
    );

    let of_a: Vec<_> = connections["a"]
        .values()
        .map(|c| (c.edge_id.as_str(), c.target.as_str()))
        .collect();
    assert_eq!(of_a, [("first", "c"), ("second", "b")]);
    assert_eq!(connections["b"][0].edge_id, "second");
    assert_eq!(connections["c"][0].edge_id, "first");
}
