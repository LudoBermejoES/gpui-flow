use gpui::{AnyElement, App, Entity, StyleRefinement, Window, div, prelude::*, px};
use gpui_flow_core::{
    Align, AlignX, AlignY, Position, ToolbarPlacement, XYPosition, get_edge_toolbar_placement,
    get_internal_nodes_bounds, get_node_toolbar_placement,
};

use crate::{EdgeData, NodeData, ReactFlow};

/// `<NodeToolbar />`: content next to a node that does not scale with the zoom.
///
/// Upstream it is a child of the node and moves itself to the top through a portal. Here it goes
/// directly into a [`LayerPosition::Foreground`](crate::LayerPosition::Foreground) layer.
#[derive(IntoElement)]
pub struct NodeToolbar<N: NodeData, E: EdgeData = ()> {
    /// `None` shows it while its node is the only selected one.
    pub is_visible: Option<bool>,
    pub position: Position,
    /// Space between node and toolbar in pixels.
    pub offset: f64,
    pub align: Align,
    pub children: Vec<AnyElement>,
    pub node_ids: Vec<String>,
    pub flow: Entity<ReactFlow<N, E>>,
    pub style: StyleRefinement,
}

impl<N: NodeData, E: EdgeData> NodeToolbar<N, E> {
    /// Several ids give one toolbar for the whole group.
    pub fn new(
        flow: &Entity<ReactFlow<N, E>>,
        node_ids: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            is_visible: None,
            position: Position::Top,
            offset: 10.0,
            align: Align::Center,
            children: Vec::new(),
            node_ids: node_ids.into_iter().map(Into::into).collect(),
            flow: flow.clone(),
            style: StyleRefinement::default(),
        }
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for NodeToolbar<N, E> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let flow = self.flow.read(cx);
        let lookup = flow.node_lookup();
        let nodes: Vec<_> = self
            .node_ids
            .iter()
            .filter_map(|id| lookup.get(id))
            .collect();
        let is_active = self.is_visible.unwrap_or_else(|| {
            let selected = flow.nodes().iter().filter(|n| n.selected == Some(true));
            nodes.len() == 1 && nodes[0].selected == Some(true) && selected.count() == 1
        });
        let placement = (is_active && !nodes.is_empty()).then(|| {
            get_node_toolbar_placement(
                get_internal_nodes_bounds(nodes),
                flow.viewport(),
                self.position,
                self.offset,
                self.align,
            )
        });
        toolbar(placement, self.style, self.children)
    }
}

/// `<EdgeToolbar />`: content on an edge that does not scale with the zoom.
///
/// Put it into a [`LayerPosition::Foreground`](crate::LayerPosition::Foreground) layer. A selected
/// edge is painted above the `EdgeLabels` layer and would cover its toolbar there.
/// shortcut: always above the nodes, give layers a z-index when a toolbar has to go below one.
#[derive(IntoElement)]
pub struct EdgeToolbar<N: NodeData, E: EdgeData = ()> {
    /// `None` shows it while the edge is selected.
    pub is_visible: Option<bool>,
    /// Flow position, `x` and `y` upstream. Defaults to the center of the edge.
    pub at: Option<XYPosition>,
    pub align_x: AlignX,
    pub align_y: AlignY,
    pub children: Vec<AnyElement>,
    pub edge_id: String,
    pub flow: Entity<ReactFlow<N, E>>,
    pub style: StyleRefinement,
}

impl<N: NodeData, E: EdgeData> EdgeToolbar<N, E> {
    pub fn new(flow: &Entity<ReactFlow<N, E>>, edge_id: impl Into<String>) -> Self {
        Self {
            is_visible: None,
            at: None,
            align_x: AlignX::Center,
            align_y: AlignY::Center,
            children: Vec::new(),
            edge_id: edge_id.into(),
            flow: flow.clone(),
            style: StyleRefinement::default(),
        }
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for EdgeToolbar<N, E> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let flow = self.flow.read(cx);
        let placement = flow.edge_lookup().get(&self.edge_id).and_then(|edge| {
            if !self.is_visible.unwrap_or(edge.selected == Some(true)) {
                return None;
            }
            let at = self.at.or_else(|| {
                let path = flow.base_edge(edge)?.path;
                Some(XYPosition::new(path.label_x, path.label_y))
            })?;
            let viewport = flow.viewport();
            Some(get_edge_toolbar_placement(
                at.x,
                at.y,
                viewport,
                self.align_x,
                self.align_y,
            ))
        });
        toolbar(placement, self.style, self.children)
    }
}

macro_rules! element_traits {
    ($($toolbar:ident),*) => {$(
        impl<N: NodeData, E: EdgeData> ParentElement for $toolbar<N, E> {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.children.extend(elements);
            }
        }

        impl<N: NodeData, E: EdgeData> Styled for $toolbar<N, E> {
            fn style(&mut self) -> &mut StyleRefinement {
                &mut self.style
            }
        }
    )*};
}
element_traits!(NodeToolbar, EdgeToolbar);

/// gpui has no `translate(-50%)`. The content overflows an empty flex box at the anchor instead,
/// to the side its shift asks for.
fn toolbar(
    placement: Option<ToolbarPlacement>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
) -> impl IntoElement {
    div().children(placement.map(|ToolbarPlacement { anchor, shift }| {
        let mut content = div().flex_none().occlude();
        content.style().refine(&style);
        let anchor = div()
            .absolute()
            .left(px(anchor.x as f32))
            .top(px(anchor.y as f32))
            .size_0()
            .flex();
        let anchor = match shift[0] {
            0.0 => anchor.justify_start(),
            1.0 => anchor.justify_end(),
            _ => anchor.justify_center(),
        };
        let anchor = match shift[1] {
            0.0 => anchor.items_start(),
            1.0 => anchor.items_end(),
            _ => anchor.items_center(),
        };
        anchor.child(content.children(children))
    }))
}
