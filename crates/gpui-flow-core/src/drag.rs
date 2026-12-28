//! Moving one node or the whole selection.

use std::sync::Arc;

use indexmap::IndexMap;

use crate::{
    types::{
        BoundingBox, CoordinateExtent, Dimensions, InternalNodeBase, NodeBase, NodeDragItem,
        NodeLookup, NodeOrigin, OnError, Rect, SnapGrid, XYPosition,
    },
    utils::{
        box_to_rect, calc_auto_pan, calculate_node_position, get_bounds_of_boxes, get_node_extent,
        js_round, rect_to_box, snap_position,
    },
};

pub type DragItems = IndexMap<String, NodeDragItem>;

/// The grabbed node and all dragged nodes.
pub type EventNodes<D> = (Arc<NodeBase<D>>, Vec<Arc<NodeBase<D>>>);

/// The store values a drag reads.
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
        .map(|(id, node)| (id.clone(), drag_item(node, pointer)))
        .collect()
}

fn drag_item<D>(node: &InternalNodeBase<D>, pointer: XYPosition) -> NodeDragItem {
    let position_absolute = node.internals.position_absolute;
    NodeDragItem {
        id: node.id.clone(),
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
    }
}

/// `useMoveSelectedNodes`: moves every selected draggable node by `by`, each snapped and clamped
/// on its own. A moved parent is already where its children are moved from, so they are written
/// to `node_lookup` one after the other. The other fields are those of [`DragContext`].
pub fn move_selected_nodes<D>(
    node_lookup: &mut NodeLookup<D>,
    by: XYPosition,
    node_extent: CoordinateExtent,
    node_origin: NodeOrigin,
    snap_grid: Option<SnapGrid>,
    nodes_draggable: bool,
    on_error: Option<OnError>,
) -> DragItems {
    let selected: Vec<String> = node_lookup
        .iter()
        .filter(|(_, node)| {
            node.selected == Some(true) && node.draggable.unwrap_or(nodes_draggable)
        })
        .map(|(id, _)| id.clone())
        .collect();
    let mut items = DragItems::new();
    for id in selected {
        let Some(node) = node_lookup.get(&id) else {
            continue;
        };
        let mut item = drag_item(node, XYPosition::default());
        let mut next = XYPosition {
            x: item.position_absolute.x + by.x,
            y: item.position_absolute.y + by.y,
        };
        if let Some(grid) = snap_grid {
            next = snap_position(next, grid);
        }
        if let Some(result) = calculate_node_position(
            &id,
            next,
            node_lookup,
            node_origin,
            Some(node_extent),
            on_error,
        ) {
            item.position = result.position;
            item.position_absolute = result.position_absolute;
            if let Some(node) = node_lookup.get_mut(&id) {
                node.internals.position_absolute = result.position_absolute;
            }
            items.insert(id, item);
        }
    }
    items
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
    let boxes = items.values().map(|item| {
        let XYPosition { x, y } = item.position_absolute;
        let Dimensions { width, height } = item.measured;
        rect_to_box(Rect {
            x,
            y,
            width,
            height,
        })
    });
    let bounds = boxes.reduce(get_bounds_of_boxes)?;
    // through a rect and back as xyflow does, which can change the last bit of the far corner
    (items.len() > 1).then(|| rect_to_box(box_to_rect(bounds)))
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
    /// `mousePosition` of `XYDrag`, relative to the pane, in pixels: where the pointer last moved
    /// the nodes, at first where it was pressed.
    pub pointer: XYPosition,
    initial_pointer: XYPosition,
    last_position: XYPosition,
    pub started: bool,
    /// Set by the first move after the one that started the drag.
    pub auto_panning: bool,
    /// The dragged nodes were deleted. Nothing moves any more, the release still reports them.
    pub aborted: bool,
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
            auto_panning: false,
            aborted: false,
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

    /// Whether a pointer move has to move the items. `position` is the pointer in flow
    /// coordinates.
    pub fn leaves(&self, position: XYPosition, snap_grid: Option<SnapGrid>) -> bool {
        // xyflow compares where it was with the snapped position, so with a grid nearly every
        // event moves the nodes
        let snapped = snap_grid.map_or(position, |grid| snap_position(position, grid));
        self.last_position != snapped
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
                    x: js_round(next.x + offset.x),
                    y: js_round(next.y + offset.y),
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
