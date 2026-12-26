use super::get_node_dimensions;
use crate::types::{NodeLookup, NodeOrigin, XYPosition};

/// Returns the position a node needs to stay in place when its parent changes to `parent_id`, or
/// `None` if the parent can't be changed. The original passes the position to a callback.
pub fn change_parent_node<D>(
    node_id: &str,
    node_lookup: &NodeLookup<D>,
    parent_id: Option<&str>,
    node_origin: NodeOrigin,
) -> Option<XYPosition> {
    let Some(node) = node_lookup.get(node_id) else {
        log::warn!("change_parent_node: Node \"{node_id}\" does not exist");
        return None;
    };

    if parent_id == Some(node_id) {
        return None;
    }

    let parent_position = match parent_id {
        None => XYPosition::default(),
        Some(parent_id) => match node_lookup.get(parent_id) {
            Some(parent) => parent.internals.position_absolute,
            None => {
                log::warn!("change_parent_node: Parent node \"{parent_id}\" does not exist");
                return None;
            }
        },
    };

    let child_position = node.internals.position_absolute;
    let origin = node.origin.unwrap_or(node_origin);
    let dimensions = get_node_dimensions(node);

    Some(XYPosition {
        x: child_position.x + origin[0] * dimensions.width - parent_position.x,
        y: child_position.y + origin[1] * dimensions.height - parent_position.y,
    })
}
