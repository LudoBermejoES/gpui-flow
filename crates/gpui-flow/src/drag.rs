//! Port of `packages/system/src/xydrag`: moving one node or the whole selection.

use std::sync::Arc;

use gpui_flow_core::{
    BoundingBox, CoordinateExtent, Dimensions, InternalNodeBase, NodeBase, NodeDragItem,
    NodeLookup, NodeOrigin, OnError, SnapGrid, XYPosition, calc_auto_pan, calculate_node_position,
    get_node_extent, snap_position,
};
use indexmap::IndexMap;

pub type DragItems = IndexMap<String, NodeDragItem>;

/// The grabbed node and all dragged nodes.
pub type EventNodes<D> = (Arc<NodeBase<D>>, Vec<Arc<NodeBase<D>>>);

/// The store values a drag reads, `StoreItems` upstream.
#[derive(Clone, Copy)]
pub struct DragContext<'a, D> {
    pub node_lookup: &'a NodeLookup<D>,
    pub node_extent: CoordinateExtent,
    pub node_origin: NodeOrigin,
    /// `Some` if `snap_to_grid` is on.
    pub snap_grid: Option<SnapGrid>,
    pub nodes_draggable: bool,
    pub on_error: Option<OnError<'a>>,
}

fn is_parent_selected<D>(node: &InternalNodeBase<D>, node_lookup: &NodeLookup<D>) -> bool {
    let mut parent_id = node.parent_id.as_deref();
    while let Some(parent) = parent_id.and_then(|id| node_lookup.get(id)) {
        if parent.selected == Some(true) {
            return true;
        }
        parent_id = parent.parent_id.as_deref();
    }
    false
}

/// `getDragItems`: the grabbed node plus, unless `only_drag_node`, all selected nodes.
pub fn get_drag_items<D>(
    node_lookup: &NodeLookup<D>,
    nodes_draggable: bool,
    pointer: XYPosition,
    node_id: Option<&str>,
    only_drag_node: bool,
) -> DragItems {
    node_lookup
        .iter()
        .filter(|(id, node)| {
            let grabbed = node_id == Some(id.as_str());
            let dragged = grabbed || (!only_drag_node && node.selected == Some(true));
            dragged
                && (only_drag_node || !is_parent_selected(node, node_lookup))
                && node.draggable.unwrap_or(nodes_draggable)
        })
        .map(|(id, node)| {
            let position_absolute = node.internals.position_absolute;
            let item = NodeDragItem {
                id: id.clone(),
                position: node.position,
                distance: XYPosition {
                    x: pointer.x - position_absolute.x,
                    y: pointer.y - position_absolute.y,
                },
                measured: Dimensions {
                    width: node.measured.width.unwrap_or(0.0),
                    height: node.measured.height.unwrap_or(0.0),
                },
                position_absolute,
                extent: node.extent,
                parent_id: node.parent_id.clone(),
                origin: node.origin,
                expand_parent: node.expand_parent,
                dragging: None,
            };
            (id.clone(), item)
        })
        .collect()
}

/// `calculateSnapOffset`: snaps a selection as a whole, based on its first node.
fn calculate_snap_offset(items: &DragItems, grid: SnapGrid, pointer: XYPosition) -> XYPosition {
    let Some((_, first)) = items.first() else {
        return XYPosition::default();
    };
    let position = XYPosition {
        x: pointer.x - first.distance.x,
        y: pointer.y - first.distance.y,
    };
    let snapped = snap_position(position, grid);
    XYPosition {
        x: snapped.x - position.x,
        y: snapped.y - position.y,
    }
}

fn items_box(items: &DragItems) -> Option<BoundingBox> {
    (items.len() > 1).then(|| {
        items.values().fold(
            BoundingBox {
                x: f64::INFINITY,
                y: f64::INFINITY,
                x2: f64::NEG_INFINITY,
                y2: f64::NEG_INFINITY,
            },
            |bounds, item| BoundingBox {
                x: bounds.x.min(item.position_absolute.x),
                y: bounds.y.min(item.position_absolute.y),
                x2: bounds
                    .x2
                    .max(item.position_absolute.x + item.measured.width),
                y2: bounds
                    .y2
                    .max(item.position_absolute.y + item.measured.height),
            },
        )
    })
}

/// `getDragItemExtent`: keeps a selection in shape when it hits the edge of the node extent.
fn get_drag_item_extent(
    item: &NodeDragItem,
    nodes_box: Option<BoundingBox>,
    node_extent: CoordinateExtent,
) -> CoordinateExtent {
    let Some(nodes_box) = nodes_box.filter(|_| item.extent.is_none()) else {
        return node_extent;
    };
    let XYPosition { x, y } = item.position_absolute;
    [
        [
            x - nodes_box.x + node_extent[0][0],
            y - nodes_box.y + node_extent[0][1],
        ],
        [
            x + item.measured.width - nodes_box.x2 + node_extent[1][0],
            y + item.measured.height - nodes_box.y2 + node_extent[1][1],
        ],
    ]
}

/// A press on a node, or on the selection box, that becomes a drag once it passes the threshold.
#[derive(Clone, Debug)]
pub struct NodeDrag {
    /// `None` when dragging the box around the selection.
    pub node_id: Option<String>,
    pub items: DragItems,
    /// Pointer position relative to the pane, in pixels.
    pub pointer: XYPosition,
    initial_pointer: XYPosition,
    last_position: XYPosition,
    pub started: bool,
    /// Whether the drag changed any position. If not, releasing the pointer is a click.
    pub moved: bool,
}

