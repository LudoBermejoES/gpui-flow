use std::sync::Arc;

use crate::types::{ConnectionLookup, ConnectionMap, HandleType, NodeConnection};

/// Returns the key under which the connections of a node are stored in the connection lookup.
/// Without a handle type, the key covers all connections of the node. A handle id is only used
/// together with a handle type, because handle ids are only unique per handle type.
pub fn get_connection_lookup_key(
    node_id: &str,
    handle_type: Option<HandleType>,
    handle_id: Option<&str>,
) -> String {
    match (handle_type.map(HandleType::as_str), handle_id) {
        (None, _) => node_id.to_owned(),
        (Some(handle_type), None | Some("")) => format!("{node_id}-{handle_type}"),
        (Some(handle_type), Some(handle_id)) => format!("{node_id}-{handle_type}-{handle_id}"),
    }
}

/// Returns the connections of a node, optionally filtered by handle type and handle id.
pub fn get_connections_from_lookup(
    connection_lookup: &ConnectionLookup,
    node_id: &str,
    handle_type: Option<HandleType>,
    handle_id: Option<&str>,
) -> Vec<NodeConnection> {
    connection_lookup
        .get(&get_connection_lookup_key(node_id, handle_type, handle_id))
        .map(|connections| connections.values().cloned().collect())
        .unwrap_or_default()
}

pub fn are_connection_maps_equal(a: Option<&ConnectionMap>, b: Option<&ConnectionMap>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
        (None, None) => true,
        _ => false,
    }
}

/// Calls the callback with all connections in `a` that are not in `b`, if there are any.
pub fn handle_connection_change(
    a: &ConnectionMap,
    b: &ConnectionMap,
    cb: impl FnOnce(Vec<NodeConnection>),
) {
    let diff: Vec<_> = a
        .iter()
        .filter(|(key, connection)| b.get(*key) != Some(connection))
        .map(|(_, connection)| connection.clone())
        .collect();

    if !diff.is_empty() {
        cb(diff);
    }
}
