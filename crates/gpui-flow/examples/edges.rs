//! Edge types, labels, markers, custom edges and reconnecting by dragging the end of an edge, after
//! the `Edges`, `EdgeRenderer` and `ReconnectEdge` examples of `examples/react`.
//!
//! `cargo run -p gpui-flow --example edges`

use std::rc::Rc;

use gpui::{
    App, Context, Entity, Focusable, SharedString, StyleRefinement, Window, WindowOptions, div,
    prelude::*, rgb,
};
use gpui_flow::{
    BaseEdge, ConnectionLineType, Edge, EdgeLabelRenderer, EdgeMarker, EdgeMarkerType, EdgeProps,
    EdgeText, FlowEvent, MarkerType, Node, ReactFlow, ReactFlowProps, XYPosition, get_edge_path,
    reconnect_edge,
};

struct Edges {
    flow: Entity<ReactFlow<SharedString>>,
}

fn node(id: &str, r#type: &str, x: f64, y: f64) -> Node<SharedString> {
    Node {
        r#type: Some(r#type.into()),
        ..Node::new(id, XYPosition { x, y }, format!("Node {id}").into())
    }
}

fn edge(source: &str, target: &str, r#type: &str, label: &str) -> Edge {
    Edge {
        r#type: Some(r#type.into()),
        label: Some(label.into()),
        ..Edge::new(format!("e{source}-{target}"), source, target)
    }
}

fn marker(r#type: MarkerType, color: Option<&str>, size: f64) -> Option<EdgeMarkerType> {
    Some(EdgeMarkerType::Marker(EdgeMarker {
        color: color.map(Into::into),
        width: Some(size),
        height: Some(size),
        ..EdgeMarker::new(r#type)
    }))
}

/// `CustomEdge2` upstream: an own style for the label.
fn styled_label(props: &EdgeProps<()>) -> BaseEdge {
    let path = get_edge_path(ConnectionLineType::Bezier, props.position);
    BaseEdge {
        label: EdgeText::from_edge(&props.edge, &path).map(|text| EdgeText {
            label_style: StyleRefinement::default().text_color(rgb(0xffffff)),
            label_bg_style: StyleRefinement::default().bg(rgb(0xff0000)),
            ..text
        }),
        marker_end: props.edge.marker_end.clone(),
        ..BaseEdge::new(path)
    }
}

/// An edge with a button.
fn button_edge(props: &EdgeProps<()>) -> BaseEdge {
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    let id = props.edge.id.clone();
    let button = move |_: &mut Window, _: &mut App| {
        let id = id.clone();
        div()
            .id("button")
            .occlude()
            .px_2()
            .rounded_md()
            .bg(rgb(0xffcc00))
            .hover(|style| style.bg(rgb(0xffdd55)))
            .text_xs()
            .text_color(rgb(0x000000))
            .cursor_pointer()
            .on_click(move |_, _, _| println!("button of {id}"))
            .child("click me")
    };
    BaseEdge {
        label_renderers: vec![EdgeLabelRenderer::new(path.label_x, path.label_y, button)],
        marker_end: props.edge.marker_end.clone(),
        ..BaseEdge::new(path)
    }
}

impl Edges {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        use MarkerType::{Arrow, ArrowClosed};
        let props = ReactFlowProps {
            default_nodes: Some(vec![
                node("1", "input", 250.0, 0.0),
                node("2", "default", 50.0, 120.0),
                node("3", "default", 450.0, 120.0),
                node("4", "default", 50.0, 270.0),
                node("5", "default", 300.0, 270.0),
                node("6", "default", 550.0, 270.0),
                node("7", "output", 50.0, 420.0),
                node("8", "output", 300.0, 420.0),
                node("9", "output", 550.0, 420.0),
            ]),
            default_edges: Some(vec![
                Edge {
                    marker_end: marker(Arrow, None, 25.0),
                    ..edge("1", "2", "default", "bezier edge (default)")
                },
                Edge {
                    marker_start: marker(ArrowClosed, Some("#ff0072"), 20.0),
                    marker_end: marker(ArrowClosed, Some("#0041d0"), 20.0),
                    ..edge("1", "3", "smoothstep", "smoothstep, both ends")
                },
                Edge {
                    marker_end: marker(ArrowClosed, None, 25.0),
                    ..edge("2", "4", "straight", "straight edge")
                },
                Edge {
                    animated: Some(true),
                    marker_end: marker(Arrow, Some("#ff0072"), 25.0),
                    ..edge("3", "5", "step", "animated step edge")
                },
                Edge {
                    label_show_bg: Some(false),
                    marker_end: marker(ArrowClosed, None, 40.0),
                    ..edge("3", "6", "simplebezier", "no background")
                },
                Edge {
                    marker_end: marker(Arrow, None, 25.0),
                    ..edge("4", "7", "styled", "styled label")
                },
                Edge {
                    marker_end: marker(ArrowClosed, None, 25.0),
                    ..edge("5", "8", "button", "")
                },
                edge("6", "9", "straight", "no marker"),
            ]),
            edge_types: [
                ("styled".to_string(), Rc::new(styled_label) as _),
                ("button".to_string(), Rc::new(button_edge) as _),
            ]
            .into(),
            edges_reconnectable: true,
            fit_view: true,
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        cx.subscribe(&flow, |_, flow, event, cx| {
            if let FlowEvent::Reconnect { edge, connection } = event {
                flow.update(cx, |flow, cx| {
                    let connection = connection.clone();
                    let edges = reconnect_edge(edge, connection, flow.edges(), Default::default());
                    flow.set_edges(edges, cx);
                });
            }
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

impl Render for Edges {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Edges::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}
