# Coming from React Flow

For each component, prop, hook, method and function of React Flow 13.1.0: its counterpart in gpui-flow, or "none". The differences in behaviour are in the [README](../README.md#differences-from-react-flow).

Exports that only Svelte Flow, Vue Flow or `@xyflow/system` have are not listed; [api-ledger.tsv](api-ledger.tsv) has them.

Names go from `camelCase` to `snake_case`, and `type` is the field `r#type`. Below, `flow` is the `Flow` entity or, inside an update, the `Flow`.

## Components

| React Flow | gpui-flow |
|---|---|
| `ReactFlow` | `Flow::new(FlowProps { .. }, cx)` |
| `ReactFlowProvider` | none needed, hold the `Entity<Flow>` |
| `Background` | `Background::new(&flow, cx)` |
| `BaseEdge` | the `BaseEdge` that an edge renderer returns |
| `BezierEdge`, `SimpleBezierEdge`, `SmoothStepEdge`, `StepEdge`, `StraightEdge` | no components: the edge types `"default"`, `"simplebezier"`, `"smoothstep"`, `"step"`, `"straight"`; in a custom edge, `BaseEdge::from_edge` with the path function |
| `ControlButton` | `ControlButton`, in `Controls::buttons` |
| `Controls` | `Controls::new(&flow)` |
| `EdgeLabelRenderer` | `EdgeLabelRenderer::new(x, y, render)` in `BaseEdge::label_renderers` |
| `EdgeText` | `EdgeText::new(x, y, label)` as `BaseEdge::label` |
| `EdgeToolbar` | `EdgeToolbar::new(&flow, edge_id)` |
| `Handle` | `NodeProps::handle(type, position)` |
| `MiniMap` | `MiniMap::new(&flow)` |
| `MiniMapNode` | no component: the built-in rectangle, or `MiniMap::node_component` |
| `NodeResizeControl` | `NodeResizeControl::new(&flow, node_id)` |
| `NodeResizer` | `NodeResizer::new(&flow, node_id)` |
| `NodeToolbar` | `NodeToolbar::new(&flow, node_ids)` |
| `Panel` | `Panel::new(position)` |
| `ViewportPortal` | `ViewportPortal::new(&flow).child_at(position, element)` |

`Background`, `Controls`, `MiniMap`, `Panel`, the toolbars, the resizer and the portal go into `FlowProps::layers`. Toolbars and resizers do not take the id of the node they are in, pass it.

The types `ConnectionLineType`, `ConnectionMode`, `MarkerType`, `PanOnScrollMode`, `Position`, `SelectionMode`, `BackgroundVariant`, `ResizeControlVariant`, `NodeChangeset` and `EdgeChangeset` have the same names.

## Props of `ReactFlow`

A prop that is not an event is the field of `FlowProps` with the same name in `snake_case`:

| Group | Props |
|---|---|
| Elements | `nodes`, `edges`, `defaultNodes`, `defaultEdges`, `nodeTypes`, `edgeTypes`, `defaultEdgeOptions`, `defaultMarkerColor`, `nodeOrigin`, `nodeExtent`, `zIndexMode`, `onlyRenderVisibleElements` |
| Viewport | `viewport`, `defaultViewport`, `minZoom`, `maxZoom`, `translateExtent`, `fitView`, `fitViewOptions` |
| Nodes and edges | `nodesDraggable`, `nodesConnectable`, `nodesFocusable`, `edgesFocusable`, `edgesReconnectable`, `elementsSelectable`, `selectNodesOnDrag`, `nodeDragThreshold`, `reconnectRadius`, `elevateNodesOnSelect`, `elevateEdgesOnSelect`, `snapToGrid`, `snapGrid` |
| Connecting | `connectionMode`, `connectionLineType`, `connectionLineStyle`, `connectionLineComponent`, `connectionRadius`, `connectionDragThreshold`, `connectOnClick`, `isValidConnection` |
| Selection and keys | `selectionOnDrag`, `selectionMode`, `deleteKeyCode`, `selectionKeyCode`, `multiSelectionKeyCode`, `panActivationKeyCode`, `zoomActivationKeyCode`, `disableKeyboardA11y` |
| Auto pan | `autoPanOnConnect`, `autoPanOnNodeDrag`, `autoPanOnNodeFocus`, `autoPanOnSelection`, `autoPanSpeed` |
| Other | `ariaLabelConfig`, `attributionPosition`, `debug`, `onBeforeDelete` |

The others:

| React Flow | gpui-flow |
|---|---|
| `panOnDrag`, `panOnScroll`, `panOnScrollMode`, `panOnScrollSpeed`, `zoomOnScroll`, `zoomOnPinch`, `zoomOnDoubleClick`, `paneDragThreshold`, `preventScrolling` | the same names in `FlowProps::pan_zoom` (`PanZoomOptions`) |
| `proOptions.hideAttribution` | `FlowProps::hide_attribution` |
| `proOptions.account` | none |
| `forceColorMode` | `FlowProps::theme`: `FlowTheme::light()`, `FlowTheme::dark()` or from `ThemeTokens` |
| `noDragClassName`, `noPanClassName`, `noWheelClassName` | `.occlude()` on the element; `drag_handle` for the opposite |
| `connectionLineContainerStyle` | none |
| `width`, `height` | none, there is no server rendering |
| `style` | `FlowProps::style` |
| `children` | `FlowProps::layers` |
| `className`, `id`, `onScroll` | none |

### Events

Listen with `cx.subscribe(&flow, ..)`; each handler is a variant of `FlowEvent`. No variant has the mouse, touch or wheel event of the handler: see [the differences](../README.md#differences-from-react-flow) for where to read the pointer.

| Handlers | Variants |
|---|---|
| `onNodesChange`, `onEdgesChange` | `NodesChange`, `EdgesChange`, each with a `Vec` of changes instead of a changeset |
| `onNodeClick`, `onNodeDoubleClick`, `onNodeContextMenu` | `NodeClick`, `NodeDoubleClick`, `NodeContextMenu` |
| `onNodeMouseEnter`, `onNodeMouseMove`, `onNodeMouseLeave` | `NodeMouseEnter`, `NodeMouseMove`, `NodeMouseLeave` |
| `onNodeDragStart`, `onNodeDrag`, `onNodeDragStop` | `NodeDragStart`, `NodeDrag`, `NodeDragStop` |
| `onEdgeClick`, `onEdgeDoubleClick`, `onEdgeContextMenu` | `EdgeClick`, `EdgeDoubleClick`, `EdgeContextMenu` |
| `onEdgeMouseEnter`, `onEdgeMouseMove`, `onEdgeMouseLeave` | `EdgeMouseEnter`, `EdgeMouseMove`, `EdgeMouseLeave` |
| `onSelectionDragStart`, `onSelectionDrag`, `onSelectionDragStop`, `onSelectionContextMenu` | `SelectionDragStart`, `SelectionDrag`, `SelectionDragStop`, `SelectionContextMenu` |
| `onSelectionStart`, `onSelectionEnd`, `onSelectionChange` | `SelectionStart`, `SelectionEnd`, `SelectionChange` |
| `onConnect`, `onConnectStart`, `onConnectEnd` | `Connect`, `ConnectStart`, `ConnectEnd` |
| `onClickConnectStart`, `onClickConnectEnd` | `ClickConnectStart`, `ClickConnectEnd` |
| `onReconnect`, `onReconnectStart`, `onReconnectEnd` | `Reconnect`, `ReconnectStart`, `ReconnectEnd` |
| `onPaneClick`, `onPaneContextMenu`, `onPaneScroll` | `PaneClick`, `PaneContextMenu`, `PaneScroll` |
| `onPaneMouseEnter`, `onPaneMouseMove`, `onPaneMouseLeave` | `PaneMouseEnter`, `PaneMouseMove`, `PaneMouseLeave` |
| `onMove`, `onMoveStart`, `onMoveEnd`, `onViewportChange` | `Move`, `MoveStart`, `MoveEnd`, `ViewportChange` |
| `onNodesDelete`, `onEdgesDelete`, `onDelete` | `NodesDelete`, `EdgesDelete`, `Delete` |
| `onInit`, `onError` | `Init`, `Error` |

## Instance methods

`useReactFlow()` is the `Entity<Flow>`; a custom node has it in `NodeProps::flow`.

| `ReactFlowInstance` | `Flow` |
|---|---|
| `getNodes`, `getEdges` | `nodes`, `edges` |
| `setNodes`, `setEdges`, `addNodes`, `addEdges` | `set_nodes`, `set_edges`, `add_nodes`, `add_edges`; [what they report differs](../README.md#differences-from-react-flow) |
| `getNode`, `getInternalNode` | `node_lookup().get(id)`, the node itself is in `internals.user_node` |
| `getEdge` | `edge_lookup().get(id)` |
| `updateNode`, `updateNodeData` | `update_node`, `update_node_data` with a closure; `replace_node`, `replace_node_data` for `replace: true` |
| `updateEdge`, `updateEdgeData` | `update_edge`, `update_edge_data`; `replace_edge`, `replace_edge_data` |
| `changeParent` | `change_parent` |
| `deleteElements` | `delete_elements(node_ids, edge_ids)`; what was deleted comes as `FlowEvent::Delete` |
| `toObject` | `to_object` |
| `getNodesBounds` | `get_nodes_bounds(ids)` |
| `getIntersectingNodes` | `get_intersecting_nodes`, which returns ids; for a node object, give its rect (the node itself is then included) |
| `isNodeIntersecting` | `is_node_intersecting` |
| `getNodeConnections` | `get_node_connections` |
| `fitView`, `fitBounds`, `setCenter`, `setViewport`, `zoomIn`, `zoomOut`, `zoomTo` | `fit_view`, `fit_bounds`, `set_center`, `set_viewport`, `zoom_in`, `zoom_out`, `zoom_to`, each a `Task<bool>` |
| `getViewport`, `getZoom` | `viewport()`, `viewport().zoom` |
| `screenToFlowPosition`, `flowToScreenPosition` | `screen_to_flow_position` (`screen_to_flow_position_with` for `snapToGrid` and `snapGrid`), `flow_to_screen_position`; screen means window pixels |
| `viewportInitialized` | `viewport_initialized()` |

The options of a transition (`duration`, `ease`, `interpolate`) are `TransitionOptions`. The other `FitViewOptions` (`padding`, `includeHiddenNodes`, `minZoom`, `maxZoom`, `nodes`) are `FitViewOptionsBase`. `FlowProps` and `Controls` have a field for each, `fit_view_options` and `fit_view_transition`.

## Hooks

`cx.observe(&flow, ..)` runs on every change, where a hook would render again.

| Hook | gpui-flow |
|---|---|
| `useReactFlow` | the `Entity<Flow>` |
| `useNodes`, `useEdges` | `nodes()`, `edges()` |
| `useNode`, `useInternalNode`, `useInternalNodes` | `node_lookup()` |
| `useEdge` | `edge_lookup()` |
| `useNodesState`, `useEdgesState` | `default_nodes` and `default_edges`, or your own list: apply the `Vec` of `NodesChange` with `NodeChangeset::new(changes.clone()).apply_to(&nodes)` (edges: `EdgeChangeset`) and hand the result to `set_nodes` (edges: `set_edges`) |
| `useNodesData`, `useEdgesData` | `get_nodes_data`, `get_edges_data`; `Flow::observe_nodes_data`, `Flow::observe_edges_data` |
| `useNodeConnections` | `get_node_connections`, `Flow::observe_node_connections` |
| `useNodesInitialized` | `nodes_initialized(include_hidden)` |
| `useViewport` | `viewport()` |
| `useOnViewportChange` | `MoveStart`, `ViewportChange`, `MoveEnd` |
| `useOnSelectionChange` | `SelectionChange` |
| `useConnection` | `connection()` |
| `useNodeId` | `NodeProps::id` |
| `useUpdateNodeInternals` | `update_node_internals(ids)`; needed also when a custom node changes its size without a change to its `Node` |
| `experimental_useOnNodesChangeMiddleware`, `experimental_useOnEdgesChangeMiddleware` | `FlowProps::on_nodes_change_middleware`, `FlowProps::on_edges_change_middleware` |
| `useKeyPress` | none, use actions and key bindings of gpui; `KeyMatcher` matches key codes |
| `useReactFlowStoreApi`, `useNodesStore`, `useEdgesStore`, `useViewportStore`, `useConnectionStore`, `useSelectionStore`, `useOptionsStore`, `useShallow`, `useEqualSelector` | none, read the `Flow` entity |

## Functions

| React Flow | gpui-flow |
|---|---|
| `addEdge` | `add_edge(edge_or_connection, edges, AddEdgeOptions::default())` |
| `reconnectEdge` | `reconnect_edge` |
| `getBezierPath`, `getSmoothStepPath`, `getStraightPath` | `get_bezier_path`, `get_smooth_step_path`, `get_straight_path`, with a `..Params` struct |
| `getSimpleBezierPath` | `get_simple_bezier_path` |
| `getBezierEdgeCenter`, `getEdgeCenter` | `get_bezier_edge_center`, `get_edge_center` |
| `getConnectedEdges`, `getIncomers`, `getOutgoers` | `get_connected_edges`, `get_incomers`, `get_outgoers` |
| `getNodesBounds`, `getViewportForBounds` | `get_nodes_bounds`, `get_viewport_for_bounds` |
| `isNode`, `isEdge` | none, `Node` and `Edge` are types |
| `NodeChangeset.applyTo`, `EdgeChangeset.applyTo` | `NodeChangeset::new(changes.clone()).apply_to(&nodes)`, the same for edges; `changes` is the `Vec` that `FlowEvent::NodesChange` holds |

## Types

### `Node`, `InternalNode`

`Node<N>` has one data type `N` for all nodes; the built-in types show `NodeData::label`.

Same names in `snake_case`: `id`, `position`, `data`, `type`, `sourcePosition`, `targetPosition`, `hidden`, `selected`, `dragging`, `draggable`, `selectable`, `focusable`, `connectable`, `deletable`, `dragHandle`, `width`, `height`, `initialWidth`, `initialHeight`, `parentId`, `zIndex`, `extent`, `expandParent`, `ariaLabel`, `ariaRole`, `origin`, `handles`, `measured`, `resizing`, `style`. `InternalNode` adds `internals`.

`className` and `domAttributes`: none, JSON keeps them.

`NodeHandle` has the same fields: `id`, `type`, `position`, `x`, `y`, `width`, `height`.

### `Edge`, `DefaultEdgeOptions`, `EdgeMarker`

`DefaultEdgeOptions` has all of these except `id`, `source`, `target`, `sourceHandle`, `targetHandle` and `selected`. Its `data` does not reach existing edges.

Same names in `snake_case`: `id`, `type`, `source`, `target`, `sourceHandle`, `targetHandle`, `animated`, `hidden`, `deletable`, `selectable`, `selected`, `focusable`, `reconnectable`, `data`, `zIndex`, `style`, `interactionWidth`, `ariaLabel`, `ariaRole`, `markerStart`, `markerEnd`, `pathOptions`, `label`, `labelStyle`, `labelShowBg`, `labelBgStyle`, `labelBgPadding`, `labelBgBorderRadius`. `style` is an `EdgeStyle`, the label styles are a gpui `StyleRefinement`. `label` is a `String`; an element goes into `BaseEdge::label_renderers` of a custom edge.

`className` and `domAttributes`: none, JSON keeps them.

`EdgeMarker` has the same fields: `type`, `color`, `width`, `height`, `markerUnits`, `orient`, `strokeWidth`.

### Connection state and `AriaLabelConfig`

`ConnectionInProgress` and `FinalConnectionState` have the same fields in `snake_case`: `from`, `fromHandle`, `fromNode`, `fromPosition`, `to`, `toHandle`, `toNode`, `toPosition`, `isValid`, `pointer`. `from_handle` of `FinalConnectionState` is a `HandleRef`, with only `node_id`, `id` and `type`. Instead of `inProgress`, `connection()` returns `Some` while a connection is dragged.

The keys of `AriaLabelConfig` become fields with `_` for `.`: `node_a11y_description_default`, `node_a11y_description_keyboard_disabled`, `node_a11y_description_aria_live_message`, `edge_a11y_description_default`, `controls_aria_label`, `controls_zoom_in_aria_label`, `controls_zoom_out_aria_label`, `controls_fit_view_aria_label`, `controls_interactive_aria_label`, `minimap_aria_label`, `handle_aria_label`.

## Props of custom elements

### `NodeProps`

| React Flow | gpui-flow |
|---|---|
| `id`, `selected`, `dragging`, `selectable`, `draggable`, `isConnectable`, `zIndex` | the same fields of `NodeProps` |
| `positionAbsoluteX`, `positionAbsoluteY` | `position_absolute` |
| `data`, `type`, `deletable`, `dragHandle`, `parentId`, `sourcePosition`, `targetPosition`, `width`, `height` | fields of `NodeProps::node`; the measured size is in `node.measured`. `type` is `None` when unset, React Flow passes `'default'` |

### `EdgeProps`

| React Flow | gpui-flow |
|---|---|
| `selected`, `selectable`, `deletable` | the same fields of `EdgeProps` |
| `sourceX`, `sourceY`, `targetX`, `targetY`, `sourcePosition`, `targetPosition` | `EdgeProps::position` |
| `id`, `type`, `data`, `source`, `target`, `animated`, `style`, `interactionWidth`, `pathOptions`, `markerStart`, `markerEnd`, `label`, `labelStyle`, `labelShowBg`, `labelBgStyle`, `labelBgPadding`, `labelBgBorderRadius` | fields of `EdgeProps::edge` |
| `sourceHandleId`, `targetHandleId` | `edge.source_handle`, `edge.target_handle` |

### `ConnectionLineComponentProps`

| React Flow | gpui-flow |
|---|---|
| `fromX`, `fromY`, `toX`, `toY`, `fromPosition`, `toPosition` | `ConnectionLineProps::position` |
| `connectionStatus` | `ConnectionLineProps::is_valid` |
| `fromNode`, `fromHandle`, `toNode`, `toHandle`, `pointer` | fields of `ConnectionLineProps::connection` |
| `connectionLineType`, `connectionLineStyle` | `FlowProps` of the flow that the renderer gets |

### `BaseEdgeProps`, `EdgeTextProps`, `EdgeLabelRendererProps`

| React Flow | gpui-flow |
|---|---|
| `path` | `BaseEdge::new(path)` |
| `interactionWidth`, `markerStart`, `markerEnd` | fields of `BaseEdge` |
| `label`, `labelX` / `x`, `labelY` / `y` | `EdgeText::new(x, y, label)` as `BaseEdge::label` |
| `labelStyle`, `labelShowBg`, `labelBgStyle`, `labelBgPadding`, `labelBgBorderRadius` | fields of `EdgeText` |
| `children` of `EdgeLabelRenderer` | the closure of `EdgeLabelRenderer::new` |

## Props of components

### `Handle`

`type` and `position` are the arguments of `NodeProps::handle`. `id`, `isConnectable`, `isConnectableStart`, `isConnectableEnd`, `isValidConnection` and `onConnect` are builder methods of `Handle`. `isConnectable` defaults to the `is_connectable` of the node, not to `true`.

### `Background`, `Controls`, `MiniMap`, `Panel`

Props are fields of the same name in `snake_case`, set with `Background { gap: [20.0, 20.0], ..Background::new(&flow, cx) }`; `style` is any method of `gpui::Styled`.

| Component | Fields | Other |
|---|---|---|
| `Background` | `variant`, `gap`, `size`, `offset`, `lineWidth`, `color`, `bgColor` | `style`: `Styled`. `id`, `className`, `patternClassName`: none |
| `Controls` | `showZoom`, `showFitView`, `showInteractive`, `fitViewOptions`, `onZoomIn`, `onZoomOut`, `onFitView`, `onInteractiveChange`, `position`, `orientation`, `aria-label` | `children`: `buttons`. `style`: `Styled`. `className`: none |
| `MiniMap` | `nodeColor`, `nodeStrokeColor`, `nodeBorderRadius`, `nodeStrokeWidth`, `nodeComponent`, `bgColor`, `maskColor`, `maskStrokeColor`, `maskStrokeWidth`, `position`, `onClick`, `onNodeClick`, `pannable`, `zoomable`, `inversePan`, `zoomStep`, `offsetScale`, `ariaLabel` | `width`, `height`: numbers. `nodeColor`, `nodeStrokeColor`: only a function, no string. `style`: `Styled`. `nodeClassName`: none |
| `Panel` | | `position`: the argument of `Panel::new` |

`MiniMap::node_component` returns no element: it paints the node with the `Window`. It gets `MiniMapNodeProps`: `borderRadius`, `color`, `selected`, `strokeColor` and `strokeWidth` are its fields; `x`, `y`, `width` and `height` are `bounds`, in window pixels; `id` and `style` are in `node`; `onClick` is `MiniMap::on_node_click`; `className` and `shapeRendering`: none.

### `NodeResizer`, `NodeResizeControl`, `NodeToolbar`, `EdgeToolbar`

`className`: none. `style` of the toolbars: the methods of `Styled`.

| Component | Fields | Other |
|---|---|---|
| `NodeResizer` | `isVisible`, `color`, `handleStyle`, `lineStyle`, `keepAspectRatio`, `autoScale`, `shouldResize`, `onResizeStart`, `onResize`, `onResizeEnd` | `nodeId`: the argument of `new`. `minWidth`, `minHeight`, `maxWidth`, `maxHeight`: `boundaries`. `handleClassName`, `lineClassName`: none |
| `NodeResizeControl` | `position`, `variant`, `resizeDirection`, `color`, `keepAspectRatio`, `autoScale`, `shouldResize`, `onResizeStart`, `onResize`, `onResizeEnd` | `nodeId`, the sizes: as `NodeResizer`. `children`: `.child(..)`. `style`: `Styled`. `className`: none. `position` does not follow `variant`: set a side for a line |
| `NodeToolbar` | `isVisible`, `position`, `offset`, `align` | `nodeId`: the argument of `new`. Children: `.child(..)` |
| `EdgeToolbar` | `isVisible`, `alignX`, `alignY` | `edgeId`: the argument of `new`. `x`, `y`: `at`. `children`: `.child(..)` |
