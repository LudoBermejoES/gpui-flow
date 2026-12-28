//! Replays what `tools/gestures.mjs` recorded with React Flow, see there for the format: for the
//! same input, the flow has to report the same and show the same viewport.

// the JSON of gpui, so that the tests need no dependency of their own
use gpui::private::serde_json::{Value, json};
use gpui_flow_core::{HandleType, NodeChange, NodeHandle, Position};

use super::*;

const PAN_ZOOM: &str = include_str!("recorded/pan-zoom.json");
const NODE_DRAG: &str = include_str!("recorded/node-drag.json");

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
    let handle = |handle: &Value| NodeHandle {
        id: handle["id"].as_str().map(String::from),
        x: number(&handle["x"]),
        y: number(&handle["y"]),
        position: match text(&handle["position"]) {
            "top" => Position::Top,
            "bottom" => Position::Bottom,
            "left" => Position::Left,
            "right" => Position::Right,
            other => panic!("unknown position {other}"),
        },
        r#type: match text(&handle["type"]) {
            "source" => HandleType::Source,
            "target" => HandleType::Target,
            other => panic!("unknown handle type {other}"),
        },
        width: handle["width"].as_f64(),
        height: handle["height"].as_f64(),
    };
    for key in value.as_object().unwrap().keys() {
        let known = ["id", "position", "data", "width", "height", "handles"];
        assert!(known.contains(&key.as_str()), "unknown node field {key}");
    }
    let handles = value.get("handles");
    let position = &value["position"];
    Node {
        width: value["width"].as_f64(),
        height: value["height"].as_f64(),
        handles: handles.map(|handles| list(handles).iter().map(handle).collect()),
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

/// The `flow` of a case. Panics on a prop that it does not know, so no case passes without it.
fn flow_props(value: &Value) -> FlowProps<()> {
    let mut props = FlowProps::default();
    for (key, value) in value.as_object().unwrap() {
        match key.as_str() {
            "defaultNodes" => {
                props.default_nodes = Some(list(value).iter().map(flow_node).collect());
            }
            "defaultEdges" => {
                let edge = |edge: &Value| {
                    for key in edge.as_object().unwrap().keys() {
                        let known = ["id", "source", "target"];
                        assert!(known.contains(&key.as_str()), "unknown edge field {key}");
                    }
                    Edge::new(
                        text(&edge["id"]),
                        text(&edge["source"]),
                        text(&edge["target"]),
                    )
                };
                props.default_edges = Some(list(value).iter().map(edge).collect());
            }
            other => panic!("unknown prop {other}"),
        }
    }
    props
}

fn viewport_json(Viewport { x, y, zoom }: Viewport) -> Value {
    json!({ "x": x, "y": y, "zoom": zoom })
}

fn node_json(node: &Arc<Node<()>>) -> Value {
    let XYPosition { x, y } = node.position;
    json!({ "id": node.id, "position": { "x": x, "y": y } })
}

/// An event as the recorder writes it. What it does not know here differs from every recording.
fn event_json(event: &FlowEvent<()>) -> Value {
    use FlowEvent::*;

    let debug = format!("{event:?}");
    let name = &debug[..debug.find(['(', ' ']).unwrap_or(debug.len())];
    let mut json = match event {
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
                other => json!({ "unknown": format!("{other:?}") }),
            };
            json!({ "changes": changes.iter().map(change).collect::<Vec<_>>() })
        }
        NodeClick(node)
        | NodeDoubleClick(node)
        | NodeContextMenu(node)
        | NodeMouseEnter(node)
        | NodeMouseLeave(node) => json!({ "node": node.id }),
        EdgeClick(edge)
        | EdgeDoubleClick(edge)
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
        SelectionStart | SelectionEnd | PaneClick | PaneContextMenu => json!({}),
        _ => json!({ "unknown": debug }),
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

/// Runs the cases and returns the first difference of each.
fn replay(cases: &Value, cx: &mut TestAppContext) -> Vec<String> {
    assert!(!list(cases).is_empty());
    let mut differences = Vec::new();
    for case in list(cases) {
        let mut test = Test::new(flow_props(&case["flow"]), cx);
        let log = Rc::new(RefCell::new(Vec::new()));
        let (events, flow) = (log.clone(), test.flow.clone());
        test.cx.update(|_, cx| {
            cx.subscribe(&flow, move |_, event, _| {
                events.borrow_mut().push(event_json(event));
            })
            .detach();
        });

        // gpui events carry what the browser keeps track of
        let mut pressed = None;
        let mut modifiers = NONE;
        for (index, step) in list(&case["steps"]).iter().enumerate() {
            let input = &step["input"];
            let position = || at(number(&input["x"]) as f32, number(&input["y"]) as f32);
            let button = || match number(&input["button"]) as u8 {
                0 => MouseButton::Left,
                1 => MouseButton::Middle,
                2 => MouseButton::Right,
                other => panic!("unknown button {other}"),
            };
            let kind = text(&input["type"]);
            match kind {
                "move" => test.cx.simulate_mouse_move(position(), pressed, modifiers),
                "down" => {
                    pressed = Some(button());
                    test.cx.simulate_mouse_down(position(), button(), modifiers);
                }
                "up" => {
                    pressed = None;
                    test.cx.simulate_mouse_up(position(), button(), modifiers);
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
                    test.cx.simulate_event(ScrollEvent {
                        position: position(),
                        delta,
                        modifiers: Modifiers {
                            control: input["ctrlKey"] == true,
                            shift: input["shiftKey"] == true,
                            ..modifiers
                        },
                        ..ScrollEvent::default()
                    });
                }
                "key" => {
                    let down = input["down"] == true;
                    match text(&input["key"]) {
                        "Shift" => modifiers.shift = down,
                        "Control" => modifiers.control = down,
                        "Alt" => modifiers.alt = down,
                        "Meta" => modifiers.platform = down,
                        other => panic!("unknown key {other}"),
                    }
                    test.cx.simulate_modifiers_change(modifiers);
                }
                "wait" => test
                    .cx
                    .executor()
                    .advance_clock(Duration::from_millis(number(&input["ms"]) as u64)),
                other => panic!("unknown input {other}"),
            }
            if kind != "wait" {
                test.cx.executor().advance_clock(FRAME);
            }
            test.cx.run_until_parked();

            let events = Value::Array(log.take());
            let viewport = viewport_json(test.viewport());
            if !same(&step["events"], &events) || !same(&step["viewport"], &viewport) {
                differences.push(format!(
                    "{}, step {index}: {input}\nxyflow {} {}\nport   {viewport} {events}",
                    text(&case["name"]),
                    step["viewport"],
                    step["events"],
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
fn pans_and_zooms_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(PAN_ZOOM, cx);
}

#[gpui::test]
fn drags_a_node_like_react_flow(cx: &mut TestAppContext) {
    assert_replays(NODE_DRAG, cx);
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
