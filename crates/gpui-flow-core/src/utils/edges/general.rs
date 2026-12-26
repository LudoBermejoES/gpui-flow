use std::sync::Arc;

use crate::{
    types::{
        Connection, Dimensions, EdgeBase, InternalNodeBase, OnError, Rect, Transform, XYPosition,
        ZIndexMode,
    },
    utils::{box_to_rect, error_messages, get_bounds_of_boxes, get_overlapping_area, node_to_box},
};

/// Returns `[centerX, centerY, offsetX, offsetY]`. This is used for straight edges and simple
/// smoothstep edges (LTR, RTL, BTT, TTB).
pub fn get_edge_center(source: XYPosition, target: XYPosition) -> [f64; 4] {
    let center = |source: f64, target: f64, offset: f64| {
        if target < source {
            target + offset
        } else {
            target - offset
        }
    };
    let x_offset = (target.x - source.x).abs() / 2.0;
    let y_offset = (target.y - source.y).abs() / 2.0;

    [
        center(source.x, target.x, x_offset),
        center(source.y, target.y, y_offset),
        x_offset,
        y_offset,
    ]
}

/// Returns the z-index for an edge based on the nodes it connects and whether it is selected.
/// By default, edges are rendered below nodes. This behaviour is different for edges that are
/// connected to nodes with a parent, as they are rendered above the parent node.
pub fn get_elevated_edge_z_index<D>(
    source_node: &InternalNodeBase<D>,
    target_node: &InternalNodeBase<D>,
    selected: bool,
    z_index: i64,
    elevate_on_select: bool,
    z_index_mode: ZIndexMode,
) -> i64 {
    if z_index_mode == ZIndexMode::Manual {
        return z_index;
    }

    let edge_z = if elevate_on_select && selected {
        z_index + 1000
    } else {
        z_index
    };
    let node_z = |node: &InternalNodeBase<D>| {
        if node.parent_id.is_some() || (elevate_on_select && node.selected == Some(true)) {
            node.internals.z
        } else {
            0
        }
    };

    edge_z + node_z(source_node).max(node_z(target_node))
}

/// Checks if the bounds of both nodes overlap with a pane of the given size.
pub fn is_edge_visible<D>(
    source_node: &InternalNodeBase<D>,
    target_node: &InternalNodeBase<D>,
    pane: Dimensions,
    [tx, ty, t_scale]: Transform,
) -> bool {
    let mut edge_box = get_bounds_of_boxes(
        node_to_box(source_node, [0.0, 0.0]),
        node_to_box(target_node, [0.0, 0.0]),
    );

    if edge_box.x == edge_box.x2 {
        edge_box.x2 += 1.0;
    }

    if edge_box.y == edge_box.y2 {
        edge_box.y2 += 1.0;
    }

    let view_rect = Rect {
        x: -tx / t_scale,
        y: -ty / t_scale,
        width: pane.width / t_scale,
        height: pane.height / t_scale,
    };

    get_overlapping_area(view_rect, box_to_rect(edge_box)) > 0.0
}

/// Generates the id of an edge from its connection.
pub type GetEdgeId<'a> = &'a dyn Fn(&Connection) -> String;

/// The default edge id generator. Generates an id based on the source, target, and handles.
pub fn get_edge_id(connection: &Connection) -> String {
    format!(
        "xy-edge__{}{}-{}{}",
        connection.source,
        connection.source_handle.as_deref().unwrap_or(""),
        connection.target,
        connection.target_handle.as_deref().unwrap_or(""),
    )
}

fn connection_exists<D>(edge: &EdgeBase<D>, edges: &[Arc<EdgeBase<D>>]) -> bool {
    fn handle(id: &Option<String>) -> Option<&str> {
        id.as_deref().filter(|id| !id.is_empty())
    }

    edges.iter().any(|el| {
        el.source == edge.source
            && el.target == edge.target
            && handle(&el.source_handle) == handle(&edge.source_handle)
            && handle(&el.target_handle) == handle(&edge.target_handle)
    })
}

/// What [`add_edge`] accepts.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeOrConnection<D = ()> {
    Edge(Arc<EdgeBase<D>>),
    Connection(Connection),
}

