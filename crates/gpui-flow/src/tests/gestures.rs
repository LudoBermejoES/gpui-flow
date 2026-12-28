//! Replays what `tools/gestures.mjs` recorded with React Flow, see there for the format: for the
//! same input, the flow has to report the same and show the same viewport.

// the JSON of gpui, so that the tests need no dependency of their own
use gpui::private::serde_json::{Value, json};
use gpui::{FocusHandle, TouchEvent, TouchId, TouchPhase};
use gpui_flow_core::{
    Connection, ConnectionMode, CoordinateExtent, DefaultEdgeOptions, Dimensions, EdgeChange,
    HandleType, NodeChange, NodeChangeset, NodeExtent, NodeHandle, PanOnScrollMode, Position,
};

use super::*;

const VIEWPORT_CALLS: &str = include_str!("recorded/viewport-calls.json");
const PAN_ZOOM: &str = include_str!("recorded/pan-zoom.json");
const NODE_DRAG: &str = include_str!("recorded/node-drag.json");
const KEYS: &str = include_str!("recorded/keys.json");
const SELECTION: &str = include_str!("recorded/selection.json");
const CONNECT: &str = include_str!("recorded/connect.json");
const KEYBOARD_MOVE: &str = include_str!("recorded/keyboard-move.json");
const VIEW_PROPS: &str = include_str!("recorded/view-props.json");
const NODRAG: &str = include_str!("recorded/nodrag.json");
const ARIA: &str = include_str!("recorded/aria.json");
const FOCUS: &str = include_str!("recorded/focus.json");
const NODE_FOCUS: &str = include_str!("recorded/node-focus.json");
const LARGE_FOCUS: &str = include_str!("recorded/large-focus.json");
const TOUCH: &str = include_str!("recorded/touch.json");

/// As `FRAME` of the recorder.
const FRAME: Duration = Duration::from_millis(16);

fn parse(recording: &str) -> Value {
    gpui::private::serde_json::from_str(recording).unwrap()
}

