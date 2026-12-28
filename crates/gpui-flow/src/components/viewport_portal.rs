use gpui::{
    AnyElement, App, AvailableSpace, Entity, IntoElement, Window, canvas, prelude::*, size,
};
use gpui_flow_core::XYPosition;

use crate::{EdgeData, NodeData, ReactFlow};

/// `<ViewportPortal />`: any elements at positions of the flow. They move and zoom with it.
///
/// Lengths in rem scale with the zoom, lengths in pixels do not. The
/// [`LayerPosition`](crate::LayerPosition) of its layer says whether it is above or below nodes and
/// edges.
#[derive(IntoElement)]
pub struct ViewportPortal<N: NodeData, E: EdgeData = ()> {
    /// Elements and the flow position of their top left corner.
    pub children: Vec<(XYPosition, AnyElement)>,
    pub flow: Entity<ReactFlow<N, E>>,
}

impl<N: NodeData, E: EdgeData> ViewportPortal<N, E> {
    pub fn new(flow: &Entity<ReactFlow<N, E>>) -> Self {
        Self {
            children: Vec::new(),
            flow: flow.clone(),
        }
    }

    pub fn child_at(mut self, position: XYPosition, child: impl IntoElement) -> Self {
        self.children.push((position, child.into_any_element()));
        self
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for ViewportPortal<N, E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { children, flow } = self;
        let rem_size = window.rem_size() * flow.read(cx).viewport().zoom as f32;
        canvas(
            move |_, window, cx| {
                window.with_rem_size(Some(rem_size), |window| {
                    let place = |(position, mut child): (XYPosition, AnyElement)| {
                        let origin = flow.read(cx).flow_to_screen_position(position);
                        let available =
                            size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                        child.prepaint_as_root(origin, available, window, cx);
                        child
                    };
                    children.into_iter().map(place).collect::<Vec<_>>()
                })
            },
            move |_, children, window, cx| {
                window.with_rem_size(Some(rem_size), |window| {
                    for mut child in children {
                        child.paint(window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}
