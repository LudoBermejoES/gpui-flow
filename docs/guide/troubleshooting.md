# Problems and limits

## What goes wrong

| What you see | Why |
|---|---|
| Nothing is drawn | The element around the flow has no size. Use `size_full()` or a fixed one |
| Nodes do not move, edges are missing, `add_nodes` adds nothing | The flow is controlled, because `default_nodes` or `default_edges` is `None`, and nobody [applies the changes](state.md#controlled-flows). To start empty, use `Some(Vec::new())` |
| Keys do nothing | The flow does not have the [focus](interaction.md#keys) |
| An edge is missing | A node or handle with that id does not exist (error 008), or an end is hidden. With several handles, name them on the edge |
| Edges stay where a node was before it grew | A custom node changed its size by itself: call [`update_node_internals`](nodes.md#custom-nodes) |
| A custom node looks wrong when zoomed | Lengths in `px(..)` do not scale, use rem or `props.px(..)` |
| Handles are in the wrong place or cut | The element around them needs `relative()`, and its border is painted above them |
| Pressing a button in a node drags the node | It needs [`.occlude()`](nodes.md#inputs-and-buttons-in-a-node) |
| Dragging the end of an edge changes nothing | The app has to [move the edge](connections.md#moving-the-end-of-an-edge) |
| A button on an edge disappears behind it | The selected edge is raised: `elevate_edges_on_select: false`, or use an `EdgeToolbar` |
| A panic about an entity that is already being updated | `is_valid_connection` or a middleware reads the flow. They run while it is updated: capture what they need |
| Changing a prop does nothing | `cx.notify()` is missing, or it is one of the [initial ones](getting-started.md#changing-options-later) |

## Errors

Reported once as `FlowEvent::Error { id, message }` and logged with `log::warn!`. The ids are those of React Flow.

| Id | |
|---|---|
| 003 | A node type is not in `node_types`. It is drawn as `default` |
| 005 | `NodeExtent::Parent` on a node without a parent |
| 006 | An edge without source or target was added |
| 007 | `reconnect_edge` did not find the old edge |
| 008 | An edge names a handle that does not exist |
| 009 | A marker is not in `markers` |
| 011 | An edge type is not in `edge_types`. It is drawn as `default` |
| 012, 016 | A node or edge that a gesture was about is gone |
| 015 | A node that is not measured was dragged |

`reconnect_edge` and `add_edge` have no flow to report to; they give 006 and 007 to `on_error` of their options.

## Large flows

By default all nodes are drawn, also those outside the view. From about 1,000 nodes, set `only_render_visible_elements: true`: the time per frame then depends on what is visible. [Measurements](../benchmarks.md).

With it, a node outside the view is not drawn at all: what gpui keeps for its elements is lost, an input in it gets no keys, and Tab reaches only what is drawn.

Also for large flows:

- Keep renderers cheap, they run for each drawn node in each frame.
- Replace many nodes with one `set_nodes` instead of many `update_node`.

## Not supported

- Pinch and two-finger pan on a touch screen: gpui 0.3.0 does not report a second finger. A trackpad works.
- Scaling a node like an image: gpui cannot, so custom nodes are drawn at each zoom.
- Layout algorithms, collaboration and undo: not part of the library, see [Recipes](recipes.md).
- What else differs from React Flow is in the [README](../../README.md#differences-from-react-flow).
