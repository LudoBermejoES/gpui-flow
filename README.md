# gpui-flow

A port of [React Flow](https://github.com/xyflow/xyflow) to [gpui](https://github.com/zed-industries/gpui).

- `crates/gpui-flow-core`: the UI independent part (types, changesets, graph helpers, edge paths, sub flows), ported from `packages/system` of xyflow (`@xyflow/system` 1.0.2, commit `69efc8e`).
- `crates/gpui-flow`: the `ReactFlow` entity for gpui 0.3.0, ported from `packages/react`. It has nodes, edges, pan and zoom, dragging, selecting and connecting.

```sh
cargo run -p gpui-flow --example basic
```

What differs from the original:

- `on*` callbacks are `FlowEvent`s, listen with `cx.subscribe`. The methods of `useReactFlow()` are on the entity.
- gpui cannot scale an element tree, so nodes render at the current zoom. In a custom node, use lengths in rem or `NodeProps::px`.
- `nodrag`, `nopan` and `nowheel` are `.occlude()` on the element.

Not ported yet: edge labels and markers, reconnecting edges, `dragHandle`, `defaultEdgeOptions`, `onBeforeDelete`, a controlled viewport, focus and tab order of single nodes and edges, touch.

## License

MIT. This is a derivative work of xyflow, Copyright (c) 2019-2025 webkid GmbH. See [LICENSE](LICENSE).