fn list(value: &Value) -> &[Value] {
    value
        .as_array()
        .unwrap_or_else(|| panic!("not a list: {value}"))
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn flow_node(value: &Value) -> Node<()> {
    let handle = |handle: &Value| {
        let position = match text(&handle["position"]) {
            "top" => Position::Top,
            "bottom" => Position::Bottom,
            "left" => Position::Left,
            "right" => Position::Right,
            other => panic!("unknown position {other}"),
        };
        let r#type = match text(&handle["type"]) {
            "source" => HandleType::Source,
            "target" => HandleType::Target,
            other => panic!("unknown handle type {other}"),
        };
        let at = XYPosition::new(number(&handle["x"]), number(&handle["y"]));
        let mut read = NodeHandle::new(r#type, position, at);
        read.id = handle["id"].as_str().map(String::from);
        read.width = handle["width"].as_f64();
        read.height = handle["height"].as_f64();
        read
    };
    for key in value.as_object().unwrap().keys() {
        let known = [
            "id",
            "position",
            "data",
            "width",
            "height",
            "handles",
            "type",
            "selected",
            "draggable",
            "parentId",
            "extent",
            "expandParent",
            "dragHandle",
            "connectable",
            "selectable",
            "deletable",
            "focusable",
            "ariaLabel",
            "ariaRole",
        ];
        assert!(known.contains(&key.as_str()), "unknown node field {key}");
    }
    let node_extent = value.get("extent").map(|value| match value.as_str() {
        Some("parent") => NodeExtent::Parent,
        _ => NodeExtent::Coordinate(extent(value)),
    });
    let handles = value.get("handles");
    let position = &value["position"];
    Node {
        width: value["width"].as_f64(),
        height: value["height"].as_f64(),
        handles: handles.map(|handles| list(handles).iter().map(handle).collect()),
        r#type: value["type"].as_str().map(String::from),
        selected: value["selected"].as_bool(),
        draggable: value["draggable"].as_bool(),
        connectable: value["connectable"].as_bool(),
        selectable: value["selectable"].as_bool(),
        deletable: value["deletable"].as_bool(),
        focusable: value["focusable"].as_bool(),
        aria_label: value["ariaLabel"].as_str().map(String::from),
        aria_role: value["ariaRole"].as_str().map(String::from),
        parent_id: value["parentId"].as_str().map(String::from),
        extent: node_extent,
        expand_parent: value["expandParent"].as_bool(),
        // a CSS selector there, a name here
        drag_handle: value["dragHandle"]
            .as_str()
            .map(|selector| selector.trim_start_matches('.').into()),
        ..Node::new(
            text(&value["id"]),
            XYPosition {
                x: number(&position["x"]),
                y: number(&position["y"]),
            },
            (),
        )
    }
}

fn extent(value: &Value) -> CoordinateExtent {
    let pair = |value: &Value| [number(&value[0]), number(&value[1])];
    [pair(&value[0]), pair(&value[1])]
}

fn buttons(value: &Value) -> PanOnDrag {
    match value {
        Value::Bool(enabled) => PanOnDrag::Enabled(*enabled),
        buttons => PanOnDrag::Buttons(list(buttons).iter().map(|b| number(b) as u8).collect()),
    }
}

fn key_code(value: &Value) -> KeyCode {
    match value {
        Value::Null => KeyCode::default(),
        Value::Array(codes) => match codes.as_slice() {
            [a, b] => [text(a), text(b)].into(),
            other => panic!("unknown key codes {other:?}"),
        },
        code => text(code).into(),
    }
}

fn edge(value: &Value) -> Edge<()> {
    for key in value.as_object().unwrap().keys() {
        let known = [
            "id",
            "source",
            "target",
            "selectable",
            "deletable",
            "hidden",
            "interactionWidth",
            "zIndex",
            "focusable",
            "ariaLabel",
            "ariaRole",
        ];
        assert!(known.contains(&key.as_str()), "unknown edge field {key}");
    }
    let mut edge = Edge::new(
        text(&value["id"]),
        text(&value["source"]),
        text(&value["target"]),
    );
    edge.selectable = value["selectable"].as_bool();
    let label = value.get("ariaLabel");
    edge.aria_label = label.map(|label| label.as_str().map(String::from));
    edge.aria_role = value["ariaRole"].as_str().map(String::from);
    edge.focusable = value["focusable"].as_bool();
    edge.deletable = value["deletable"].as_bool();
    edge.hidden = value["hidden"].as_bool();
    edge.interaction_width = value["interactionWidth"].as_f64();
    edge.z_index = value["zIndex"].as_i64();
    edge
}

/// The `flow` of a case. Panics on a prop that it does not know, so no case passes without it.
fn flow_props(value: &Value, mac: bool) -> FlowProps<()> {
    // where React Flow runs decides on these, not where the test runs
    let secondary = KeyCode::from(if mac { "Meta" } else { "Control" });
    let handled = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let grip = div().relative().w(px(20.0)).h(px(20.0));
        let grip = grip.child(props.drag_handle("drag-handle"));
        div().size_full().child(grip).into_any_element()
    };
    let mut node_types: NodeTypes<()> = [("handled".into(), Rc::new(handled) as _)].into();
    for (name, flag) in [("off", 0), ("no start", 1), ("no end", 2)] {
        let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
            let restricted = |handle: Handle| match flag {
                0 => handle.is_connectable(false),
                1 => handle.is_connectable_start(false),
                _ => handle.is_connectable_end(false),
            };
            let node = div().relative().size_full();
            node.child(restricted(props.handle(HandleType::Target, Position::Top)))
                .child(restricted(
                    props.handle(HandleType::Source, Position::Bottom),
                ))
                .into_any_element()
        };
        node_types.insert(name.into(), Rc::new(renderer));
    }
    let sides = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let side = |position, id| props.handle(HandleType::Source, position).id(id);
        let node = div().relative().size_full();
        node.child(side(Position::Left, "l"))
            .child(side(Position::Right, "r"))
            .into_any_element()
    };
    node_types.insert("sides".into(), Rc::new(sides));
    // the upper half keeps the pointer, as `nodrag` and `nodrag nopan` do
    let child = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let child = div().id("nodrag").occlude().h(props.px(20.0)).w_full();
        div().size_full().child(child).into_any_element()
    };
    node_types.insert("nodrag".into(), Rc::new(child));
    node_types.insert("nopan".into(), Rc::new(child));
    let reaching = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let child = div().id("nodrag").occlude().absolute().w_full();
        let child = child.top(props.px(20.0)).h(props.px(60.0));
        div().relative().size_full().child(child).into_any_element()
    };
    node_types.insert("reaching".into(), Rc::new(reaching));
    let filled = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let child = div().id("nodrag").occlude().size_full();
        let node = div().relative().size_full().child(child);
        node.child(props.handle(HandleType::Target, Position::Top))
            .child(props.handle(HandleType::Source, Position::Bottom))
            .into_any_element()
    };
    node_types.insert("filled".into(), Rc::new(filled));
    let refusing = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let no = |handle: Handle| handle.is_valid_connection(|_| false);
        let node = div().relative().size_full();
        node.child(no(props.handle(HandleType::Target, Position::Top)))
            .child(no(props.handle(HandleType::Source, Position::Bottom)))
            .into_any_element()
    };
    node_types.insert("refusing".into(), Rc::new(refusing));
    let mut props = FlowProps {
        node_types,
        multi_selection_key_code: secondary.clone(),
        zoom_activation_key_code: secondary,
        ..FlowProps::default()
    };
    for (key, value) in value.as_object().unwrap() {
        let flag = || value.as_bool().unwrap();
        match key.as_str() {
            "defaultNodes" => {
                props.default_nodes = Some(list(value).iter().map(flow_node).collect());
            }
            "defaultEdges" => props.default_edges = Some(list(value).iter().map(edge).collect()),
            "panOnDrag" => props.pan_zoom.pan_on_drag = buttons(value),
            "panOnScroll" => props.pan_zoom.pan_on_scroll = flag(),
            "panOnScrollSpeed" => props.pan_zoom.pan_on_scroll_speed = number(value),
            "panOnScrollMode" => {
                props.pan_zoom.pan_on_scroll_mode = match text(value) {
                    "free" => PanOnScrollMode::Free,
                    "vertical" => PanOnScrollMode::Vertical,
                    "horizontal" => PanOnScrollMode::Horizontal,
                    other => panic!("unknown mode {other}"),
                };
            }
            "paneDragThreshold" => props.pan_zoom.pane_drag_threshold = number(value),
            "zoomOnScroll" => props.pan_zoom.zoom_on_scroll = flag(),
            "zoomOnPinch" => props.pan_zoom.zoom_on_pinch = flag(),
            "zoomOnDoubleClick" => props.pan_zoom.zoom_on_double_click = flag(),
            "preventScrolling" => props.pan_zoom.prevent_scrolling = flag(),
            "zoomActivationKeyCode" => props.zoom_activation_key_code = key_code(value),
            "connectionMode" => {
                props.connection_mode = match text(value) {
                    "strict" => ConnectionMode::Strict,
                    "loose" => ConnectionMode::Loose,
                    other => panic!("unknown mode {other}"),
                };
            }
            "connectionRadius" => props.connection_radius = number(value),
            "connectionDragThreshold" => props.connection_drag_threshold = number(value),
            "connectOnClick" => props.connect_on_click = flag(),
            "selectionOnDrag" => props.selection_on_drag = flag(),
            "selectionKeyCode" => props.selection_key_code = key_code(value),
            "deleteKeyCode" => props.delete_key_code = key_code(value),
            "panActivationKeyCode" => props.pan_activation_key_code = key_code(value),
            "selectionMode" => {
                props.selection_mode = match text(value) {
                    "partial" => SelectionMode::Partial,
                    "full" => SelectionMode::Full,
                    other => panic!("unknown mode {other}"),
                };
            }
            "elevateNodesOnSelect" => props.elevate_nodes_on_select = flag(),
            "elevateEdgesOnSelect" => props.elevate_edges_on_select = flag(),
            "isValidConnection" => {
                assert_eq!(text(value), "not to c");
                props.is_valid_connection = Some(Rc::new(|connection| connection.target != "c"));
            }
            "defaultEdgeOptions" => {
                props.default_edge_options = Some(DefaultEdgeOptions {
                    animated: value["animated"].as_bool(),
                    r#type: value["type"].as_str().map(String::from),
                    focusable: value["focusable"].as_bool(),
                    aria_label: value
                        .get("ariaLabel")
                        .map(|label| label.as_str().map(String::from)),
                    aria_role: value["ariaRole"].as_str().map(String::from),
                    ..DefaultEdgeOptions::default()
                });
            }
            "nodesFocusable" => props.nodes_focusable = flag(),
            "edgesFocusable" => props.edges_focusable = flag(),
            "nodes" => props.nodes = list(value).iter().map(flow_node).collect(),
            "ariaLabelConfig" => props.aria_label_config = aria_label_config(value),
            "autoPanOnNodeFocus" => props.auto_pan_on_node_focus = flag(),
            "disableKeyboardA11y" => props.disable_keyboard_a11y = flag(),
            "nodesConnectable" => props.nodes_connectable = flag(),
            "elementsSelectable" => props.elements_selectable = flag(),
            "edgesReconnectable" => props.edges_reconnectable = flag(),
            "reconnectRadius" => props.reconnect_radius = number(value),
            "autoPanOnConnect" => props.auto_pan_on_connect = flag(),
            "autoPanOnSelection" => props.auto_pan_on_selection = flag(),
            "multiSelectionKeyCode" => props.multi_selection_key_code = key_code(value),
            "nodesDraggable" => props.nodes_draggable = flag(),
            "nodeDragThreshold" => props.node_drag_threshold = number(value),
            "selectNodesOnDrag" => props.select_nodes_on_drag = flag(),
            "autoPanOnNodeDrag" => props.auto_pan_on_node_drag = flag(),
            "autoPanSpeed" => props.auto_pan_speed = number(value),
            "minZoom" => props.min_zoom = number(value),
            "maxZoom" => props.max_zoom = number(value),
            "translateExtent" => props.translate_extent = extent(value),
            "nodeExtent" => props.node_extent = extent(value),
            "snapToGrid" => props.snap_to_grid = flag(),
            "snapGrid" => props.snap_grid = [number(&value[0]), number(&value[1])],
            "defaultViewport" => {
                props.default_viewport = Viewport {
                    x: number(&value["x"]),
                    y: number(&value["y"]),
                    zoom: number(&value["zoom"]),
                };
            }
            "fitView" => props.fit_view = flag(),
            "fitViewOptions" => {
                let pixels = text(&value["padding"]).strip_suffix("px").unwrap();
                props.fit_view_options.padding =
                    Some(Padding::All(PaddingWithUnit::Px(pixels.parse().unwrap())));
            }
            other => panic!("unknown prop {other}"),
        }
    }
    props
}

