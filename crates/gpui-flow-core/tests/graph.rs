//! Port of `utils/graph.test.ts`.
//!
//! `isNodeBase` / `isEdgeBase` have no test because they have no port, the type system tells nodes
//! and edges apart.

use std::{collections::HashSet, sync::Arc};

use gpui_flow_core::*;

fn node(id: &str, x: f64, y: f64, parent_id: Option<&str>) -> Arc<NodeBase> {
    Arc::new(NodeBase {
        parent_id: parent_id.map(Into::into),
        measured: Some(Measured {
            width: Some(100.0),
            height: Some(50.0),
        }),
        ..NodeBase::new(id, XYPosition::new(x, y), ())
    })
}

fn adopt(nodes: &[Arc<NodeBase>]) -> NodeLookup {
    let mut node_lookup = NodeLookup::new();
    adopt_user_nodes(
        nodes,
        &mut node_lookup,
        &mut ParentLookup::new(),
        &UpdateNodesOptions::default(),
    );
    node_lookup
}

fn ids(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

mod get_elements_to_remove {
    use super::*;

    fn tree() -> [Arc<NodeBase>; 3] {
        [
            node("parent", 0.0, 0.0, None),
            node("child", 0.0, 0.0, Some("parent")),
            node("grandchild", 0.0, 0.0, Some("child")),
        ]
    }

    fn edges() -> [Arc<EdgeBase>; 1] {
        [EdgeBase::new("child-grandchild", "child", "grandchild").into()]
    }

    #[test]
    fn removes_the_full_subtree_in_input_order() {
        let [parent, child, grandchild] = tree();
        for nodes in [
            [parent.clone(), grandchild.clone(), child.clone()],
            [child, parent, grandchild],
        ] {
            let result = get_elements_to_remove(&ids(&["parent"]), &ids(&[]), &nodes, &edges());
            assert_eq!(result.nodes, nodes);
            assert_eq!(result.edges, edges());
        }
    }

    #[test]
    fn preserves_protected_subtrees_but_allows_explicitly_selected_descendants_to_be_removed() {
        let [parent, mut child, grandchild] = tree();
        Arc::make_mut(&mut child).deletable = Some(false);
        let nodes = [grandchild.clone(), child, parent.clone()];

        let result = get_elements_to_remove(&ids(&["parent"]), &ids(&[]), &nodes, &edges());
        assert_eq!(result.nodes, std::slice::from_ref(&parent));
        assert_eq!(result.edges, []);

        let explicit = ids(&["parent", "grandchild"]);
        let result = get_elements_to_remove(&explicit, &ids(&[]), &nodes, &edges());
        assert_eq!(result.nodes, [grandchild, parent]);
        assert_eq!(result.edges, edges());
    }

    #[test]
    fn passes_the_complete_unordered_subtree_to_on_before_delete_and_respects_a_veto() {
        let [parent, child, grandchild] = tree();
        let nodes = [grandchild, child, parent];
        let elements = get_elements_to_remove(&ids(&["parent"]), &ids(&[]), &nodes, &edges());
        assert_eq!(elements.nodes, nodes);
        assert_eq!(elements.edges, edges());

        let result = OnBeforeDeleteResult::Cancel.resolve(elements);
        assert_eq!(result.nodes, []);
        assert_eq!(result.edges, []);
    }
}

mod fit_viewport {
    use super::*;

    fn fit(nodes: &[&str]) -> Option<Viewport> {
        let mut hidden = node("hidden", 800.0, 600.0, None);
        Arc::make_mut(&mut hidden).hidden = Some(true);
        let node_lookup = adopt(&[
            node("a", 0.0, 0.0, None),
            node("b", 400.0, 300.0, None),
            hidden,
        ]);
        let options = FitViewOptionsBase {
            nodes: Some(nodes.iter().map(|id| id.to_string()).collect()),
            ..Default::default()
        };
        gpui_flow_core::fit_viewport(&node_lookup, 1000.0, 800.0, 0.5, 2.0, &options)
    }

    #[test]
    fn fits_the_given_nodes() {
        // centers the 100x50 node at the maximum zoom
        let expected = Viewport {
            x: 400.0,
            y: 350.0,
            zoom: 2.0,
        };
        assert_eq!(fit(&["a"]), Some(expected));
    }

    #[test]
    fn keeps_the_current_viewport_when_there_is_nothing_to_fit() {
        assert_eq!(fit(&[]), None);
        assert_eq!(fit(&["missing"]), None);
        assert_eq!(fit(&["hidden"]), None);
    }
}

mod graph_helpers {
    use super::*;

    fn setup() -> (Vec<Arc<NodeBase>>, Vec<Arc<EdgeBase>>) {
        (
            vec![
                node("1", 250.0, 5.0, None),
                node("2", 100.0, 100.0, None),
                node("3", 400.0, 100.0, None),
                node("4", 400.0, 200.0, None),
            ],
            vec![
                EdgeBase::new("e1-2", "1", "2").into(),
                EdgeBase::new("e1-3", "1", "3").into(),
                EdgeBase::new("e2-3", "2", "3").into(),
            ],
        )
    }

    #[test]
    fn get_outgoers_returns_the_targets_of_a_node() {
        let (nodes, edges) = setup();
        assert_eq!(get_outgoers("1", &nodes, &edges), nodes[1..3]);
        assert_eq!(get_outgoers("3", &nodes, &edges), []);
    }

    #[test]
    fn get_incomers_returns_the_sources_of_a_node() {
        let (nodes, edges) = setup();
        assert_eq!(get_incomers("3", &nodes, &edges), nodes[..2]);
        assert_eq!(get_incomers("1", &nodes, &edges), []);
    }
}

mod get_nodes_bounds {
    use super::*;

    fn bounds(nodes: &[Arc<NodeBase>], lookup: &NodeLookup) -> Rect {
        let nodes = nodes.iter().map(|node| NodeOrId::Node(node));
        gpui_flow_core::get_nodes_bounds(nodes, [0.0, 0.0], Some(lookup))
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn calculates_the_bounds() {
        let cases = [
            (
                vec![node("1", 10.0, 10.0, None)],
                rect(10.0, 10.0, 100.0, 50.0),
            ),
            (
                vec![node("1", -10.0, -10.0, None)],
                rect(-10.0, -10.0, 100.0, 50.0),
            ),
            (
                vec![node("1", -10.0, 10.0, None), node("2", 100.0, 100.0, None)],
                rect(-10.0, 10.0, 210.0, 140.0),
            ),
            (
                vec![
                    node("1", 10.0, 10.0, None),
                    node("2", 200.0, 100.0, Some("1")),
                    node("3", 0.0, 200.0, Some("1")),
                ],
                rect(10.0, 10.0, 300.0, 250.0),
            ),
        ];
        for (nodes, expected) in cases {
            assert_eq!(bounds(&nodes, &adopt(&nodes)), expected);
        }
    }

    #[test]
    fn calculates_the_bounds_of_child_nodes_only() {
        let nodes = [
            node("1", 10.0, 10.0, None),
            node("2", 20.0, 20.0, Some("1")),
            node("3", 20.0, 200.0, Some("1")),
        ];
        assert_eq!(
            bounds(&nodes[1..], &adopt(&nodes)),
            rect(30.0, 30.0, 100.0, 230.0)
        );
    }

    #[test]
    fn ignores_unresolvable_ids_instead_of_stretching_the_bounds_to_the_origin() {
        let node_lookup = adopt(&[node("1", 100.0, 100.0, None)]);
        // '2' is not in the lookup (e.g. a stale id after that node was removed)
        let nodes = [NodeOrId::Id("1"), NodeOrId::Id("2")];
        assert_eq!(
            gpui_flow_core::get_nodes_bounds(nodes, [0.0, 0.0], Some(&node_lookup)),
            rect(100.0, 100.0, 100.0, 50.0)
        );
    }
}

#[test]
fn calculate_node_position_clamps_a_child_to_a_parent_that_is_not_measured_yet() {
    let node_lookup = adopt(&[
        Arc::new(NodeBase {
            // intrinsic size, but no measured dimensions yet
            initial_width: Some(200.0),
            initial_height: Some(100.0),
            ..NodeBase::new("parent", XYPosition::default(), ())
        }),
        Arc::new(NodeBase {
            measured: Some(Measured {
                width: Some(50.0),
                height: Some(50.0),
            }),
            parent_id: Some("parent".into()),
            extent: Some(NodeExtent::Parent),
            ..NodeBase::new("child", XYPosition::default(), ())
        }),
    ]);

    let next_position = XYPosition::new(500.0, 500.0);
    let position =
        calculate_node_position("child", next_position, &node_lookup, [0.0, 0.0], None, None)
            .unwrap();

    // the child must stay inside the parent: max x = 200 - 50, max y = 100 - 50
    assert_eq!(position.position_absolute, XYPosition::new(150.0, 50.0));
}
