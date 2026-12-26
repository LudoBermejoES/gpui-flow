//! Nodes for tests: 100x40, a target handle in the center of the top, a source handle in the
//! center of the bottom.

use std::sync::Arc;

use gpui_flow_core::*;

pub(crate) fn node(id: &str, x: f64, y: f64) -> NodeBase {
    NodeBase {
        measured: Some(Measured {
            width: Some(100.0),
            height: Some(40.0),
        }),
        ..NodeBase::new(id, XYPosition { x, y }, ())
    }
}

pub(crate) fn lookup_of(nodes: Vec<NodeBase>) -> NodeLookup {
    let nodes: Vec<_> = nodes.into_iter().map(Arc::new).collect();
    let mut lookup = NodeLookup::new();
    adopt_user_nodes(
        &nodes,
        &mut lookup,
        &mut ParentLookup::new(),
        &UpdateNodesOptions::default(),
    );
    for node in lookup.values_mut() {
        let handle = |r#type, position, y| HandleBounds {
            id: None,
            node_id: node.id.clone(),
            x: 47.0,
            y,
            position,
            r#type,
            width: 6.0,
            height: 6.0,
        };
        node.internals.handle_bounds = Some(NodeHandleBounds {
            source: vec![handle(HandleType::Source, Position::Bottom, 34.0)],
            target: vec![handle(HandleType::Target, Position::Top, 0.0)],
        });
    }
    lookup
}

pub(crate) fn lookup(nodes: &[(&str, f64, f64)]) -> NodeLookup {
    lookup_of(nodes.iter().map(|&(id, x, y)| node(id, x, y)).collect())
}