/// An 800x600 pane at the top left of a bigger window, as the page of the recorder.
struct Page {
    flow: Entity<Flow>,
    /// Wheel events that the flow let through to what it is in.
    scrolled: Rc<Cell<usize>>,
    /// An element over the pane: x, y, width and height.
    cover: Option<[f32; 4]>,
    /// Whether the controls and the minimap are on the flow.
    chrome: bool,
    /// An element after the flow in the order of Tab.
    beside: Option<FocusHandle>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scrolled = self.scrolled.clone();
        let pane = div()
            .w(px(800.0))
            .h(px(600.0))
            .on_scroll(move |_, _, _| scrolled.set(scrolled.get() + 1))
            .relative()
            .child(self.flow.clone())
            .when(self.chrome, |pane| {
                pane.child(Controls::new(&self.flow))
                    .child(MiniMap::new(&self.flow))
            });
        let cover = self.cover.map(|[x, y, width, height]| {
            let cover = div().absolute().occlude();
            cover.left(px(x)).top(px(y)).w(px(width)).h(px(height))
        });
        let beside = self.beside.as_ref().map(|handle| {
            // gpui leaves Tab to the app
            let tab = |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let keystroke = &event.keystroke;
                if keystroke.key != "tab" {
                } else if keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
            };
            div().id("beside").track_focus(handle).on_key_down(tab)
        });
        div()
            .size_full()
            .child(pane)
            .children(cover)
            .children(beside)
    }
}

fn open(
    props: FlowProps<()>,
    cover: Option<[f32; 4]>,
    chrome: bool,
    cx: &mut TestAppContext,
) -> (Entity<Flow>, Rc<Cell<usize>>, &mut VisualTestContext) {
    let scrolled = Rc::new(Cell::new(0));
    let count = scrolled.clone();
    let (page, cx) = cx.add_window_view(|window, cx| {
        let flow = cx.new(|cx| Flow::new(props, cx));
        window.focus(&flow.focus_handle(cx), cx);
        Page {
            flow,
            scrolled: count,
            cover,
            chrome,
            beside: None,
        }
    });
    let flow = page.read_with(cx, |page, _| page.flow.clone());
    cx.simulate_resize(size(px(1000.0), px(800.0)));
    cx.run_until_parked();
    (flow, scrolled, cx)
}

/// Draws the frames that the flow asks for during `duration`, one every 16ms.
fn pass(flow: &Entity<Flow>, duration: Duration, cx: &mut VisualTestContext) {
    let mut left = duration;
    while !left.is_zero() {
        let step = left.min(FRAME);
        left -= step;
        cx.executor().advance_clock(step);
        flow.update(cx, |flow, cx| {
            if flow.needs_frame() {
                // React Flow pans by the same amount in every frame, however long it took
                if !flow.pan_zoom.is_animating() {
                    flow.last_tick = None;
                }
                flow.tick(cx);
            }
        });
        cx.run_until_parked();
    }
}

fn viewport_json(Viewport { x, y, zoom }: Viewport) -> Value {
    json!({ "x": x, "y": y, "zoom": zoom })
}

fn node_json(node: &Arc<Node<()>>) -> Value {
    let XYPosition { x, y } = node.position;
    json!({ "id": node.id, "position": { "x": x, "y": y } })
}

fn type_name(r#type: HandleType) -> &'static str {
    match r#type {
        HandleType::Source => "source",
        HandleType::Target => "target",
    }
}

fn handle_json(handle: &HandleRef) -> Value {
    json!({ "nodeId": handle.node_id, "id": handle.id, "type": type_name(handle.r#type) })
}

fn connection_json(connection: &Connection) -> Value {
    json!({
        "source": connection.source,
        "sourceHandle": connection.source_handle,
        "target": connection.target,
        "targetHandle": connection.target_handle,
    })
}

fn position_name(position: Position) -> &'static str {
    match position {
        Position::Top => "top",
        Position::Bottom => "bottom",
        Position::Left => "left",
        Position::Right => "right",
    }
}

fn state_json(state: &FinalConnectionState) -> Value {
    let point = |XYPosition { x, y }| json!({ "x": x, "y": y });
    let to_handle = state.to_handle.as_ref().map(|handle| {
        let mut json = handle_json(&handle.into());
        json["x"] = handle.x.into();
        json["y"] = handle.y.into();
        json
    });
    json!({
        "isValid": state.is_valid,
        "from": point(state.from),
        "fromHandle": handle_json(&state.from_handle),
        "to": point(state.to),
        "toHandle": to_handle,
        "fromNode": state.from_node.id,
        "fromPosition": position_name(state.from_position),
        "toNode": state.to_node.as_ref().map(|node| &node.id),
        "toPosition": state.to_position.map(position_name),
        "pointer": point(state.pointer),
    })
}

fn edges_json(edges: &[Arc<Edge<()>>]) -> Value {
    let edge = |edge: &Arc<Edge<()>>| {
        json!({
            "id": edge.id,
            "source": edge.source,
            "sourceHandle": edge.source_handle,
            "target": edge.target,
            "targetHandle": edge.target_handle,
            "type": edge.r#type,
            "animated": edge.animated,
        })
    };
    edges.iter().map(edge).collect::<Vec<_>>().into()
}

/// An event as the recorder writes it.
fn event_json(event: &FlowEvent<()>) -> Value {
    use FlowEvent::*;

    let debug = format!("{event:?}");
    let name = &debug[..debug.find(['(', ' ']).unwrap_or(debug.len())];
    let mut json = match event {
        EdgesChange(changes) => {
            let change = |change: &EdgeChange<()>| match change {
                EdgeChange::Select(change) => {
                    json!({ "type": "select", "id": change.id, "selected": change.selected })
                }
                EdgeChange::Remove(change) => json!({ "type": "remove", "id": change.id }),
                other => json!({ "unknown": format!("{other:?}") }),
            };
            json!({ "changes": changes.iter().map(change).collect::<Vec<_>>() })
        }
        Connect(connection) => json!({ "connection": connection_json(connection) }),
        ConnectStart(handle) | ClickConnectStart(handle) => {
            json!({ "handle": handle_json(handle) })
        }
        // a state whose fields are all null is `None`
        ClickConnectEnd(state) => {
            let empty = json!({ "isValid": null });
            json!({ "state": state.as_ref().map_or(empty, state_json) })
        }
        ConnectEnd(state) => json!({ "state": state_json(state) }),
        Reconnect { edge, connection } => {
            json!({ "edge": edge.id, "connection": connection_json(connection) })
        }
        ReconnectStart { edge, handle_type } => {
            json!({ "edge": edge.id, "handleType": type_name(*handle_type) })
        }
        ReconnectEnd {
            edge,
            handle_type,
            state,
        } => json!({
            "edge": edge.id,
            "handleType": type_name(*handle_type),
            "state": state_json(state),
        }),
        Delete { nodes, edges } => json!({
            "nodes": nodes.iter().map(|node| &node.id).collect::<Vec<_>>(),
            "edges": edges.iter().map(|edge| &edge.id).collect::<Vec<_>>(),
        }),
        NodesChange(changes) => {
            let change = |change: &NodeChange<()>| match change {
                NodeChange::Select(change) => {
                    json!({ "type": "select", "id": change.id, "selected": change.selected })
                }
                NodeChange::Position(change) => json!({
                    "type": "position",
                    "id": change.id,
                    "position": change.position.map(|XYPosition { x, y }| json!({ "x": x, "y": y })),
                    "dragging": change.dragging,
                }),
                NodeChange::Remove(change) => json!({ "type": "remove", "id": change.id }),
                NodeChange::Add(change) => json!({ "type": "add", "id": change.id }),
                NodeChange::Dimensions(change) => json!({
                    "type": "dimensions",
                    "id": change.id,
                    "dimensions": change.dimensions.map(|Dimensions { width, height }| {
                        json!({ "width": width, "height": height })
                    }),
                    "resizing": change.resizing,
                    "setAttributes": change.set_attributes.map(|_| true),
                }),
                other => json!({ "unknown": format!("{other:?}") }),
            };
            // React Flow hands out a `Changeset`, which has the changes of an element together
            let changes = NodeChangeset::new(changes.iter().cloned());
            json!({ "changes": changes.iter().map(change).collect::<Vec<_>>() })
        }
        SelectionChange { nodes, edges } => json!({
            "nodes": nodes.iter().map(|node| &node.id).collect::<Vec<_>>(),
            "edges": edges.iter().map(|edge| &edge.id).collect::<Vec<_>>(),
        }),
        NodesDelete(nodes) => {
            json!({ "nodes": nodes.iter().map(|node| &node.id).collect::<Vec<_>>() })
        }
        EdgesDelete(edges) => {
            json!({ "edges": edges.iter().map(|edge| &edge.id).collect::<Vec<_>>() })
        }
        NodeClick(node)
        | NodeMouseMove(node)
        | NodeDoubleClick(node)
        | NodeContextMenu(node)
        | NodeMouseEnter(node)
        | NodeMouseLeave(node) => json!({ "node": node.id }),
        EdgeClick(edge)
        | EdgeDoubleClick(edge)
        | EdgeMouseMove(edge)
        | EdgeContextMenu(edge)
        | EdgeMouseEnter(edge)
        | EdgeMouseLeave(edge) => json!({ "edge": edge.id }),
        NodeDragStart { node, nodes } | NodeDrag { node, nodes } | NodeDragStop { node, nodes } => {
            json!({
                "node": node_json(node),
                "nodes": nodes.iter().map(node_json).collect::<Vec<_>>(),
            })
        }
        SelectionDragStart(nodes)
        | SelectionDrag(nodes)
        | SelectionDragStop(nodes)
        | SelectionContextMenu(nodes) => {
            json!({ "nodes": nodes.iter().map(node_json).collect::<Vec<_>>() })
        }
        ViewportChange(viewport) | MoveStart(viewport) | Move(viewport) | MoveEnd(viewport) => {
            json!({ "viewport": viewport_json(*viewport) })
        }
        SelectionStart | SelectionEnd | PaneClick | PaneContextMenu | PaneMouseEnter
        | PaneMouseMove | PaneMouseLeave | PaneScroll | Init => json!({}),
        Error { id, .. } => json!({ "id": id }),
    };
    json["name"] = name.into();
    json
}

/// Numbers may differ in the last bits. A missing field is the same as `null`.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(_), Value::Number(_)) => (number(a) - number(b)).abs() < 1e-9,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.keys().chain(y.keys()).all(|key| same(&a[key], &b[key]))
        }
        _ => a == b,
    }
}

