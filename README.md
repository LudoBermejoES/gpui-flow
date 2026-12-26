# gpui-flow

A port of [React Flow](https://github.com/xyflow/xyflow) to [gpui](https://github.com/zed-industries/gpui).

- `crates/gpui-flow-core`: the UI independent part (types, changesets, graph helpers, edge paths, sub flows), ported from `packages/system` of xyflow (`@xyflow/system` 1.0.2, commit `69efc8e`).
- `crates/gpui-flow`: the `ReactFlow` entity for gpui 0.3.0, ported from `packages/react`. It has nodes, edges, pan and zoom, dragging, selecting and connecting.

```sh
cargo run -p gpui-flow --example basic
cargo run -p gpui-flow --example components
cargo run -p gpui-flow --example edges
```

What differs from the original:

- `on*` callbacks are `FlowEvent`s, listen with `cx.subscribe`. The methods of `useReactFlow()` are on the entity.
- For a controlled viewport, set `ReactFlowProps::viewport` and write `FlowEvent::ViewportChange` back to it while handling the event. The next change starts from what you wrote, also when you rejected or limited the last one.
- gpui cannot scale an element tree, so nodes render at the current zoom. In a custom node, use lengths in rem or `NodeProps::px`.
- `nodrag`, `nopan` and `nowheel` are `.occlude()` on the element.
- `dragHandle` is a name instead of a CSS selector. Add `NodeProps::drag_handle(name)` as a child to the elements a node can be dragged by.
- `onBeforeDelete` returns a gpui `Task` with an `OnBeforeDeleteResult`.
- `Background`, `Controls`, `MiniMap`, `Panel`, `NodeToolbar`, `EdgeToolbar` and `NodeResizer` are not children of the flow or of a node. They go into `ReactFlowProps::layers`, and the toolbars and the resizer take an id.
- A custom edge returns a `BaseEdge`. Its `label` is the `EdgeText`, and its `label_renderers` replace `<EdgeLabelRenderer>`. Marker colors are hex strings (`#ff0072`), and markers with a custom SVG id are not drawn.
- Edges can only be reconnected with `edges_reconnectable: true` or `Edge::reconnectable`. The original looks for an `onReconnect` handler instead, a `FlowEvent` cannot tell whether anyone listens.

Not ported yet: focus and tab order of single nodes and edges, touch. [docs/api-parity.md](docs/api-parity.md) lists every API.

## License

MIT. This is a derivative work of xyflow, Copyright (c) 2019-2025 webkid GmbH. See [LICENSE](LICENSE).
