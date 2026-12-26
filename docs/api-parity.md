# Đối chiếu API với React Flow

So với `@xyflow/react` 13.1.0, commit [`69efc8e`](https://github.com/xyflow/xyflow/tree/69efc8ec49fd8521326898377a568ece0870da7b).
Danh sách API lấy từ các export của `packages/react/src/index.ts`, nên không bỏ sót tên nào.

- **đã port**: có trong repo này và dùng được.
- **chưa port**: có nghĩa trong gpui nhưng chưa làm.
- **không áp dụng**: chỉ có nghĩa với React, DOM hoặc TypeScript.

| Nhóm | đã port | chưa port | không áp dụng |
|---|---|---|---|
| Component | 0 | 21 | 1 |
| Hook | 0 | 19 | 12 |
| Hàm tiện ích | 12 | 1 | 2 |
| Kiểu dữ liệu | 48 | 91 | 14 |
| Prop của `ReactFlow` | 0 | 116 | 5 |
| Phương thức của `ReactFlowInstance` | 1 | 31 | 0 |

## Component

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `Background` | chưa port |  |
| `BaseEdge` | chưa port |  |
| `BezierEdge` | chưa port |  |
| `ControlButton` | chưa port |  |
| `Controls` | chưa port |  |
| `EdgeLabelRenderer` | chưa port |  |
| `EdgeText` | chưa port |  |
| `EdgeToolbar` | chưa port |  |
| `Handle` | chưa port |  |
| `MiniMap` | chưa port |  |
| `MiniMapNode` | chưa port |  |
| `NodeResizeControl` | chưa port |  |
| `NodeResizer` | chưa port |  |
| `NodeToolbar` | chưa port |  |
| `Panel` | chưa port |  |
| `ReactFlow` | chưa port |  |
| `ReactFlowProvider` | không áp dụng | Chia sẻ `Entity` thay cho React context |
| `SimpleBezierEdge` | chưa port |  |
| `SmoothStepEdge` | chưa port |  |
| `StepEdge` | chưa port |  |
| `StraightEdge` | chưa port |  |
| `ViewportPortal` | chưa port |  |

## Hook

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `experimental_useOnEdgesChangeMiddleware` | chưa port |  |
| `experimental_useOnNodesChangeMiddleware` | chưa port |  |
| `useConnection` | chưa port |  |
| `useConnectionStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useEdge` | chưa port |  |
| `useEdges` | chưa port |  |
| `useEdgesData` | chưa port |  |
| `useEdgesState` | không áp dụng | State nằm trong `Entity` của ứng dụng |
| `useEdgesStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useEqualSelector` | không áp dụng | Tối ưu re-render của React |
| `useInternalNode` | chưa port |  |
| `useInternalNodes` | chưa port |  |
| `useKeyPress` | chưa port |  |
| `useNode` | chưa port |  |
| `useNodeConnections` | chưa port |  |
| `useNodeId` | chưa port |  |
| `useNodes` | chưa port |  |
| `useNodesData` | chưa port |  |
| `useNodesInitialized` | chưa port |  |
| `useNodesState` | không áp dụng | State nằm trong `Entity` của ứng dụng |
| `useNodesStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useOnSelectionChange` | chưa port |  |
| `useOnViewportChange` | chưa port |  |
| `useOptionsStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useReactFlow` | chưa port |  |
| `useReactFlowStoreApi` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useSelectionStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useShallow` | không áp dụng | Tối ưu re-render của React |
| `useUpdateNodeInternals` | không áp dụng | gpui đo lại layout ở mỗi khung hình |
| `useViewport` | chưa port |  |
| `useViewportStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |

## Hàm tiện ích

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `addEdge` | đã port | `add_edge` |
| `getBezierEdgeCenter` | đã port | `get_bezier_edge_center` |
| `getBezierPath` | đã port | `get_bezier_path` |
| `getConnectedEdges` | đã port | `get_connected_edges` |
| `getEdgeCenter` | đã port | `get_edge_center` |
| `getIncomers` | đã port | `get_incomers` |
| `getNodesBounds` | đã port | `get_nodes_bounds` |
| `getOutgoers` | đã port | `get_outgoers` |
| `getSimpleBezierPath` | chưa port |  |
| `getSmoothStepPath` | đã port | `get_smooth_step_path` |
| `getStraightPath` | đã port | `get_straight_path` |
| `getViewportForBounds` | đã port | `get_viewport_for_bounds` |
| `isEdge` | không áp dụng | Rust đã phân biệt bằng kiểu |
| `isNode` | không áp dụng | Rust đã phân biệt bằng kiểu |
| `reconnectEdge` | đã port | `reconnect_edge` |

## Kiểu dữ liệu

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `AddChange` | đã port | `AddChange` |
| `Align` | đã port | `Align` |
| `AriaLabelConfig` | chưa port |  |
| `BackgroundProps` | chưa port |  |
| `BackgroundVariant` | chưa port |  |
| `BaseEdgeProps` | chưa port |  |
| `BezierEdgeProps` | chưa port |  |
| `BezierPathOptions` | chưa port |  |
| `Box` | đã port | `BoundingBox` |
| `BuiltInEdge` | không áp dụng | Union kiểu của TypeScript |
| `BuiltInNode` | không áp dụng | Union kiểu của TypeScript |
| `ColorMode` | chưa port |  |
| `Connection` | đã port | `Connection` |
| `ConnectionInProgress` | đã port | `ConnectionInProgress` |
| `ConnectionLineComponent` | chưa port |  |
| `ConnectionLineComponentProps` | chưa port |  |
| `ConnectionLineType` | đã port | `ConnectionLineType` |
| `ConnectionMode` | đã port | `ConnectionMode` |
| `ConnectionState` | đã port | `ConnectionState` |
| `ConnectionStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `ControlButtonProps` | chưa port |  |
| `ControlLinePosition` | đã port | gộp vào `ControlPosition`, xem `XY_RESIZER_LINE_POSITIONS` |
| `ControlPosition` | đã port | `ControlPosition` |
| `ControlProps` | chưa port |  |
| `CoordinateExtent` | đã port | `CoordinateExtent` |
| `DefaultEdgeOptions` | chưa port |  |
| `DeleteElementsOptions` | chưa port |  |
| `DimensionChange` | đã port | `DimensionChange` |
| `Dimensions` | đã port | `Dimensions` |
| `Edge` | chưa port |  |
| `EdgeChange` | đã port | `EdgeChange` |
| `EdgeChangeset` | đã port | `EdgeChangeset` |
| `EdgeComponentProps` | chưa port |  |
| `EdgeComponentWithPathOptions` | chưa port |  |
| `EdgeLabelOptions` | chưa port |  |
| `EdgeLabelRendererProps` | chưa port |  |
| `EdgeMarker` | đã port | `EdgeMarker` |
| `EdgeMarkerType` | đã port | `EdgeMarkerType` |
| `EdgeMouseHandler` | chưa port |  |
| `EdgeProps` | chưa port |  |
| `EdgeTextProps` | chưa port |  |
| `EdgeToolbarProps` | chưa port |  |
| `EdgeTypes` | chưa port |  |
| `EdgeWrapperProps` | không áp dụng | Prop nội bộ của component React |
| `EdgesStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `FinalConnectionState` | chưa port |  |
| `FitBounds` | chưa port |  |
| `FitBoundsOptions` | chưa port |  |
| `FitView` | chưa port |  |
| `FitViewOptions` | chưa port |  |
| `FitViewParams` | chưa port |  |
| `GeneralHelpers` | chưa port |  |
| `GetBezierPathParams` | đã port | `GetBezierPathParams` |
| `GetMiniMapNodeAttribute` | chưa port |  |
| `GetSmoothStepPathParams` | đã port | `GetSmoothStepPathParams` |
| `GetStraightPathParams` | đã port | `GetStraightPathParams` |
| `HandleBounds` | đã port | `HandleBounds` |
| `HandleProps` | chưa port |  |
| `HandleType` | đã port | `HandleType` |
| `InternalNode` | chưa port |  |
| `IsValidConnection` | chưa port |  |
| `KeyCode` | chưa port |  |
| `MarkerType` | đã port | `MarkerType` |
| `MiniMapNodeProps` | chưa port |  |
| `MiniMapNodes` | chưa port |  |
| `MiniMapProps` | chưa port |  |
| `NoConnection` | chưa port |  |
| `Node` | chưa port |  |
| `NodeChange` | đã port | `NodeChange` |
| `NodeChangeset` | đã port | `NodeChangeset` |
| `NodeConnection` | đã port | `NodeConnection` |
| `NodeHandle` | đã port | `NodeHandle` |
| `NodeMouseHandler` | chưa port |  |
| `NodeOrigin` | đã port | `NodeOrigin` |
| `NodeProps` | chưa port |  |
| `NodeResizerProps` | chưa port |  |
| `NodeToolbarProps` | chưa port |  |
| `NodeTypes` | chưa port |  |
| `NodeWrapperProps` | không áp dụng | Prop nội bộ của component React |
| `NodesStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `OnBeforeDelete` | chưa port |  |
| `OnConnect` | chưa port |  |
| `OnConnectEnd` | chưa port |  |
| `OnConnectStart` | chưa port |  |
| `OnConnectStartParams` | chưa port |  |
| `OnDelete` | chưa port |  |
| `OnEdgesChange` | chưa port |  |
| `OnEdgesDelete` | chưa port |  |
| `OnError` | đã port | `OnError` |
| `OnInit` | chưa port |  |
| `OnMove` | chưa port |  |
| `OnMoveEnd` | chưa port |  |
| `OnMoveStart` | chưa port |  |
| `OnNodeDrag` | chưa port |  |
| `OnNodesChange` | chưa port |  |
| `OnNodesDelete` | chưa port |  |
| `OnReconnect` | chưa port |  |
| `OnResize` | chưa port |  |
| `OnResizeEnd` | chưa port |  |
| `OnResizeStart` | chưa port |  |
| `OnSelectionChangeFunc` | chưa port |  |
| `OnSelectionChangeParams` | chưa port |  |
| `OnSelectionDrag` | chưa port |  |
| `PanOnScrollMode` | đã port | `PanOnScrollMode` |
| `PanelPosition` | đã port | `PanelPosition` |
| `PanelProps` | chưa port |  |
| `Position` | đã port | `Position` |
| `PositionChange` | đã port | `PositionChange` |
| `ProOptions` | chưa port |  |
| `ReactFlowActions` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowInstance` | chưa port |  |
| `ReactFlowJsonObject` | chưa port |  |
| `ReactFlowProps` | chưa port |  |
| `ReactFlowState` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowStoreApi` | không áp dụng | Kiểu nội bộ của store zustand |
| `Rect` | đã port | `Rect` |
| `RemoveChange` | đã port | `RemoveChange` |
| `ReplaceChange` | đã port | `ReplaceChange` |
| `ResizeControlLineProps` | chưa port |  |
| `ResizeControlProps` | chưa port |  |
| `ResizeControlVariant` | đã port | `ResizeControlVariant` |
| `ResizeDragEvent` | không áp dụng | Bọc sự kiện của d3-drag |
| `ResizeParams` | đã port | `ResizeParams` |
| `ResizeParamsWithDirection` | đã port | `ResizeParams` và `[i8; 2]` |
| `SelectionChange` | đã port | `SelectionChange` |
| `SelectionDragHandler` | chưa port |  |
| `SelectionMode` | đã port | `SelectionMode` |
| `SelectionRect` | đã port | `SelectionRect` |
| `SelectionStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `SetCenter` | chưa port |  |
| `SetCenterOptions` | chưa port |  |
| `SetViewport` | chưa port |  |
| `ShouldResize` | đã port | closure của `XYResizer::drag` |
| `SimpleBezierEdgeProps` | chưa port |  |
| `SmoothStepEdgeProps` | chưa port |  |
| `SmoothStepPathOptions` | chưa port |  |
| `SnapGrid` | đã port | `SnapGrid` |
| `StepEdgeProps` | chưa port |  |
| `StraightEdgeProps` | chưa port |  |
| `Transform` | đã port | `Transform` |
| `UnselectNodesAndEdgesParams` | chưa port |  |
| `UseNodeConnectionsParams` | chưa port |  |
| `UseNodesInitializedOptions` | chưa port |  |
| `UseOnSelectionChangeOptions` | chưa port |  |
| `UseOnViewportChangeOptions` | chưa port |  |
| `Viewport` | đã port | `Viewport` |
| `ViewportHelperFunctionOptions` | chưa port |  |
| `ViewportHelperFunctions` | chưa port |  |
| `ViewportStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `XYPosition` | đã port | `XYPosition` |
| `XYZPosition` | chưa port |  |
| `ZIndexMode` | đã port | `ZIndexMode` |

## Prop của `ReactFlow`

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `nodes` | chưa port |  |
| `edges` | chưa port |  |
| `defaultNodes` | chưa port |  |
| `defaultEdges` | chưa port |  |
| `defaultEdgeOptions` | chưa port |  |
| `onNodeClick` | chưa port |  |
| `onNodeDoubleClick` | chưa port |  |
| `onNodeMouseEnter` | chưa port |  |
| `onNodeMouseMove` | chưa port |  |
| `onNodeMouseLeave` | chưa port |  |
| `onNodeContextMenu` | chưa port |  |
| `onNodeDragStart` | chưa port |  |
| `onNodeDrag` | chưa port |  |
| `onNodeDragStop` | chưa port |  |
| `onEdgeClick` | chưa port |  |
| `onEdgeContextMenu` | chưa port |  |
| `onEdgeMouseEnter` | chưa port |  |
| `onEdgeMouseMove` | chưa port |  |
| `onEdgeMouseLeave` | chưa port |  |
| `onEdgeDoubleClick` | chưa port |  |
| `onReconnect` | chưa port |  |
| `onReconnectStart` | chưa port |  |
| `onReconnectEnd` | chưa port |  |
| `onNodesChange` | chưa port |  |
| `onEdgesChange` | chưa port |  |
| `onNodesDelete` | chưa port |  |
| `onEdgesDelete` | chưa port |  |
| `onDelete` | chưa port |  |
| `onSelectionDragStart` | chưa port |  |
| `onSelectionDrag` | chưa port |  |
| `onSelectionDragStop` | chưa port |  |
| `onSelectionStart` | chưa port |  |
| `onSelectionEnd` | chưa port |  |
| `onSelectionContextMenu` | chưa port |  |
| `onConnect` | chưa port |  |
| `onConnectStart` | chưa port |  |
| `onConnectEnd` | chưa port |  |
| `onClickConnectStart` | chưa port |  |
| `onClickConnectEnd` | chưa port |  |
| `onInit` | chưa port |  |
| `onMove` | chưa port |  |
| `onMoveStart` | chưa port |  |
| `onMoveEnd` | chưa port |  |
| `onSelectionChange` | chưa port |  |
| `onPaneScroll` | chưa port |  |
| `onPaneClick` | chưa port |  |
| `onPaneContextMenu` | chưa port |  |
| `onPaneMouseEnter` | chưa port |  |
| `onPaneMouseMove` | chưa port |  |
| `onPaneMouseLeave` | chưa port |  |
| `paneDragThreshold` | chưa port |  |
| `onBeforeDelete` | chưa port |  |
| `nodeTypes` | chưa port |  |
| `edgeTypes` | chưa port |  |
| `connectionLineType` | chưa port |  |
| `connectionLineStyle` | chưa port |  |
| `connectionLineComponent` | chưa port |  |
| `connectionLineContainerStyle` | không áp dụng | Không có thẻ svg bao ngoài |
| `connectionMode` | chưa port |  |
| `deleteKeyCode` | chưa port |  |
| `selectionKeyCode` | chưa port |  |
| `selectionOnDrag` | chưa port |  |
| `selectionMode` | chưa port |  |
| `panActivationKeyCode` | chưa port |  |
| `multiSelectionKeyCode` | chưa port |  |
| `zoomActivationKeyCode` | chưa port |  |
| `snapToGrid` | chưa port |  |
| `snapGrid` | chưa port |  |
| `onlyRenderVisibleElements` | chưa port |  |
| `nodesDraggable` | chưa port |  |
| `autoPanOnNodeFocus` | chưa port |  |
| `nodesConnectable` | chưa port |  |
| `nodesFocusable` | chưa port |  |
| `nodeOrigin` | chưa port |  |
| `edgesFocusable` | chưa port |  |
| `edgesReconnectable` | chưa port |  |
| `elementsSelectable` | chưa port |  |
| `selectNodesOnDrag` | chưa port |  |
| `panOnDrag` | chưa port |  |
| `minZoom` | chưa port |  |
| `maxZoom` | chưa port |  |
| `viewport` | chưa port |  |
| `defaultViewport` | chưa port |  |
| `onViewportChange` | chưa port |  |
| `translateExtent` | chưa port |  |
| `preventScrolling` | không áp dụng | Không có trang web để cuộn |
| `nodeExtent` | chưa port |  |
| `defaultMarkerColor` | chưa port |  |
| `zoomOnScroll` | chưa port |  |
| `zoomOnPinch` | chưa port |  |
| `panOnScroll` | chưa port |  |
| `panOnScrollSpeed` | chưa port |  |
| `panOnScrollMode` | chưa port |  |
| `zoomOnDoubleClick` | chưa port |  |
| `reconnectRadius` | chưa port |  |
| `noDragClassName` | không áp dụng | gpui không có class CSS; phần tử con tự chặn sự kiện |
| `noWheelClassName` | không áp dụng | như trên |
| `noPanClassName` | không áp dụng | như trên |
| `fitView` | chưa port |  |
| `fitViewOptions` | chưa port |  |
| `connectOnClick` | chưa port |  |
| `attributionPosition` | chưa port |  |
| `proOptions` | chưa port |  |
| `elevateNodesOnSelect` | chưa port |  |
| `elevateEdgesOnSelect` | chưa port |  |
| `disableKeyboardA11y` | chưa port |  |
| `autoPanOnNodeDrag` | chưa port |  |
| `autoPanOnConnect` | chưa port |  |
| `autoPanOnSelection` | chưa port |  |
| `autoPanSpeed` | chưa port |  |
| `connectionRadius` | chưa port |  |
| `onError` | chưa port |  |
| `isValidConnection` | chưa port |  |
| `nodeDragThreshold` | chưa port |  |
| `connectionDragThreshold` | chưa port |  |
| `width` | chưa port |  |
| `height` | chưa port |  |
| `forceColorMode` | chưa port |  |
| `debug` | chưa port |  |
| `ariaLabelConfig` | chưa port |  |
| `zIndexMode` | chưa port |  |

## Phương thức của `ReactFlowInstance`

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `getNodes` | chưa port |  |
| `setNodes` | chưa port |  |
| `addNodes` | chưa port |  |
| `getNode` | chưa port |  |
| `getInternalNode` | chưa port |  |
| `getEdges` | chưa port |  |
| `setEdges` | chưa port |  |
| `addEdges` | chưa port |  |
| `getEdge` | chưa port |  |
| `toObject` | chưa port |  |
| `deleteElements` | chưa port |  |
| `getIntersectingNodes` | chưa port |  |
| `isNodeIntersecting` | chưa port |  |
| `updateNode` | chưa port |  |
| `updateNodeData` | chưa port |  |
| `changeParent` | chưa port |  |
| `updateEdge` | chưa port |  |
| `updateEdgeData` | chưa port |  |
| `getNodesBounds` | đã port | `get_nodes_bounds` |
| `getNodeConnections` | chưa port |  |
| `fitView` | chưa port |  |
| `zoomIn` | chưa port |  |
| `zoomOut` | chưa port |  |
| `zoomTo` | chưa port |  |
| `getZoom` | chưa port |  |
| `setViewport` | chưa port |  |
| `getViewport` | chưa port |  |
| `setCenter` | chưa port |  |
| `fitBounds` | chưa port |  |
| `screenToFlowPosition` | chưa port |  |
| `flowToScreenPosition` | chưa port |  |
| `viewportInitialized` | chưa port |  |