/// gpui names of the keys that React knows.
fn key_name(key: &str) -> &str {
    match key {
        " " => "space",
        "ArrowUp" => "up",
        "Delete" => "delete",
        "ArrowDown" => "down",
        "ArrowLeft" => "left",
        "ArrowRight" => "right",
        "Escape" => "escape",
        "Tab" => "tab",
        "Enter" => "enter",
        "Backspace" => "backspace",
        "a" | "A" => "a",
        "d" => "d",
        "p" => "p",
        "s" => "s",
        other => panic!("unknown key {other}"),
    }
}

/// What a run of animated steps had: d3 takes other frames than the port, so only which events
/// there were and the viewport of the last of each counts.
fn collapsed(events: &[Value]) -> Value {
    let mut names: Vec<Value> = Vec::new();
    for event in events {
        match names.iter_mut().find(|seen| seen["name"] == event["name"]) {
            Some(seen) => *seen = event.clone(),
            None => names.push(event.clone()),
        }
    }
    Value::Array(names)
}

/// The events of a run with a transition that was cut off, without how far it got.
fn without_moves(events: &[Value]) -> Value {
    let moves = |event: &&Value| !matches!(text(&event["name"]), "Move" | "ViewportChange");
    let names = events
        .iter()
        .filter(moves)
        .map(|event| event["name"].clone());
    Value::Array(names.collect())
}

/// What a step added to the viewport: the zoom factor and the pan on top of it.
fn added(before: &Value, after: &Value) -> Value {
    let factor = number(&after["zoom"]) / number(&before["zoom"]);
    let pan = |axis| number(&after[axis]) - factor * number(&before[axis]);
    json!({ "x": pan("x"), "y": pan("y"), "zoom": factor })
}

fn aria_label_config(value: &Value) -> PartialAriaLabelConfig {
    let mut config = PartialAriaLabelConfig::default();
    for (key, value) in value.as_object().unwrap() {
        let field = match key.as_str() {
            "node.a11yDescription.default" => &mut config.node_a11y_description_default,
            "edge.a11yDescription.default" => &mut config.edge_a11y_description_default,
            "controls.ariaLabel" => &mut config.controls_aria_label,
            "controls.zoomIn.ariaLabel" => &mut config.controls_zoom_in_aria_label,
            "controls.zoomOut.ariaLabel" => &mut config.controls_zoom_out_aria_label,
            "controls.fitView.ariaLabel" => &mut config.controls_fit_view_aria_label,
            "controls.interactive.ariaLabel" => &mut config.controls_interactive_aria_label,
            "minimap.ariaLabel" => &mut config.minimap_aria_label,
            other => panic!("unknown text {other}"),
        };
        *field = Some(text(value).into());
    }
    config
}

/// The accessibility tree that gpui builds, in the form of the recorder.
fn aria_json(cx: &mut VisualTestContext) -> Value {
    let tree = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = parse(&tree.expect("a tree"));
    let nodes = &tree["nodes"];
    let mut found: Vec<&Value> = Vec::new();
    let mut queue = vec![text(&tree["root"])];
    while let Some(key) = queue.pop() {
        let node = &nodes[key];
        found.push(node);
        let children = node.get("children").map(list).unwrap_or_default();
        queue.extend(children.iter().rev().map(text));
    }
    let element = |node: &&Value| {
        let aria = &node["aria"];
        json!({
            "role": aria["role"],
            "label": aria["label"],
            "description": aria["description"],
        })
    };
    let of_kind = |kind: &str| -> Vec<Value> {
        let nodes = found.iter();
        let nodes = nodes.filter(|node| node["aria"]["role_description"] == kind);
        nodes.map(element).collect()
    };
    let by_role = |role: &str| found.iter().find(|node| node["aria"]["role"] == role);
    let mut json = json!({
        "edges": of_kind("edge"),
        "nodes": of_kind("node"),
        "live": by_role("Label").map(|node| &node["aria"]["value"]),
    });
    if let Some(toolbar) = by_role("Toolbar") {
        let buttons = list(&toolbar["children"]).iter();
        let buttons: Vec<_> = buttons
            .map(|key| nodes[text(key)]["aria"]["label"].clone())
            .collect();
        json["controls"] = json!({ "label": toolbar["aria"]["label"], "buttons": buttons });
        let minimap = found.iter().find(|node| {
            node["aria"]["role"] == "Image" && node["aria"].get("role_description").is_none()
        });
        json["minimap"] = minimap.map(|node| node["aria"]["label"].clone()).into();
    }
    json
}

