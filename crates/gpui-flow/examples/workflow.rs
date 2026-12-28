//! A workflow editor: drag steps from the sidebar into the flow, insert steps with the button on an
//! edge and test the workflow. The test run only simulates the steps, nothing is sent anywhere.
//!
//! `cargo run -p gpui-flow --example workflow`

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{
    AnyElement, App, Context, Entity, Focusable, Hsla, Pixels, Point, Task, WeakEntity, Window,
    WindowOptions, div, prelude::*, px, relative, rgb, svg,
};
use gpui_flow::{
    Background, BackgroundVariant, BaseEdge, ConnectionLineType, Controls, DefaultEdgeOptions,
    EdgeLabelRenderer, EdgeMarker, EdgeMarkerType, EdgeProps, EdgeToolbar, FitViewOptionsBase,
    FlowEvent, HandleType, LayerPosition, LayerRenderer, MarkerType, MiniMap, NodeData, NodeProps,
    Panel, PanelPosition, Position, ReactFlow, ReactFlowProps, XYPosition, get_edge_path,
};

/// Edges know whether the test run went along them.
type Flow = ReactFlow<Step, bool>;
type Node = gpui_flow::Node<Step>;
type Edge = gpui_flow::Edge<bool>;

const NODE_WIDTH: f64 = 200.0;
/// Vertical distance between the steps.
const ROW: f64 = 160.0;
const STEP_DURATION: Duration = Duration::from_millis(900);
const GREEN: u32 = 0x16a34a;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Trigger,
    Condition,
    Action,
}

impl Kind {
    fn color(self) -> Hsla {
        rgb(match self {
            Kind::Trigger => 0x7c3aed,
            Kind::Condition => 0xd97706,
            Kind::Action => 0x2563eb,
        })
        .into()
    }
}

#[derive(Debug)]
struct StepType {
    kind: Kind,
    icon: &'static [u8],
    name: &'static str,
    detail: &'static str,
}

static WEBHOOK: StepType = StepType {
    kind: Kind::Trigger,
    icon: include_bytes!("../icons/webhook.svg"),
    name: "Webhook",
    detail: "When an order arrives",
};
static SCHEDULE: StepType = StepType {
    kind: Kind::Trigger,
    icon: include_bytes!("../icons/calendar-clock.svg"),
    name: "Schedule",
    detail: "Every day at 9:00",
};
static CONDITION: StepType = StepType {
    kind: Kind::Condition,
    icon: include_bytes!("../icons/split.svg"),
    name: "Condition",
    detail: "Total above 100?",
};
static HTTP: StepType = StepType {
    kind: Kind::Action,
    icon: include_bytes!("../icons/globe.svg"),
    name: "HTTP request",
    detail: "Reserve the items",
};
static EMAIL: StepType = StepType {
    kind: Kind::Action,
    icon: include_bytes!("../icons/mail.svg"),
    name: "Send email",
    detail: "To the customer",
};
static DELAY: StepType = StepType {
    kind: Kind::Action,
    icon: include_bytes!("../icons/hourglass.svg"),
    name: "Delay",
    detail: "Wait for an hour",
};
static STEP_TYPES: [&StepType; 6] = [&WEBHOOK, &SCHEDULE, &CONDITION, &HTTP, &EMAIL, &DELAY];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Status {
    #[default]
    Idle,
    Waiting,
    Running,
    Done,
    Skipped,
}

/// Data of a node.
#[derive(Clone, Debug)]
struct Step {
    r#type: &'static StepType,
    status: Status,
    /// Which way the test run leaves a condition.
    answer: bool,
}

impl NodeData for Step {}

fn node(id: &str, r#type: &'static StepType, x: f64, y: f64) -> Node {
    let step = Step {
        r#type,
        status: Status::Idle,
        answer: true,
    };
    Node {
        r#type: Some("step".into()),
        ..Node::new(id, XYPosition { x, y }, step)
    }
}

