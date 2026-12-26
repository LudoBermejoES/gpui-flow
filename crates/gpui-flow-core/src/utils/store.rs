use std::{
    collections::{HashMap, HashSet},
    mem,
    sync::Arc,
};

use indexmap::{IndexMap, map::Entry};

use super::{
    clamp_position, clamp_position_to_parent, get_bounds_of_rects, get_connection_lookup_key,
    get_node_dimensions, get_node_position_with_origin, js_round, node_to_rect,
};
use crate::{
    changes::{DimensionChange, NodeChange, SetAttributes, dimension_change, position_change},
    types::{
        ConnectionLookup, CoordinateExtent, Dimensions, EdgeBase, EdgeLookup, HandleBounds,
        HandleType, INFINITE_EXTENT, InternalNodeBase, InternalNodeUpdate, NodeBase,
        NodeConnection, NodeExtent, NodeHandleBounds, NodeInternals, NodeLookup, NodeOrigin,
        ParentLookup, Rect, XYPosition, ZIndexMode,
    },
};

const SELECTED_NODE_Z: i64 = 1000;
const ROOT_PARENT_Z_INCREMENT: i64 = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UpdateNodesOptions {
    pub node_origin: NodeOrigin,
    pub node_extent: CoordinateExtent,
    pub elevate_nodes_on_select: bool,
    pub z_index_mode: ZIndexMode,
    /// Keep the internal node if the user node is the same `Arc` as before.
    pub check_equality: bool,
}

impl Default for UpdateNodesOptions {
    fn default() -> Self {
        Self {
            node_origin: [0.0, 0.0],
            node_extent: INFINITE_EXTENT,
            elevate_nodes_on_select: true,
            z_index_mode: ZIndexMode::Basic,
            check_equality: true,
        }
    }
}

impl UpdateNodesOptions {
    fn selected_node_z(&self) -> i64 {
        if self.elevate_nodes_on_select && self.z_index_mode != ZIndexMode::Manual {
            SELECTED_NODE_Z
        } else {
            0
        }
    }
}

fn get_position_absolute<D>(
    node: &InternalNodeBase<D>,
    node_origin: NodeOrigin,
    node_extent: CoordinateExtent,
) -> XYPosition {
    let extent = match node.extent {
        Some(NodeExtent::Coordinate(extent)) => extent,
        _ => node_extent,
    };
    clamp_position(
        get_node_position_with_origin(node, node_origin),
        extent,
        get_node_dimensions(node),
    )
}

/// Recalculates the absolute position of all nodes, e.g. after the node origin or extent changed.
pub fn update_absolute_positions<D>(
    node_lookup: &mut NodeLookup<D>,
    parent_lookup: &mut ParentLookup,
    options: &UpdateNodesOptions,
) {
    for index in 0..node_lookup.len() {
        let node = &mut node_lookup[index];
        if node.parent_id.is_some() {
            let id = node.id.clone();
            update_child_node(
                &id,
                node_lookup,
                parent_lookup,
                options,
                None,
                &mut HashSet::new(),
            );
        } else {
            node.internals.position_absolute =
                get_position_absolute(node, options.node_origin, options.node_extent);
        }
    }
}

fn parse_handles<D>(
    user_node: &NodeBase<D>,
    previous_handle_bounds: Option<NodeHandleBounds>,
) -> Option<NodeHandleBounds> {
    let Some(handles) = &user_node.handles else {
        // if the user re-initializes the node or removes `measured` for whatever reason,
        // we reset the handle bounds so that the node gets re-measured
        return user_node.measured.and(previous_handle_bounds);
    };

    let mut bounds = NodeHandleBounds::default();
    for handle in handles {
        let handle_bounds = HandleBounds {
            id: handle.id.clone(),
            node_id: user_node.id.clone(),
            x: handle.x,
            y: handle.y,
            position: handle.position,
            r#type: handle.r#type,
            width: handle.width.unwrap_or(1.0),
            height: handle.height.unwrap_or(1.0),
        };
        match handle.r#type {
            HandleType::Source => bounds.source.push(handle_bounds),
            HandleType::Target => bounds.target.push(handle_bounds),
        }
    }
    Some(bounds)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdoptUserNodesReturn {
    pub nodes_initialized: bool,
    pub has_selected_nodes: bool,
    /// Ids of the internal nodes that were added, changed or removed.
    pub updated_nodes: HashSet<String>,
}