/// The attributes of the DOM as gpui has them.
fn gpui_aria(recorded: &Value) -> Value {
    let mut aria = recorded.clone();
    for kind in ["edges", "nodes"] {
        for element in aria[kind].as_array_mut().unwrap() {
            // gpui leaves out an element without a role, see `a11y.rs`
            let role = match element["role"].as_str() {
                None | Some("group") => "Group",
                Some("img") => "Image",
                Some("button") => "Button",
                Some("link") => "Link",
                Some(other) => panic!("unknown role {other}"),
            };
            element["role"] = role.into();
            element.as_object_mut().unwrap().remove("roledescription");
        }
    }
    aria
}

/// Runs the cases and returns the first difference of each.
fn replay(cases: &Value, cx: &mut TestAppContext) -> Vec<String> {
    assert!(!list(cases).is_empty());
    let mut differences = Vec::new();
    for case in list(cases) {
        let mac = case["os"] == "mac";
        if case.get("os").is_some() && mac != cfg!(target_os = "macos") {
            continue;
        }
        let cover = case
            .get("cover")
            .map(|cover| ["x", "y", "width", "height"].map(|side| number(&cover[side]) as f32));
        let chrome = case["chrome"] == true;
        let (flow, scrolled, cx) = open(flow_props(&case["flow"], mac), cover, chrome, cx);
        let beside = (case["beside"] == true).then(|| {
            cx.update(|window, cx| {
                let handle = cx.focus_handle().tab_stop(true);
                let page = window.root::<Page>().flatten().expect("the page");
                page.update(cx, |page, cx| {
                    page.beside = Some(handle.clone());
                    cx.notify();
                });
                handle
            })
        });
        if case["steps"][0].get("aria").is_some() {
            cx.simulate_accessibility_activation();
        }
        // the recorder leaves out what follows from the mount, like the end of `fitView`
        pass(&flow, Duration::from_secs(1), cx);
        let log = Rc::new(RefCell::new(Vec::new()));
        let events = log.clone();
        cx.update(|_, cx| {
            cx.subscribe(&flow, move |_, event, _| {
                events.borrow_mut().push(event_json(event));
            })
            .detach();
        });

        // gpui events carry what the browser keeps track of
        let mut pressed = None;
        let mut modifiers = NONE;
        let mut finger = 0;
        let steps = list(&case["steps"]);
        let mut expected = Vec::new();
        let mut edges = flow.read_with(cx, |flow, _| edges_json(flow.edges()));
        // the viewports of xyflow and of the port after the last step
        let mut previous = (Value::Null, Value::Null);
        // set from the gesture that cuts off a transition on
        let (mut waited, mut cut) = (false, false);
        for (index, step) in steps.iter().enumerate() {
            let input = &step["input"];
            let position = || at(number(&input["x"]) as f32, number(&input["y"]) as f32);
            let button = || match number(&input["button"]) as u8 {
                0 => MouseButton::Left,
                1 => MouseButton::Middle,
                2 => MouseButton::Right,
                other => panic!("unknown button {other}"),
            };
            let count = || number(&input["count"]) as usize;
            let kind = text(&input["type"]);
            let mut prevented = None;
            match kind {
                "move" => cx.simulate_mouse_move(position(), pressed, modifiers),
                "down" => {
                    pressed = Some(button());
                    cx.simulate_event(MouseDownEvent {
                        position: position(),
                        button: button(),
                        modifiers,
                        click_count: count(),
                        first_mouse: false,
                    });
                }
                "up" => {
                    pressed = None;
                    cx.simulate_event(MouseUpEvent {
                        position: position(),
                        button: button(),
                        modifiers,
                        click_count: count(),
                    });
                }
                "wheel" => {
                    // the DOM scrolls down with positive deltas, gpui with negative ones
                    let x = -number(&input["deltaX"]) as f32;
                    let y = -number(&input["deltaY"]) as f32;
                    let delta = match number(&input["deltaMode"]) as u8 {
                        0 => ScrollDelta::Pixels(at(x, y)),
                        1 => ScrollDelta::Lines(point(x, y)),
                        other => panic!("unknown deltaMode {other}"),
                    };
                    let before = scrolled.get();
                    cx.simulate_event(ScrollEvent {
                        position: position(),
                        delta,
                        modifiers: Modifiers {
                            control: input["ctrlKey"] == true,
                            shift: input["shiftKey"] == true,
                            ..modifiers
                        },
                        ..ScrollEvent::default()
                    });
                    prevented = Some(scrolled.get() == before);
                }
                "key" => {
                    let down = input["down"] == true;
                    match text(&input["key"]) {
                        "Shift" => modifiers.shift = down,
                        "Control" => modifiers.control = down,
                        "Alt" => modifiers.alt = down,
                        "Meta" => modifiers.platform = down,
                        key => {
                            let keystroke = Keystroke {
                                modifiers,
                                key: key_name(key).into(),
                                key_char: None,
                            };
                            if down {
                                cx.simulate_event(KeyDownEvent {
                                    keystroke,
                                    is_held: false,
                                    prefer_character_input: false,
                                });
                            } else {
                                cx.simulate_event(KeyUpEvent { keystroke });
                            }
                        }
                    }
                    if matches!(text(&input["key"]), "Shift" | "Control" | "Alt" | "Meta") {
                        cx.simulate_modifiers_change(modifiers);
                    }
                }
                // what is lost is not held in the events that follow
                "lost" => {
                    let mut held = modifiers;
                    let flag = |name: &str| input["modifiers"][name] == true;
                    held.shift |= flag("shiftKey");
                    held.control |= flag("ctrlKey");
                    held.alt |= flag("altKey");
                    held.platform |= flag("metaKey");
                    match text(&input["key"]) {
                        "Shift" | "Control" | "Alt" | "Meta" => cx.simulate_modifiers_change(held),
                        key => cx.simulate_event(KeyDownEvent {
                            keystroke: Keystroke {
                                modifiers: held,
                                key: key_name(key).into(),
                                key_char: None,
                            },
                            is_held: false,
                            prefer_character_input: false,
                        }),
                    }
                }
                "call" => {
                    let args = &input["args"];
                    let options = TransitionOptions::default();
                    flow.update(cx, |flow, cx| {
                        let task = match text(&input["method"]) {
                            "addNodes" => {
                                let nodes = list(&args[0]).iter().map(flow_node).collect();
                                return flow.add_nodes(nodes, cx);
                            }
                            "deleteElements" => {
                                let nodes = list(&args[0]["nodes"]).iter();
                                let ids: Vec<_> = nodes.map(|node| text(&node["id"])).collect();
                                return flow.delete_elements(&ids, &[], cx);
                            }
                            "setViewport" => {
                                let viewport = Viewport {
                                    x: number(&args[0]["x"]),
                                    y: number(&args[0]["y"]),
                                    zoom: number(&args[0]["zoom"]),
                                };
                                flow.set_viewport(viewport, options, cx)
                            }
                            "zoomTo" => flow.zoom_to(number(&args[0]), options, cx),
                            "zoomIn" => flow.zoom_in(options, cx),
                            "zoomOut" => flow.zoom_out(options, cx),
                            "setCenter" => {
                                let center = XYPosition::new(number(&args[0]), number(&args[1]));
                                flow.set_center(center, args[2]["zoom"].as_f64(), options, cx)
                            }
                            "fitBounds" => {
                                let bounds = Rect {
                                    x: number(&args[0]["x"]),
                                    y: number(&args[0]["y"]),
                                    width: number(&args[0]["width"]),
                                    height: number(&args[0]["height"]),
                                };
                                flow.fit_bounds(bounds, DEFAULT_FIT_VIEW_PADDING, options, cx)
                            }
                            "fitView" => flow.fit_view(FitViewOptionsBase::default(), options, cx),
                            other => panic!("unknown method {other}"),
                        };
                        task.detach();
                    });
                }
                "focus" => {
                    let node = Target::Node(text(&input["node"]).into());
                    cx.update(|window, cx| {
                        let handle = flow.read(cx).focus_stops[&node].clone();
                        window.focus(&handle, cx);
                    });
                }
                "touch" => {
                    let phase = match text(&input["phase"]) {
                        "start" => TouchPhase::Started,
                        "move" => TouchPhase::Moved,
                        "end" => TouchPhase::Ended,
                        other => panic!("unknown phase {other}"),
                    };
                    finger += u64::from(phase == TouchPhase::Started);
                    cx.simulate_event(TouchEvent {
                        id: TouchId(finger),
                        phase,
                        position: position(),
                        ..TouchEvent::default()
                    });
                }
                "wait" => pass(
                    &flow,
                    Duration::from_millis(number(&input["ms"]) as u64),
                    cx,
                ),
                other => panic!("unknown input {other}"),
            }
            if kind != "wait" {
                pass(&flow, FRAME, cx);
            }
            cx.run_until_parked();

            expected.extend(list(&step["events"]).iter().cloned());
            // How far a transition got when it is cut off depends on the frames. What the gesture
            // that cuts it off adds to the viewport does not.
            if step["interrupted"] == true {
                let now = (
                    step["viewport"].clone(),
                    viewport_json(flow.read_with(cx, |flow, _| flow.viewport())),
                );
                let cuts = !cut && waited && matches!(kind, "down" | "wheel");
                waited |= kind == "wait";
                if cuts {
                    cut = true;
                    let zoom = |viewport: &Value| number(&viewport["zoom"]);
                    assert!(
                        [&previous.0, &previous.1]
                            .iter()
                            .all(|viewport| 1.0 < zoom(viewport) && zoom(viewport) < 2.0),
                        "{}, step {index}: not cut off while zooming: {previous:?}",
                        text(&case["name"]),
                    );
                }
                if cut && !same(&added(&previous.0, &now.0), &added(&previous.1, &now.1)) {
                    differences.push(format!(
                        "{}, step {index}: {input}\nxyflow from {} to {}\nport   from {} to {}",
                        text(&case["name"]),
                        previous.0,
                        now.0,
                        previous.1,
                        now.1,
                    ));
                    break;
                }
                previous = now;
            }
            let animated = step["animated"] == true;
            let more = steps.get(index + 1);
            let interrupted = step["interrupted"] == true;
            if (animated && more.is_some_and(|step| step["animated"] == true))
                || (interrupted && more.is_some())
            {
                continue;
            }
            let (mut expected_events, mut events) = (std::mem::take(&mut expected), log.take());
            let (expected_events, events) = if interrupted {
                (without_moves(&expected_events), without_moves(&events))
            } else if animated {
                (collapsed(&expected_events), collapsed(&events))
            } else {
                (
                    Value::Array(std::mem::take(&mut expected_events)),
                    Value::Array(std::mem::take(&mut events)),
                )
            };
            let viewport = viewport_json(flow.read_with(cx, |flow, _| flow.viewport()));
            if let Some(changed) = step.get("edges") {
                edges = changed.clone();
            }
            let port_edges = flow.read_with(cx, |flow, _| edges_json(flow.edges()));
            if !same(&edges, &port_edges) {
                differences.push(format!(
                    "{}, step {index}: {input}\nxyflow edges {edges}\nport   edges {port_edges}",
                    text(&case["name"]),
                ));
                break;
            }
            if let Some(expected) = step.get("focused") {
                let focused = cx.update(|window, cx| match flow.read(cx).focused_element(window) {
                    Some(Target::Node(id) | Target::Edge(id)) => Value::from(id),
                    _ if beside.as_ref().is_some_and(|one| one.is_focused(window)) => {
                        "beside".into()
                    }
                    _ => Value::Null,
                });
                if *expected != focused {
                    differences.push(format!(
                        "{}, step {index}: {input}\nxyflow focus {expected}\nport   focus {focused}",
                        text(&case["name"]),
                    ));
                    break;
                }
            }
            if let Some(expected) = step.get("aria") {
                let port = aria_json(cx);
                let expected = gpui_aria(expected);
                if expected != port {
                    differences.push(format!(
                        "{}, step {index}: {input}\nxyflow aria {expected}\nport   aria {port}",
                        text(&case["name"]),
                    ));
                    break;
                }
            }
            let same_prevented = prevented.is_none_or(|prevented| input["prevented"] == prevented);
            if !same(&expected_events, &events)
                || (!interrupted && !same(&step["viewport"], &viewport))
                || !same_prevented
            {
                differences.push(format!(
                    "{}, step {index}: {input}\nxyflow {} {expected_events}\nport   {viewport} {events}{}",
                    text(&case["name"]),
                    step["viewport"],
                    if same_prevented { "" } else { "\nprevented differs" },
                ));
                break;
            }
        }
    }
    differences
}