fn edge(source: &str, source_handle: Option<&str>, target: &str) -> Edge {
    Edge {
        source_handle: source_handle.map(Into::into),
        ..Edge::new(format!("{source}-{target}"), source, target)
    }
}

/// Source and target of all edges.
type Links = Vec<(String, String)>;

fn links(edges: &[Arc<Edge>]) -> Links {
    edges
        .iter()
        .map(|edge| (edge.source.clone(), edge.target.clone()))
        .collect()
}

/// A step and all steps that come after it.
fn downstream(id: &str, links: &Links) -> HashSet<String> {
    let mut found = HashSet::from([id.to_string()]);
    let mut open = vec![id.to_string()];
    while let Some(id) = open.pop() {
        for (_, target) in links.iter().filter(|(source, _)| *source == id) {
            if found.insert(target.clone()) {
                open.push(target.clone());
            }
        }
    }
    found
}

/// Whether the test run continues along an edge.
fn is_taken(edge: &Edge, nodes: &[Arc<Node>], statuses: &HashMap<String, Status>) -> bool {
    let source = nodes.iter().find(|node| node.id == edge.source);
    source.is_some_and(|source| {
        let answer = if source.data.answer { "yes" } else { "no" };
        statuses.get(&source.id) == Some(&Status::Done)
            && edge.source_handle.as_deref().is_none_or(|id| id == answer)
    })
}

/// The next moment of a test run: finishes the running steps and starts the ones after them. A step
/// waits for all steps before it, and is skipped when the run came along none of its edges.
fn advance(nodes: &[Arc<Node>], edges: &[Arc<Edge>]) -> HashMap<String, Status> {
    let mut statuses: HashMap<_, _> = nodes
        .iter()
        .map(|node| match node.data.status {
            Status::Running => (node.id.clone(), Status::Done),
            status => (node.id.clone(), status),
        })
        .collect();
    loop {
        let next = nodes.iter().find_map(|node| {
            if statuses[&node.id] != Status::Waiting {
                return None;
            }
            let mut incoming = edges.iter().filter(|edge| edge.target == node.id);
            let is_blocked = incoming.clone().any(|edge| {
                matches!(
                    statuses.get(&edge.source),
                    Some(Status::Waiting | Status::Running)
                )
            });
            if is_blocked {
                return None;
            }
            let runs = node.data.r#type.kind == Kind::Trigger
                || incoming.any(|edge| is_taken(edge, nodes, &statuses));
            let status = if runs {
                Status::Running
            } else {
                Status::Skipped
            };
            Some((node.id.clone(), status))
        });
        let Some((id, status)) = next else {
            return statuses;
        };
        statuses.insert(id, status);
    }
}

struct Workflow {
    flow: Entity<Flow>,
    /// `is_valid_connection` cannot read the flow, which is being updated when it is called.
    links: Rc<RefCell<Links>>,
    next_id: usize,
    /// The edge with an open menu.
    inserting: Option<String>,
    run: Option<Task<()>>,
}

impl Workflow {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nodes = vec![
            node("1", &WEBHOOK, 150.0, 0.0),
            node("2", &CONDITION, 150.0, ROW),
            node("3", &HTTP, 0.0, 2.0 * ROW),
            node("4", &DELAY, 300.0, 2.0 * ROW),
            node("5", &EMAIL, 150.0, 3.0 * ROW),
        ];
        let next_id = nodes.len() + 1;
        let edges = vec![
            edge("1", None, "2"),
            edge("2", Some("yes"), "3"),
            edge("2", Some("no"), "4"),
            edge("3", None, "5"),
            edge("4", None, "5"),
        ];
        let links = Rc::new(RefCell::new(self::links(
            &edges.iter().cloned().map(Arc::new).collect::<Vec<_>>(),
        )));