/// Rebuilds `node_lookup` and `parent_lookup` from the nodes provided by the user.
pub fn adopt_user_nodes<D>(
    nodes: &[Arc<NodeBase<D>>],
    node_lookup: &mut NodeLookup<D>,
    parent_lookup: &mut ParentLookup,
    options: &UpdateNodesOptions,
) -> AdoptUserNodesReturn {
    let mut previous_lookup = mem::take(node_lookup);
    parent_lookup.clear();

    let mut result = AdoptUserNodesReturn {
        nodes_initialized: !nodes.is_empty(),
        ..Default::default()
    };
    let mut subflows = nodes
        .iter()
        .any(|node| node.parent_id.is_some())
        .then(SubflowContext::default);

    for user_node in nodes {
        let previous = previous_lookup
            .swap_remove(&user_node.id)
            // the same id twice
            .or_else(|| node_lookup.get(&user_node.id).cloned());

        let internal_node = match previous {
            Some(previous)
                if options.check_equality
                    && Arc::ptr_eq(user_node, &previous.internals.user_node) =>
            {
                previous
            }
            previous => {
                result.updated_nodes.insert(user_node.id.clone());
                create_internal_node(user_node, previous, options)
            }
        };

        if (internal_node.measured.width.is_none() || internal_node.measured.height.is_none())
            && internal_node.hidden != Some(true)
        {
            result.nodes_initialized = false;
        }
        result.has_selected_nodes |= user_node.selected == Some(true);

        node_lookup.insert(user_node.id.clone(), internal_node);

        if let Some(context) = &mut subflows {
            context.resolve_node(
                &user_node.id,
                node_lookup,
                parent_lookup,
                options,
                &mut result.updated_nodes,
            );
        }
    }

    // Any deferred child node which has not been processed yet is missing a parent node
    if cfg!(debug_assertions) {
        for (parent_id, child_ids) in subflows.iter().flat_map(|context| &context.deferred) {
            for child_id in child_ids {
                log::warn!(
                    "Parent node with id \"{parent_id}\" is missing for child node with id \"{child_id}\""
                );
            }
        }
    }

    // An unchanged parent can lose its last child without receiving a new user node.
    for node in node_lookup.values_mut() {
        if node.internals.is_parent && !parent_lookup.contains_key(&node.id) {
            node.internals.is_parent = false;
            result.updated_nodes.insert(node.id.clone());
        }
    }

    // what is left was removed
    result.updated_nodes.extend(previous_lookup.into_keys());
    result
}

fn create_internal_node<D>(
    user_node: &Arc<NodeBase<D>>,
    previous: Option<InternalNodeBase<D>>,
    options: &UpdateNodesOptions,
) -> InternalNodeBase<D> {
    let mut node = InternalNodeBase {
        measured: user_node.measured.unwrap_or_default(),
        internals: NodeInternals {
            position_absolute: XYPosition::default(),
            z: calculate_z(user_node, options),
            root_parent_index: None,
            user_node: user_node.clone(),
            handle_bounds: parse_handles(
                user_node,
                previous.and_then(|previous| previous.internals.handle_bounds),
            ),
            is_parent: false,
        },
    };
    node.internals.position_absolute =
        get_position_absolute(&node, options.node_origin, options.node_extent);
    node
}

#[derive(Default)]
struct SubflowContext {
    root_parent_index: i64,
    processed: HashSet<String>,
    /// Child nodes grouped by the parent id they are waiting for.
    deferred: HashMap<String, Vec<String>>,
}

impl SubflowContext {
    fn resolve_node<D>(
        &mut self,
        node_id: &str,
        node_lookup: &mut NodeLookup<D>,
        parent_lookup: &mut ParentLookup,
        options: &UpdateNodesOptions,
        updated_nodes: &mut HashSet<String>,
    ) {
        // The parent may appear later in the nodes or may itself still be deferred.
        if let Some(parent_id) = &node_lookup[node_id].parent_id {
            if !self.processed.contains(parent_id) {
                self.deferred
                    .entry(parent_id.clone())
                    .or_default()
                    .push(node_id.to_owned());
                return;
            }

            update_child_node(
                node_id,
                node_lookup,
                parent_lookup,
                options,
                Some(&mut self.root_parent_index),
                updated_nodes,
            );
        }

        self.processed.insert(node_id.to_owned());

        // Processing this node may unblock multiple generations of descendants.
        for child_id in self.deferred.remove(node_id).unwrap_or_default() {
            self.resolve_node(
                &child_id,
                node_lookup,
                parent_lookup,
                options,
                updated_nodes,
            );
        }
    }
}

