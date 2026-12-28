//! Methods for apps that the flow itself does not need.

use std::sync::Arc;

use gpui::{Context, Task};
use gpui_flow_core::*;

use crate::{Edge, EdgeData, Flow, Node, NodeData, TransitionOptions};

/// A node by its id, or an area in flow coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeOrRect<'a> {
    Node(&'a str),
    Rect(Rect),
}

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    pub fn update_edge(
        &mut self,
        id: &str,
        update: impl Fn(&mut Edge<E>) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        let change = EdgeChange::Update(UpdateChange {
            id: id.into(),
            item: Patch::new(update),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    pub fn update_edge_data(
        &mut self,
        id: &str,
        update: impl Fn(&mut E) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        let change = EdgeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Merge(Patch::new(update)),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    /// The flow as it is, to save it. With the `serde` feature its JSON is that of React Flow.
    /// Restore it with [`Self::set_nodes`], [`Self::set_edges`] and [`Self::set_viewport`].
    pub fn to_object(&self) -> FlowJsonObject<N, E> {
        FlowJsonObject {
            nodes: self.nodes().to_vec(),
            edges: self.edges().to_vec(),
            viewport: self.viewport(),
        }
    }

    /// Moves a node into another parent, or out of its parent. It stays where it is on the pane.
    pub fn change_parent(&mut self, id: &str, parent_id: Option<&str>, cx: &mut Context<Self>) {
        let origin = self.props.node_origin;
        let Some(position) = change_parent_node(id, &self.node_lookup, parent_id, origin) else {
            return;
        };
        let parent_id = parent_id.map(String::from);
        self.update_node(
            id,
            move |node| {
                node.parent_id = parent_id.clone();
                node.position = position;
            },
            cx,
        );
    }

    pub fn replace_edge(&mut self, id: &str, edge: Edge<E>, cx: &mut Context<Self>) {
        let change = EdgeChange::Replace(ReplaceChange {
            id: id.into(),
            item: Arc::new(edge),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    pub fn replace_edge_data(&mut self, id: &str, data: E, cx: &mut Context<Self>) {
        let change = EdgeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Replace(data),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    pub fn replace_node(&mut self, id: &str, node: Node<N>, cx: &mut Context<Self>) {
        let change = NodeChange::Replace(ReplaceChange {
            id: id.into(),
            item: Arc::new(node),
        });
        self.emit_node_changes(vec![change], cx);
    }

    pub fn replace_node_data(&mut self, id: &str, data: N, cx: &mut Context<Self>) {
        let change = NodeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Replace(data),
        });
        self.emit_node_changes(vec![change], cx);
    }

    /// The box around the nodes with these ids, without the ids that no node has.
    pub fn get_nodes_bounds(&self, ids: &[&str]) -> Rect {
        get_nodes_bounds(
            ids.iter().map(|&id| NodeOrId::Id(id)),
            self.props.node_origin,
            Some(&self.node_lookup),
        )
    }

    /// Whether the pane has been laid out.
    pub fn viewport_initialized(&self) -> bool {
        self.dimensions() != Dimensions::default()
    }

    /// `useNodesInitialized`: whether there are nodes and all of them are measured. Hidden nodes
    /// are never measured, so with `include_hidden` one of them makes this `false`.
    pub fn nodes_initialized(&self, include_hidden: bool) -> bool {
        if include_hidden {
            return !self.node_lookup.is_empty()
                && self.node_lookup.values().all(|node| {
                    node.internals.handle_bounds.is_some()
                        && node_has_dimensions(&*node.internals.user_node)
                });
        }
        // of the nodes of the app: without its changes applied they stay unmeasured
        !self.nodes().is_empty()
            && self.nodes().iter().all(|node| {
                let measured = node.measured.unwrap_or_default();
                node.hidden == Some(true) || measured.width.is_some() && measured.height.is_some()
            })
    }

    /// Ids of the nodes that overlap with a node or an area, out of `nodes` or else all nodes.
    /// With `partially` set to `false` one of both has to be inside of the other.
    pub fn get_intersecting_nodes(
        &self,
        target: NodeOrRect,
        partially: bool,
        nodes: Option<&[Arc<Node<N>>]>,
    ) -> Vec<String> {
        let Some(area) = self.rect_of(target) else {
            return Vec::new();
        };
        let origin = self.props.node_origin;
        let others = |id: &str| target != NodeOrRect::Node(id);
        match nodes {
            Some(nodes) => nodes
                .iter()
                .filter(|node| others(&node.id))
                .filter(|node| overlaps(node_to_rect(&***node, origin), area, partially))
                .map(|node| node.id.clone())
                .collect(),
            None => self
                .node_lookup
                .values()
                .filter(|node| others(&node.id))
                .filter(|node| overlaps(node_to_rect(*node, origin), area, partially))
                .map(|node| node.id.clone())
                .collect(),
        }
    }

    pub fn is_node_intersecting(&self, target: NodeOrRect, area: Rect, partially: bool) -> bool {
        self.rect_of(target)
            .is_some_and(|rect| overlaps(rect, area, partially))
    }

    fn rect_of(&self, target: NodeOrRect) -> Option<Rect> {
        match target {
            NodeOrRect::Node(id) => Some(node_to_rect(
                self.node_lookup.get(id)?,
                self.props.node_origin,
            )),
            NodeOrRect::Rect(rect) => Some(rect),
        }
    }

    pub fn get_node_connections(
        &self,
        node_id: &str,
        handle_type: Option<HandleType>,
        handle_id: Option<&str>,
    ) -> Vec<NodeConnection> {
        get_connections_from_lookup(self.connection_lookup(), node_id, handle_type, handle_id)
    }

    pub fn fit_bounds(
        &mut self,
        bounds: Rect,
        padding: Padding,
        options: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let Dimensions { width, height } = self.dimensions();
        let (min_zoom, max_zoom) = (self.props.min_zoom, self.props.max_zoom);
        let viewport = get_viewport_for_bounds(bounds, width, height, min_zoom, max_zoom, padding);
        self.set_viewport(viewport, options, cx)
    }
}

fn overlaps(a: Rect, b: Rect, partially: bool) -> bool {
    let area = get_overlapping_area(a, b);
    partially && area > 0.0
        || is_rect_fully_overlapped(area, a)
        || is_rect_fully_overlapped(area, b)
}
