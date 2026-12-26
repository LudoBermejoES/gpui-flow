//! Port of `changes/changeset.test.ts`.

use std::sync::Arc;

use gpui_flow_core::*;

type Node = NodeBase<&'static str>;
type Edge = EdgeBase<&'static str>;

fn nodes() -> Vec<Arc<Node>> {
    let node = |id, x, y, data| NodeBase::new(id, XYPosition::new(x, y), data);
    vec![
        Arc::new(NodeBase {
            r#type: Some("input".into()),
            ..node("1", 250.0, 5.0, "Node 1")
        }),
        node("2", 100.0, 100.0, "Node 2").into(),
        node("3", 400.0, 100.0, "Node 3").into(),
        node("4", 400.0, 200.0, "Node 4").into(),
    ]
}

fn edges() -> Vec<Arc<Edge>> {
    vec![
        Arc::new(EdgeBase {
            animated: Some(true),
            ..EdgeBase::new("e1-2", "1", "2")
        }),
        EdgeBase::new("e1-3", "1", "3").into(),
        EdgeBase::new("e2-3", "2", "3").into(),
    ]
}

#[test]
fn adds_a_node_or_edge() {
    let nodes = nodes();
    let next_nodes = NodeChangeset::new([add_change(nodes[0].clone())]).apply_to(&[]);
    assert_eq!(next_nodes, nodes[..1]);

    let edges = edges();
    let next_edges = EdgeChangeset::new([add_change(edges[0].clone())]).apply_to(&[]);
    assert_eq!(next_edges, edges[..1]);
}

#[test]
fn adds_multiple_nodes_or_edges() {
    let node_changes = nodes().into_iter().take(2).map(add_change);
    assert_eq!(NodeChangeset::new(node_changes).apply_to(&[]).len(), 2);

    let edge_changes = edges().into_iter().take(2).map(add_change);
    assert_eq!(EdgeChangeset::new(edge_changes).apply_to(&[]).len(), 2);
}

// The input can't be mutated in Rust, so that part of the original tests is left out.
#[test]
fn removes_a_node_or_edge() {
    let next_nodes = NodeChangeset::new([remove_change("1")]).apply_to(&nodes());
    assert_eq!(next_nodes, nodes()[1..]);

    let next_edges = EdgeChangeset::new([remove_change("e1-2")]).apply_to(&edges());
    assert_eq!(next_edges, edges()[1..]);
}

#[test]
fn removes_multiple_nodes_or_edges() {
    let changes = [remove_change("1"), remove_change("2")];
    assert_eq!(NodeChangeset::new(changes).apply_to(&nodes()).len(), 2);

    let changes = [remove_change("e1-2"), remove_change("e1-3")];
    assert_eq!(EdgeChangeset::new(changes).apply_to(&edges()).len(), 1);
}

#[test]
fn selects_a_node_or_edge() {
    let next_nodes = NodeChangeset::new([selection_change("1", true)]).apply_to(&nodes());
    assert_eq!(next_nodes[0].selected, Some(true));

    let next_edges = EdgeChangeset::new([selection_change("e1-2", true)]).apply_to(&edges());
    assert_eq!(next_edges[0].selected, Some(true));
}

#[test]
fn deselects_a_node_or_edge() {
    let mut nodes = nodes();
    for node in &mut nodes {
        Arc::make_mut(node).selected = Some(true);
    }
    let next_nodes = NodeChangeset::new([selection_change("1", false)]).apply_to(&nodes);
    assert_eq!(next_nodes[0].selected, Some(false));
    assert_eq!(next_nodes[1].selected, Some(true));

    let mut edges = edges();
    for edge in &mut edges {
        Arc::make_mut(edge).selected = Some(true);
    }
    let next_edges = EdgeChangeset::new([selection_change("e1-2", false)]).apply_to(&edges);
    assert_eq!(next_edges[0].selected, Some(false));
    assert_eq!(next_edges[1].selected, Some(true));
}

#[test]
fn updates_node_position() {
    let position = XYPosition::new(100.0, 100.0);
    let next_nodes = NodeChangeset::new([position_change("1", position)]).apply_to(&nodes());
    assert_eq!(next_nodes[0].position, position);
}

#[test]
fn updates_node_dimensions() {
    let dimensions = Dimensions {
        width: 200.0,
        height: 200.0,
    };
    let next_nodes = NodeChangeset::new([dimension_change("1", dimensions)]).apply_to(&nodes());

    assert_eq!(next_nodes[0].measured, Some(dimensions.into()));
    assert_eq!(next_nodes[0].width, None);
    assert_eq!(next_nodes[0].height, None);
}

#[test]
fn updates_node_position_and_dimensions() {
    let position = XYPosition::new(100.0, 100.0);
    let dimensions = Dimensions {
        width: 200.0,
        height: 200.0,
    };
    let next_nodes = NodeChangeset::new([
        position_change("1", position),
        dimension_change("1", dimensions),
    ])
    .apply_to(&nodes());

    assert_eq!(next_nodes[0].position, position);
    assert_eq!(next_nodes[0].measured, Some(dimensions.into()));
}

#[test]
fn replaces_nodes_or_edges() {
    let nodes = nodes();
    let change = NodeChange::Replace(ReplaceChange {
        id: "1".into(),
        item: nodes[1].clone(),
    });
    let next_nodes = NodeChangeset::new([change]).apply_to(&nodes);
    assert_eq!(next_nodes.len(), 4);
    assert_eq!(next_nodes[0], nodes[1]);

    let edges = edges();
    let change = EdgeChange::Replace(ReplaceChange {
        id: "e1-2".into(),
        item: edges[1].clone(),
    });
    let next_edges = EdgeChangeset::new([change]).apply_to(&edges);
    assert_eq!(next_edges.len(), 3);
    assert_eq!(next_edges[0], edges[1]);
}

// The tests below are not part of the original.

#[test]
fn only_changed_nodes_get_a_new_arc() {
    let nodes = nodes();
    let next_nodes = NodeChangeset::new([selection_change("1", true)]).apply_to(&nodes);
    assert!(!Arc::ptr_eq(&next_nodes[0], &nodes[0]));
    assert!(Arc::ptr_eq(&next_nodes[1], &nodes[1]));
}

#[test]
fn updates_and_merges_data() {
    let next_nodes = NodeChangeset::new([
        update_change("1", Patch::new(|node: &mut Node| node.hidden = Some(true))),
        data_change("1", DataUpdate::Merge(Patch::new(|data| *data = "merged"))),
        data_change("2", DataUpdate::Replace("replaced")),
    ])
    .apply_to(&nodes());

    assert_eq!(next_nodes[0].hidden, Some(true));
    assert_eq!(next_nodes[0].data, "merged");
    assert_eq!(next_nodes[1].data, "replaced");
}

#[test]
fn queries_and_removes_queued_changes() {
    let select: NodeChange = selection_change("1", true);
    let mut changes = NodeChangeset::new([
        select.clone(),
        position_change("1", XYPosition::default()),
        add_change(NodeBase::new("2", XYPosition::default(), ())),
    ]);

    assert_eq!(changes.get_by_type(ChangeType::Select), [&select]);
    assert_eq!(changes.get_new_nodes().len(), 1);
    assert_eq!(changes.iter().count(), 3);

    changes.remove(&select);
    assert_eq!(changes.get_for_node("1").len(), 1);
    changes.remove_for_node("1");
    assert!(!changes.is_empty());
    changes.remove_for_node("2");
    assert!(changes.is_empty());
}
