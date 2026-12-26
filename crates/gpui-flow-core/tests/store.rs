//! Port of `utils/store.test.ts`.

use std::sync::Arc;

use gpui_flow_core::*;

fn node(id: &str, x: f64, y: f64, width: f64, height: f64, parent_id: Option<&str>) -> NodeBase {
    NodeBase {
        measured: Some(Measured {
            width: Some(width),
            height: Some(height),
        }),
        parent_id: parent_id.map(Into::into),
        ..NodeBase::new(id, XYPosition::new(x, y), ())
    }
}

fn setup<const N: usize>(nodes: [NodeBase; N], options: UpdateNodesOptions) -> NodeLookup {
    let mut node_lookup = NodeLookup::new();
    adopt_user_nodes(
        &nodes.map(Arc::new),
        &mut node_lookup,
        &mut ParentLookup::new(),
        &options,
    );
    node_lookup
}

fn position_absolute(node_lookup: &NodeLookup, id: &str) -> [f64; 2] {
    let XYPosition { x, y } = node_lookup[id].internals.position_absolute;
    [x, y]
}

#[test]
fn builds_the_node_lookup() {
    let node_lookup = setup(
        [node("1", 250.0, 5.0, 100.0, 50.0, None)],
        Default::default(),
    );
    assert_eq!(node_lookup.len(), 1);
    assert_eq!(node_lookup["1"].id, "1");
}

#[test]
fn calculates_position_absolute_with_node_origin() {
    let node_lookup = setup(
        [node("1", 250.0, 5.0, 100.0, 50.0, None)],
        UpdateNodesOptions {
            node_origin: [0.5, 0.5],
            ..Default::default()
        },
    );
    assert_eq!(position_absolute(&node_lookup, "1"), [200.0, -20.0]);
}

#[test]
fn calculates_position_absolute_with_node_extent() {
    let node_lookup = setup(
        [node("1", 500.0, 500.0, 50.0, 25.0, None)],
        UpdateNodesOptions {
            node_extent: [[0.0, 0.0], [100.0, 100.0]],
            ..Default::default()
        },
    );
    assert_eq!(position_absolute(&node_lookup, "1"), [50.0, 75.0]);
}

#[test]
fn calculates_position_absolute_for_a_sub_flow() {
    let node_lookup = setup(
        [
            node("1", 100.0, 100.0, 100.0, 50.0, None),
            node("2", 0.0, 0.0, 100.0, 50.0, Some("1")),
        ],
        Default::default(),
    );
    assert_eq!(node_lookup.len(), 2);
    assert_eq!(position_absolute(&node_lookup, "2"), [100.0, 100.0]);
}

#[test]
fn calculates_position_absolute_for_a_sub_flow_with_node_origin() {
    let node_lookup = setup(
        [
            node("1", 100.0, 100.0, 100.0, 50.0, None),
            node("2", 0.0, 0.0, 100.0, 50.0, Some("1")),
        ],
        UpdateNodesOptions {
            node_origin: [0.5, 0.5],
            ..Default::default()
        },
    );
    assert_eq!(position_absolute(&node_lookup, "1"), [50.0, 75.0]);
    assert_eq!(position_absolute(&node_lookup, "2"), [0.0, 50.0]);
}

#[test]
fn calculates_position_absolute_for_a_sub_flow_with_node_extent() {
    let node_lookup = setup(
        [
            node("a", 500.0, 500.0, 100.0, 50.0, None),
            node("b", 0.0, 0.0, 100.0, 50.0, None),
            node("c", 1000.0, 1000.0, 100.0, 50.0, Some("a")),
        ],
        UpdateNodesOptions {
            node_extent: [[0.0, 0.0], [200.0, 200.0]],
            ..Default::default()
        },
    );
    // outside of the node extent: gets clamped
    assert_eq!(position_absolute(&node_lookup, "a"), [100.0, 150.0]);
    // inside of the node extent: not affected
    assert_eq!(position_absolute(&node_lookup, "b"), [0.0, 0.0]);
    // child outside of the node extent: gets clamped as well
    assert_eq!(position_absolute(&node_lookup, "c"), [100.0, 150.0]);
}

// Regression test for https://github.com/xyflow/xyflow/issues/5835
#[test]
fn update_node_internals_does_not_crash_when_a_node_parent_is_absent_from_the_lookup() {
    let mut node_lookup = NodeLookup::new();
    let mut parent_lookup = ParentLookup::new();
    adopt_user_nodes(
        &[
            node("parent", 0.0, 0.0, 200.0, 200.0, None).into(),
            Arc::new(NodeBase {
                extent: Some(NodeExtent::Parent),
                ..node("child", 0.0, 0.0, 50.0, 50.0, Some("parent"))
            }),
        ],
        &mut node_lookup,
        &mut parent_lookup,
        &Default::default(),
    );
    // the parent gets removed, but the child is still measured
    node_lookup.shift_remove("parent");

    let result = update_node_internals(
        &[InternalNodeUpdate {
            id: "child".into(),
            dimensions: Dimensions {
                width: 50.0,
                height: 50.0,
            },
            handle_bounds: Default::default(),
            force: true,
        }],
        &mut node_lookup,
        &mut parent_lookup,
        [0.0, 0.0],
        INFINITE_EXTENT,
        ZIndexMode::Basic,
    );
    assert!(result.updated_internals);
}
