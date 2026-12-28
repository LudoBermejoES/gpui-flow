//! Moving one node or the whole selection. The maths needs no gpui, so it lives in the core.

pub use gpui_flow_core::{DragContext, DragItems, EventNodes, NodeDrag, get_drag_items};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{lookup, lookup_of, node};
    use gpui_flow_core::{Dimensions, INFINITE_EXTENT, NodeLookup, XYPosition};

    fn pos(x: f64, y: f64) -> XYPosition {
        XYPosition { x, y }
    }

    fn context<D>(node_lookup: &NodeLookup<D>) -> DragContext<'_, D> {
        DragContext {
            node_lookup,
            node_extent: INFINITE_EXTENT,
            node_origin: [0.0, 0.0],
            snap_grid: None,
            nodes_draggable: true,
            on_error: None,
        }
    }

    fn positions(drag: &NodeDrag) -> Vec<(&str, f64, f64)> {
        drag.items
            .values()
            .map(|item| (&*item.id, item.position.x, item.position.y))
            .collect()
    }

    #[test]
    fn dragging_an_unselected_node_leaves_the_selection_alone() {
        let nodes = lookup_of(vec![
            node("a", 0.0, 0.0),
            gpui_flow_core::NodeBase {
                selected: Some(true),
                ..node("b", 200.0, 0.0)
            },
        ]);
        let mut drag = NodeDrag::new(Some("a".into()), pos(10.0, 10.0));
        assert!(!drag.passes_threshold(pos(11.0, 10.0), 1.0));
        assert!(drag.passes_threshold(pos(11.0, 11.0), 1.0));
        drag.start(pos(10.0, 10.0), false, context(&nodes));
        assert!(drag.update(pos(15.0, 30.0), context(&nodes)));
        assert_eq!(positions(&drag), [("a", 5.0, 20.0)]);
        assert!(!drag.update(pos(15.0, 30.0), context(&nodes)), "no change");

        // with the multi selection key both move
        drag.start(pos(10.0, 10.0), true, context(&nodes));
        assert_eq!(drag.items.len(), 2);
    }

    #[test]
    fn a_selection_snaps_as_a_whole() {
        let selected = |id, x, y| gpui_flow_core::NodeBase {
            selected: Some(true),
            ..node(id, x, y)
        };
        let nodes = lookup_of(vec![selected("a", 0.0, 0.0), selected("b", 103.0, 7.0)]);
        let context = DragContext {
            snap_grid: Some([20.0, 20.0]),
            ..context(&nodes)
        };
        let mut drag = NodeDrag::new(None, pos(0.0, 0.0));
        drag.start(pos(0.0, 0.0), false, context);
        drag.update(pos(29.0, 31.0), context);
        assert_eq!(positions(&drag), [("a", 20.0, 40.0), ("b", 123.0, 47.0)]);
    }

    #[test]
    fn a_selection_keeps_its_shape_at_the_node_extent() {
        let selected = |id, x, y| gpui_flow_core::NodeBase {
            selected: Some(true),
            ..node(id, x, y)
        };
        let nodes = lookup_of(vec![selected("a", 0.0, 0.0), selected("b", 150.0, 50.0)]);
        let context = DragContext {
            node_extent: [[0.0, 0.0], [300.0, 300.0]],
            ..context(&nodes)
        };
        let mut drag = NodeDrag::new(None, pos(0.0, 0.0));
        drag.start(pos(0.0, 0.0), false, context);
        // nodes are 100 wide, so `b` stops at 200 and `a` 150 before it
        drag.update(pos(500.0, 0.0), context);
        assert_eq!(positions(&drag), [("a", 50.0, 0.0), ("b", 200.0, 50.0)]);
    }

    #[test]
    fn auto_pan_stops_when_the_nodes_reached_the_extent() {
        let nodes = lookup(&[("a", 0.0, 0.0)]);
        let pane = Dimensions {
            width: 400.0,
            height: 300.0,
        };
        let mut drag = NodeDrag::new(Some("a".into()), pos(0.0, 150.0));
        drag.start(pos(0.0, 150.0), false, context(&nodes));
        assert_eq!(drag.auto_pan(pane, 15.0, context(&nodes)), pos(15.0, 0.0));
        let limited = DragContext {
            node_extent: [[0.0, 0.0], [300.0, 300.0]],
            ..context(&nodes)
        };
        assert_eq!(drag.auto_pan(pane, 15.0, limited), pos(0.0, 0.0));
    }

    #[test]
    fn only_draggable_nodes_move() {
        let nodes = lookup_of(vec![gpui_flow_core::NodeBase {
            draggable: Some(false),
            ..node("a", 0.0, 0.0)
        }]);
        assert!(get_drag_items(&nodes, true, pos(0.0, 0.0), Some("a"), true).is_empty());
        let nodes = lookup(&[("a", 0.0, 0.0)]);
        assert!(get_drag_items(&nodes, false, pos(0.0, 0.0), Some("a"), true).is_empty());
    }
}