        let this = cx.weak_entity();
        let (node_owner, edge_owner, menu_owner) = (this.clone(), this.clone(), this.clone());
        let current_links = links.clone();
        let props = ReactFlowProps {
            default_nodes: Some(nodes),
            default_edges: Some(edges),
            node_types: [(
                "step".to_string(),
                Rc::new(
                    move |props: NodeProps<Step, bool>, _: &mut Window, _: &mut App| {
                        step_node(&props, &node_owner)
                    },
                ) as _,
            )]
            .into(),
            edge_types: [(
                "insert".to_string(),
                Rc::new(move |props: &EdgeProps<bool>, _: &_| insert_edge(props, &edge_owner)) as _,
            )]
            .into(),
            default_edge_options: Some(DefaultEdgeOptions {
                r#type: Some("insert".into()),
                ..DefaultEdgeOptions::default()
            }),
            connection_line_type: ConnectionLineType::SmoothStep,
            // a loop would never end
            is_valid_connection: Some(Rc::new(move |connection| {
                !downstream(&connection.target, &current_links.borrow())
                    .contains(&connection.source)
            })),
            layers: vec![
                (
                    LayerPosition::Background,
                    layer(|flow, cx| Background {
                        variant: BackgroundVariant::Dots,
                        ..Background::new(flow, cx)
                    }),
                ),
                (
                    LayerPosition::Foreground,
                    layer(|flow, _| Controls::new(flow)),
                ),
                (
                    LayerPosition::Foreground,
                    layer(|flow, _| MiniMap {
                        pannable: true,
                        node_color: Some(Rc::new(|node: &Node| {
                            Some(node.data.r#type.kind.color())
                        })),
                        ..MiniMap::new(flow)
                    }),
                ),
                (
                    LayerPosition::Foreground,
                    layer(move |flow, cx| div().children(insert_menu(flow, &menu_owner, cx))),
                ),
                (
                    LayerPosition::Foreground,
                    layer(move |_, cx| div().size_full().children(run_panel(&this, cx))),
                ),
            ],
            min_zoom: 0.2,
            // a selected edge would be painted above its button
            elevate_edges_on_select: false,
            fit_view: true,
            fit_view_options: FitViewOptionsBase {
                max_zoom: Some(1.0),
                ..FitViewOptionsBase::default()
            },
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        cx.subscribe(&flow, |this, flow, event, cx| match event {
            FlowEvent::EdgesChange(_) => {
                *this.links.borrow_mut() = self::links(flow.read(cx).edges());
            }
            FlowEvent::PaneClick | FlowEvent::NodeClick(_) | FlowEvent::EdgeClick(_) => {
                this.inserting = None;
                cx.notify();
            }
            _ => {}
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self {
            flow,
            links,
            next_id,
            inserting: None,
            run: None,
        }
    }

    fn new_id(&mut self) -> String {
        let id = self.next_id.to_string();
        self.next_id += 1;
        id
    }

    /// Adds a step that was dropped at a window position.
    fn drop_step(
        &mut self,
        r#type: &'static StepType,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.new_id();
        self.flow.update(cx, |flow, cx| {
            let XYPosition { x, y } = flow.screen_to_flow_position(at);
            flow.add_nodes(vec![node(&id, r#type, x - NODE_WIDTH / 2.0, y - 20.0)], cx);
            flow.add_selected_nodes(&[&id], cx);
        });
        // so that the delete key works
        window.focus(&self.flow.focus_handle(cx), cx);
    }

    /// Puts a step on an edge and moves everything after it down.
    fn insert_step(&mut self, edge_id: &str, r#type: &'static StepType, cx: &mut Context<Self>) {
        self.inserting = None;
        cx.notify();
        let Some(old) = self.flow.read(cx).edge_lookup().get(edge_id).cloned() else {
            return;
        };
        let Some(position) = self
            .flow
            .read(cx)
            .node_lookup()
            .get(&old.target)
            .map(|node| node.position)
        else {
            return;
        };
        let id = self.new_id();
        let after = downstream(&old.target, &self.links.borrow());
        self.flow.update(cx, |flow, cx| {
            for id in &after {
                flow.update_node(id, |node| node.position.y += ROW, cx);
            }
            flow.add_nodes(vec![node(&id, r#type, position.x, position.y)], cx);
            let handle = (r#type.kind == Kind::Condition).then_some("yes");
            flow.add_edges(vec![edge(&id, handle, &old.target)], cx);
            flow.update_edge(edge_id, move |edge| edge.target = id.clone(), cx);
        });
    }

    fn start_run(&mut self, cx: &mut Context<Self>) {
        self.set_statuses(|_| Status::Waiting, cx);
        self.run = Some(cx.spawn(async move |this, cx| {
            while let Ok(true) = this.update(cx, |this, cx| this.advance_run(cx)) {
                cx.background_executor().timer(STEP_DURATION).await;
            }
            this.update(cx, |this, cx| {
                this.run = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn stop_run(&mut self, cx: &mut Context<Self>) {
        self.run = None;
        self.set_statuses(|_| Status::Idle, cx);
        cx.notify();
    }

    /// Returns whether any step is running now.
    fn advance_run(&mut self, cx: &mut Context<Self>) -> bool {
        let flow = self.flow.read(cx);
        let statuses = advance(flow.nodes(), flow.edges());
        let is_running = statuses.values().any(|status| *status == Status::Running);
        self.set_statuses(|id| statuses[id], cx);
        is_running
    }

    fn set_statuses(&mut self, status: impl Fn(&str) -> Status, cx: &mut Context<Self>) {
        self.flow.update(cx, |flow, cx| {
            let nodes = flow.nodes().to_vec();
            let statuses: HashMap<_, _> = nodes
                .iter()
                .map(|node| (node.id.clone(), status(&node.id)))
                .collect();
            for node in nodes.iter() {
                let status = statuses[&node.id];
                if node.data.status != status {
                    flow.update_node_data(&node.id, move |step| step.status = status, cx);
                }
            }
            for edge in flow.edges().to_vec() {
                let taken = is_taken(&edge, &nodes, &statuses);
                let animated = taken && statuses.get(&edge.target) == Some(&Status::Running);
                if (edge.data, edge.animated) != (taken, Some(animated)) {
                    let update = move |edge: &mut Edge| {
                        edge.data = taken;
                        edge.animated = Some(animated);
                    };
                    flow.update_edge(&edge.id, update, cx);
                }
            }
        });
    }
}

fn layer<Element: IntoElement>(
    render: impl Fn(&Entity<Flow>, &App) -> Element + 'static,
) -> LayerRenderer<Step, bool> {
    Rc::new(move |flow, _, cx| render(flow, cx).into_any_element())
}

/// A Lucide icon. Its size is in rem, so it scales with the zoom.
fn icon(data: &[u8], color: Hsla) -> gpui::Svg {
    svg().data(data).flex_none().size_4().text_color(color)
}

fn step_label(step: &StepType) -> gpui::Div {
    let color = step.kind.color();
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .text_color(color)
        .child(icon(step.icon, color))
        .child(step.name)
}

fn step_node(props: &NodeProps<Step, bool>, workflow: &WeakEntity<Workflow>) -> AnyElement {
    let Step {
        r#type,
        status,
        answer,
    } = props.node.data;
    let color = r#type.kind.color();
    let (status_text, border) = match status {
        Status::Idle => ("", None),
        Status::Waiting => ("Waiting", None),
        Status::Running => ("Running", Some(color)),
        Status::Done => ("Done", Some(rgb(GREEN).into())),
        Status::Skipped => ("Skipped", None),
    };
    let selected = props.selected.then_some(props.theme.node_selected_shadow);
    // gpui paints the border of an element above its children, so it is a sibling of the handles
    let frame = div()
        .absolute()
        .inset_0()
        .rounded_md()
        .border(props.px(1.5))
        .border_color(selected.or(border).unwrap_or(rgb(0xd4d4d8).into()))
        .bg(rgb(0xffffff));
    let content = div()
        .relative()
        .px_3()
        .py_2()
        .flex()
        .flex_col()
        .when(status == Status::Skipped, |this| this.opacity(0.4))
        .child(
            div()
                .flex()
                .justify_between()
                .child(step_label(r#type))
                .child(
                    div()
                        .text_xs()
                        .text_color(border.unwrap_or(rgb(0x71717a).into()))
                        .child(status_text),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(0x52525b))
                .child(r#type.detail),
        );

    let handle = |r#type, position| props.handle(r#type, position).size(props.px(9.0));
    let node = div()
        .relative()
        .w(props.px(NODE_WIDTH as f32))
        .whitespace_nowrap()
        .text_sm()
        .child(frame)
        .child(content);
    let node = if r#type.kind == Kind::Condition {
        let (id, workflow) = (props.id.clone(), workflow.clone());
        let branch = |label: &'static str, active: bool| {
            div()
                .w_1_2()
                .text_center()
                .text_color(rgb(if active { 0x18181b } else { 0xa1a1aa }))
                .child(label)
        };
        node.child(
            div()
                .id("answer")
                .occlude()
                .relative()
                .mx_3()
                .mb_1()
                .px_1()
                .rounded_sm()
                .bg(rgb(0xf4f4f5))
                .hover(|style| style.bg(rgb(0xe4e4e7)))
                .cursor_pointer()
                .text_xs()
                .text_center()
                .text_color(rgb(0x52525b))
                .child(if answer {
                    "Test with: yes"
                } else {
                    "Test with: no"
                })
                .on_click(move |_, _, cx| {
                    let flip = |step: &mut Step| step.answer = !step.answer;
                    workflow
                        .update(cx, |this, cx| {
                            this.flow
                                .update(cx, |flow, cx| flow.update_node_data(&id, flip, cx));
                        })
                        .ok();
                }),
        )
        .child(
            div()
                .relative()
                .pb_1()
                .flex()
                .text_xs()
                .child(branch("Yes", answer))
                .child(branch("No", !answer)),
        )
        .child(
            handle(HandleType::Source, Position::Bottom)
                .id("yes")
                .left(relative(0.25)),
        )
        .child(
            handle(HandleType::Source, Position::Bottom)
                .id("no")
                .left(relative(0.75)),
        )
    } else {
        node.child(handle(HandleType::Source, Position::Bottom))
    };
    node.when(r#type.kind != Kind::Trigger, |this| {
        this.child(handle(HandleType::Target, Position::Top))
    })
    .into_any_element()
}

/// An edge with a button that opens the menu of [`insert_menu`].
fn insert_edge(props: &EdgeProps<bool>, workflow: &WeakEntity<Workflow>) -> BaseEdge {
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    let taken = props.edge.data;
    let (id, workflow) = (props.edge.id.clone(), workflow.clone());
    let button = move |_: &mut Window, _: &mut App| {
        let (id, workflow) = (id.clone(), workflow.clone());
        div()
            .id("insert")
            .occlude()
            .size_5()
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(rgb(0xa1a1aa))
            .bg(rgb(0xffffff))
            .hover(|style| style.bg(rgb(0xe4e4e7)))
            .cursor_pointer()
            .child(icon(include_bytes!("../icons/plus.svg"), rgb(0x18181b).into()).size_3p5())
            .on_click(move |_, _, cx| {
                workflow
                    .update(cx, |this, cx| {
                        this.inserting = Some(id.clone());
                        cx.notify();
                    })
                    .ok();
            })
    };
    BaseEdge {
        color: taken.then(|| rgb(GREEN).into()),
        stroke_width: if taken { 2.0 } else { 1.0 },
        marker_end: Some(EdgeMarkerType::Marker(EdgeMarker {
            color: taken.then(|| format!("#{GREEN:06x}")),
            width: Some(20.0),
            height: Some(20.0),
            marker_units: Some("userSpaceOnUse".into()),
            ..EdgeMarker::new(MarkerType::ArrowClosed)
        })),
        label_renderers: vec![EdgeLabelRenderer::new(path.label_x, path.label_y, button)],
        ..BaseEdge::new(path)
    }
}

/// The steps that can be put on the edge whose button was clicked.
fn insert_menu(
    flow: &Entity<Flow>,
    workflow: &WeakEntity<Workflow>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let edge_id = workflow.upgrade()?.read(cx).inserting.clone()?;
    let steps = STEP_TYPES
        .into_iter()
        .filter(|step| step.kind != Kind::Trigger)
        .map(|step| {
            let (edge_id, workflow) = (edge_id.clone(), workflow.clone());
            div()
                .id(step.name)
                .px_3()
                .py_1()
                .hover(|style| style.bg(rgb(0xf4f4f5)))
                .cursor_pointer()
                .child(step_label(step))
                .on_click(move |_, _, cx| {
                    workflow
                        .update(cx, |this, cx| this.insert_step(&edge_id, step, cx))
                        .ok();
                })
        });
    let menu = EdgeToolbar {
        is_visible: Some(true),
        ..EdgeToolbar::new(flow, edge_id.clone())
    };
    Some(
        menu.py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(0xd4d4d8))
            .bg(rgb(0xffffff))
            .shadow_md()
            .text_sm()
            .whitespace_nowrap()
            .children(steps),
    )
}

fn run_panel(workflow: &WeakEntity<Workflow>, cx: &App) -> Option<impl IntoElement + use<>> {
    let is_running = workflow.upgrade()?.read(cx).run.is_some();
    let workflow = workflow.clone();
    let (run_icon, label): (&[u8], _) = if is_running {
        (include_bytes!("../icons/square.svg"), "Stop")
    } else {
        (include_bytes!("../icons/play.svg"), "Test run")
    };
    let button = div()
        .id("run")
        .debug_selector(|| "run".into())
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(if is_running { 0xb91c1c } else { 0x15803d }))
        .hover(|style| style.opacity(0.9))
        .text_sm()
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap_1p5()
        .child(icon(run_icon, gpui::white()))
        .child(label)
        .on_click(move |_, _, cx| {
            workflow
                .update(cx, |this, cx| {
                    if is_running {
                        this.stop_run(cx);
                    } else {
                        this.start_run(cx);
                    }
                })
                .ok();
        });
    Some(Panel::new(PanelPosition::TopRight).child(button))
}

/// A step in the sidebar, and what is under the pointer while dragging it.
struct StepCard(&'static StepType);

impl StepCard {
    fn element(&self) -> gpui::Div {
        div()
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(0xd4d4d8))
            .bg(rgb(0xffffff))
            .text_sm()
            .child(step_label(self.0))
    }
}

impl Render for StepCard {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.element().opacity(0.8)
    }
}

fn sidebar() -> impl IntoElement {
    div()
        .w(px(180.0))
        .flex_none()
        .h_full()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .border_r_1()
        .border_color(rgb(0xe4e4e7))
        .bg(rgb(0xfafafa))
        .text_color(rgb(0x52525b))
        .child(div().text_xs().child("Drag a step into the flow"))
        .children(STEP_TYPES.map(|step| {
            StepCard(step)
                .element()
                .id(step.name)
                .debug_selector(|| step.name.into())
                .cursor_grab()
                .hover(|style| style.border_color(rgb(0x71717a)))
                .on_drag(step, |step, _, _, cx| cx.new(|_| StepCard(step)))
        }))
}

impl Render for Workflow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let drop = cx.listener(|this, step: &&'static StepType, window, cx| {
            this.drop_step(step, window.mouse_position(), window, cx);
        });
        div().flex().size_full().child(sidebar()).child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .on_drop::<&'static StepType>(drop)
                .child(self.flow.clone()),
        )
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Workflow::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, size};

    use super::*;

    fn open(cx: &mut TestAppContext) -> (Entity<Workflow>, &mut VisualTestContext) {
        let (workflow, cx) = cx.add_window_view(Workflow::new);
        cx.simulate_resize(size(px(1200.0), px(800.0)));
        cx.run_until_parked();
        (workflow, cx)
    }

    fn click(selector: &'static str, cx: &mut VisualTestContext) {
        let at = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
    }

    fn statuses(workflow: &Entity<Workflow>, cx: &mut VisualTestContext) -> Vec<Status> {
        workflow.read_with(cx, |this, cx| {
            let nodes = this.flow.read(cx).nodes();
            nodes.iter().map(|node| node.data.status).collect()
        })
    }

    #[gpui::test]
    fn a_run_takes_one_branch_and_continues_after_it(cx: &mut TestAppContext) {
        use Status::*;
        let (workflow, cx) = open(cx);
        click("run", cx);
        for expected in [
            [Running, Waiting, Waiting, Waiting, Waiting],
            [Done, Running, Waiting, Waiting, Waiting],
            [Done, Done, Running, Skipped, Waiting],
            [Done, Done, Done, Skipped, Running],
            [Done, Done, Done, Skipped, Done],
        ] {
            assert_eq!(statuses(&workflow, cx), expected);
            cx.executor().advance_clock(STEP_DURATION);
            cx.run_until_parked();
        }
        let taken: Vec<_> = workflow.read_with(cx, |this, cx| {
            assert!(this.run.is_none());
            let edges = this.flow.read(cx).edges();
            edges.iter().map(|edge| edge.data).collect()
        });
        assert_eq!(taken, [true, true, false, true, false]);
    }

    #[gpui::test]
    fn dropping_a_card_adds_a_step_under_the_pointer(cx: &mut TestAppContext) {
        let (workflow, cx) = open(cx);
        let from = cx.debug_bounds("Send email").unwrap().center();
        let to = Point::new(px(900.0), px(600.0));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        for at in [from + Point::new(px(10.0), px(0.0)), to] {
            cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
        }
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        workflow.read_with(cx, |this, cx| {
            let flow = this.flow.read(cx);
            assert_eq!(flow.nodes().len(), 6);
            let node = &flow.nodes()[5];
            assert_eq!(node.data.r#type.name, "Send email");
            assert_eq!(node.selected, Some(true));
            let at = flow.screen_to_flow_position(to);
            assert_eq!(node.position.x, at.x - NODE_WIDTH / 2.0);
        });
    }

    #[gpui::test]
    fn inserting_a_step_splits_the_edge(cx: &mut TestAppContext) {
        let (workflow, cx) = open(cx);
        let button = workflow.read_with(cx, |this, cx| {
            let flow = this.flow.read(cx);
            let path = flow.base_edge(&flow.edge_lookup()["2-4"]).unwrap().path;
            flow.flow_to_screen_position(XYPosition::new(path.label_x, path.label_y))
        });
        cx.simulate_click(button, Modifiers::default());
        cx.run_until_parked();
        workflow.update(cx, |this, cx| {
            let edge = this.inserting.clone().expect("the menu is open");
            this.insert_step(&edge, &EMAIL, cx);
        });
        cx.run_until_parked();
        workflow.read_with(cx, |this, cx| {
            let flow = this.flow.read(cx);
            assert_eq!(this.inserting, None);
            let edge = &flow.edge_lookup()["2-4"];
            assert_eq!(edge.source_handle.as_deref(), Some("no"));
            assert_eq!((&*edge.source, &*edge.target), ("2", "6"));
            assert!(this.links.borrow().contains(&("6".into(), "4".into())));
            let y = |id: &str| flow.node_lookup()[id].position.y / ROW;
            assert_eq!(["3", "6", "4", "5"].map(y), [2.0, 2.0, 3.0, 4.0]);

            let is_valid = flow.props.is_valid_connection.clone().unwrap();
            let connection = |source: &str, target: &str| gpui_flow::Connection {
                source: source.into(),
                source_handle: None,
                target: target.into(),
                target_handle: None,
            };
            assert!(!is_valid(&connection("5", "6")), "a loop");
            assert!(is_valid(&connection("1", "6")));
        });
    }
}