/// Updates the absolute position and z-index of a child node and the parent lookup.
fn update_child_node<D>(
    node_id: &str,
    node_lookup: &mut NodeLookup<D>,
    parent_lookup: &mut ParentLookup,
    options: &UpdateNodesOptions,
    root_parent_index: Option<&mut i64>,
    updated_nodes: &mut HashSet<String>,
) {
    let Some(parent_id) = node_lookup
        .get(node_id)
        .and_then(|node| node.parent_id.clone())
    else {
        return;
    };
    let Some(parent) = node_lookup.get_mut(&parent_id) else {
        log::warn!("Parent node {parent_id} not found.");
        return;
    };

    if let Some(root_parent_index) = root_parent_index {
        // We just want to set the root parent index for the first child
        if parent.parent_id.is_none()
            && parent.internals.root_parent_index.is_none()
            && options.z_index_mode == ZIndexMode::Auto
        {
            *root_parent_index += 1;
            parent.internals.root_parent_index = Some(*root_parent_index);
            parent.internals.z += *root_parent_index * ROOT_PARENT_Z_INCREMENT;
        }

        // But we need to continue from there also when the parent has not been updated
        if let Some(index) = parent.internals.root_parent_index {
            *root_parent_index = index;
        }
    }

    if !parent.internals.is_parent {
        parent.internals.is_parent = true;
        updated_nodes.insert(parent_id.clone());
    }

    let (position_absolute, z) =
        calculate_child_xyz(&node_lookup[node_id], &node_lookup[&parent_id], options);
    let internals = &mut node_lookup[node_id].internals;
    if position_absolute != internals.position_absolute || z != internals.z {
        internals.position_absolute = position_absolute;
        internals.z = z;
        updated_nodes.insert(node_id.to_owned());
    }

    parent_lookup
        .entry(parent_id)
        .or_default()
        .insert(node_id.to_owned());
}

fn calculate_z<D>(node: &NodeBase<D>, options: &UpdateNodesOptions) -> i64 {
    let selected_z = if node.selected == Some(true) {
        options.selected_node_z()
    } else {
        0
    };
    node.z_index.unwrap_or(0) + selected_z
}

fn calculate_child_xyz<D>(
    child: &InternalNodeBase<D>,
    parent: &InternalNodeBase<D>,
    options: &UpdateNodesOptions,
) -> (XYPosition, i64) {
    let parent_position = parent.internals.position_absolute;
    let child_dimensions = get_node_dimensions(child);
    let mut position = get_node_position_with_origin(child, options.node_origin);
    if let Some(NodeExtent::Coordinate(extent)) = child.extent {
        position = clamp_position(position, extent, child_dimensions);
    }

    let mut position_absolute = clamp_position(
        XYPosition {
            x: parent_position.x + position.x,
            y: parent_position.y + position.y,
        },
        options.node_extent,
        child_dimensions,
    );
    if child.extent == Some(NodeExtent::Parent) {
        position_absolute = clamp_position_to_parent(position_absolute, child_dimensions, parent);
    }

    let z = calculate_z(child, options).max(parent.internals.z + 1);
    (position_absolute, z)
}

/// A child that might expand its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct ParentExpandChild {
    pub id: String,
    pub parent_id: String,
    pub rect: Rect,
}

