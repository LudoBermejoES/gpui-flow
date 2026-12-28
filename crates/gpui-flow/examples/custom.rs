//! An own look for everything the flow draws: nodes, handles, edges, markers, the connection line,
//! the selection and the components.
//!
//! `cargo run -p gpui-flow --example custom`

use std::{collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, App, BorderStyle, BoxShadow, Context, Entity, Focusable, Hsla, LineCap,
    SharedString, StyleRefinement, Window, WindowOptions, div, linear_color_stop, linear_gradient,
    point, prelude::*, px, rgb, svg,
};
use gpui_flow::{
    Background, BaseEdge, BuiltInNode, ConnectionLineProps, ConnectionLineType, Controls,
    CustomMarker, DefaultEdgeOptions, Edge, EdgeLabelRenderer, EdgeMarkerType, EdgePainter,
    EdgeProps, EdgeStyle, FlowTheme, HandleType, LayerPosition, MarkerPaint, MiniMap, Node,
    NodeProps, NodeResizer, Path, PathCommand, Position, ReactFlow, ReactFlowProps, Viewport,
    ViewportPortal, XYPosition, get_edge_path,
};

type Flow = ReactFlow<SharedString>;

const PINK: u32 = 0xf472b6;
const CYAN: u32 = 0x22d3ee;
const GREEN: u32 = 0x4ade80;
const RED: u32 = 0xf87171;
const PANEL: u32 = 0x1e1b4b;
const LINE: u32 = 0x6366f1;

fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn style() -> StyleRefinement {
    StyleRefinement::default()
}

fn glow(hex: u32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: color(hex).opacity(0.5),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(16.0),
        spread_radius: px(1.0),
        inset: false,
    }]
}

/// All nodes of the type `default`: the built-in node with another look while it is selected.
fn default_node(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
    let selected = props.selected;
    BuiltInNode::new("default", props)
        .handle_style(style().bg(rgb(CYAN)).border_color(rgb(PANEL)))
        .when(selected, |node| {
            node.border_color(rgb(CYAN)).shadow(glow(CYAN))
        })
        .into_any_element()
}

