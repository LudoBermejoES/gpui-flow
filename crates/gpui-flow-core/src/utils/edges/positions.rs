use crate::{
    types::{
        ConnectionMode, Dimensions, EdgePosition, HandleBounds, HandleType, InternalNodeBase,
        OnError, Position, XYPosition,
    },
    utils::{error_messages, get_node_dimensions},
};

pub struct GetEdgePositionParams<'a, D = ()> {
    pub id: &'a str,
    pub source_node: &'a InternalNodeBase<D>,
    pub source_handle: Option<&'a str>,
    pub target_node: &'a InternalNodeBase<D>,
    pub target_handle: Option<&'a str>,
    pub connection_mode: ConnectionMode,
    pub on_error: Option<OnError<'a>>,
}

fn is_node_initialized<D>(node: &InternalNodeBase<D>) -> bool {
    let has_handles = node
        .handles
        .as_ref()
        .is_some_and(|handles| !handles.is_empty());

    let has_width = [node.measured.width, node.width, node.initial_width]
        .into_iter()
        .flatten()
        .any(|width| width != 0.0);

    (node.internals.handle_bounds.is_some() || has_handles) && has_width
}

/// Returns the start and end of an edge, or `None` if a node is not measured or a handle is missing.
pub fn get_edge_position<D>(params: GetEdgePositionParams<'_, D>) -> Option<EdgePosition> {
    let GetEdgePositionParams {
        source_node,
        target_node,
        ..
    } = params;

    if !is_node_initialized(source_node) || !is_node_initialized(target_node) {
        return None;
    }

    let source_bounds = source_node.internals.handle_bounds.as_ref();
    let target_bounds = target_node.internals.handle_bounds.as_ref();

    let source_handle = get_handle(
        source_bounds.into_iter().flat_map(|bounds| &bounds.source),
        params.source_handle,
    );
    let target_handle = get_handle(
        target_bounds.into_iter().flat_map(|bounds| {
            // when connection type is loose we can define all handles as sources and connect source -> source
            let sources = match params.connection_mode {
                ConnectionMode::Strict => &[][..],
                ConnectionMode::Loose => &bounds.source,
            };
            bounds.target.iter().chain(sources)
        }),
        params.target_handle,
    );

    let (Some(source_handle), Some(target_handle)) = (source_handle, target_handle) else {
        if let Some(on_error) = params.on_error {
            let (handle_type, handle_id) = match source_handle {
                None => (HandleType::Source, params.source_handle),
                Some(_) => (HandleType::Target, params.target_handle),
            };
            on_error(
                "008",
                &error_messages::error008(handle_type, handle_id, params.id),
            );
        }
        return None;
    };

    let source = get_handle_position(source_node, Some(source_handle), Position::Bottom, false);
    let target = get_handle_position(target_node, Some(target_handle), Position::Top, false);

    Some(EdgePosition {
        source_x: source.x,
        source_y: source.y,
        target_x: target.x,
        target_y: target.y,
        source_position: source_handle.position,
        target_position: target_handle.position,
    })
}

/// Returns the absolute position of a handle at the side it is facing, or its center.
/// Without a handle, the node itself is used with the fallback position.
pub fn get_handle_position<D>(
    node: &InternalNodeBase<D>,
    handle: Option<&HandleBounds>,
    fallback_position: Position,
    center: bool,
) -> XYPosition {
    let node_position = node.internals.position_absolute;
    let x = handle.map_or(0.0, |handle| handle.x) + node_position.x;
    let y = handle.map_or(0.0, |handle| handle.y) + node_position.y;
    let Dimensions { width, height } = match handle {
        Some(handle) => Dimensions {
            width: handle.width,
            height: handle.height,
        },
        None => get_node_dimensions(node),
    };

    if center {
        return XYPosition::new(x + width / 2.0, y + height / 2.0);
    }

    match handle.map_or(fallback_position, |handle| handle.position) {
        Position::Top => XYPosition::new(x + width / 2.0, y),
        Position::Right => XYPosition::new(x + width, y + height / 2.0),
        Position::Bottom => XYPosition::new(x + width / 2.0, y + height),
        Position::Left => XYPosition::new(x, y + height / 2.0),
    }
}

/// If no handle id is given, we use the first handle, otherwise we check for the id.
fn get_handle<'a>(
    mut bounds: impl Iterator<Item = &'a HandleBounds>,
    handle_id: Option<&str>,
) -> Option<&'a HandleBounds> {
    match handle_id {
        None | Some("") => bounds.next(),
        Some(handle_id) => bounds.find(|handle| handle.id.as_deref() == Some(handle_id)),
    }
}
