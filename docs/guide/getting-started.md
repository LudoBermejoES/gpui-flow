# Getting started

## Install

```toml
[dependencies]
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["font-kit", "wayland", "x11"] }
gpui-flow = { git = "https://github.com/LudoBermejoES/gpui-flow" }
```

The `serde` feature of `gpui-flow` adds [saving and loading JSON](saving.md).

On Debian or Ubuntu, gpui also needs `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev`.

## First window

`Flow` is a gpui entity. Create it from `FlowProps`, render it as a child and subscribe to its events. It fills its parent, so the parent needs a size.

```rust,no_run
use gpui::{App, Context, Entity, Focusable, SharedString, Window, WindowOptions, div, prelude::*};
use gpui_flow::*;

struct Editor {
    flow: Entity<Flow<SharedString>>,
}

impl Editor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let props = FlowProps {
            default_nodes: Some(vec![
                Node::new("a", XYPosition::new(0.0, 0.0), "Hello".into()),
                Node::new("b", XYPosition::new(100.0, 120.0), "World".into()),
            ]),
            default_edges: Some(vec![Edge::new("a-b", "a", "b")]),
            fit_view: true,
            ..FlowProps::default()
        };
        let flow = cx.new(|cx| Flow::new(props, cx));
        cx.subscribe(&flow, |_, _, event, _| {
            if let FlowEvent::Connect(connection) = event {
                println!("{} -> {}", connection.source, connection.target);
            }
        })
        .detach();
        // keys are heard only while the flow has the focus
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |window, cx| {
            cx.new(|cx| Editor::new(window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

That already pans, zooms, selects, drags, connects and deletes.

## Data of nodes and edges

`Flow<N, E>` has one type for the data of all nodes, `N`, and one for that of all edges, `E` (`()` if left out). `N` implements `NodeData`, whose `label` is the text of the built-in node types. `SharedString` and `()` implement it already. `E` needs `Clone + Default`.

```rust
use gpui::SharedString;
use gpui_flow::*;

#[derive(Clone)]
enum Step {
    Start,
    Request { url: String },
}

impl NodeData for Step {
    fn label(&self) -> Option<SharedString> {
        Some(match self {
            Step::Start => "Start".into(),
            Step::Request { url } => url.clone().into(),
        })
    }
}

#[derive(Clone, Default)]
struct Link {
    weight: f64,
}

type StepFlow = Flow<Step, Link>;
type StepNode = Node<Step>;
type StepEdge = Edge<Link>;
```

Use an enum if nodes hold different things, and [`node_types`](nodes.md#custom-nodes) to draw them.

Nodes and edges in a flow are `Arc`s that never change in place. The methods of the flow replace them, and `Arc::ptr_eq` tells which ones changed.

## Who owns the nodes

| | Uncontrolled | Controlled |
|---|---|---|
| Start with | `default_nodes`, `default_edges` | `nodes`, `edges` |
| A gesture | is applied by the flow, then reported | is only reported |
| Your part | nothing | apply the changes and call `set_nodes`, `set_edges` |

**An uncontrolled flow that starts empty needs `Some(Vec::new())`** in both. With `None` it is controlled: `add_nodes` and drawn edges are then only reported. Many examples of this guide show just the option they are about and leave the nodes out.

Start uncontrolled: the flow is the owner, read it with `flow.read(cx).nodes()`. Choose controlled if another model has to be the source of truth, see [Controlled flows](state.md#controlled-flows). Nodes and edges can differ.

## Changing options later

All options stay in `flow.props`. Change them there and call `cx.notify()`. Only the initial ones do nothing later: `nodes`, `edges`, `default_nodes`, `default_edges`, `default_viewport` and `fit_view`.

```rust
use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn lock(flow: &Entity<Flow<SharedString>>, cx: &mut App) {
    flow.update(cx, |flow, cx| {
        flow.props.nodes_draggable = false;
        flow.props.nodes_connectable = false;
        flow.props.elements_selectable = false;
        cx.notify();
    });
}
```

## Units

| Unit | Where | Changes with the zoom |
|---|---|---|
| Flow units, `f64` | positions, sizes, `Node::style`, edge widths | drawn length = units × zoom |
| Window pixels, gpui `Pixels` | mouse events, `flow_to_screen_position` | |
| Pane pixels | `Viewport::x` and `y`, `ConnectionInProgress::pointer` | |
| Rem, in custom nodes and edge labels | `text_sm`, `p_2`, `w_40` | yes, the flow scales the rem size there |

`x` grows to the right and `y` down. The position of a node is its top left corner, unless [`node_origin`](nodes.md#origin) says otherwise. More in [Coordinates](viewport.md#coordinates).
