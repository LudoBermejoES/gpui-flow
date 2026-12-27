//! All additional components in one flow, after the `Backgrounds`, `InteractiveMinimap`,
//! `NodeToolbar`, `EdgeToolbar` and `NodeResizer` examples of `examples/react`.
//!
//! `cargo run -p gpui-flow --example components`

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, SharedString, Window, WindowOptions, div,
    prelude::*, px, rgb, svg,
};
use gpui_flow::{
    AlignX, AlignY, Background, BackgroundVariant, Controls, Edge, EdgeToolbar, FlowTheme,
    LayerPosition, LayerRenderer, MiniMap, Node, NodeResizeControl, NodeResizer, NodeToolbar,
    Panel, PanelPosition, Position, ReactFlow, ReactFlowProps, ResizeBoundaries,
    ResizeControlDirection, XYPosition,
};

type Flow = ReactFlow<SharedString>;

struct Components {
    flow: Entity<Flow>,
}

fn node(id: &str, label: &'static str, x: f64, y: f64) -> Node<SharedString> {
    Node::new(id, XYPosition { x, y }, label.into())
}

fn sized(node: Node<SharedString>, width: f64, height: f64) -> Node<SharedString> {
    Node {
        width: Some(width),
        height: Some(height),
        ..node
    }
}

fn button(label: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    let label = label.into();
    div()
        .id(label.clone())
        .px_2()
        .py_0p5()
        .rounded_sm()
        .border_1()
        .border_color(rgb(0x767676))
        .bg(rgb(0xefefef))
        .hover(|style| style.bg(rgb(0xe0e0e0)))
        .text_color(rgb(0x000000))
        .text_size(px(12.0))
        .cursor_pointer()
        .child(label)
}

fn layer<Element: IntoElement>(
    render: impl Fn(&Entity<Flow>, &App) -> Element + 'static,
) -> LayerRenderer<SharedString, ()> {
    Rc::new(move |flow, _, cx| render(flow, cx).into_any_element())
}

fn background(variant: BackgroundVariant) -> LayerRenderer<SharedString, ()> {
    layer(move |flow, cx| Background {
        variant,
        ..Background::new(flow, cx)
    })
}

fn minimap(flow: &Entity<Flow>, _: &App) -> impl IntoElement + use<> {
    let target = flow.clone();
    MiniMap {
        pannable: true,
        zoomable: true,
        node_color: Some(Rc::new(|node| match node.r#type.as_deref() {
            Some("input") => Some(rgb(0x0041d0).into()),
            Some("output") => Some(rgb(0xff0072).into()),
            _ => None,
        })),
        on_click: Some(Rc::new(|at, _, _| println!("minimap click {at:?}"))),
        on_node_click: Some(Rc::new(move |node, _, cx| {
            println!("minimap node click {}", node.id);
            target.update(cx, |flow, cx| {
                let options = gpui_flow::FitViewOptionsBase {
                    nodes: Some(vec![node.id.clone()]),
                    ..Default::default()
                };
                flow.fit_view(options, Default::default(), cx);
            });
        })),
        ..MiniMap::new(flow)
    }
}

fn node_toolbars(flow: &Entity<Flow>, _: &App) -> impl IntoElement + use<> {
    let toolbar = |position, id: &'static str| {
        let flow = flow.clone();
        NodeToolbar {
            position,
            ..NodeToolbar::new(&flow, [id])
        }
        .flex()
        .gap_1()
        .child(button("copy").on_click(move |_, _, _| println!("copy {id}")))
        .child(button("delete").on_click(move |_, _, cx| {
            flow.update(cx, |flow, cx| flow.delete_elements(&[id], &[], cx));
        }))
    };
    div()
        .child(toolbar(Position::Top, "1"))
        .child(toolbar(Position::Right, "3"))
        // always visible, like `isVisible` upstream
        .child(
            NodeToolbar {
                is_visible: Some(true),
                position: Position::Bottom,
                ..NodeToolbar::new(flow, ["2"])
            }
            .child(button("always visible")),
        )
}

