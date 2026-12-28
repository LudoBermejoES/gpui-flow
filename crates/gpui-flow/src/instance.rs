//! Methods for apps that the flow itself does not need.

use std::sync::Arc;

use gpui::{Context, Entity, Subscription, Task};
use gpui_flow_core::*;

use crate::{Edge, EdgeData, Flow, Node, NodeData, TransitionOptions};

/// What `useNodesData` and `useEdgesData` give of a node or an edge.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementData<D> {
    pub id: String,
    pub r#type: Option<String>,
    pub data: D,
}

/// A node by its id, or an area in flow coordinates. For a node object, which xyflow also takes,
/// give its rect; `get_intersecting_nodes` then also returns the node itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeOrRect<'a> {
    Node(&'a str),
    Rect(Rect),
}

/// `shallowElementData` over time. An element that is the same object did not change; of a new
/// object, `id`, `type` and `data` decide, so a move or a selection is no change.
fn observe<F: 'static, T: 'static, X: 'static, D: Clone + PartialEq + 'static>(
    flow: &Entity<F>,
    ids: &[&str],
    cx: &mut Context<T>,
    element: fn(&F, &str) -> Option<Arc<X>>,
    data: fn(&X) -> ElementData<D>,
    mut on_change: impl FnMut(&mut T, Vec<ElementData<D>>, &mut Context<T>) + 'static,
) -> Subscription {
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    let elements =
        move |flow: &F| -> Vec<Arc<X>> { ids.iter().filter_map(|id| element(flow, id)).collect() };
    let mut seen = elements(flow.read(cx));
    let mut last: Vec<_> = seen.iter().map(|element| data(element)).collect();
    cx.observe(flow, move |this, flow, cx| {
        let now = elements(flow.read(cx));
        if now.len() == seen.len() && now.iter().zip(&seen).all(|(a, b)| Arc::ptr_eq(a, b)) {
            return;
        }
        let next: Vec<_> = now.iter().map(|element| data(element)).collect();
        seen = now;
        if next != last {
            last.clone_from(&next);
            on_change(this, next, cx);
        }
    })
}

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    fn node_element(&self, id: &str) -> Option<Arc<Node<N>>> {
        Some(self.node_lookup.get(id)?.internals.user_node.clone())
    }

    fn edge_element(&self, id: &str) -> Option<Arc<Edge<E>>> {
        self.edge_lookup.get(id).cloned()
    }

    fn node_data(node: &Node<N>) -> ElementData<N> {
        ElementData {
            id: node.id.clone(),
            r#type: node.r#type.clone(),
            data: node.data.clone(),
        }
    }

    fn edge_data(edge: &Edge<E>) -> ElementData<E> {
        ElementData {
            id: edge.id.clone(),
            r#type: edge.r#type.clone(),
            data: edge.data.clone(),
        }
    }

    /// `getElementsData` for nodes, without the ids that no node has.
    pub fn get_nodes_data(&self, ids: &[&str]) -> Vec<ElementData<N>> {
        let nodes = ids.iter().filter_map(|id| self.node_element(id));
        nodes.map(|node| Self::node_data(&node)).collect()
    }

    /// `getElementsData` for edges, without the ids that no edge has.
    pub fn get_edges_data(&self, ids: &[&str]) -> Vec<ElementData<E>> {
        let edges = ids.iter().filter_map(|id| self.edge_element(id));
        edges.map(|edge| Self::edge_data(&edge)).collect()
    }

    /// `useNodesData`: calls `on_change` with the data of these nodes when it changes.
    ///
    /// Data is compared with `PartialEq`, xyflow with `Object.is`: replacing it with an equal
    /// value calls nothing here.
    pub fn observe_nodes_data<T: 'static>(
        flow: &Entity<Self>,
        ids: &[&str],
        cx: &mut Context<T>,
        on_change: impl FnMut(&mut T, Vec<ElementData<N>>, &mut Context<T>) + 'static,
    ) -> Subscription
    where
        N: PartialEq,
    {
        observe(
            flow,
            ids,
            cx,
            Self::node_element,
            Self::node_data,
            on_change,
        )
    }

    /// `useEdgesData`: calls `on_change` with the data of these edges when it changes.
    ///
    /// Data is compared with `PartialEq`, xyflow with `Object.is`: replacing it with an equal
    /// value calls nothing here.
    pub fn observe_edges_data<T: 'static>(
        flow: &Entity<Self>,
        ids: &[&str],
        cx: &mut Context<T>,
        on_change: impl FnMut(&mut T, Vec<ElementData<E>>, &mut Context<T>) + 'static,
    ) -> Subscription
    where
        E: PartialEq,
    {
        observe(
            flow,
            ids,
            cx,
            Self::edge_element,
            Self::edge_data,
            on_change,
        )
    }

    pub fn update_edge(
        &mut self,
        id: &str,
        update: impl Fn(&mut Edge<E>) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.edge_lookup.contains_key(id) {
            return;
        }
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
        if !self.edge_lookup.contains_key(id) {
            return;
        }
        let change = EdgeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Merge(Patch::new(update)),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    /// The flow as it is, to save it. With the `serde` feature its JSON is that of React Flow.
    /// Restore it with [`Self::set_nodes`], [`Self::set_edges`] and [`Self::set_viewport`], before
    /// the first layout with `default_viewport`.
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
        if !self.edge_lookup.contains_key(id) {
            return;
        }
        let change = EdgeChange::Replace(ReplaceChange {
            id: id.into(),
            item: Arc::new(edge),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    pub fn replace_edge_data(&mut self, id: &str, data: E, cx: &mut Context<Self>) {
        if !self.edge_lookup.contains_key(id) {
            return;
        }
        let change = EdgeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Replace(data),
        });
        self.emit_edge_changes(vec![change], cx);
    }

    pub fn replace_node(&mut self, id: &str, node: Node<N>, cx: &mut Context<Self>) {
        if !self.node_lookup.contains_key(id) {
            return;
        }
        let change = NodeChange::Replace(ReplaceChange {
            id: id.into(),
            item: Arc::new(node),
        });
        self.emit_node_changes(vec![change], cx);
    }

    pub fn replace_node_data(&mut self, id: &str, data: N, cx: &mut Context<Self>) {
        if !self.node_lookup.contains_key(id) {
            return;
        }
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
        self.laid_out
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

    /// `useNodeConnections` with `onConnect` and `onDisconnect`: calls `on_disconnect` with the
    /// connections of a node, or of one of its handles, that are gone, then `on_connect` with the
    /// new ones. What is connected at this call is not new. `get_node_connections` gives the list.
    pub fn observe_node_connections<T: 'static>(
        flow: &Entity<Self>,
        node_id: &str,
        handle_type: Option<HandleType>,
        handle_id: Option<&str>,
        cx: &mut Context<T>,
        mut on_connect: impl FnMut(&mut T, Vec<NodeConnection>, &mut Context<T>) + 'static,
        mut on_disconnect: impl FnMut(&mut T, Vec<NodeConnection>, &mut Context<T>) + 'static,
    ) -> Subscription {
        let key = get_connection_lookup_key(node_id, handle_type, handle_id);
        let connections = move |flow: &Self| -> ConnectionMap {
            flow.connection_lookup()
                .get(&key)
                .cloned()
                .unwrap_or_default()
        };
        let mut last = connections(flow.read(cx));
        cx.observe(flow, move |this, flow, cx| {
            let now = connections(flow.read(cx));
            handle_connection_change(&last, &now, |gone| on_disconnect(this, gone, cx));
            handle_connection_change(&now, &last, |new| on_connect(this, new, cx));
            last = now;
        })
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