/// A node of our own. Its handles are icons, and turn green while a connection can end there.
fn round_node(props: NodeProps<SharedString>, _: &mut Window, cx: &mut App) -> AnyElement {
    let connection = props.flow.read(cx).connection();
    let is_target = connection.is_some_and(|connection| {
        let to = connection.to_node.as_ref();
        connection.is_valid == Some(true) && to.is_some_and(|node| node.id == props.id)
    });
    let accent = color(if is_target { GREEN } else { PINK });
    let handle = |r#type, position| {
        let offset = props.px(-10.0);
        props
            .handle(r#type, position)
            .size(props.px(20.0))
            .border(props.px(2.0))
            .border_color(rgb(PANEL))
            .bg(accent)
            .flex()
            .items_center()
            .justify_center()
            .map(|handle| match position {
                Position::Left => handle.ml(offset).mt(offset),
                _ => handle.mr(offset).mt(offset),
            })
            .child(
                svg()
                    .data(include_bytes!("../icons/plus.svg").as_slice())
                    .size(props.px(12.0))
                    .text_color(rgb(PANEL)),
            )
    };
    let mut node = div()
        .relative()
        .size(props.px(110.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_center()
        .text_size(props.px(12.0))
        .text_color(rgb(0xffffff))
        .bg(rgb(PANEL))
        .shadow(glow(if is_target { GREEN } else { PINK }));
    node.style().refine(&props.style());
    node.child(handle(HandleType::Target, Position::Left))
        .child(props.node.data.clone())
        .child(handle(HandleType::Source, Position::Right))
        .into_any_element()
}

/// Two lines side by side, that get brighter while the pointer is over the edge.
fn double_edge(props: &EdgeProps<()>, flow: &Flow) -> BaseEdge {
    let is_hovered =
        flow.hovered() == Some(&gpui_flow::Target::Edge(props.edge.id.clone())) || props.selected;
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    BaseEdge {
        painter: Some(EdgePainter::new(move |props, window, _| {
            let line = |stroke, width| EdgeStyle {
                stroke: Some(stroke),
                stroke_width: Some(width),
                ..EdgeStyle::default()
            };
            let outer = color(PINK).opacity(if is_hovered { 1.0 } else { 0.6 });
            props.paint_path(props.path, line(outer, 6.0), window);
            props.paint_path(props.path, line(color(0x0f0a2e), 3.0), window);
        })),
        ..BaseEdge::from_edge(&props.edge, path)
    }
}

/// Green over a handle that can be connected, red over another one, with a dot at the pointer.
fn connection_line(props: &ConnectionLineProps<SharedString>, _: &Flow) -> BaseEdge {
    let accent = match props.is_valid {
        Some(true) => GREEN,
        Some(false) => RED,
        None => CYAN,
    };
    let position = props.position;
    let dot = EdgeLabelRenderer::new(position.target_x, position.target_y, move |_, _| {
        div().size_3().rounded_full().bg(rgb(accent))
    });
    BaseEdge {
        color: Some(color(accent)),
        stroke_width: 2.0,
        stroke_dasharray: Some(vec![2.0, 6.0]),
        stroke_linecap: LineCap::Round,
        label_renderers: vec![dot],
        ..BaseEdge::new(get_edge_path(ConnectionLineType::Bezier, position))
    }
}

/// A polygon with its tip at the end of the edge.
fn polygon(points: &[(f64, f64)]) -> Path {
    let start = PathCommand::MoveTo(XYPosition::new(0.0, 0.0));
    let lines = points
        .iter()
        .map(|&(x, y)| PathCommand::LineTo(XYPosition::new(x, y)));
    let close = PathCommand::LineTo(XYPosition::new(0.0, 0.0));
    Path([start].into_iter().chain(lines).chain([close]).collect())
}

fn node(id: &str, x: f64, y: f64, label: &'static str) -> Node<SharedString> {
    Node::new(id, XYPosition { x, y }, label.into())
}

fn edge(source: &str, target: &str, marker: &str, stroke: EdgeStyle) -> Edge {
    Edge {
        style: Some(stroke),
        marker_end: Some(EdgeMarkerType::Custom(marker.into())),
        ..Edge::new(format!("{source}-{target}"), source, target)
    }
}

fn layers() -> Vec<(LayerPosition, gpui_flow::LayerRenderer<SharedString, ()>)> {
    vec![
        (
            LayerPosition::Background,
            Rc::new(|flow, _, cx| {
                Background {
                    gap: [28.0, 28.0],
                    size: Some(2.0),
                    color: Some(color(LINE).opacity(0.35)),
                    ..Background::new(flow, cx)
                }
                .into_any_element()
            }),
        ),
        (
            LayerPosition::Background,
            Rc::new(|flow, _, _| {
                let title = div()
                    .text_3xl()
                    .text_color(color(LINE).opacity(0.6))
                    .child("Part of the canvas");
                ViewportPortal::new(flow)
                    .child_at(XYPosition { x: 0.0, y: -90.0 }, title)
                    .into_any_element()
            }),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(|flow, _, _| {
                NodeResizer {
                    color: Some(color(CYAN)),
                    handle_style: style().size(px(10.0)).rounded_full(),
                    line_style: style().opacity(0.4),
                    ..NodeResizer::new(flow, "resize")
                }
                .into_any_element()
            }),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(|flow, _, _| {
                Controls {
                    button_style: style()
                        .size(px(34.0))
                        .bg(rgb(PANEL))
                        .border_color(rgb(LINE))
                        .text_color(rgb(CYAN)),
                    ..Controls::new(flow)
                }
                .rounded(px(12.0))
                .border_1()
                .border_color(rgb(LINE))
                .into_any_element()
            }),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(|flow, _, _| {
                MiniMap {
                    pannable: true,
                    node_color: Some(Rc::new(|node| {
                        let round = node.r#type.as_deref() == Some("round");
                        Some(color(if round { PINK } else { CYAN }))
                    })),
                    bg_color: Some(color(PANEL)),
                    mask_color: Some(color(0x0f0a2e).opacity(0.7)),
                    ..MiniMap::new(flow)
                }
                .rounded(px(12.0))
                .border_1()
                .border_color(rgb(LINE))
                .into_any_element()
            }),
        ),
    ]
}

struct Custom {
    flow: Entity<Flow>,
}

impl Custom {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = |hex| EdgeStyle {
            stroke: Some(color(hex)),
            stroke_width: Some(2.0),
            ..EdgeStyle::default()
        };
        let round = |id, x, y, label| Node {
            r#type: Some("round".into()),
            ..node(id, x, y, label)
        };
        let gradient = linear_gradient(
            135.0,
            linear_color_stop(rgb(0x7c3aed), 0.0),
            linear_color_stop(rgb(0xdb2777), 1.0),
        );
        let markers = HashMap::from([
            (
                "diamond".to_string(),
                CustomMarker::new(polygon(&[(-9.0, -6.0), (-18.0, 0.0), (-9.0, 6.0)])),
            ),
            (
                "hollow".to_string(),
                CustomMarker {
                    fill: MarkerPaint::Color(color(0x0f0a2e)),
                    stroke: MarkerPaint::Edge,
                    stroke_width: 2.0,
                    ..CustomMarker::new(polygon(&[(-14.0, -8.0), (-14.0, 8.0)]))
                },
            ),
        ]);

        let props = ReactFlowProps {
            default_nodes: Some(vec![
                // one node with its own style
                node("gradient", 0.0, 0.0, "Own gradient")
                    .bg(gradient)
                    .border_0()
                    .rounded_xl()
                    .p(px(16.0))
                    .text_size(px(14.0))
                    .text_color(rgb(0xffffff)),
                node("dashed", 260.0, 10.0, "Own border")
                    .border_2()
                    .border_dashed()
                    .border_color(rgb(CYAN)),
                node("plain", 580.0, 10.0, "Colors of the theme"),
                round("in", 110.0, 200.0, "Own type"),
                round("out", 360.0, 200.0, "Drag a plus").bg(rgb(0x4c1d95)),
                Node {
                    width: Some(170.0),
                    height: Some(70.0),
                    ..node("resize", 570.0, 220.0, "NodeResizer")
                },
            ]),
            default_edges: Some(vec![
                Edge {
                    label: Some("dash dot".into()),
                    label_style: Some(
                        style()
                            .text_color(rgb(PANEL))
                            .font_weight(gpui::FontWeight::BOLD),
                    ),
                    label_bg_style: Some(style().bg(rgb(CYAN)).rounded_full().px(px(8.0))),
                    ..edge(
                        "gradient",
                        "in",
                        "diamond",
                        EdgeStyle {
                            stroke_dasharray: Some(vec![10.0, 4.0, 2.0, 4.0]),
                            ..line(CYAN)
                        },
                    )
                },
                Edge {
                    r#type: Some("double".into()),
                    marker_end: None,
                    ..Edge::new("in-out", "in", "out")
                },
                edge("dashed", "out", "hollow", line(PINK)),
                Edge {
                    animated: Some(true),
                    ..edge(
                        "plain",
                        "resize",
                        "hollow",
                        EdgeStyle {
                            stroke_dasharray: Some(vec![0.1, 7.0]),
                            stroke_linecap: Some(LineCap::Round),
                            stroke_width: Some(4.0),
                            ..line(GREEN)
                        },
                    )
                },
            ]),
            node_types: [
                ("default".to_string(), Rc::new(default_node) as _),
                ("round".to_string(), Rc::new(round_node) as _),
            ]
            .into(),
            edge_types: [("double".to_string(), Rc::new(double_edge) as _)].into(),
            markers: Rc::new(markers),
            default_edge_options: Some(DefaultEdgeOptions {
                style: Some(line(LINE)),
                ..DefaultEdgeOptions::default()
            }),
            connection_line_component: Some(Rc::new(connection_line)),
            selection_style: StyleRefinement {
                // dashed by default
                border_style: Some(BorderStyle::Solid),
                ..style()
                    .bg(color(CYAN).opacity(0.1))
                    .border_color(rgb(CYAN))
                    .rounded_lg()
            },
            nodes_selection_style: style()
                .bg(color(PINK).opacity(0.08))
                .border_color(rgb(PINK))
                .border_2()
                .rounded_lg(),
            theme: FlowTheme {
                background: color(0x0f0a2e),
                node: color(PANEL),
                node_border: color(LINE),
                ..FlowTheme::dark()
            },
            default_viewport: Viewport::default(),
            fit_view: true,
            layers: layers(),
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

impl Render for Custom {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Custom::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}
