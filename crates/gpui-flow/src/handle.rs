//! Port of `packages/system/src/xyhandle`: finding and validating handles while connecting.
//!
//! The original looks handles up in the DOM. Here [`ConnectableHandles`] keeps what it reads from
//! class names, and [`handle_at`] replaces `elementFromPoint`.

use std::collections::HashMap;

use gpui_flow_core::{
    Connection, ConnectionMode, HandleBounds, HandleType, InternalNodeBase, NodeLookup, Position,
    Rect, XYPosition, get_handle_position, get_overlapping_area,
};

/// Added to the connection radius when looking for nodes that may own the closest handle.
const ADDITIONAL_DISTANCE: f64 = 250.0;

/// Identifies a handle, `data-id` upstream.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HandleRef {
    pub node_id: String,
    pub id: Option<String>,
    pub r#type: HandleType,
}

impl From<&HandleBounds> for HandleRef {
    fn from(handle: &HandleBounds) -> Self {
        Self {
            node_id: handle.node_id.clone(),
            id: handle.id.clone(),
            r#type: handle.r#type,
        }
    }
}

/// `isConnectable`, `isConnectableStart` and `isConnectableEnd` of a rendered handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandleConnectable {
    pub connectable: bool,
    pub start: bool,
    pub end: bool,
}

impl Default for HandleConnectable {
    fn default() -> Self {
        Self {
            connectable: true,
            start: true,
            end: true,
        }
    }
}

/// Settings of the rendered handles. Handles that are not listed can be connected.
pub type ConnectableHandles = HashMap<HandleRef, HandleConnectable>;

/// The outcome of [`is_valid_handle`].
#[derive(Clone, Debug, PartialEq)]
pub struct HandleValidation {
    pub is_valid: bool,
    pub connection: Connection,
    pub to_handle: Option<HandleBounds>,
}

fn all_handles<D>(node: &InternalNodeBase<D>) -> impl Iterator<Item = &HandleBounds> {
    node.internals
        .handle_bounds
        .iter()
        .flat_map(|bounds| bounds.source.iter().chain(&bounds.target))
}

/// The rectangle of a node in flow coordinates.
pub(crate) fn node_rect<D>(node: &InternalNodeBase<D>) -> Rect {
    let XYPosition { x, y } = node.internals.position_absolute;
    Rect {
        x,
        y,
        width: node
            .measured
            .width
            .or(node.width)
            .or(node.initial_width)
            .unwrap_or(0.0),
        height: node
            .measured
            .height
            .or(node.height)
            .or(node.initial_height)
            .unwrap_or(0.0),
    }
}

pub(crate) fn contains(rect: Rect, position: XYPosition) -> bool {
    position.x >= rect.x
        && position.y >= rect.y
        && position.x <= rect.x + rect.width
        && position.y <= rect.y + rect.height
}

/// The handle of `node` at a flow position. Later handles are painted on top.
pub fn handle_at<D>(node: &InternalNodeBase<D>, position: XYPosition) -> Option<&HandleBounds> {
    let origin = node.internals.position_absolute;
    all_handles(node)
        .filter(|handle| {
            let rect = Rect {
                x: origin.x + handle.x,
                y: origin.y + handle.y,
                width: handle.width,
                height: handle.height,
            };
            contains(rect, position)
        })
        .last()
}