/// Returns the changes that make the parents big enough to contain their children.
pub fn handle_expand_parent<D>(
    children: &[ParentExpandChild],
    node_lookup: &NodeLookup<D>,
    parent_lookup: &ParentLookup,
    node_origin: NodeOrigin,
) -> Vec<NodeChange<D>> {
    let mut changes = Vec::new();
    let mut parent_expansions: IndexMap<&str, (Rect, &InternalNodeBase<D>)> = IndexMap::new();

    // determine the expanded rectangle the child nodes would take for each parent
    for child in children {
        let Some(parent) = node_lookup.get(&child.parent_id) else {
            continue;
        };
        let (expanded_rect, _) = parent_expansions
            .entry(&child.parent_id)
            .or_insert_with(|| (node_to_rect(parent, node_origin), parent));
        *expanded_rect = get_bounds_of_rects(*expanded_rect, child.rect);
    }

    for (parent_id, (expanded_rect, parent)) in parent_expansions {
        // determine the position & dimensions of the parent
        let position_absolute = parent.internals.position_absolute;
        let dimensions = get_node_dimensions(parent);
        let origin = parent.origin.unwrap_or(node_origin);

        // determine how much the parent expands in width and position
        let x_change = js_round((position_absolute.x - expanded_rect.x).max(0.0));
        let y_change = js_round((position_absolute.y - expanded_rect.y).max(0.0));

        let new_width = dimensions.width.max(js_round(expanded_rect.width));
        let new_height = dimensions.height.max(js_round(expanded_rect.height));

        let width_change = (new_width - dimensions.width) * origin[0];
        let height_change = (new_height - dimensions.height) * origin[1];

        // We need to correct the position of the parent node if the origin is not [0,0]
        if x_change > 0.0 || y_change > 0.0 || width_change != 0.0 || height_change != 0.0 {
            changes.push(position_change(
                parent_id,
                XYPosition {
                    x: parent.position.x - x_change + width_change,
                    y: parent.position.y - y_change + height_change,
                },
            ));

            // We move all child nodes in the opposite direction
            // so the x,y changes of the parent do not move the children
            for child_id in parent_lookup.get(parent_id).into_iter().flatten() {
                if children.iter().any(|child| child.id == *child_id) {
                    continue;
                }
                if let Some(child_node) = node_lookup.get(child_id) {
                    changes.push(position_change(
                        child_id,
                        XYPosition {
                            x: child_node.position.x + x_change,
                            y: child_node.position.y + y_change,
                        },
                    ));
                }
            }
        }

        // We need to correct the dimensions of the parent node if the origin is not [0,0]
        if dimensions.width < expanded_rect.width
            || dimensions.height < expanded_rect.height
            || x_change != 0.0
            || y_change != 0.0
        {
            let mut new_dimensions = Dimensions {
                width: new_width,
                height: new_height,
            };
            if x_change != 0.0 {
                new_dimensions.width += origin[0] * x_change - width_change;
            }
            if y_change != 0.0 {
                new_dimensions.height += origin[1] * y_change - height_change;
            }
            changes.push(NodeChange::Dimensions(DimensionChange {
                id: parent_id.to_owned(),
                dimensions: Some(new_dimensions),
                set_attributes: Some(SetAttributes::Both),
                ..Default::default()
            }));
        }
    }

    changes
}

#[derive(Clone, Debug)]
pub struct UpdateNodeInternalsReturn<D = ()> {
    /// Dimension and position changes to apply to the user nodes.
    pub changes: Vec<NodeChange<D>>,
    pub updated_internals: bool,
    /// Ids of the internal nodes that changed.
    pub updated_nodes: HashSet<String>,
}

/// Stores new measurements of nodes. The original measures the DOM elements here, in this port the
/// caller passes the measured size and handles.
pub fn update_node_internals<D>(
    updates: &[InternalNodeUpdate],
    node_lookup: &mut NodeLookup<D>,
    parent_lookup: &mut ParentLookup,
    node_origin: NodeOrigin,
    node_extent: CoordinateExtent,
    z_index_mode: ZIndexMode,
) -> UpdateNodeInternalsReturn<D> {
    let mut changes = Vec::new();
    let mut updated_nodes = HashSet::new();
    // nodes that might trigger changes of their parent
    let mut expand_parent_ids = Vec::new();

    for update in updates {
        let Some(node) = node_lookup.get_mut(&update.id) else {
            continue;
        };

        if node.hidden == Some(true) {
            node.internals.handle_bounds = None;
            updated_nodes.insert(update.id.clone());
            continue;
        }

        let dimensions = update.dimensions;
        let dimension_changed = node.measured != dimensions.into();
        let do_update = dimensions.width != 0.0
            && dimensions.height != 0.0
            && (dimension_changed || node.internals.handle_bounds.is_none() || update.force);
        if !do_update {
            continue;
        }

        node.measured = dimensions.into();
        node.internals.handle_bounds = Some(update.handle_bounds.clone());
        if node.parent_id.is_none() {
            node.internals.position_absolute =
                get_position_absolute(node, node_origin, node_extent);
        }
        updated_nodes.insert(update.id.clone());

        if dimension_changed {
            changes.push(dimension_change(&update.id, dimensions));

            if node.expand_parent == Some(true) && node.parent_id.is_some() {
                expand_parent_ids.push(&update.id);
            }
        }
    }

    let updated_internals = !updated_nodes.is_empty();

    if updated_internals {
        let options = UpdateNodesOptions {
            node_origin,
            node_extent,
            z_index_mode,
            ..Default::default()
        };
        let child_ids: Vec<String> = parent_lookup.values().flatten().cloned().collect();
        for child_id in child_ids {
            update_child_node(
                &child_id,
                node_lookup,
                parent_lookup,
                &options,
                None,
                &mut updated_nodes,
            );
        }
    }

    let parent_expand_children: Vec<_> = expand_parent_ids
        .into_iter()
        .filter_map(|id| {
            let node = node_lookup.get(id)?;
            Some(ParentExpandChild {
                id: id.clone(),
                parent_id: node.parent_id.clone()?,
                rect: node_to_rect(node, node_origin),
            })
        })
        .collect();
    changes.extend(handle_expand_parent(
        &parent_expand_children,
        node_lookup,
        parent_lookup,
        node_origin,
    ));

    UpdateNodeInternalsReturn {
        changes,
        updated_internals,
        updated_nodes,
    }
}