fn edge_toolbars(flow: &Entity<Flow>, _: &App) -> impl IntoElement + use<> {
    let toolbar = |id: &'static str, align_x, align_y| {
        let target = flow.clone();
        EdgeToolbar {
            is_visible: Some(true),
            align_x,
            align_y,
            ..EdgeToolbar::new(flow, id)
        }
        .child(button("Delete").on_click(move |_, _, cx| {
            target.update(cx, |flow, cx| flow.delete_elements(&[], &[id], cx));
        }))
    };
    div()
        .child(toolbar("e1-2", AlignX::Center, AlignY::Center))
        .child(toolbar("e1-3", AlignX::Left, AlignY::Bottom))
}

fn resizers(flow: &Entity<Flow>, _: &App) -> impl IntoElement + use<> {
    div()
        .child(NodeResizer {
            boundaries: ResizeBoundaries {
                min_width: 100.0,
                min_height: 80.0,
                max_width: 300.0,
                max_height: 200.0,
            },
            on_resize_end: Some(Rc::new(|params, _, _| println!("resized to {params:?}"))),
            ..NodeResizer::new(flow, "resizer")
        })
        .child(NodeResizer {
            color: Some(rgb(0xff0072).into()),
            keep_aspect_ratio: true,
            ..NodeResizer::new(flow, "ratio")
        })
        // a control with its own look, which only resizes horizontally
        .child(
            NodeResizeControl {
                resize_direction: Some(ResizeControlDirection::Horizontal),
                ..NodeResizeControl::new(flow, "control")
            }
            .size(px(14.0))
            .border_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .data(include_bytes!("../icons/move-horizontal.svg"))
                    .size(px(12.0))
                    .text_color(gpui::white()),
            ),
        )
}

impl Components {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let props = ReactFlowProps {
            default_nodes: Some(vec![
                Node {
                    r#type: Some("input".into()),
                    selected: Some(true),
                    ..node("1", "Select me", 150.0, 0.0)
                },
                node("2", "Toolbar below", 0.0, 150.0),
                Node {
                    r#type: Some("output".into()),
                    ..node("3", "Toolbar right", 300.0, 150.0)
                },
                sized(
                    node("resizer", "Resize me (min and max)", 0.0, 280.0),
                    150.0,
                    80.0,
                ),
                sized(
                    node("ratio", "Keeps its aspect ratio", 200.0, 280.0),
                    150.0,
                    100.0,
                ),
                sized(
                    node("control", "Horizontal control", 0.0, 400.0),
                    150.0,
                    60.0,
                ),
            ]),
            default_edges: Some(vec![
                Edge::new("e1-2", "1", "2"),
                Edge {
                    r#type: Some("smoothstep".into()),
                    ..Edge::new("e1-3", "1", "3")
                },
            ]),
            min_zoom: 0.2,
            max_zoom: 4.0,
            fit_view: true,
            layers: vec![
                (
                    LayerPosition::Background,
                    background(BackgroundVariant::Dots),
                ),
                (LayerPosition::Foreground, layer(edge_toolbars)),
                (LayerPosition::Foreground, layer(resizers)),
                (LayerPosition::Foreground, layer(node_toolbars)),
                (LayerPosition::Foreground, layer(minimap)),
                (
                    LayerPosition::Foreground,
                    layer(|flow, _| Controls::new(flow)),
                ),
                (LayerPosition::Foreground, layer(panel)),
            ],
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

fn panel(flow: &Entity<Flow>, _: &App) -> AnyElement {
    let variants = [
        ("dots", BackgroundVariant::Dots),
        ("lines", BackgroundVariant::Lines),
        ("cross", BackgroundVariant::Cross),
    ];
    let theme = flow.clone();
    Panel::new(PanelPosition::TopRight)
        .flex()
        .gap_1()
        .children(variants.map(|(label, variant)| {
            let flow = flow.clone();
            button(label).on_click(move |_, _, cx| {
                flow.update(cx, |flow, cx| {
                    flow.props.layers[0].1 = background(variant);
                    cx.notify();
                });
            })
        }))
        .child(button("toggle theme").on_click(move |_, _, cx| {
            theme.update(cx, |flow, cx| {
                let light = FlowTheme::light();
                let is_light = flow.props.theme == light;
                flow.props.theme = if is_light { FlowTheme::dark() } else { light };
                cx.notify();
            });
        }))
        .into_any_element()
}

impl Render for Components {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Components::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}