impl NodeDrag {
    pub fn new(node_id: Option<String>, pointer: XYPosition) -> Self {
        Self {
            node_id,
            items: DragItems::new(),
            pointer,
            initial_pointer: pointer,
            last_position: XYPosition::default(),
            started: false,
            moved: false,
        }
    }

    /// Whether `pointer` is far enough from the start of the press.
    pub fn passes_threshold(&self, pointer: XYPosition, threshold: f64) -> bool {
        let (dx, dy) = (
            pointer.x - self.initial_pointer.x,
            pointer.y - self.initial_pointer.y,
        );
        dx.hypot(dy) > threshold
    }

    /// `startDrag`. `position` is the pointer in flow coordinates.
    pub fn start<D>(
        &mut self,
        position: XYPosition,
        multi_selection_active: bool,
        context: DragContext<D>,
    ) {
        let node = self
            .node_id
            .as_ref()
            .and_then(|id| context.node_lookup.get(id));
        // grabbing a node that isn't selected leaves the selection where it is
        let only_drag_node =
            !multi_selection_active && node.is_some_and(|node| node.selected != Some(true));
        self.started = true;
        self.last_position = position;
        self.items = get_drag_items(
            context.node_lookup,
            context.nodes_draggable,
            position,
            self.node_id.as_deref(),
            only_drag_node,
        );
    }

    /// `updateNodes`: moves the items to the pointer. Returns whether any position changed.
    pub fn update<D>(&mut self, position: XYPosition, context: DragContext<D>) -> bool {
        self.last_position = position;
        let nodes_box = items_box(&self.items);
        let snap_offset = context
            .snap_grid
            .filter(|_| self.items.len() > 1)
            .map(|grid| calculate_snap_offset(&self.items, grid, position));
        let mut changed = false;

        for (id, item) in &mut self.items {
            // deleted while dragging
            if !context.node_lookup.contains_key(id) {
                continue;
            }
            let mut next = XYPosition {
                x: position.x - item.distance.x,
                y: position.y - item.distance.y,
            };
            if let Some(offset) = snap_offset {
                next = XYPosition {
                    x: (next.x + offset.x).round(),
                    y: (next.y + offset.y).round(),
                };
            } else if let Some(grid) = context.snap_grid {
                next = snap_position(next, grid);
            }
            let Some(result) = calculate_node_position(
                id,
                next,
                context.node_lookup,
                context.node_origin,
                Some(get_drag_item_extent(item, nodes_box, context.node_extent)),
                context.on_error,
            ) else {
                continue;
            };
            changed |= item.position != result.position;
            item.position = result.position;
            item.position_absolute = result.position_absolute;
        }
        self.moved |= changed;
        changed
    }

    /// `constrainAutoPan`: how far to pan this frame, zero if no node can follow.
    pub fn auto_pan<D>(&self, pane: Dimensions, speed: f64, context: DragContext<D>) -> XYPosition {
        let [x, y] = calc_auto_pan(self.pointer, pane, speed, 40.0);
        let nodes_box = items_box(&self.items);
        let (mut can_pan_x, mut can_pan_y) = (false, false);
        for (id, item) in &self.items {
            let Some(node) = context.node_lookup.get(id) else {
                continue;
            };
            let extent = get_drag_item_extent(item, nodes_box, context.node_extent);
            let Some([[left, top], [right, bottom]]) = get_node_extent(
                node.extent,
                node.parent_id.as_deref(),
                node.expand_parent == Some(true),
                context.node_lookup,
                Some(extent),
                None,
            ) else {
                return XYPosition { x, y };
            };
            let position = item.position_absolute;
            can_pan_x |= if x > 0.0 {
                position.x > left
            } else {
                position.x < right - item.measured.width
            };
            can_pan_y |= if y > 0.0 {
                position.y > top
            } else {
                position.y < bottom - item.measured.height
            };
        }
        XYPosition {
            x: if can_pan_x { x } else { 0.0 },
            y: if can_pan_y { y } else { 0.0 },
        }
    }

    /// The flow position under the pointer after the pane moved by `delta` pixels.
    pub fn position_after_pan(&self, delta: XYPosition, zoom: f64) -> XYPosition {
        XYPosition {
            x: self.last_position.x - delta.x / zoom,
            y: self.last_position.y - delta.y / zoom,
        }
    }

    /// Whether every dragged node was deleted.
    pub fn nodes_removed<D>(&self, node_lookup: &NodeLookup<D>) -> bool {
        match &self.node_id {
            Some(id) => !node_lookup.contains_key(id),
            None => {
                self.started
                    && !self.items.is_empty()
                    && !self.items.keys().any(|id| node_lookup.contains_key(id))
            }
        }
    }

    /// `getEventHandlerParams`: the grabbed node and all dragged nodes at their new positions.
    pub fn event_nodes<D: Clone>(
        &self,
        node_lookup: &NodeLookup<D>,
        dragging: bool,
    ) -> Option<EventNodes<D>> {
        let nodes: Vec<_> = self
            .items
            .iter()
            .filter_map(|(id, item)| {
                let mut node = NodeBase::clone(node_lookup.get(id)?);
                node.position = item.position;
                node.dragging = Some(dragging);
                Some(Arc::new(node))
            })
            .collect();
        let grabbed = nodes
            .iter()
            .find(|node| Some(&node.id) == self.node_id.as_ref())
            .or(nodes.first())?
            .clone();
        Some((grabbed, nodes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{lookup, lookup_of, node};
    use gpui_flow_core::INFINITE_EXTENT;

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