#[track_caller]
fn assert_replays(recording: &str, cx: &mut TestAppContext) {
    let differences = replay(&parse(recording), cx);
    assert!(differences.is_empty(), "{}", differences.join("\n\n"));
}

#[gpui::test]
fn takes_a_finger_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(TOUCH, cx);
}

#[gpui::test]
fn pans_and_zooms_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(PAN_ZOOM, cx);
}

#[gpui::test]
fn reports_viewport_calls_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(VIEWPORT_CALLS, cx);
}

#[gpui::test]
fn drags_a_node_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(NODE_DRAG, cx);
}

#[gpui::test]
fn moves_nodes_with_the_arrow_keys_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(KEYBOARD_MOVE, cx);
}

#[gpui::test]
fn connects_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(CONNECT, cx);
}

#[gpui::test]
fn takes_key_codes_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(KEYS, cx);
}

#[gpui::test]
fn selects_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(SELECTION, cx);
}

#[gpui::test]
fn shows_the_viewport_of_react_flow_for_its_props(cx: &mut TestAppContext) {
    assert_replays(VIEW_PROPS, cx);
}

#[gpui::test]
fn focuses_and_selects_with_the_keys_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(FOCUS, cx);
}

/// More elements than are drawn a tab stop, unlike in the other recordings of the focus.
#[gpui::test]
fn tabs_through_elements_outside_the_view_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(LARGE_FOCUS, cx);
}