/// Calls `update` for both ends of the edge with the keys of the connection lookup and the key of
/// the connection.
fn for_each_end<D>(edge: &EdgeBase<D>, mut update: impl FnMut([Option<String>; 3], String)) {
    let source_handle = edge.source_handle.as_deref();
    let target_handle = edge.target_handle.as_deref();
    let source_key = format!("{}-{}", edge.source, source_handle.unwrap_or("null"));
    let target_key = format!("{}-{}", edge.target, target_handle.unwrap_or("null"));

    let lookup_keys = |node_id: &str, handle_type, handle_id: Option<&str>| {
        [
            Some(node_id.to_owned()),
            Some(get_connection_lookup_key(node_id, Some(handle_type), None)),
            handle_id
                .filter(|id| !id.is_empty())
                .map(|id| get_connection_lookup_key(node_id, Some(handle_type), Some(id))),
        ]
    };

    update(
        lookup_keys(&edge.source, HandleType::Source, source_handle),
        format!("{target_key}--{source_key}"),
    );
    update(
        lookup_keys(&edge.target, HandleType::Target, target_handle),
        format!("{source_key}--{target_key}"),
    );
}

/// Syncs both lookups with the edges and returns the ids of the edges that were added, changed or
/// removed. Connection maps that others still hold are not modified but replaced.
pub fn update_connection_lookup<D>(
    connection_lookup: &mut ConnectionLookup,
    edge_lookup: &mut EdgeLookup<D>,
    edges: &[Arc<EdgeBase<D>>],
) -> HashSet<String> {
    let previous_lookup = mem::take(edge_lookup);
    let mut updated_edges = HashSet::new();
    let mut connections_to_add = Vec::new();

    for edge in edges {
        let existing = previous_lookup.get(&edge.id);

        if !existing.is_some_and(|existing| Arc::ptr_eq(existing, edge)) {
            // Data, selection and style changes should not affect the connection lookup
            let is_same_connection = existing.is_some_and(|existing| {
                existing.source == edge.source
                    && existing.target == edge.target
                    && existing.source_handle == edge.source_handle
                    && existing.target_handle == edge.target_handle
            });
            if !is_same_connection {
                if let Some(existing) = existing {
                    remove_connection(connection_lookup, existing);
                }
                connections_to_add.push(edge);
            }
            updated_edges.insert(edge.id.clone());
        }

        edge_lookup.insert(edge.id.clone(), edge.clone());
    }

    for (id, edge) in previous_lookup {
        if !edge_lookup.contains_key(&id) {
            remove_connection(connection_lookup, &edge);
            updated_edges.insert(id);
        }
    }

    // Remove old connections before adding new ones that may use the same connection key.
    for edge in connections_to_add {
        add_connection(connection_lookup, edge);
    }

    updated_edges
}

fn add_connection<D>(connection_lookup: &mut ConnectionLookup, edge: &EdgeBase<D>) {
    let connection = NodeConnection {
        edge_id: edge.id.clone(),
        source: edge.source.clone(),
        target: edge.target.clone(),
        source_handle: edge.source_handle.clone(),
        target_handle: edge.target_handle.clone(),
    };

    for_each_end(edge, |lookup_keys, connection_key| {
        for lookup_key in lookup_keys.into_iter().flatten() {
            let connections = connection_lookup.entry(lookup_key).or_default();
            Arc::make_mut(connections).insert(connection_key.clone(), connection.clone());
        }
    });
}

fn remove_connection<D>(connection_lookup: &mut ConnectionLookup, edge: &EdgeBase<D>) {
    for_each_end(edge, |lookup_keys, connection_key| {
        for lookup_key in lookup_keys.into_iter().flatten() {
            if let Entry::Occupied(mut entry) = connection_lookup.entry(lookup_key) {
                Arc::make_mut(entry.get_mut()).shift_remove(&connection_key);
                if entry.get().is_empty() {
                    entry.shift_remove();
                }
            }
        }
    });
}
