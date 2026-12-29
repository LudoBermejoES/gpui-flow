# Events and state

- [Events](#events)
- [Reading a flow](#reading-a-flow)
- [Changing a flow](#changing-a-flow)
- [Watching a part](#watching-a-part)
- [Controlled flows](#controlled-flows)
- [Changes](#changes)
- [Middleware](#middleware)

## Events

Subscribe to the entity. The listener can update the flow. `FlowEvent` can get more variants, so a `match` needs a `_` arm.

```rust
use gpui::{Context, Entity, SharedString, Window};
use gpui_flow::*;

fn listen<T: 'static>(
    flow: &Entity<Flow<SharedString>>,
    window: &mut Window,
    cx: &mut Context<T>,
) {
    // `subscribe_in` also gives the window, where the pointer and the modifiers are
    cx.subscribe_in(flow, window, |_, _, event, window, _| match event {
        FlowEvent::NodeDoubleClick(node) => println!("open {}", node.id),
        FlowEvent::NodeContextMenu(node) => {
            println!("menu for {} at {:?}", node.id, window.mouse_position());
        }
        FlowEvent::PaneClick if window.modifiers().alt => println!("alt click"),
        _ => {}
    })
    .detach();
}
```

| Group | Events |
|---|---|
| Changes | `NodesChange(Vec<NodeChange>)`, `EdgesChange(Vec<EdgeChange>)` |
| Nodes, with the node | `NodeClick`, `NodeDoubleClick`, `NodeContextMenu`, `NodeMouseEnter`, `NodeMouseMove`, `NodeMouseLeave` |
| Dragging, with `node` and all `nodes` | `NodeDragStart`, `NodeDrag`, `NodeDragStop` |
| Edges, with the edge | `EdgeClick`, `EdgeDoubleClick`, `EdgeContextMenu`, `EdgeMouseEnter`, `EdgeMouseMove`, `EdgeMouseLeave` |
| Selection | `SelectionChange { nodes, edges }`, `SelectionStart`, `SelectionEnd`; with the nodes: `SelectionDragStart`, `SelectionDrag`, `SelectionDragStop`, `SelectionContextMenu` |
| [Connecting](connections.md#events) | `Connect`, `ConnectStart`, `ConnectEnd`, `ClickConnectStart`, `ClickConnectEnd`, `Reconnect`, `ReconnectStart`, `ReconnectEnd` |
| Pane | `PaneClick`, `PaneContextMenu`, `PaneMouseEnter`, `PaneMouseMove`, `PaneMouseLeave`, `PaneScroll` (a wheel that neither pans nor zooms) |
| [Viewport](viewport.md#events) | `ViewportChange`, `MoveStart`, `Move`, `MoveEnd` |
| Deleting | `EdgesDelete`, `NodesDelete`, `Delete { nodes, edges }` |
| Other | `Init`: the pane has its size. `Error { id, message }`, see [errors](troubleshooting.md#errors) |

## Reading a flow

`flow.read(cx)` gives the `Flow`. An element that reads it while it renders is drawn again when it changes; elsewhere use `cx.observe(&flow, ..)`.

| Method | |
|---|---|
| `nodes()`, `edges()` | In their order, as `Arc`s |
| `node_lookup()`, `edge_lookup()` | By id. A node there also has its measured size and `internals`: `position_absolute`, `z`, `user_node`, `handle_bounds` |
| `get_nodes_data(ids)`, `get_edges_data(ids)` | `id`, `type` and `data` only |
| `get_nodes_bounds(ids)` | The box around them |
| `get_intersecting_nodes(target, partially, nodes)`, `is_node_intersecting(target, area, partially)` | What overlaps a node or an area. `partially: false`: one has to be inside of the other |
| `get_node_connections(id, type, handle)`, `connection_lookup()` | See [Reading connections](connections.md#reading-connections) |
| `connection()` | The connection that is being dragged |
| `viewport()`, `dimensions()`, `viewport_initialized()` | |
| `nodes_initialized(include_hidden)` | Whether all nodes are measured |
| `hovered()`, `target_at(position)` | What is under the pointer, or at a place |
| `user_selection_rect()`, `nodes_selection_bounds()` | See [Selecting](interaction.md#selecting) |
| `base_edge(edge)` | Path and look of an edge |
| `aria_labels()` | See [Accessibility](accessibility.md#texts) |
| `to_object()` | Nodes, edges and viewport, see [Saving](saving.md) |

```rust
use gpui::SharedString;
use gpui_flow::*;

/// The group that a node was dropped on.
fn group_below(flow: &Flow<SharedString>, id: &str) -> Option<String> {
    let below = flow.get_intersecting_nodes(NodeOrRect::Node(id), true, None);
    below.into_iter().find(|other| {
        let node = &flow.node_lookup()[other];
        node.r#type.as_deref() == Some("group")
    })
}
```

## Changing a flow

Call these inside `flow.update(cx, |flow, cx| ..)`:

| Method | |
|---|---|
| `add_nodes(nodes, cx)`, `add_edges(edges, cx)` | |
| `update_node(id, closure, cx)`, `update_edge(id, closure, cx)` | Changes some fields |
| `update_node_data(id, closure, cx)`, `update_edge_data(id, closure, cx)` | Changes the data |
| `replace_node(id, node, cx)`, `replace_node_data(id, data, cx)`, `replace_edge(id, edge, cx)`, `replace_edge_data(id, data, cx)` | |
| `delete_elements(node_ids, edge_ids, cx)`, `delete_selected_elements(cx)` | See [Deleting](interaction.md#deleting) |
| `set_nodes(nodes, cx)`, `set_edges(edges, cx)` | Replaces the whole list, reports no change |
| `change_parent(id, parent, cx)` | See [Sub flows](sub-flows.md) |
| `add_selected_nodes(ids, cx)`, `add_selected_edges(ids, cx)`, `unselect_all(cx)` | See [Selecting](interaction.md#selecting) |
| `update_node_internals(ids, cx)` | Measures again, see [Custom nodes](nodes.md#custom-nodes) |
| `emit_node_changes(changes, cx)`, `emit_edge_changes(changes, cx)` | Your own [changes](#changes) |

```rust
use std::sync::Arc;

use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn examples(flow: &Entity<Flow<SharedString>>, cx: &mut App) {
    flow.update(cx, |flow, cx| {
        flow.update_node("a", |node| node.position.x += 50.0, cx);
        flow.update_node_data("a", |label| *label = "New label".into(), cx);
        flow.update_edge("a-b", |edge| edge.animated = Some(true), cx);

        // many at once: one list, no events
        let shifted = flow.nodes().iter().map(|node| {
            let mut node = Node::clone(node);
            node.position.y += 100.0;
            Arc::new(node)
        });
        flow.set_nodes(shifted.collect(), cx);
    });
}
```

The closures of `update_*` are kept in the change that is reported, so they capture owned values, `Send + Sync`, and may run more than once.

In a controlled flow these methods, except `set_nodes` and `set_edges`, only report the change.

## Watching a part

The observers call back only when the data of these nodes or edges changes, not when they move or are selected. Data needs `PartialEq`.

```rust
use gpui::{Context, Entity, SharedString, Subscription};
use gpui_flow::*;

struct Preview {
    text: SharedString,
    _watch: Subscription,
}

impl Preview {
    fn new(flow: &Entity<Flow<SharedString>>, cx: &mut Context<Self>) -> Self {
        let watch = Flow::observe_nodes_data(flow, &["title"], cx, |this: &mut Self, data, cx| {
            this.text = data.first().map(|node| node.data.clone()).unwrap_or_default();
            cx.notify();
        });
        Self { text: "".into(), _watch: watch }
    }
}
```

`observe_edges_data` does the same for edges, and [`observe_node_connections`](connections.md#reading-connections) for connections.

## Controlled flows

The owner has the list, applies the changes and hands it back. Without that, nothing moves, not even the measured size gets in, and edges are not drawn.

```rust
use std::sync::Arc;

use gpui::{App, AppContext, Context, Entity, SharedString};
use gpui_flow::*;

struct Document {
    nodes: Vec<Arc<Node<SharedString>>>,
    edges: Vec<Arc<Edge>>,
    flow: Entity<Flow<SharedString>>,
}

impl Document {
    fn new(nodes: Vec<Node<SharedString>>, edges: Vec<Edge>, cx: &mut Context<Self>) -> Self {
        let props = FlowProps {
            nodes: nodes.clone(),
            edges: edges.clone(),
            ..FlowProps::default()
        };
        let flow = cx.new(|cx| Flow::new(props, cx));
        cx.subscribe(&flow, |this, flow, event, cx| match event {
            FlowEvent::NodesChange(changes) => {
                this.nodes = NodeChangeset::new(changes.clone()).apply_to(&this.nodes);
                flow.update(cx, |flow, cx| flow.set_nodes(this.nodes.clone(), cx));
            }
            FlowEvent::EdgesChange(changes) => {
                this.edges = EdgeChangeset::new(changes.clone()).apply_to(&this.edges);
                flow.update(cx, |flow, cx| flow.set_edges(this.edges.clone(), cx));
            }
            FlowEvent::Connect(connection) => {
                let options = AddEdgeOptions::default();
                this.edges = add_edge(connection.clone(), &this.edges, options);
                flow.update(cx, |flow, cx| flow.set_edges(this.edges.clone(), cx));
            }
            _ => {}
        })
        .detach();
        Self {
            nodes: nodes.into_iter().map(Arc::new).collect(),
            edges: edges.into_iter().map(Arc::new).collect(),
            flow,
        }
    }
}
```

`default_edge_options` does not get into `Connect`. To use its `data` and `deletable` for the new edge, build it with `DefaultEdgeOptions::new_edge(connection)`.

## Changes

`NodeChange` is one of `Position`, `Dimensions`, `Select`, `Add`, `Remove`, `Replace`, `Update` and `Data`; `EdgeChange` has the last six. `NodeChangeset` and `EdgeChangeset` collect and apply them without a window:

```rust
use gpui_flow::*;

let nodes = [Node::new("a", XYPosition::default(), ()).into()];
let mut changes = NodeChangeset::default();
changes.add(position_change("a", XYPosition::new(10.0, 20.0)));
changes.add(selection_change("a", true));

let next = changes.apply_to(&nodes);
assert_eq!(next[0].position, XYPosition::new(10.0, 20.0));
assert_eq!(next[0].selected, Some(true));
// the old list is as it was
assert_eq!(nodes[0].selected, None);
```

The other functions that make changes: `dimension_change`, `add_change`, `remove_change`, `replace_change`, `update_change`, `data_change`, `get_selection_changes` and `get_deselection_changes`.

## Middleware

`on_nodes_change_middleware` and `on_edges_change_middleware` see changes before they are applied and reported, and return those that should be. They run in their order. They cannot use the flow, which is being changed.

```rust
use std::rc::Rc;

use gpui::SharedString;
use gpui_flow::*;

/// Nodes move only sideways.
fn props(y: f64) -> FlowProps<SharedString> {
    FlowProps {
        on_nodes_change_middleware: vec![Rc::new(move |mut changes: Vec<NodeChange<_>>| {
            for change in &mut changes {
                if let NodeChange::Position(PositionChange { position: Some(at), .. }) = change {
                    at.y = y;
                }
            }
            changes
        })],
        ..FlowProps::default()
    }
}
```

`set_nodes`, `set_edges` and the edge that an uncontrolled flow adds on connect skip it.

`debug: true` logs the id and type of each change with `log::info!`.