#[gpui::test]
fn shows_a_node_that_the_keyboard_focuses_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(NODE_FOCUS, cx);
}

#[gpui::test]
fn tells_screen_readers_what_react_flow_does(cx: &mut TestAppContext) {
    assert_replays(ARIA, cx);
}

#[gpui::test]
fn takes_a_press_on_a_nodrag_child_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(NODRAG, cx);
}

/// In React Flow the wrapper is an `application` and the label is text in the node.
#[gpui::test]
fn a_screen_reader_gets_the_flow_and_the_text_of_its_nodes(cx: &mut TestAppContext) {
    let node = |id: &str, y| {
        Node::new(
            id,
            XYPosition::new(100.0, y),
            gpui::SharedString::from("Text"),
        )
    };
    let mut group = node("group", 300.0);
    group.r#type = Some("group".into());
    let props = FlowProps::<gpui::SharedString> {
        default_nodes: Some(vec![node("a", 100.0), group]),
        ..FlowProps::default()
    };
    let (flow, cx) = cx.add_window_view(|_, cx| crate::Flow::new(props, cx));
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.focus(&flow.focus_handle(cx), cx);
        window.refresh();
    });
    cx.run_until_parked();
    let tree = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = parse(&tree.expect("a tree"));
    let nodes = tree["nodes"].as_object().unwrap();
    let count = |key: &str, value: &str| {
        let nodes = nodes.values();
        nodes.filter(|node| node["aria"][key] == value).count()
    };
    assert_eq!(count("role", "Application"), 1);
    assert_eq!(count("role_description", "node"), 2);
    assert_eq!(count("value", "Text"), 1);
}

/// The labels of the children of each node in the accessibility tree.
fn handle_labels(cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    let tree = cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = parse(&tree.expect("a tree"));
    let nodes = tree["nodes"].as_object().unwrap().values();
    let nodes = nodes.filter(|node| node["aria"]["role_description"] == "node");
    let label = |key: &Value| {
        let child = &tree["nodes"][text(key)]["aria"];
        assert_eq!(child["role"], "Button");
        text(&child["label"]).to_string()
    };
    nodes
        .map(|node| list(&node["children"]).iter().map(label).collect())
        .collect()
}

/// `handle.ariaLabel`, which the handles of Svelte and Vue have.
#[gpui::test]
fn a_node_holds_its_handles_for_screen_readers(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props.aria_label_config.handle_aria_label = Some("Port".into());
    let (_, _, cx) = open(props, None, false, cx);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    assert_eq!(handle_labels(cx), vec![vec!["Port"; 2]; 2]);
}

#[gpui::test]
fn the_app_writes_the_message_about_a_moved_node(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props
        .aria_label_config
        .node_a11y_description_aria_live_message =
        Some(Arc::new(|direction, x, y| format!("{direction} {x} {y}")));
    let (_, _, cx) = open(props, None, false, cx);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    cx.simulate_keystrokes("tab tab enter down");
    cx.run_until_parked();
    assert_eq!(aria_json(cx)["live"], "down 100 105");
}

/// The focus is on the element that a screen reader reads, and the sizes of these elements are only
/// for it: a press inside the bounds of an edge does not focus it.
#[gpui::test]
fn a_screen_reader_follows_the_focus(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    let edge = props.default_edges.as_ref().unwrap()[0].clone();
    // React Flow only warns about an id that is used twice
    props.default_edges.as_mut().unwrap().push(edge);
    props.default_nodes.as_mut().unwrap()[1].position.x = 300.0;
    let (flow, _, cx) = open(props, None, false, cx);
    cx.simulate_accessibility_activation();
    cx.run_until_parked();
    let focused = |cx: &mut VisualTestContext| {
        let tree = cx.update(|window, _| window.debug_a11y_tree_json());
        let tree = parse(&tree.expect("a tree"));
        let key = tree["gpui_focus"].as_str()?;
        Some(tree["nodes"][key]["aria"]["role_description"].clone())
    };
    // within the bounds of the edge, away from its line
    cx.simulate_click(point(px(340.0), px(160.0)), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.update(|w, cx| flow.read(cx).focused_element(w)), None);
    for (keys, kind) in [("tab", "edge"), ("tab", "node")] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert_eq!(focused(cx), Some(kind.into()), "{keys}");
    }
    // selected and unselected, the focus goes to the flow and Tab goes on from the node
    cx.simulate_keystrokes("enter escape tab");
    cx.run_until_parked();
    assert_eq!(focused(cx), Some("node".into()));
}

/// Clicks and presses backspace in a flow without the focus that `open` gives. Returns the nodes
/// that are left.
fn delete_after_click(name: &str, at: [f32; 2], cx: &mut TestAppContext) -> Vec<String> {
    let cases = parse(NODRAG);
    let mut cases = cases.as_array().expect("cases").iter();
    let case = cases.find(|case| case["name"] == name).expect("a case");
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    cx.simulate_click(point(px(at[0]), px(at[1])), Modifiers::default());
    cx.simulate_keystrokes("backspace");
    flow.read_with(cx, |flow, _| {
        flow.nodes().iter().map(|node| node.id.clone()).collect()
    })
}

/// A press on the child focuses the flow, as in the browser.
#[gpui::test]
fn a_click_on_a_nodrag_child_focuses_the_flow(cx: &mut TestAppContext) {
    let left = delete_after_click("click on a nodrag child", [150.0, 110.0], cx);
    assert_eq!(left, ["b"]);
}

/// The child of `a` also hides the root of the flow below `b`.
#[gpui::test]
fn a_click_on_a_node_over_a_nodrag_child_focuses_the_flow(cx: &mut TestAppContext) {
    let left = delete_after_click("node over a nodrag child", [180.0, 110.0], cx);
    assert_eq!(left, ["a"]);
}

#[gpui::test]
fn a_focusable_element_on_a_node_keeps_its_focus(cx: &mut TestAppContext) {
    let input = cx.update(|cx| cx.focus_handle());
    let focused = input.clone();
    let child = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let child = div()
            .id("input")
            .track_focus(&focused)
            .occlude()
            .size_full();
        child.into_any_element()
    };
    let case = &parse(NODRAG)[0];
    let mut props = flow_props(&case["flow"], false);
    props.node_types.insert("nodrag".into(), Rc::new(child));
    let (_, _, cx) = open(props, None, false, cx);
    cx.simulate_click(point(px(150.0), px(110.0)), Modifiers::default());
    assert!(cx.update(|window, _| input.is_focused(window)));
}

#[gpui::test]
fn keys_typed_into_an_input_in_a_node_stay_there(cx: &mut TestAppContext) {
    let input = cx.update(|cx| cx.focus_handle());
    let tracked = input.clone();
    let child = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let child = div().id("input").track_focus(&tracked).size_full();
        child.into_any_element()
    };
    let case = &parse(NODRAG)[0];
    let mut props = flow_props(&case["flow"], false);
    props.node_types.insert("nodrag".into(), Rc::new(child));
    let (flow, _, cx) = open(props, None, false, cx);
    flow.update(cx, |flow, cx| flow.add_selected_nodes(&["a"], cx));
    cx.simulate_click(point(px(150.0), px(110.0)), Modifiers::default());
    cx.run_until_parked();
    let state = |cx: &mut VisualTestContext| {
        flow.read_with(cx, |flow, _| {
            let nodes = flow.nodes().iter();
            nodes
                .map(|node| (node.id.clone(), node.selected, node.position.x))
                .collect::<Vec<_>>()
        })
    };
    let before = state(cx);
    cx.simulate_keystrokes("escape enter space right backspace tab");
    assert_eq!(state(cx), before);
    assert!(cx.update(|window, _| input.is_focused(window)));
}