/// `getClosestHandle`: the handle within `connection_radius` of a flow position. The returned
/// bounds hold the absolute position of the handle's connection point.
pub fn get_closest_handle<D>(
    position: XYPosition,
    connection_radius: f64,
    node_lookup: &NodeLookup<D>,
    from_handle: &HandleBounds,
) -> Option<HandleBounds> {
    let distance = connection_radius + ADDITIONAL_DISTANCE;
    let area = Rect {
        x: position.x - distance,
        y: position.y - distance,
        width: distance * 2.0,
        height: distance * 2.0,
    };
    let mut closest: Vec<HandleBounds> = Vec::new();
    let mut min_distance = f64::INFINITY;

    for node in node_lookup.values() {
        if get_overlapping_area(area, node_rect(node)) <= 0.0 {
            continue;
        }
        for handle in all_handles(node) {
            if HandleRef::from(handle) == HandleRef::from(from_handle) {
                continue;
            }
            let XYPosition { x, y } =
                get_handle_position(node, Some(handle), handle.position, true);
            let distance = (x - position.x).hypot(y - position.y);
            if distance > connection_radius || distance > min_distance {
                continue;
            }
            if distance < min_distance {
                closest.clear();
                min_distance = distance;
            }
            closest.push(HandleBounds {
                x,
                y,
                ..handle.clone()
            });
        }
    }

    // when handles lie on top of each other we prefer the opposite type
    let opposite = closest
        .iter()
        .position(|handle| handle.r#type != from_handle.r#type)
        .unwrap_or(0);
    (!closest.is_empty()).then(|| closest.swap_remove(opposite))
}

/// `getHandle`
pub fn get_handle<D>(
    node_id: &str,
    handle_type: HandleType,
    handle_id: Option<&str>,
    node_lookup: &NodeLookup<D>,
    connection_mode: ConnectionMode,
    with_absolute_position: bool,
) -> Option<HandleBounds> {
    let node = node_lookup.get(node_id)?;
    let mut handles = all_handles(node)
        .filter(|handle| connection_mode == ConnectionMode::Loose || handle.r#type == handle_type);
    let handle = match handle_id {
        Some(id) => handles.find(|handle| handle.id.as_deref() == Some(id)),
        None => handles.next(),
    }?;
    let mut result = handle.clone();
    if with_absolute_position {
        let XYPosition { x, y } = get_handle_position(node, Some(handle), handle.position, true);
        (result.x, result.y) = (x, y);
    }
    Some(result)
}

/// `isConnectionValid`: `None` while the pointer is not near any handle.
pub fn is_connection_valid(is_inside_radius: bool, is_handle_valid: bool) -> Option<bool> {
    if is_handle_valid {
        Some(true)
    } else {
        is_inside_radius.then_some(false)
    }
}

/// `isValidHandle`: the connection that ending on `handle` would create, and whether it is allowed.
pub fn is_valid_handle<D>(
    handle: &HandleRef,
    from: &HandleRef,
    connection_mode: ConnectionMode,
    connectable: &ConnectableHandles,
    is_valid_connection: impl Fn(&Connection) -> bool,
    node_lookup: &NodeLookup<D>,
) -> HandleValidation {
    let (source, target) = match from.r#type {
        HandleType::Target => (handle, from),
        HandleType::Source => (from, handle),
    };
    let connection = Connection {
        source: source.node_id.clone(),
        source_handle: source.id.clone(),
        target: target.node_id.clone(),
        target_handle: target.id.clone(),
    };
    let flags = connectable.get(handle).copied().unwrap_or_default();
    let allowed = flags.connectable
        && flags.end
        && match connection_mode {
            // no source to source or target to target edges
            ConnectionMode::Strict => handle.r#type != from.r#type,
            ConnectionMode::Loose => handle.node_id != from.node_id || handle.id != from.id,
        };

    HandleValidation {
        is_valid: allowed && is_valid_connection(&connection),
        connection,
        to_handle: get_handle(
            &handle.node_id,
            handle.r#type,
            handle.id.as_deref(),
            node_lookup,
            connection_mode,
            true,
        ),
    }
}

/// Where a connection line starts, `getHandlePosition(..., Position.Left, true)`.
pub(crate) fn handle_center<D>(node: &InternalNodeBase<D>, handle: &HandleBounds) -> XYPosition {
    get_handle_position(node, Some(handle), Position::Left, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::lookup;

    fn handle(node: &str, r#type: HandleType) -> HandleRef {
        HandleRef {
            node_id: node.into(),
            id: None,
            r#type,
        }
    }

    // `lookup` puts 100x40 nodes at the given positions, with a target handle in the center of the
    // top and a source handle in the center of the bottom

    #[test]
    fn finds_the_closest_handle_within_the_radius() {
        let nodes = lookup(&[("a", 0.0, 0.0), ("b", 0.0, 100.0), ("c", 200.0, 100.0)]);
        let from = get_handle(
            "a",
            HandleType::Source,
            None,
            &nodes,
            ConnectionMode::Strict,
            false,
        )
        .unwrap();
        let find = |x, y| {
            get_closest_handle(XYPosition { x, y }, 20.0, &nodes, &from)
                .map(|handle| (handle.node_id, handle.r#type))
        };
        assert_eq!(find(55.0, 110.0), Some(("b".into(), HandleType::Target)));
        assert_eq!(find(245.0, 90.0), Some(("c".into(), HandleType::Target)));
        assert_eq!(
            find(55.0, 122.0 - 1.0),
            Some(("b".into(), HandleType::Source))
        );
        assert_eq!(find(150.0, 70.0), None);
        assert_eq!(find(50.0, 40.0), None, "ignores the handle it started from");
    }

    #[test]
    fn prefers_the_opposite_type_for_overlapping_handles() {
        // the source handle of `b` lies on the target handle of `c`
        let nodes = lookup(&[("a", 500.0, 0.0), ("b", 0.0, 0.0), ("c", 0.0, 40.0)]);
        for (r#type, expected) in [(HandleType::Source, "c"), (HandleType::Target, "b")] {
            let from = get_handle("a", r#type, None, &nodes, ConnectionMode::Strict, false);
            let position = XYPosition { x: 50.0, y: 40.0 };
            let closest = get_closest_handle(position, 20.0, &nodes, &from.unwrap()).unwrap();
            assert_eq!(closest.node_id, expected);
        }
    }

    #[test]
    fn validates_types_flags_and_the_user_callback() {
        let nodes = lookup(&[("a", 0.0, 0.0), ("b", 0.0, 100.0)]);
        let validate = |to: &HandleRef, from: &HandleRef, mode, flags: &ConnectableHandles, ok| {
            is_valid_handle(to, from, mode, flags, |_| ok, &nodes)
        };
        let (a_source, b_target, b_source) = (
            handle("a", HandleType::Source),
            handle("b", HandleType::Target),
            handle("b", HandleType::Source),
        );
        let none = ConnectableHandles::new();
        let strict = ConnectionMode::Strict;

        let result = validate(&b_target, &a_source, strict, &none, true);
        assert!(result.is_valid);
        assert_eq!(
            (&*result.connection.source, &*result.connection.target),
            ("a", "b")
        );
        // starting at the target creates the same edge
        let reversed = validate(&a_source, &b_target, strict, &none, true);
        assert_eq!(reversed.connection, result.connection);

        assert!(!validate(&b_source, &a_source, strict, &none, true).is_valid);
        assert!(validate(&b_source, &a_source, ConnectionMode::Loose, &none, true).is_valid);
        assert!(!validate(&a_source, &a_source, ConnectionMode::Loose, &none, true).is_valid);
        assert!(!validate(&b_target, &a_source, strict, &none, false).is_valid);

        let no_end = HandleConnectable {
            end: false,
            ..HandleConnectable::default()
        };
        let flags = ConnectableHandles::from([(b_target.clone(), no_end)]);
        assert!(!validate(&b_target, &a_source, strict, &flags, true).is_valid);
    }

    #[test]
    fn connection_validity_is_unknown_away_from_handles() {
        assert_eq!(is_connection_valid(false, false), None);
        assert_eq!(is_connection_valid(true, false), Some(false));
        assert_eq!(is_connection_valid(false, true), Some(true));
    }
}
