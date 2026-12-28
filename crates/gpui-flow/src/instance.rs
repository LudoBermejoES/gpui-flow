//! Methods for apps that the flow itself does not need.

use gpui::{Context, Task};
use gpui_flow_core::*;

use crate::{Edge, EdgeData, Flow, NodeData, TransitionOptions};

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

    /// Ids of the nodes that overlap with a node or an area. With `partially` set to `false` one
    /// of both has to be inside of the other.
    pub fn get_intersecting_nodes(&self, target: NodeOrRect, partially: bool) -> Vec<String> {
        let Some(area) = self.rect_of(target) else {
            return Vec::new();
        };
        self.node_lookup
            .values()
            .filter(|node| target != NodeOrRect::Node(&node.id))
            .filter(|node| overlaps(node_to_rect(*node, self.props.node_origin), area, partially))
            .map(|node| node.id.clone())
            .collect()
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