/// What React Flow unmounts leaves the focus to the document, here the flow takes it.
#[gpui::test]
fn the_flow_takes_the_focus_of_a_node_that_is_not_drawn_anymore(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props.only_render_visible_elements = true;
    let (flow, _, cx) = open(props, None, false, cx);
    let culled = |flow: &mut Flow, cx: &mut Context<Flow>| {
        let viewport = Viewport {
            x: -2000.0,
            ..Viewport::default()
        };
        flow.set_viewport(viewport, TransitionOptions::default(), cx)
            .detach();
    };
    cx.simulate_click(point(px(150.0), px(120.0)), Modifiers::default());
    flow.update(cx, culled);
    cx.run_until_parked();
    assert!(cx.update(|window, cx| flow.focus_handle(cx).is_focused(window)));
}

/// The focus must not be lost on the way: the app would hear `on_focus_lost` and could take it.
#[gpui::test]
fn deleting_the_focused_node_does_not_lose_the_focus(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    let lost = Rc::new(Cell::new(0));
    let count = lost.clone();
    let host = cx.update(|window, cx| {
        cx.new(|cx| {
            cx.on_focus_lost(window, move |_, _, _| count.set(count.get() + 1))
                .detach();
        })
    });
    cx.simulate_click(point(px(150.0), px(120.0)), Modifiers::default());
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    assert_eq!(flow.read_with(cx, |flow, _| flow.nodes().len()), 1);
    assert!(cx.update(|window, cx| flow.focus_handle(cx).is_focused(window)));
    assert_eq!(lost.get(), 0);
    drop(host);
}

/// Tab from where the only element was finds no other stop.
#[gpui::test]
fn tab_after_deleting_the_only_element_keeps_the_focus_in_the_flow(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props.default_nodes.as_mut().unwrap().truncate(1);
    props.default_edges = Some(Vec::new());
    let (flow, _, cx) = open(props, None, false, cx);
    cx.simulate_click(point(px(150.0), px(120.0)), Modifiers::default());
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    for keys in ["tab", "shift-tab"] {
        cx.simulate_keystrokes(keys);
        cx.run_until_parked();
        assert!(cx.update(|window, cx| flow.focus_handle(cx).is_focused(window)));
    }
}

#[gpui::test]
fn tab_starts_again_when_the_focus_comes_back(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    cx.update(|window, _| window.activate_window());
    // selected and unselected, the focus goes to the flow and Tab would go on from `a`
    cx.simulate_keystrokes("tab tab enter escape");
    cx.run_until_parked();
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.focus(&flow.focus_handle(cx), cx));
    cx.simulate_keystrokes("tab");
    let focused = cx.update(|window, cx| flow.read(cx).focused_element(window));
    assert_eq!(focused, Some(Target::Edge("a-b".into())));
}

#[gpui::test]
fn escape_on_an_element_that_is_not_selectable_unselects_the_others(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props.default_nodes.as_mut().unwrap()[0].selectable = Some(false);
    let (flow, _, cx) = open(props, None, false, cx);
    flow.update(cx, |flow, cx| flow.add_selected_nodes(&["b"], cx));
    cx.simulate_click(point(px(150.0), px(120.0)), Modifiers::default());
    cx.simulate_keystrokes("escape");
    flow.read_with(cx, |flow, _| {
        assert!(flow.nodes().iter().all(|node| node.selected != Some(true)));
    });
}

/// React Flow hears `deleteKeyCode` on the window, the flow only while it has the focus.
#[gpui::test]
fn a_click_with_the_selection_key_from_outside_focuses_the_flow(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    cx.update(|window, cx| window.blur(cx));
    cx.simulate_modifiers_change(Modifiers::shift());
    cx.simulate_click(point(px(150.0), px(120.0)), Modifiers::shift());
    cx.simulate_modifiers_change(Modifiers::none());
    cx.simulate_keystrokes("backspace");
    flow.read_with(cx, |flow, _| assert_eq!(flow.nodes().len(), 1));
}

/// Here `Escape` unselects all from the flow, it must not select the node where the box started.
#[gpui::test]
fn escape_after_a_box_from_a_node_does_not_select_it(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    cx.simulate_keystrokes("tab tab");
    let (from, to) = (point(px(150.0), px(120.0)), point(px(520.0), px(360.0)));
    cx.simulate_modifiers_change(Modifiers::shift());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::shift());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::shift());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::shift());
    cx.simulate_modifiers_change(Modifiers::none());
    cx.simulate_keystrokes("escape");
    flow.read_with(cx, |flow, _| {
        assert!(flow.nodes().iter().all(|node| node.selected != Some(true)));
    });
}

/// Unlike React Flow, where only a focused node moves: here the flow and an edge do too.
#[gpui::test]
fn arrow_keys_move_the_selection_from_the_flow_and_an_edge(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let (flow, _, cx) = open(flow_props(&case["flow"], false), None, false, cx);
    flow.update(cx, |flow, cx| flow.add_selected_nodes(&["a"], cx));
    let x = |cx: &mut VisualTestContext| flow.read_with(cx, |flow, _| flow.nodes()[0].position.x);
    cx.update(|window, cx| window.focus(&flow.focus_handle(cx), cx));
    cx.simulate_keystrokes("right");
    assert_eq!(x(cx), 105.0);
    // the first stop is the edge
    cx.simulate_keystrokes("tab right");
    let focused = cx.update(|window, cx| flow.read(cx).focused_element(window));
    assert_eq!(focused, Some(Target::Edge("a-b".into())));
    assert_eq!(x(cx), 110.0);
}

#[gpui::test]
fn an_edge_keeps_the_focus_while_it_is_reconnected(cx: &mut TestAppContext) {
    let case = &parse(FOCUS)[0];
    let mut props = flow_props(&case["flow"], false);
    props.edges_reconnectable = true;
    let (flow, _, cx) = open(props, None, false, cx);
    // the end of `a-b` at `b`
    let from = point(px(150.0), px(295.0));
    cx.simulate_mouse_move(from, None, Modifiers::default());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    let to = point(px(400.0), px(400.0));
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    let focused = cx.update(|window, cx| flow.read(cx).focused_element(window));
    assert!(flow.read_with(cx, |flow, _| flow.reconnecting_edge().is_some()));
    assert_eq!(focused, Some(Target::Edge("a-b".into())));
}

#[gpui::test]
fn a_wrong_viewport_fails_the_replay(cx: &mut TestAppContext) {
    let mut cases = parse(PAN_ZOOM);
    let x = &mut cases[0]["steps"][3]["viewport"]["x"];
    *x = json!(number(x) + 0.001);
    let differences = replay(&cases, cx);
    assert_eq!(differences.len(), 1, "{differences:?}");
    assert!(differences[0].starts_with("pane pan, step 3:"));
}
