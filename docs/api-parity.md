# API parity with React Flow

Compared with `@xyflow/react` 13.1.0, commit [`69efc8e`](https://github.com/xyflow/xyflow/tree/69efc8ec49fd8521326898377a568ece0870da7b).
The list of APIs comes from the exports of `packages/react/src/index.ts`, so no name is missing.

- **ported**: in this repository and usable.
- **not ported**: makes sense in gpui, but is not done yet.
- **not applicable**: only makes sense for React, the DOM or TypeScript.

| Group | ported | not ported | not applicable |
|---|---|---|---|
| Components | 20 | 1 | 1 |
| Hooks | 15 | 4 | 12 |
| Utility functions | 13 | 0 | 2 |
| Types | 125 | 12 | 16 |
| Props of `ReactFlow` | 97 | 15 | 9 |
| Methods of `ReactFlowInstance` | 32 | 0 | 0 |

## Components

| Original API | Status | Rust / notes |
|---|---|---|
| `Background` | ported | `Background` |
| `BaseEdge` | ported | `BaseEdge` |
| `BezierEdge` | ported | `r#type`: `"default"` |
| `ControlButton` | ported | `ControlButton` |
| `Controls` | ported | `Controls` |
| `EdgeLabelRenderer` | ported | `EdgeLabelRenderer`, goes into `BaseEdge::label_renderers` |
| `EdgeText` | ported | `EdgeText`, goes into `BaseEdge::label` |
| `EdgeToolbar` | ported | `EdgeToolbar`, goes into `layers`; always above the nodes |
| `Handle` | ported | `Handle` |
| `MiniMap` | ported | `MiniMap` |
| `MiniMapNode` | ported | `MiniMapNodeRenderer`, takes `MiniMapNodeProps` |
| `NodeResizeControl` | ported | `NodeResizeControl`, goes into `layers` and takes the id of the node |
| `NodeResizer` | ported | `NodeResizer`, goes into `layers` and takes the id of the node |
| `NodeToolbar` | ported | `NodeToolbar`, goes into `layers` and takes the id of the node |
| `Panel` | ported | `Panel` |
| `ReactFlow` | ported | `ReactFlow` |
| `ReactFlowProvider` | not applicable | Share the `Entity` instead of a React context |
| `SimpleBezierEdge` | ported | `r#type`: `"simplebezier"` |
| `SmoothStepEdge` | ported | `r#type`: `"smoothstep"` |
| `StepEdge` | ported | `r#type`: `"step"` |
| `StraightEdge` | ported | `r#type`: `"straight"` |
| `ViewportPortal` | not ported | there is `layers`, but its coordinates are screen pixels and it does not zoom by itself |

## Hooks

| Original API | Status | Rust / notes |
|---|---|---|
| `experimental_useOnEdgesChangeMiddleware` | not ported |  |
| `experimental_useOnNodesChangeMiddleware` | not ported |  |
| `useConnection` | ported | `flow.connection()` |
| `useConnectionStore` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useEdge` | ported | `flow.edge_lookup()` |
| `useEdges` | ported | `flow.edges()` |
| `useEdgesData` | ported | `flow.edge_lookup()` |
| `useEdgesState` | not applicable | The state lives in an `Entity` of the app |
| `useEdgesStore` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useEqualSelector` | not applicable | Optimizes React re-renders |
| `useInternalNode` | ported | `flow.node_lookup()` |
| `useInternalNodes` | ported | `flow.node_lookup()` |
| `useKeyPress` | not applicable | Use the key events and actions of gpui |
| `useNode` | ported | `flow.node_lookup()` |
| `useNodeConnections` | ported | `flow.get_node_connections()` |
| `useNodeId` | ported | `NodeProps::node` |
| `useNodes` | ported | `flow.nodes()` |
| `useNodesData` | ported | `flow.node_lookup()` |
| `useNodesInitialized` | not ported |  |
| `useNodesState` | not applicable | The state lives in an `Entity` of the app |
| `useNodesStore` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useOnSelectionChange` | not ported |  |
| `useOnViewportChange` | ported | `FlowEvent::MoveStart`, `Move`, `MoveEnd` |
| `useOptionsStore` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useReactFlow` | ported | methods of `Entity<ReactFlow>` |
| `useReactFlowStoreApi` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useSelectionStore` | not applicable | Read it from the `Entity`, no selector hook needed |
| `useShallow` | not applicable | Optimizes React re-renders |
| `useUpdateNodeInternals` | ported | `flow.update_node_internals()` |
| `useViewport` | ported | `flow.viewport()` |
| `useViewportStore` | not applicable | Read it from the `Entity`, no selector hook needed |

## Utility functions

| Original API | Status | Rust / notes |
|---|---|---|
| `addEdge` | ported | `add_edge` |
| `getBezierEdgeCenter` | ported | `get_bezier_edge_center` |
| `getBezierPath` | ported | `get_bezier_path` |
| `getConnectedEdges` | ported | `get_connected_edges` |
| `getEdgeCenter` | ported | `get_edge_center` |
| `getIncomers` | ported | `get_incomers` |
| `getNodesBounds` | ported | `get_nodes_bounds` |
| `getOutgoers` | ported | `get_outgoers` |
| `getSimpleBezierPath` | ported | `get_simple_bezier_path` |
| `getSmoothStepPath` | ported | `get_smooth_step_path` |
| `getStraightPath` | ported | `get_straight_path` |
| `getViewportForBounds` | ported | `get_viewport_for_bounds` |
| `isEdge` | not applicable | Rust tells them apart by type |
| `isNode` | not applicable | Rust tells them apart by type |
| `reconnectEdge` | ported | `reconnect_edge` |

## Types

| Original API | Status | Rust / notes |
|---|---|---|
| `AddChange` | ported | `AddChange` |
| `Align` | ported | `Align` |
| `AriaLabelConfig` | not ported |  |
| `BackgroundProps` | ported | fields of `Background` |
| `BackgroundVariant` | ported | `BackgroundVariant` |
| `BaseEdgeProps` | ported | fields of `BaseEdge` |
| `BezierEdgeProps` | ported | `EdgeProps` |
| `BezierPathOptions` | not ported | Built-in edges use the defaults; a custom edge type can pass its own |
| `Box` | ported | `BoundingBox` |
| `BuiltInEdge` | not applicable | TypeScript union type |
| `BuiltInNode` | not applicable | TypeScript union type |
| `ColorMode` | ported | `FlowTheme::light()` and `dark()` |
| `Connection` | ported | `Connection` |
| `ConnectionInProgress` | ported | `ConnectionInProgress` |
| `ConnectionLineComponent` | not ported |  |
| `ConnectionLineComponentProps` | not ported |  |
| `ConnectionLineType` | ported | `ConnectionLineType` |
| `ConnectionMode` | ported | `ConnectionMode` |
| `ConnectionState` | ported | `ConnectionState` |
| `ConnectionStore` | not applicable | Internal type of the zustand store |
| `ControlButtonProps` | ported | fields of `ControlButton` |
| `ControlLinePosition` | ported | merged into `ControlPosition`, see `XY_RESIZER_LINE_POSITIONS` |
| `ControlPosition` | ported | `ControlPosition` |
| `ControlProps` | ported | fields of `Controls` |
| `CoordinateExtent` | ported | `CoordinateExtent` |
| `DefaultEdgeOptions` | ported | `DefaultEdgeOptions` |
| `DeleteElementsOptions` | ported | parameters of `delete_elements` |
| `DimensionChange` | ported | `DimensionChange` |
| `Dimensions` | ported | `Dimensions` |
| `Edge` | ported | `Edge` |
| `EdgeChange` | ported | `EdgeChange` |
| `EdgeChangeset` | ported | `EdgeChangeset` |
| `EdgeComponentProps` | ported | `EdgeProps` |
| `EdgeComponentWithPathOptions` | not applicable | TypeScript helper type |
| `EdgeLabelOptions` | ported | the `label*` fields of `Edge`, and `EdgeText`; styles are set with `EdgeText` in a custom edge type |
| `EdgeLabelRendererProps` | ported | `EdgeLabelRenderer` |
| `EdgeMarker` | ported | `EdgeMarker` |
| `EdgeMarkerType` | ported | `EdgeMarkerType` |
| `EdgeMouseHandler` | ported | `FlowEvent::Edge*` |
| `EdgeProps` | ported | `EdgeProps` |
| `EdgeTextProps` | ported | `EdgeText` |
| `EdgeToolbarProps` | ported | fields of `EdgeToolbar` |
| `EdgeTypes` | ported | `EdgeTypes` |
| `EdgeWrapperProps` | not applicable | Internal props of a React component |
| `EdgesStore` | not applicable | Internal type of the zustand store |
| `FinalConnectionState` | ported | `FinalConnectionState` |
| `FitBounds` | ported | `ReactFlow::fit_bounds` |
| `FitBoundsOptions` | ported | parameters of `fit_bounds` |
| `FitView` | ported | `ReactFlow::fit_view` |
| `FitViewOptions` | ported | `FitViewOptionsBase` |
| `FitViewParams` | ported | parameters of `fit_viewport` |
| `GeneralHelpers` | ported | methods of `ReactFlow` |
| `GetBezierPathParams` | ported | `GetBezierPathParams` |
| `GetMiniMapNodeAttribute` | ported | `NodeColor` |
| `GetSmoothStepPathParams` | ported | `GetSmoothStepPathParams` |
| `GetStraightPathParams` | ported | `GetStraightPathParams` |
| `HandleBounds` | ported | `HandleBounds` |
| `HandleProps` | ported | fields of `Handle` |
| `HandleType` | ported | `HandleType` |
| `InternalNode` | ported | `InternalNodeBase` |
| `IsValidConnection` | ported | `IsValidConnection` |
| `KeyCode` | ported | `SharedString` or `Modifiers` |
| `MarkerType` | ported | `MarkerType` |
| `MiniMapNodeProps` | ported | `MiniMapNodeProps` |
| `MiniMapNodes` | ported | `MiniMapNodeRenderer` |
| `MiniMapProps` | ported | fields of `MiniMap` |
| `NoConnection` | ported | `Option::None` |
| `Node` | ported | `Node` |
| `NodeChange` | ported | `NodeChange` |
| `NodeChangeset` | ported | `NodeChangeset` |
| `NodeConnection` | ported | `NodeConnection` |
| `NodeHandle` | ported | `NodeHandle` |
| `NodeMouseHandler` | ported | `FlowEvent::Node*` |
| `NodeOrigin` | ported | `NodeOrigin` |
| `NodeProps` | ported | `NodeProps` |
| `NodeResizerProps` | ported | fields of `NodeResizer` |
| `NodeToolbarProps` | ported | fields of `NodeToolbar` |
| `NodeTypes` | ported | `NodeTypes` |
| `NodeWrapperProps` | not applicable | Internal props of a React component |
| `NodesStore` | not applicable | Internal type of the zustand store |
| `OnBeforeDelete` | ported | `OnBeforeDelete` |
| `OnConnect` | ported | `FlowEvent::Connect` |
| `OnConnectEnd` | ported | `FlowEvent::ConnectEnd` |
| `OnConnectStart` | ported | `FlowEvent::ConnectStart` |
| `OnConnectStartParams` | ported | `HandleRef` |
| `OnDelete` | ported | `FlowEvent::Delete` |
| `OnEdgesChange` | ported | `FlowEvent::EdgesChange` |
| `OnEdgesDelete` | ported | `FlowEvent::Delete` |
| `OnError` | ported | `OnError` |
| `OnInit` | not applicable | `ReactFlow::new` returns the flow right away |
| `OnMove` | ported | `FlowEvent::Move` |
| `OnMoveEnd` | ported | `FlowEvent::MoveEnd` |
| `OnMoveStart` | ported | `FlowEvent::MoveStart` |
| `OnNodeDrag` | ported | `FlowEvent::NodeDrag*` |
| `OnNodesChange` | ported | `FlowEvent::NodesChange` |
| `OnNodesDelete` | ported | `FlowEvent::Delete` |
| `OnReconnect` | ported | `FlowEvent::Reconnect` |
| `OnResize` | ported | `OnResize` |
| `OnResizeEnd` | ported | `OnResizeParams` |
| `OnResizeStart` | ported | `OnResizeParams` |
| `OnSelectionChangeFunc` | not ported |  |
| `OnSelectionChangeParams` | not ported |  |
| `OnSelectionDrag` | ported | `FlowEvent::SelectionDrag*` |
| `PanOnScrollMode` | ported | `PanOnScrollMode` |
| `PanelPosition` | ported | `PanelPosition` |
| `PanelProps` | ported | fields of `Panel` |
| `Position` | ported | `Position` |
| `PositionChange` | ported | `PositionChange` |
| `ProOptions` | not ported |  |
| `ReactFlowActions` | not applicable | Internal type of the zustand store |
| `ReactFlowInstance` | ported | methods of `ReactFlow` |
| `ReactFlowJsonObject` | ported | `nodes()`, `edges()` and `viewport()`, no serde yet |
| `ReactFlowProps` | ported | `ReactFlowProps` |
| `ReactFlowState` | not applicable | Internal type of the zustand store |
| `ReactFlowStore` | not applicable | Internal type of the zustand store |
| `ReactFlowStoreApi` | not applicable | Internal type of the zustand store |
| `Rect` | ported | `Rect` |
| `RemoveChange` | ported | `RemoveChange` |
| `ReplaceChange` | ported | `ReplaceChange` |
| `ResizeControlLineProps` | ported | fields of `NodeResizeControl` |
| `ResizeControlProps` | ported | fields of `NodeResizeControl` |
| `ResizeControlVariant` | ported | `ResizeControlVariant` |
| `ResizeDragEvent` | not applicable | Wraps the d3-drag event |
| `ResizeParams` | ported | `ResizeParams` |
| `ResizeParamsWithDirection` | ported | `ResizeParams` and `[i8; 2]` |
| `SelectionChange` | ported | `SelectionChange` |
| `SelectionDragHandler` | ported | `FlowEvent::SelectionDrag*` |
| `SelectionMode` | ported | `SelectionMode` |
| `SelectionRect` | ported | `SelectionRect` |
| `SelectionStore` | not applicable | Internal type of the zustand store |
| `SetCenter` | ported | `ReactFlow::set_center` |
| `SetCenterOptions` | ported | parameters of `set_center` |
| `SetViewport` | ported | `ReactFlow::set_viewport` |
| `ShouldResize` | ported | `ShouldResize` |
| `SimpleBezierEdgeProps` | ported | `EdgeProps` |
| `SmoothStepEdgeProps` | ported | `EdgeProps` |
| `SmoothStepPathOptions` | not ported | Built-in edges use the defaults; a custom edge type can pass its own |
| `SnapGrid` | ported | `SnapGrid` |
| `StepEdgeProps` | ported | `EdgeProps` |
| `StraightEdgeProps` | ported | `EdgeProps` |
| `Transform` | ported | `Transform` |
| `UnselectNodesAndEdgesParams` | not ported |  |
| `UseNodeConnectionsParams` | ported | parameters of `get_node_connections` |
| `UseNodesInitializedOptions` | not ported |  |
| `UseOnSelectionChangeOptions` | not ported |  |
| `UseOnViewportChangeOptions` | ported | `FlowEvent::Move*` |
| `Viewport` | ported | `Viewport` |
| `ViewportHelperFunctionOptions` | ported | `TransitionOptions` |
| `ViewportHelperFunctions` | ported | methods of `ReactFlow` |
| `ViewportStore` | not applicable | Internal type of the zustand store |
| `XYPosition` | ported | `XYPosition` |
| `XYZPosition` | not ported |  |
| `ZIndexMode` | ported | `ZIndexMode` |

## Props of `ReactFlow`

| Original API | Status | Rust / notes |
|---|---|---|
| `nodes` | ported | `nodes` |
| `edges` | ported | `edges` |
| `defaultNodes` | ported | `default_nodes` |
| `defaultEdges` | ported | `default_edges` |
| `defaultEdgeOptions` | ported | `default_edge_options` |
| `onNodeClick` | ported | `FlowEvent::NodeClick` |
| `onNodeDoubleClick` | ported | `FlowEvent::NodeDoubleClick` |
| `onNodeMouseEnter` | ported | `FlowEvent::NodeMouseEnter` |
| `onNodeMouseMove` | not ported |  |
| `onNodeMouseLeave` | ported | `FlowEvent::NodeMouseLeave` |
| `onNodeContextMenu` | ported | `FlowEvent::NodeContextMenu` |
| `onNodeDragStart` | ported | `FlowEvent::NodeDragStart` |
| `onNodeDrag` | ported | `FlowEvent::NodeDrag` |
| `onNodeDragStop` | ported | `FlowEvent::NodeDragStop` |
| `onEdgeClick` | ported | `FlowEvent::EdgeClick` |
| `onEdgeContextMenu` | ported | `FlowEvent::EdgeContextMenu` |
| `onEdgeMouseEnter` | ported | `FlowEvent::EdgeMouseEnter` |
| `onEdgeMouseMove` | not ported |  |
| `onEdgeMouseLeave` | ported | `FlowEvent::EdgeMouseLeave` |
| `onEdgeDoubleClick` | ported | `FlowEvent::EdgeDoubleClick` |
| `onReconnect` | ported | `FlowEvent::Reconnect` |
| `onReconnectStart` | ported | `FlowEvent::ReconnectStart` |
| `onReconnectEnd` | ported | `FlowEvent::ReconnectEnd` |
| `onNodesChange` | ported | `FlowEvent::NodesChange` |
| `onEdgesChange` | ported | `FlowEvent::EdgesChange` |
| `onNodesDelete` | ported | `FlowEvent::Delete` |
| `onEdgesDelete` | ported | `FlowEvent::Delete` |
| `onDelete` | ported | `FlowEvent::Delete` |
| `onSelectionDragStart` | ported | `FlowEvent::SelectionDragStart` |
| `onSelectionDrag` | ported | `FlowEvent::SelectionDrag` |
| `onSelectionDragStop` | ported | `FlowEvent::SelectionDragStop` |
| `onSelectionStart` | ported | `FlowEvent::SelectionStart` |
| `onSelectionEnd` | ported | `FlowEvent::SelectionEnd` |
| `onSelectionContextMenu` | ported | `FlowEvent::SelectionContextMenu` |
| `onConnect` | ported | `FlowEvent::Connect` |
| `onConnectStart` | ported | `FlowEvent::ConnectStart` |
| `onConnectEnd` | ported | `FlowEvent::ConnectEnd` |
| `onClickConnectStart` | ported | `FlowEvent::ClickConnectStart` |
| `onClickConnectEnd` | ported | `FlowEvent::ClickConnectEnd` |
| `onInit` | not applicable | `ReactFlow::new` returns the flow right away |
| `onMove` | ported | `FlowEvent::Move` |
| `onMoveStart` | ported | `FlowEvent::MoveStart` |
| `onMoveEnd` | ported | `FlowEvent::MoveEnd` |
| `onSelectionChange` | not ported |  |
| `onPaneScroll` | not ported |  |
| `onPaneClick` | ported | `FlowEvent::PaneClick` |
| `onPaneContextMenu` | ported | `FlowEvent::PaneContextMenu` |
| `onPaneMouseEnter` | not ported |  |
| `onPaneMouseMove` | not ported |  |
| `onPaneMouseLeave` | not ported |  |
| `paneDragThreshold` | ported | `pan_zoom.pane_drag_threshold` |
| `onBeforeDelete` | ported | `on_before_delete` |
| `nodeTypes` | ported | `node_types` |
| `edgeTypes` | ported | `edge_types` |
| `connectionLineType` | ported | `connection_line_type` |
| `connectionLineStyle` | ported | `FlowTheme::connection_line`, color only |
| `connectionLineComponent` | not ported |  |
| `connectionLineContainerStyle` | not applicable | There is no svg element around it |
| `connectionMode` | ported | `connection_mode` |
| `deleteKeyCode` | ported | `delete_key` |
| `selectionKeyCode` | ported | `selection_key` |
| `selectionOnDrag` | ported | `selection_on_drag` |
| `selectionMode` | ported | `selection_mode` |
| `panActivationKeyCode` | ported | `pan_activation_key` |
| `multiSelectionKeyCode` | ported | `multi_selection_key` |
| `zoomActivationKeyCode` | ported | `zoom_activation_key` |
| `snapToGrid` | ported | `snap_to_grid` |
| `snapGrid` | ported | `snap_grid` |
| `onlyRenderVisibleElements` | ported | `only_render_visible_elements` |
| `nodesDraggable` | ported | `nodes_draggable` |
| `autoPanOnNodeFocus` | not ported |  |
| `nodesConnectable` | ported | `nodes_connectable` |
| `nodesFocusable` | not ported |  |
| `nodeOrigin` | ported | `node_origin` |
| `edgesFocusable` | not ported |  |
| `edgesReconnectable` | ported | `edges_reconnectable`, off by default, because an event cannot tell whether anyone listens |
| `elementsSelectable` | ported | `elements_selectable` |
| `selectNodesOnDrag` | ported | `select_nodes_on_drag` |
| `panOnDrag` | ported | `pan_zoom.pan_on_drag` |
| `minZoom` | ported | `min_zoom` |
| `maxZoom` | ported | `max_zoom` |
| `viewport` | ported | `viewport` |
| `defaultViewport` | ported | `default_viewport` |
| `onViewportChange` | ported | `FlowEvent::ViewportChange` |
| `translateExtent` | ported | `translate_extent` |
| `preventScrolling` | not applicable | There is no web page to scroll |
| `nodeExtent` | ported | `node_extent` |
| `defaultMarkerColor` | ported | `default_marker_color` |
| `zoomOnScroll` | ported | `pan_zoom.zoom_on_scroll` |
| `zoomOnPinch` | ported | `pan_zoom.zoom_on_pinch` |
| `panOnScroll` | ported | `pan_zoom.pan_on_scroll` |
| `panOnScrollSpeed` | ported | `pan_zoom.pan_on_scroll_speed` |
| `panOnScrollMode` | ported | `pan_zoom.pan_on_scroll_mode` |
| `zoomOnDoubleClick` | ported | `pan_zoom.zoom_on_double_click` |
| `reconnectRadius` | ported | `reconnect_radius` |
| `noDragClassName` | not applicable | gpui has no CSS classes; child elements block the events themselves |
| `noWheelClassName` | not applicable | same as above |
| `noPanClassName` | not applicable | same as above |
| `fitView` | ported | `fit_view` |
| `fitViewOptions` | ported | `fit_view_options` |
| `connectOnClick` | ported | `connect_on_click` |
| `attributionPosition` | not ported |  |
| `proOptions` | not ported |  |
| `elevateNodesOnSelect` | ported | `elevate_nodes_on_select` |
| `elevateEdgesOnSelect` | ported | `elevate_edges_on_select` |
| `disableKeyboardA11y` | ported | `disable_keyboard_a11y` |
| `autoPanOnNodeDrag` | ported | `auto_pan_on_node_drag` |
| `autoPanOnConnect` | ported | `auto_pan_on_connect` |
| `autoPanOnSelection` | ported | `auto_pan_on_selection` |
| `autoPanSpeed` | ported | `auto_pan_speed` |
| `connectionRadius` | ported | `connection_radius` |
| `onError` | not ported |  |
| `isValidConnection` | ported | `is_valid_connection` |
| `nodeDragThreshold` | ported | `node_drag_threshold` |
| `connectionDragThreshold` | ported | `connection_drag_threshold` |
| `width` | not applicable | The size follows the parent element in gpui |
| `height` | not applicable | same as above |
| `forceColorMode` | ported | `theme`, `FlowTheme::light()` and `dark()` |
| `debug` | not applicable | Use the `log` crate |
| `ariaLabelConfig` | not ported |  |
| `zIndexMode` | ported | `z_index_mode` |

## Methods of `ReactFlowInstance`

| Original API | Status | Rust / notes |
|---|---|---|
| `getNodes` | ported | `nodes()` |
| `setNodes` | ported | `set_nodes()` |
| `addNodes` | ported | `add_nodes()` |
| `getNode` | ported | `node_lookup()` |
| `getInternalNode` | ported | `node_lookup()` |
| `getEdges` | ported | `edges()` |
| `setEdges` | ported | `set_edges()` |
| `addEdges` | ported | `add_edges()` |
| `getEdge` | ported | `edge_lookup()` |
| `toObject` | ported | `nodes()`, `edges()` and `viewport()` |
| `deleteElements` | ported | `delete_elements()` |
| `getIntersectingNodes` | ported | `get_intersecting_nodes()` |
| `isNodeIntersecting` | ported | `is_node_intersecting()` |
| `updateNode` | ported | `update_node()` |
| `updateNodeData` | ported | `update_node_data()` |
| `changeParent` | ported | `change_parent()` |
| `updateEdge` | ported | `update_edge()` |
| `updateEdgeData` | ported | `update_edge_data()` |
| `getNodesBounds` | ported | `get_nodes_bounds` |
| `getNodeConnections` | ported | `get_node_connections()` |
| `fitView` | ported | `fit_view()` |
| `zoomIn` | ported | `zoom_in()` |
| `zoomOut` | ported | `zoom_out()` |
| `zoomTo` | ported | `zoom_to()` |
| `getZoom` | ported | `viewport().zoom` |
| `setViewport` | ported | `set_viewport()` |
| `getViewport` | ported | `viewport()` |
| `setCenter` | ported | `set_center()` |
| `fitBounds` | ported | `fit_bounds()` |
| `screenToFlowPosition` | ported | `screen_to_flow_position()` |
| `flowToScreenPosition` | ported | `flow_to_screen_position()` |
| `viewportInitialized` | ported | `dimensions()` is not 0 |
