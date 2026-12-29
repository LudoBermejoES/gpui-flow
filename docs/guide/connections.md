# Connections

A user connects two handles by dragging from one to the other, or by clicking both. An uncontrolled flow adds the edge and reports `FlowEvent::Connect`; a controlled one only reports it.

- [Options](#options)
- [Which connections are allowed](#which-connections-are-allowed)
- [Events](#events)
- [The line while connecting](#the-line-while-connecting)
- [Moving the end of an edge](#moving-the-end-of-an-edge)
- [Reading connections](#reading-connections)

## Options

| Field of `FlowProps` | Default | |
|---|---|---|
| `nodes_connectable` | `true` | `Node::connectable` and `Handle::is_connectable` win |
| `connection_mode` | `Strict` | `Loose` also connects source to source and target to target |
| `connection_radius` | 20 | How near to a handle a drop counts, in flow units |
| `connection_drag_threshold` | 1 | Pixels before a press on a handle is a drag |
| `connect_on_click` | `true` | Click one handle, then the other |
| `is_valid_connection` | `None` | See below |
| `default_edge_options` | `None` | [What a new edge looks like](edges.md#defaults-for-all-edges) |
| `connection_line_type`, `connection_line_style`, `connection_line_component` | `Bezier` | [The line while connecting](#the-line-while-connecting) |
| `auto_pan_on_connect` | `true` | Pans when the pointer comes near the border |

## Which connections are allowed

A connection needs a source and a target handle that can be connected, or any two different handles with `ConnectionMode::Loose`. `is_valid_connection` refuses more. The flow is being updated when it is called, so it **cannot read the flow**: capture what it needs.

```rust
use std::{cell::RefCell, collections::HashSet, rc::Rc};

use gpui::{App, AppContext, Context, Entity, SharedString};
use gpui_flow::*;

/// One edge into each node, and none from a node to itself.
fn flow<T: 'static>(cx: &mut Context<T>) -> Entity<Flow<SharedString>> {
    let taken = Rc::new(RefCell::new(HashSet::<String>::new()));
    let check = taken.clone();
    let props = FlowProps {
        default_nodes: Some(Vec::new()),
        default_edges: Some(Vec::new()),
        is_valid_connection: Some(Rc::new(move |connection: &Connection| {
            connection.source != connection.target && !check.borrow().contains(&connection.target)
        })),
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| Flow::new(props, cx));
    // on every change of the flow, also of its edges
    cx.observe(&flow, move |_, flow, cx| {
        let edges = flow.read(cx).edges();
        *taken.borrow_mut() = edges.iter().map(|edge| edge.target.clone()).collect();
    })
    .detach();
    flow
}
```

`Handle::is_valid_connection` replaces the check of the flow for one handle. A drag asks the handle where it starts, two clicks ask the second handle.

`add_edge` and the flow never add a second edge between the same two handles.

## Events

| Event | When |
|---|---|
| `ConnectStart(HandleRef)` | A drag from a handle starts |
| `Connect(Connection)` | A valid connection was made, by dragging or clicking |
| `ConnectEnd(FinalConnectionState)` | The drag ended, with or without a connection |
| `ClickConnectStart(HandleRef)`, `ClickConnectEnd(..)` | The same for two clicks |

`FinalConnectionState` says where the drag ended: `to` in flow units, `to_node` and `to_handle` if there was one, and `is_valid`: `None` away from any handle, else whether it could connect. With it, dropping on the pane can create a node:

```rust
use gpui::{Context, Entity, SharedString};
use gpui_flow::*;

fn add_on_drop<T: 'static>(flow: &Entity<Flow<SharedString>>, cx: &mut Context<T>) {
    let mut next_id = 0;
    cx.subscribe(flow, move |_, flow, event, cx| {
        let FlowEvent::ConnectEnd(state) = event else { return };
        if state.is_valid.is_some() || state.from_handle.r#type != HandleType::Source {
            return;
        }
        next_id += 1;
        let id = format!("new-{next_id}");
        let node = Node {
            // the drop is at the middle of its upper side
            origin: Some([0.5, 0.0]),
            ..Node::new(&id, state.to, "New".into())
        };
        let edge = Edge {
            source_handle: state.from_handle.id.clone(),
            ..Edge::new(format!("e-{id}"), &state.from_handle.node_id, &id)
        };
        flow.update(cx, |flow, cx| {
            flow.add_nodes(vec![node], cx);
            flow.add_edges(vec![edge], cx);
        });
    })
    .detach();
}
```

## The line while connecting

`connection_line_type` is `Bezier`, `Straight`, `Step`, `SmoothStep` or `SimpleBezier`, and `connection_line_style` an `EdgeStyle`. A component replaces it and returns a `BaseEdge`, like a custom edge:

```rust
use std::rc::Rc;

use gpui::{SharedString, rgb};
use gpui_flow::*;

/// Green over a handle that can be connected, red over another one.
fn line(props: &ConnectionLineProps<SharedString>, _: &Flow<SharedString>) -> BaseEdge {
    let color = match props.is_valid {
        Some(true) => 0x16a34a,
        Some(false) => 0xdc2626,
        None => 0x6b7280,
    };
    BaseEdge {
        color: Some(rgb(color).into()),
        stroke_width: 2.0,
        ..BaseEdge::new(get_edge_path(ConnectionLineType::Bezier, props.position))
    }
}

fn props() -> FlowProps<SharedString> {
    FlowProps {
        connection_line_component: Some(Rc::new(line)),
        ..FlowProps::default()
    }
}
```

`props.connection` is the `ConnectionInProgress`, with the nodes and handles at both ends. Anything else reads it with `flow.connection()`, which is `None` when no connection is dragged. A custom node uses that to show that it is a target, see `round_node` in `examples/custom.rs`.

## Moving the end of an edge

Turn it on for all edges with `edges_reconnectable`, or for one with `Edge::reconnectable`. The flow reports the new connection and **does not change the edge**, not even in an uncontrolled flow:

```rust
use gpui::{App, AppContext, Context, Entity, SharedString};
use gpui_flow::*;

fn flow<T: 'static>(cx: &mut Context<T>) -> Entity<Flow<SharedString>> {
    let props = FlowProps {
        default_nodes: Some(Vec::new()),
        default_edges: Some(Vec::new()),
        edges_reconnectable: true,
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| Flow::new(props, cx));
    cx.subscribe(&flow, |_, flow, event, cx| match event {
        FlowEvent::Reconnect { edge, connection } => flow.update(cx, |flow, cx| {
            let options = ReconnectEdgeOptions::default();
            let edges = reconnect_edge(edge, connection.clone(), flow.edges(), options);
            flow.set_edges(edges, cx);
        }),
        // dropped on the pane: delete it
        FlowEvent::ReconnectEnd { edge, state, .. } if state.is_valid.is_none() => {
            flow.update(cx, |flow, cx| flow.delete_elements(&[], &[&edge.id], cx));
        }
        _ => {}
    })
    .detach();
    flow
}
```

- `reconnect_edge` gives the edge a new id made of its new ends. `should_replace_id: false` keeps the old one.
- `reconnect_radius` (10) is the size of the area at each end, in flow units.
- `ReconnectStart` and `ReconnectEnd` have the `handle_type` of the end that stays.
- A finger cannot reconnect edges.

## Reading connections

```rust
use gpui::{Context, Entity, SharedString};
use gpui_flow::*;

fn inputs(flow: &Flow<SharedString>, node_id: &str) -> Vec<String> {
    flow.get_node_connections(node_id, Some(HandleType::Target), None)
        .into_iter()
        .map(|connection| connection.source)
        .collect()
}

/// Keep the subscription: dropping it stops the calls.
fn watch<T: 'static>(
    flow: &Entity<Flow<SharedString>>,
    cx: &mut Context<T>,
) -> gpui::Subscription {
    Flow::observe_node_connections(
        flow,
        "sum",
        Some(HandleType::Target),
        None,
        cx,
        |_, connected, _| println!("{} new inputs", connected.len()),
        |_, gone, _| println!("{} inputs gone", gone.len()),
    )
}
```

The last argument of `get_node_connections` is a handle id, for one handle. `connection_lookup()` is the map behind it. `get_incomers`, `get_outgoers` and `get_connected_edges` are in [Functions](functions.md#graph-queries).
