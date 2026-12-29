# gpui-flow

> A fork of [alexnguyen03/gpui-flow](https://github.com/alexnguyen03/gpui-flow) that takes the port to every feature of [React Flow](https://github.com/xyflow/xyflow) 13.1.0.

Node based editors for [gpui](https://github.com/zed-industries/gpui): flowcharts, workflow editors, database diagrams and more.

[![The workflow editor example](docs/workflow.png)](https://alexnguyen03.github.io/gpui-flow/?example=workflow)

[Try the examples in your browser](https://alexnguyen03.github.io/gpui-flow/).

## Install

gpui-flow is not on crates.io yet, so add it from git. The API can still change before 0.1.0 is released.

```toml
[dependencies]
gpui = "0.3.0"
gpui_platform = { version = "0.3.0", features = ["font-kit", "wayland", "x11"] }
gpui-flow = { git = "https://github.com/LudoBermejoES/gpui-flow" }
```

On Debian or Ubuntu, gpui also needs `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev`.

A window with two connected nodes:

```rust
use gpui::{App, SharedString, WindowOptions, prelude::*};
use gpui_flow::{Edge, Flow, FlowProps, Node, XYPosition};

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let props = FlowProps::<SharedString> {
            default_nodes: Some(vec![
                Node::new("1", XYPosition { x: 0.0, y: 0.0 }, "Hello".into()),
                Node::new("2", XYPosition { x: 100.0, y: 100.0 }, "World".into()),
            ]),
            default_edges: Some(vec![Edge::new("1-2", "1", "2")]),
            fit_view: true,
            ..FlowProps::default()
        };
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|cx| Flow::new(props, cx))
        })
        .detach_and_log_err(cx);
    });
}
```

The [guide](docs/guide/README.md) explains everything the library supports, with examples: nodes, edges, connections, events, components, saving and recipes such as undo, copy and paste or a sidebar.

## Follow the theme of your app

Map the tokens of your theme to `ThemeTokens`, and everything the flow draws follows it: nodes, edges, labels, selection, controls, minimap and resizer.

[![The themes example](docs/themes.png)](https://alexnguyen03.github.io/gpui-flow/?example=themes)

```rust
let theme = FlowTheme::from(ThemeTokens {
    background: my_theme.background,
    surface: my_theme.panel,
    border: my_theme.border,
    text: my_theme.foreground,
    muted: my_theme.muted_foreground,
    accent: my_theme.primary,
    radius: my_theme.radius,
});
// any part can still have its own color
let theme = FlowTheme { edge_selected: my_theme.warning, ..theme };
```

Set it as `FlowProps::theme`. When the theme of your app changes, set `flow.props.theme` again and call `cx.notify()`, as the [themes example](crates/gpui-flow/examples/themes.rs) does. Fonts come from the elements around the flow. Custom nodes read the same colors from `NodeProps::theme`.

## Your own look

Everything the flow draws can be restyled or replaced. What you leave alone keeps the default look. The [custom look example](crates/gpui-flow/examples/custom.rs) uses most of it.

[![The custom look example](docs/custom.png)](https://alexnguyen03.github.io/gpui-flow/?example=custom)

| What | Restyle it | Replace it |
|---|---|---|
| All colors | `FlowProps::theme`, from `ThemeTokens` | |
| Pane | `style`, `cursors` | `layers` below, between and above nodes and edges |
| One node | `Node::new(..).bg(color).rounded_lg()`, any method of `gpui::Styled` | `node_types` |
| All nodes of a built-in type | `node_types` with `BuiltInNode` | `node_types` with the name of the type |
| Handles | any method of `gpui::Styled`, `BuiltInNode::handle_style` | their children, e.g. an icon |
| Edges | `Edge::style`: color, width, dashes, line cap | `edge_types`, with `BaseEdge::painter` to paint the line yourself |
| Edge labels | `label_style`, `label_bg_style` | `BaseEdge::label_renderers` |
| Markers | `EdgeMarker` | `FlowProps::markers` and `EdgeMarkerType::Custom` |
| Connection line | `connection_line_style` | `connection_line_component` |
| Selection | `selection_style`, `nodes_selection_style` | a layer that reads `user_selection_rect()` and `nodes_selection_bounds()` |
| `Controls` | any method of `gpui::Styled`, `button_style`, `tooltip` | `buttons`, or a `Panel` of your own |
| `MiniMap` | any method of `gpui::Styled`, color fields | `node_component` |
| `NodeResizer` | `handle_style`, `line_style` | `NodeResizeControl` with children |

Renderers of nodes and edges, and the connection line, can read the flow. A node can for example turn green while a connection ends on it.

## Crates

- `crates/gpui-flow-core`: the UI independent part (types, changesets, graph helpers, edge paths, sub flows).
- `crates/gpui-flow`: the `Flow` entity for gpui 0.3.0. It has nodes, edges, pan and zoom, dragging, selecting and connecting.
- `crates/gpui-flow-demo`: the examples on a web page. It is not published to crates.io.

## Examples

| Database schema | Flowchart |
|---|---|
| [![The database schema example](docs/erd.png)](https://alexnguyen03.github.io/gpui-flow/?example=erd) | [![The flowchart example](docs/flowchart.png)](https://alexnguyen03.github.io/gpui-flow/?example=flowchart) |

| Edges | Components |
|---|---|
| [![The edges example](docs/edges.png)](https://alexnguyen03.github.io/gpui-flow/?example=edges) | [![The components example](docs/components.png)](https://alexnguyen03.github.io/gpui-flow/?example=components) |

```sh
cargo run -p gpui-flow --example basic
cargo run -p gpui-flow --example components
cargo run -p gpui-flow --example custom
cargo run -p gpui-flow --example edges
cargo run -p gpui-flow --example erd
cargo run -p gpui-flow --example flowchart
cargo run -p gpui-flow --example themes
cargo run -p gpui-flow --example workflow
```

The same examples run in the browser at <https://alexnguyen03.github.io/gpui-flow/>, with WebGPU or WebGL2. To run that page locally, install [Trunk](https://trunkrs.dev) and the `wasm32-unknown-unknown` target, then run `trunk serve` in `crates/gpui-flow-demo`.

## Coming from React Flow

[docs/migration.md](docs/migration.md) names the counterpart of each component, prop, hook, method and function of React Flow, or says that there is none. [docs/benchmarks.md](docs/benchmarks.md) has the time per frame of large flows.

### What is supported

Two ledgers list what xyflow 13.1.0 has and what proves it here:

| Ledger | Rows | `ported` | `recorded` | `n/a` |
|---|---|---|---|---|
| [docs/api-ledger.tsv](docs/api-ledger.tsv): props, fields, methods, hooks and exports | 747 | 354 | 308 | 85 |
| [docs/test-ledger.tsv](docs/test-ledger.tsv): unit and end-to-end tests | 229 | 132 | 81 | 16 |

- `ported`: a Rust test proves it.
- `recorded`: a test replays what xyflow did and compares.
- `n/a`: does not apply, with the reason, e.g. CSS, the DOM or a binding of Vue or Svelte. The API ledger also covers `@xyflow/system` and exports of Svelte Flow and Vue Flow.

### Differences from React Flow

Props and defaults:

- Edges can only be reconnected with `edges_reconnectable: true` or `Edge::reconnectable`. In React Flow an `onReconnect` handler is enough.
- Markers have the color of their edge, unless they or `default_marker_color` set one; in React Flow they are `#b1b1b7`. `EdgeMarker::color` is a hex string, `default_marker_color` an `Hsla`. `EdgeMarker::orient` reads `auto`, `auto-start-reverse` and degrees; another CSS angle unit counts as 0. A marker with a custom id is a `CustomMarker` in `FlowProps::markers`, and an unknown id is reported as error 009.
- The "React Flow" attribution is off by default. `attribution_position: Some(PanelPosition::BottomRight)` shows it where React Flow does.
- `BaseEdge::interaction_width` of a custom edge falls back to the width of the edge, then of `default_edge_options`, then 20. In React Flow it is 20 unless the custom edge passes the width on.
- The `data` of `default_edge_options` only gets into the edges that connecting creates and that `DefaultEdgeOptions::new_edge` makes. Existing edges keep their data; in React Flow an edge without `data` gets the default.
- There are no CSS classes. `style` of a node is a gpui `StyleRefinement` whose pixels are flow units: the built-in types apply it, a custom node applies `NodeProps::style()` to the element it is meant for. `style` and `className` in JSON are written back, not applied.
- The flow does not follow the light or dark scheme by itself: the app sets `FlowProps::theme`.
- Without a counterpart: `domAttributes` (JSON keeps them), `connectionLineContainerStyle`, `width` and `height` for server rendering, and CSS length strings for the size of the minimap. `MiniMap::width` and `height` are numbers.
- The `label` of an edge is a `String`, not an element. A custom edge adds elements with `BaseEdge::label_renderers`.
- A handle of a custom node follows `nodes_connectable` and `Node::connectable`. In React Flow it is connectable unless the node passes `isConnectable` on; `Handle::is_connectable(true)` does the same here.
- Nodes render at the current zoom, gpui cannot scale an element tree. In a custom node, use lengths in rem or `NodeProps::px`.
- A custom node that changes its size without a change to its `Node` keeps its old bounds and handles, so its edges stay in the old place, until the app calls `Flow::update_node_internals`. React Flow measures it again when its size changes.
- `EdgeToolbar`, in the `Foreground` layer, is always above the nodes. In React Flow it has the z-index of its edge, so nodes on the same level stay above it.
- `NodeResizeControl::new` sets `position` to `BottomRight` whatever the `variant`: set a side such as `Right` with `variant: ResizeControlVariant::Line`. In React Flow the default position follows the variant.
- `auto_pan_speed` is in pixels per 60th of a second, at any refresh rate. React Flow pans by `autoPanSpeed` every frame, so twice as fast at 120 Hz.

Events and methods:

- `set_nodes` and `set_edges` replace the list at once, also in a controlled flow, and report no `NodesChange` or `EdgesChange`. In React Flow `setNodes` calls `onNodesChange`, `setEdges` calls `onEdgesChange` in a controlled flow, and there the owner applies the changes.
- `add_edges` and the methods that update or replace an edge report `EdgesChange` also in an uncontrolled flow, where React Flow reports nothing.
- A `FlowEvent` carries no mouse, touch or wheel event: the events of nodes, edges and the pane, like `NodeContextMenu`, `PaneClick` or `PaneScroll`, have no position, button, modifiers or wheel delta. `ConnectEnd` and `ReconnectEnd` have the `pointer` of their state. A listener that has the window, from `cx.subscribe_in`, reads `window.mouse_position()` and `window.modifiers()`.
- `FlowProps::debug` logs the id and type of each change, React Flow the whole change.
- `Connect` and `Handle::on_connect` get the connection without `default_edge_options`.
- `ClickConnectEnd` holds `None`, where React Flow hands out a state with every field null.
- The change middleware runs on every change that is reported, of nodes and edges. React Flow runs it on drags and on the methods that change nodes, not on selection, measuring or deletion, and on no edge. `set_nodes`, `set_edges` and the edge that an uncontrolled flow adds on connect report no change and skip it.
- `delete_elements` returns nothing, what was deleted comes as `FlowEvent::Delete`. `get_intersecting_nodes` returns ids, not nodes.
- `observe_nodes_data` and `observe_edges_data` compare data with `PartialEq`, React Flow with `Object.is`.
- `FlowEvent::Error` has the ids and texts of the [errors of React Flow](https://reactflow.dev/error). Errors that only a browser or React can cause (001, 002, 004, 010, 013, 014) do not happen. An error is reported when it appears, not on every render, and always logged with `log::warn!` too. An unknown node type (003) is reported before an unknown edge type (011), in React Flow after it.

Keyboard and focus:

- Keys are heard only while the flow has the focus; React Flow hears them on the whole page. A pointer move releases a modifier that the unfocused flow did not see go up.
- Arrow keys move the selection also when the flow or an edge has the focus, not only a node.
- gpui does not tell left from right modifiers, so `ShiftRight` never matches, letter codes like `KeyZ` follow the keyboard layout, and `Digit1` does not match with Shift.
- An input in a node takes its Tab stop after all nodes and edges, not after its node. A node takes no key while something in it has the focus; in React Flow only an input keeps its keys.
- A selection box that starts on a node or edge gives the flow the focus; in React Flow it stays where it was. The flow also takes it from a node that is no longer drawn, where React Flow leaves it to the page.
- Two edges with the same id share one Tab stop.
- There is no `useKeyPress`; use the actions and key bindings of gpui.
- Handles are buttons with a name for screen readers, as in Svelte Flow and Vue Flow. A node that cannot take the focus is a group, as gpui leaves out an element without a role.
- On macOS, gpui reports Control with the left button as the right button, which pans only if `pan_on_drag` names it: with `"Control"` as `pan_activation_key_code`, that drag opens the context menu. Use another key there.

Touch, which is only tested with simulated input:

- A second finger is ignored, so two do not zoom: gpui 0.3.0 does not report it to the elements.
- After a selection box of a finger, React Flow reports a `SelectionEnd` for every later touch; gpui-flow does not.
- A finger does not reconnect edges and has no context menu.
- A finger drags after 8px also with a drag threshold of 0, where React Flow starts at once.
- A cancelled touch ends a connection; React Flow does not listen for that.

## Good to know

- One finger drags nodes, connects, pans, resizes and moves the minimap; with the selection key, or with `pan_on_drag` off and `selection_on_drag` on, it draws a selection box.
- The key props (`delete_key_code` and the four others) take a `KeyCode`: a key with the name of the DOM (`"Backspace"`, `"Meta"`), a combination (`"Meta+a"`) or a list of which one is enough; an empty one turns the behaviour off.
- Tab and Shift+Tab stop at each node and edge. `FlowProps::nodes_focusable`, `edges_focusable` and the `focusable` field of a node or edge control those stops. With `only_render_visible_elements`, only drawn elements take the focus. A node that the keyboard focuses wholly outside the view is centred, unless `auto_pan_on_node_focus` is off; as in React Flow, a child node is centred by its position in the parent.
- A screen reader gets the roles, names and descriptions of React Flow. `FlowProps::aria_label_config` replaces the texts; `aria_label` and `aria_role` (a name of ARIA like `"button"`; an unknown name, `none` and `presentation` count as not set, where React Flow puts any role on the element) are on nodes, edges and `DefaultEdgeOptions`. The name of an edge is an `Option<Option<String>>`: `Some(None)` gives it none.
- What happens in a flow is reported as `FlowEvent`s, listen with `cx.subscribe`. The methods to read and change a flow are on the entity.
- `FlowEvent` is `#[non_exhaustive]`, match it with a `_` arm.
- `Handle::is_valid_connection` replaces the validator of the flow and `Handle::on_connect` runs after `FlowEvent::Connect`. A drag takes those of the handle where it starts, two clicks those of the second handle, as React Flow does.
- `Flow::observe_node_connections` reports the connections that a node or handle gains and loses.
- For a controlled viewport, set `FlowProps::viewport` and write `FlowEvent::ViewportChange` back to it while handling the event. The next change starts from what you wrote, also when you rejected or limited the last one.
- `fit_view`, `set_viewport`, `set_center`, `fit_bounds` and the zoom methods return a `Task<bool>`: `true` at the target, `false` if something interrupted it. Call `.detach()` to ignore it.
- To save a flow, turn on the `serde` feature and serialize `flow.to_object()`. The JSON is that of React Flow, and fields of nodes and edges that gpui-flow does not know are written back.
- `on_nodes_change_middleware` and `on_edges_change_middleware` change or drop changes before they are applied and reported.
- A custom edge and a connection line component return a `BaseEdge`. Its `label` is an `EdgeText`, its `label_renderers` add any element, and its `painter` paints the line itself.
- To keep an element in a node from dragging, panning or zooming, add `.occlude()` to it, the `nodrag nopan nowheel` of React Flow. A click on it still selects the node; an element that should keep the click stops the mouse down.
- To drag a node only by some of its elements, set `drag_handle` to a name and add `NodeProps::drag_handle(name)` as a child to those elements.
- `on_before_delete` returns a gpui `Task` with an `OnBeforeDeleteResult`.
- `Background`, `Controls`, `MiniMap`, `Panel`, `NodeToolbar`, `EdgeToolbar`, `NodeResizer` and `ViewportPortal` go into `FlowProps::layers`. The toolbars and the resizer take an id.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Sponsor

If gpui-flow is useful to you, you can support its development on [GitHub Sponsors](https://github.com/sponsors/alexnguyen03).

## License

MIT, see [LICENSE](LICENSE). Parts are derived from xyflow, Copyright (c) 2019-2025 webkid GmbH.

gpui-flow ports [xyflow](https://github.com/xyflow/xyflow) (React Flow). Its authors ask to keep the attribution unless you support them with [React Flow Pro](https://reactflow.dev/remove-attribution); if you show their work in your app, turn it on or support them.

The icons in `crates/gpui-flow/icons` are from [Lucide](https://lucide.dev) (ISC, some MIT), see [their license](crates/gpui-flow/icons/LICENSE).
