use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::{
    DEFAULT_FIT_VIEW_PADDING, NodeGeometry, box_to_rect, clamp_position, error_messages,
    get_bounds_of_boxes, get_node_dimensions, get_overlapping_area, get_viewport_for_bounds,
    node_to_box, node_to_rect,
};
use crate::types::{
    BoundingBox, CoordinateExtent, DeleteElements, Dimensions, EdgeBase, FitViewOptionsBase,
    InternalNodeBase, NodeBase, NodeExtent, NodeLookup, NodeOrigin, OnError, Rect, Transform,
    Viewport, XYPosition,
};

/// Returns the nodes that are the target of an edge that starts at the given node.
pub fn get_outgoers<N, E>(
    node_id: &str,
    nodes: &[Arc<NodeBase<N>>],
    edges: &[Arc<EdgeBase<E>>],
) -> Vec<Arc<NodeBase<N>>> {
    let outgoer_ids: HashSet<&str> = edges
        .iter()
        .filter(|edge| edge.source == node_id)
        .map(|edge| edge.target.as_str())
        .collect();

    filter_nodes(nodes, |node| outgoer_ids.contains(node.id.as_str()))
}

/// Returns the nodes that are the source of an edge that ends at the given node.
pub fn get_incomers<N, E>(
    node_id: &str,
    nodes: &[Arc<NodeBase<N>>],
    edges: &[Arc<EdgeBase<E>>],
) -> Vec<Arc<NodeBase<N>>> {
    let incomer_ids: HashSet<&str> = edges
        .iter()
        .filter(|edge| edge.target == node_id)
        .map(|edge| edge.source.as_str())
        .collect();

    filter_nodes(nodes, |node| incomer_ids.contains(node.id.as_str()))
}

fn filter_nodes<D>(
    nodes: &[Arc<NodeBase<D>>],
    filter: impl Fn(&NodeBase<D>) -> bool,
) -> Vec<Arc<NodeBase<D>>> {
    nodes.iter().filter(|node| filter(node)).cloned().collect()
}