impl<D> From<EdgeBase<D>> for EdgeOrConnection<D> {
    fn from(edge: EdgeBase<D>) -> Self {
        EdgeOrConnection::Edge(Arc::new(edge))
    }
}

impl<D> From<Arc<EdgeBase<D>>> for EdgeOrConnection<D> {
    fn from(edge: Arc<EdgeBase<D>>) -> Self {
        EdgeOrConnection::Edge(edge)
    }
}

impl<D> From<Connection> for EdgeOrConnection<D> {
    fn from(connection: Connection) -> Self {
        EdgeOrConnection::Connection(connection)
    }
}

#[derive(Clone, Copy, Default)]
pub struct AddEdgeOptions<'a> {
    /// Generates the id of the edge if a connection is added. Default: [`get_edge_id`]
    pub get_edge_id: Option<GetEdgeId<'a>>,
    /// Called when the edge has no source or target.
    pub on_error: Option<OnError<'a>>,
}

/// Returns the edges with the new edge added.
///
/// If an edge with the same `target` and `source` already exists (and the same `target_handle` and
/// `source_handle` if those are set), then this util won't add a new edge even if the `id` is
/// different.
pub fn add_edge<D: Default>(
    edge_params: impl Into<EdgeOrConnection<D>>,
    edges: &[Arc<EdgeBase<D>>],
    options: AddEdgeOptions,
) -> Vec<Arc<EdgeBase<D>>> {
    let edge = match edge_params.into() {
        EdgeOrConnection::Edge(edge) => edge,
        EdgeOrConnection::Connection(connection) => Arc::new(EdgeBase {
            id: options.get_edge_id.unwrap_or(&get_edge_id)(&connection),
            source: connection.source,
            target: connection.target,
            source_handle: connection.source_handle,
            target_handle: connection.target_handle,
            ..Default::default()
        }),
    };
    let mut edges = edges.to_vec();

    if edge.source.is_empty() || edge.target.is_empty() {
        if let Some(on_error) = options.on_error {
            on_error("006", &error_messages::error006());
        }
    } else if !connection_exists(&edge, &edges) {
        edges.push(edge);
    }

    edges
}

#[derive(Clone, Copy)]
pub struct ReconnectEdgeOptions<'a> {
    /// Should the id of the old edge be replaced with the new connection id. Default: `true`
    pub should_replace_id: bool,
    /// Generates the id of the edge. Default: [`get_edge_id`]
    pub get_edge_id: Option<GetEdgeId<'a>>,
    /// Called when the connection has no source or target or when the old edge doesn't exist.
    pub on_error: Option<OnError<'a>>,
}

impl Default for ReconnectEdgeOptions<'_> {
    fn default() -> Self {
        Self {
            should_replace_id: true,
            get_edge_id: None,
            on_error: None,
        }
    }
}

/// Returns the edges with `old_edge` moved to the new connection.
pub fn reconnect_edge<D: Clone>(
    old_edge: &EdgeBase<D>,
    new_connection: Connection,
    edges: &[Arc<EdgeBase<D>>],
    options: ReconnectEdgeOptions,
) -> Vec<Arc<EdgeBase<D>>> {
    let error = if new_connection.source.is_empty() || new_connection.target.is_empty() {
        Some(("006", error_messages::error006()))
    } else if !edges.iter().any(|edge| edge.id == old_edge.id) {
        Some(("007", error_messages::error007(&old_edge.id)))
    } else {
        None
    };
    if let Some((id, message)) = error {
        if let Some(on_error) = options.on_error {
            on_error(id, &message);
        }
        return edges.to_vec();
    }

    // Remove old edge and create the new edge with parameters of old edge.
    let mut edge = old_edge.clone();
    if options.should_replace_id {
        edge.id = options.get_edge_id.unwrap_or(&get_edge_id)(&new_connection);
    }
    edge.source = new_connection.source;
    edge.target = new_connection.target;
    edge.source_handle = new_connection.source_handle;
    edge.target_handle = new_connection.target_handle;

    edges
        .iter()
        .filter(|edge| edge.id != old_edge.id)
        .cloned()
        .chain([Arc::new(edge)])
        .collect()
}
