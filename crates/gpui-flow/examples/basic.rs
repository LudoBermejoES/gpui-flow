//! Port of `examples/react/src/examples/Basic` without background, minimap and controls.
//!
//! `cargo run -p gpui-flow --example basic`

use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::Arc,
};

use gpui::{
    App, Context, Entity, Focusable, SharedString, Window, WindowOptions, div, prelude::*, px, rgb,
};
use gpui_flow::{
    Edge, FitViewOptionsBase, FlowEvent, FlowTheme, Node, Padding, PaddingSides, PaddingWithUnit,
    ReactFlow, ReactFlowProps, TransitionOptions, Viewport, XYPosition,
};

fn node(
    id: impl Into<String>,
    label: impl Into<SharedString>,
    x: f64,
    y: f64,
) -> Node<SharedString> {
    Node::new(id, XYPosition { x, y }, label.into())
}

/// Like `Math.random()`.
fn random() -> f64 {
    RandomState::new().build_hasher().finish() as f64 / u64::MAX as f64
}

struct BasicFlow {
    flow: Entity<ReactFlow<SharedString>>,
    hidden: bool,
}

impl BasicFlow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let props = ReactFlowProps {
            default_nodes: Some(vec![
                Node {
                    r#type: Some("input".into()),
                    ..node("1", "Node 1", 250.0, 5.0)
                },
                node("2", "Node 2", 100.0, 100.0),
                node("3", "Node 3", 400.0, 100.0),
                node("4", "Node 4", 400.0, 200.0),
            ]),
            default_edges: Some(vec![
                Edge {
                    animated: Some(true),
                    ..Edge::new("e1-2", "1", "2")
                },
                Edge::new("e1-3", "1", "3"),
            ]),
            min_zoom: 0.2,
            max_zoom: 4.0,
            fit_view: true,
            fit_view_options: FitViewOptionsBase {
                padding: Some(Padding::Sides(PaddingSides {
                    top: Some(PaddingWithUnit::Px(100.0)),
                    left: Some(PaddingWithUnit::Percent(0.0)),
                    right: Some(PaddingWithUnit::Percent(10.0)),
                    // the number 0.1 upstream, half of 1 - 1 / 1.1
                    bottom: Some(PaddingWithUnit::Percent(100.0 * 0.1 / 1.1 / 2.0)),
                    ..PaddingSides::default()
                })),
                ..FitViewOptionsBase::default()
            },
            select_nodes_on_drag: false,
            elevate_nodes_on_select: false,
            node_drag_threshold: 0.0,
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        cx.subscribe(&flow, |_, _, event, _| match event {
            FlowEvent::NodesChange(_)
            | FlowEvent::NodeClick(_)
            | FlowEvent::NodeDragStart { .. }
            | FlowEvent::NodeDrag { .. }
            | FlowEvent::NodeDragStop { .. }
            | FlowEvent::SelectionDragStart(_)
            | FlowEvent::SelectionDrag(_)
            | FlowEvent::SelectionDragStop(_)
            | FlowEvent::Connect(_) => println!("{event:?}"),
            _ => {}
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self {
            flow,
            hidden: false,
        }
    }

    fn button(
        &self,
        label: &'static str,
        on_click: impl Fn(&mut ReactFlow<SharedString>, &mut Context<ReactFlow<SharedString>>) + 'static,
    ) -> impl IntoElement {
        let flow = self.flow.clone();
        button(label).on_click(move |_, _, cx| flow.update(cx, |flow, cx| on_click(flow, cx)))
    }
}

fn button(label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(label)
        .occlude()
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

impl Render for BasicFlow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .absolute()
            .top_3()
            .right_3()
            .flex()
            .gap_1()
            .child(self.button("reset transform", |flow, cx| {
                flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx);
            }))
            .child(self.button("change pos", |flow, cx| {
                let moved = flow.nodes().iter().map(|node| {
                    let mut node = Node::clone(node);
                    node.position = XYPosition {
                        x: random() * 400.0,
                        y: random() * 400.0,
                    };
                    Arc::new(node)
                });
                flow.set_nodes(moved.collect(), cx);
            }))
            // gpui has no class names, so this switches the theme of the whole flow
            .child(self.button("toggle theme", |flow, cx| {
                let light = FlowTheme::light();
                let is_light = flow.props.theme == light;
                flow.props.theme = if is_light { FlowTheme::dark() } else { light };
                cx.notify();
            }))
            .child(self.button("toObject", |flow, _| {
                let (nodes, edges) = (flow.nodes(), flow.edges());
                println!("{nodes:#?}\n{edges:#?}\n{:#?}", flow.viewport());
            }))
            .child(self.button("deleteSelectedElements", |flow, cx| {
                flow.delete_selected_elements(cx);
            }))
            .child(self.button("deleteSomeElements", |flow, cx| {
                flow.delete_elements(&["2"], &["e1-3"], cx);
            }))
            .child(self.button("setNodes", |flow, cx| {
                let nodes = [
                    node("a", "Node a", 0.0, 0.0),
                    node("b", "Node b", 0.0, 150.0),
                ];
                flow.set_nodes(nodes.into_iter().map(Arc::new).collect(), cx);
                flow.set_edges(vec![Arc::new(Edge::new("a-b", "a", "b"))], cx);
                flow.fit_view(
                    FitViewOptionsBase::default(),
                    TransitionOptions::default(),
                    cx,
                );
            }))
            .child(self.button("updateNode", |flow, cx| {
                for id in ["1", "2"] {
                    flow.update_node_data(id, |label| *label = "update".into(), cx);
                }
            }))
            .child(self.button("addNode", |flow, cx| {
                let node = node(
                    random().to_string(),
                    "Node",
                    random() * 300.0,
                    random() * 300.0,
                );
                flow.add_nodes(vec![node], cx);
                flow.fit_view(
                    FitViewOptionsBase::default(),
                    TransitionOptions::default(),
                    cx,
                );
            }));
        let toggle = button(if self.hidden {
            "Show Flow"
        } else {
            "Hide Flow"
        })
        .absolute()
        .right_3()
        .top(px(100.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.hidden = !this.hidden;
            cx.notify();
        }));
        div()
            .relative()
            .size_full()
            .bg(rgb(0xffffff))
            .when(!self.hidden, |this| {
                this.child(self.flow.clone()).child(panel)
            })
            .child(toggle)
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| BasicFlow::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}