/// A node, or the id of one, passed to [`get_nodes_bounds`].
#[derive(Clone, Copy, Debug)]
pub enum NodeOrId<'a, D = ()> {
    Id(&'a str),
    Node(&'a NodeBase<D>),
    InternalNode(&'a InternalNodeBase<D>),
}

/// Returns the bounding box that contains all the given nodes.
/// Without a `node_lookup`, ids are ignored and child nodes are not supported.
pub fn get_nodes_bounds<'a, D: 'a>(
    nodes: impl IntoIterator<Item = NodeOrId<'a, D>>,
    node_origin: NodeOrigin,
    node_lookup: Option<&NodeLookup<D>>,
) -> Rect {
    // ids that can't be resolved are skipped, they must not stretch the bounds to the origin
    bounds_of(
        nodes
            .into_iter()
            .filter_map(|node| match (node, node_lookup) {
                (NodeOrId::InternalNode(node), _) => Some(node_to_box(node, node_origin)),
                (NodeOrId::Node(node), None) => Some(node_to_box(node, node_origin)),
                (NodeOrId::Node(NodeBase { id, .. }), Some(lookup)) => {
                    lookup.get(id).map(|node| node_to_box(node, node_origin))
                }
                (NodeOrId::Id(id), Some(lookup)) => {
                    lookup.get(id).map(|node| node_to_box(node, node_origin))
                }
                (NodeOrId::Id(_), None) => None,
            }),
    )
}

/// Returns the bounding box of internal nodes or drag items. Filter the iterator to skip nodes.
pub fn get_internal_nodes_bounds<'a, N: NodeGeometry + 'a>(
    nodes: impl IntoIterator<Item = &'a N>,
) -> Rect {
    bounds_of(nodes.into_iter().map(|node| node_to_box(node, [0.0, 0.0])))
}

fn bounds_of(boxes: impl Iterator<Item = BoundingBox>) -> Rect {
    boxes
        .reduce(get_bounds_of_boxes)
        .map(box_to_rect)
        .unwrap_or_default()
}

/// Returns the nodes inside of `rect`, which is relative to the pane.
/// Nodes that have not been measured yet are always included, so that they get rendered once.
pub fn get_nodes_inside<D>(
    nodes: &NodeLookup<D>,
    rect: Rect,
    [tx, ty, t_scale]: Transform,
    partially: bool,
    // set this if you want to pay attention to the nodes "selectable" attribute
    exclude_non_selectable_nodes: bool,
) -> Vec<&InternalNodeBase<D>> {
    let pane_rect = Rect {
        x: (rect.x - tx) / t_scale,
        y: (rect.y - ty) / t_scale,
        width: rect.width / t_scale,
        height: rect.height / t_scale,
    };

    nodes
        .values()
        .filter(|node| {
            let selectable = node.selectable.unwrap_or(true);
            if (exclude_non_selectable_nodes && !selectable) || node.hidden == Some(true) {
                return false;
            }

            let node_rect = node_to_rect(*node, [0.0, 0.0]);
            let overlapping_area = get_overlapping_area(pane_rect, node_rect);
            let partially_visible = partially && overlapping_area > 0.0;
            let force_initial_render = node.internals.handle_bounds.is_none();

            force_initial_render
                || partially_visible
                || overlapping_area >= node_rect.width * node_rect.height
                || node.dragging == Some(true)
        })
        .collect()
}

/// Returns the edges that have at least one of the given nodes as source or target.
pub fn get_connected_edges<N, E>(
    nodes: &[Arc<NodeBase<N>>],
    edges: &[Arc<EdgeBase<E>>],
) -> Vec<Arc<EdgeBase<E>>> {
    let node_ids: HashSet<&str> = nodes.iter().map(|node| node.id.as_str()).collect();

    edges
        .iter()
        .filter(|edge| {
            node_ids.contains(edge.source.as_str()) || node_ids.contains(edge.target.as_str())
        })
        .cloned()
        .collect()
}

fn is_fit_view_node<D>(node: &InternalNodeBase<D>, options: &FitViewOptionsBase) -> bool {
    // hidden nodes were never rendered, so only their declared size is known
    let is_visible = if options.include_hidden_nodes {
        let Dimensions { width, height } = get_node_dimensions(node);
        width > 0.0 && height > 0.0
    } else {
        let is_measured = |size: Option<f64>| size.is_some_and(|size| size != 0.0);
        is_measured(node.measured.width)
            && is_measured(node.measured.height)
            && node.hidden != Some(true)
    };

    is_visible
        && options
            .nodes
            .as_ref()
            .is_none_or(|ids| ids.contains(&node.id))
}

/// Returns the viewport that fits the nodes, or `None` if there is nothing to fit and the current
/// viewport should stay. The original applies the viewport itself.
pub fn fit_viewport<D>(
    nodes: &NodeLookup<D>,
    width: f64,
    height: f64,
    min_zoom: f64,
    max_zoom: f64,
    options: &FitViewOptionsBase,
) -> Option<Viewport> {
    let mut nodes_to_fit = nodes
        .values()
        .filter(|node| is_fit_view_node(node, options))
        .peekable();
    nodes_to_fit.peek()?;

    Some(get_viewport_for_bounds(
        get_internal_nodes_bounds(nodes_to_fit),
        width,
        height,
        options.min_zoom.unwrap_or(min_zoom),
        options.max_zoom.unwrap_or(max_zoom),
        options.padding.unwrap_or(DEFAULT_FIT_VIEW_PADDING),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodePosition {
    pub position: XYPosition,
    pub position_absolute: XYPosition,
}

/// Calculates the next position of a node, taking into account its extent, parent node and origin.
/// `next_position` is absolute. Returns `None` if the node doesn't exist.
pub fn calculate_node_position<D>(
    node_id: &str,
    next_position: XYPosition,
    node_lookup: &NodeLookup<D>,
    node_origin: NodeOrigin,
    node_extent: Option<CoordinateExtent>,
    on_error: Option<OnError>,
) -> Option<NodePosition> {
    let node = node_lookup.get(node_id)?;
    let parent_id = node.parent_id.as_deref();
    let parent_position = parent_id
        .and_then(|id| node_lookup.get(id))
        .map(|parent| parent.internals.position_absolute)
        .unwrap_or_default();

    let origin = node.origin.unwrap_or(node_origin);
    let extent = get_node_extent(
        node.extent,
        parent_id,
        node.expand_parent == Some(true),
        node_lookup,
        node_extent,
        on_error,
    );
    let measured = Dimensions {
        width: node.measured.width.unwrap_or(0.0),
        height: node.measured.height.unwrap_or(0.0),
    };
    let position_absolute = extent.map_or(next_position, |extent| {
        clamp_position(next_position, extent, measured)
    });

    if let (Some(on_error), true) = (
        on_error,
        node.measured.width.is_none() || node.measured.height.is_none(),
    ) {
        on_error("015", &error_messages::error015());
    }

    Some(NodePosition {
        position: XYPosition {
            x: position_absolute.x - parent_position.x + measured.width * origin[0],
            y: position_absolute.y - parent_position.y + measured.height * origin[1],
        },
        position_absolute,
    })
}

/// Returns the nodes and edges that actually get deleted, including children and connected edges.
///
/// The original also awaits `onBeforeDelete`. Here the caller passes the result to its own callback
/// and hands the answer to [`OnBeforeDeleteResult::resolve`].
pub fn get_elements_to_remove<N, E>(
    node_ids_to_remove: &HashSet<String>,
    edge_ids_to_remove: &HashSet<String>,
    nodes: &[Arc<NodeBase<N>>],
    edges: &[Arc<EdgeBase<E>>],
) -> DeleteElements<N, E> {
    let mut matching_node_ids: HashSet<&str> = HashSet::new();
    let mut children: HashMap<&str, Vec<&str>> = HashMap::new();

    for node in nodes.iter().filter(|node| node.deletable != Some(false)) {
        if node_ids_to_remove.contains(&node.id) {
            matching_node_ids.insert(&node.id);
        }
        if let Some(parent_id) = &node.parent_id {
            children.entry(parent_id).or_default().push(&node.id);
        }
    }

    let mut queue: Vec<&str> = matching_node_ids.iter().copied().collect();
    while let Some(node_id) = queue.pop() {
        for child_id in children.remove(node_id).unwrap_or_default() {
            if matching_node_ids.insert(child_id) {
                queue.push(child_id);
            }
        }
    }

    // edges of deleted nodes come first, followed by the ones to remove explicitly
    let (mut matching_edges, other_edges): (Vec<_>, Vec<_>) = edges
        .iter()
        .filter(|edge| edge.deletable != Some(false))
        .cloned()
        .partition(|edge| {
            matching_node_ids.contains(edge.source.as_str())
                || matching_node_ids.contains(edge.target.as_str())
        });
    matching_edges.extend(
        other_edges
            .into_iter()
            .filter(|edge| edge_ids_to_remove.contains(&edge.id)),
    );

    DeleteElements {
        nodes: filter_nodes(nodes, |node| matching_node_ids.contains(node.id.as_str())),
        edges: matching_edges,
    }
}

/// What an `onBeforeDelete` callback answers.
#[derive(Clone, Debug, PartialEq)]
pub enum OnBeforeDeleteResult<N = (), E = ()> {
    /// `true` in the original.
    Delete,
    /// `false` in the original.
    Cancel,
    /// Delete these elements instead.
    Elements(DeleteElements<N, E>),
}

impl<N, E> OnBeforeDeleteResult<N, E> {
    /// Returns the elements to delete, given the ones that were passed to the callback.
    pub fn resolve(self, elements: DeleteElements<N, E>) -> DeleteElements<N, E> {
        match self {
            OnBeforeDeleteResult::Delete => elements,
            OnBeforeDeleteResult::Cancel => DeleteElements {
                nodes: vec![],
                edges: vec![],
            },
            OnBeforeDeleteResult::Elements(elements) => elements,
        }
    }
}

/// Returns the absolute extent of a node or a drag item, based on its `extent`, `parent_id` and
/// `expand_parent`.
pub fn get_node_extent<D>(
    extent: Option<NodeExtent>,
    parent_id: Option<&str>,
    expand_parent: bool,
    node_lookup: &NodeLookup<D>,
    node_extent: Option<CoordinateExtent>,
    on_error: Option<OnError>,
) -> Option<CoordinateExtent> {
    let parent = parent_id.and_then(|id| node_lookup.get(id));

    match (extent, parent) {
        (Some(NodeExtent::Parent), _) if expand_parent => None,
        (Some(NodeExtent::Parent), None) => {
            if let Some(on_error) = on_error {
                on_error("005", &error_messages::error005());
            }
            None
        }
        (Some(NodeExtent::Parent), Some(parent)) => {
            let rect = node_to_rect(parent, [0.0, 0.0]);
            (rect.width != 0.0 && rect.height != 0.0).then_some({
                [
                    [rect.x, rect.y],
                    [rect.x + rect.width, rect.y + rect.height],
                ]
            })
        }
        (Some(NodeExtent::Coordinate(extent)), Some(parent)) => {
            let XYPosition { x, y } = parent.internals.position_absolute;
            Some(extent.map(|corner| [corner[0] + x, corner[1] + y]))
        }
        (Some(NodeExtent::Coordinate(extent)), None) => Some(extent),
        (None, _) => node_extent,
    }
}
