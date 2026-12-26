# Đối chiếu API với React Flow

So với `@xyflow/react` 13.1.0, commit [`69efc8e`](https://github.com/xyflow/xyflow/tree/69efc8ec49fd8521326898377a568ece0870da7b).
Danh sách API lấy từ các export của `packages/react/src/index.ts`, nên không bỏ sót tên nào.

- **đã port**: có trong repo này và dùng được.
- **chưa port**: có nghĩa trong gpui nhưng chưa làm.
- **không áp dụng**: chỉ có nghĩa với React, DOM hoặc TypeScript.

| Nhóm | đã port | chưa port | không áp dụng |
|---|---|---|---|
| Component | 18 | 3 | 1 |
| Hook | 15 | 4 | 12 |
| Hàm tiện ích | 13 | 0 | 2 |
| Kiểu dữ liệu | 119 | 18 | 16 |
| Prop của `ReactFlow` | 87 | 25 | 9 |
| Phương thức của `ReactFlowInstance` | 32 | 0 | 0 |

## Component

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `Background` | đã port | `Background` |
| `BaseEdge` | đã port | `BaseEdge` |
| `BezierEdge` | đã port | `r#type`: `"default"` |
| `ControlButton` | đã port | `ControlButton` |
| `Controls` | đã port | `Controls` |
| `EdgeLabelRenderer` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5); hiện có `LayerPosition::EdgeLabels`, vẽ theo pixel màn hình |
| `EdgeText` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5) |
| `EdgeToolbar` | đã port | `EdgeToolbar`, đặt trong `layers`; luôn nằm trên node |
| `Handle` | đã port | `Handle` |
| `MiniMap` | đã port | `MiniMap` |
| `MiniMapNode` | đã port | `MiniMapNodeRenderer`, nhận `MiniMapNodeProps` |
| `NodeResizeControl` | đã port | `NodeResizeControl`, đặt trong `layers` và nhận id của node |
| `NodeResizer` | đã port | `NodeResizer`, đặt trong `layers` và nhận id của node |
| `NodeToolbar` | đã port | `NodeToolbar`, đặt trong `layers` và nhận id của node |
| `Panel` | đã port | `Panel` |
| `ReactFlow` | đã port | `ReactFlow` |
| `ReactFlowProvider` | không áp dụng | Chia sẻ `Entity` thay cho React context |
| `SimpleBezierEdge` | đã port | `r#type`: `"simplebezier"` |
| `SmoothStepEdge` | đã port | `r#type`: `"smoothstep"` |
| `StepEdge` | đã port | `r#type`: `"step"` |
| `StraightEdge` | đã port | `r#type`: `"straight"` |
| `ViewportPortal` | chưa port | hiện có `layers`, nhưng tọa độ theo pixel màn hình và không tự phóng to |

## Hook

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `experimental_useOnEdgesChangeMiddleware` | chưa port |  |
| `experimental_useOnNodesChangeMiddleware` | chưa port |  |
| `useConnection` | đã port | `flow.connection()` |
| `useConnectionStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useEdge` | đã port | `flow.edge_lookup()` |
| `useEdges` | đã port | `flow.edges()` |
| `useEdgesData` | đã port | `flow.edge_lookup()` |
| `useEdgesState` | không áp dụng | State nằm trong `Entity` của ứng dụng |
| `useEdgesStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useEqualSelector` | không áp dụng | Tối ưu re-render của React |
| `useInternalNode` | đã port | `flow.node_lookup()` |
| `useInternalNodes` | đã port | `flow.node_lookup()` |
| `useKeyPress` | không áp dụng | Dùng sự kiện phím và action của gpui |
| `useNode` | đã port | `flow.node_lookup()` |
| `useNodeConnections` | đã port | `flow.get_node_connections()` |
| `useNodeId` | đã port | `NodeProps::node` |
| `useNodes` | đã port | `flow.nodes()` |
| `useNodesData` | đã port | `flow.node_lookup()` |
| `useNodesInitialized` | chưa port |  |
| `useNodesState` | không áp dụng | State nằm trong `Entity` của ứng dụng |
| `useNodesStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useOnSelectionChange` | chưa port |  |
| `useOnViewportChange` | đã port | `FlowEvent::MoveStart`, `Move`, `MoveEnd` |
| `useOptionsStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useReactFlow` | đã port | phương thức của `Entity<ReactFlow>` |
| `useReactFlowStoreApi` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useSelectionStore` | không áp dụng | Đọc thẳng từ `Entity`, không cần hook selector |
| `useShallow` | không áp dụng | Tối ưu re-render của React |
| `useUpdateNodeInternals` | đã port | `flow.update_node_internals()` |
| `useViewport` | đã port | `flow.viewport()` |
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
| `getSimpleBezierPath` | đã port | `get_simple_bezier_path` |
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
| `BackgroundProps` | đã port | trường của `Background` |
| `BackgroundVariant` | đã port | `BackgroundVariant` |
| `BaseEdgeProps` | đã port | trường của `BaseEdge` |
| `BezierEdgeProps` | đã port | `EdgeProps` |
| `BezierPathOptions` | chưa port | Cạnh có sẵn dùng giá trị mặc định; loại cạnh riêng tự truyền được |
| `Box` | đã port | `BoundingBox` |
| `BuiltInEdge` | không áp dụng | Union kiểu của TypeScript |
| `BuiltInNode` | không áp dụng | Union kiểu của TypeScript |
| `ColorMode` | đã port | `FlowTheme::light()` và `dark()` |
| `Connection` | đã port | `Connection` |
| `ConnectionInProgress` | đã port | `ConnectionInProgress` |
| `ConnectionLineComponent` | chưa port |  |
| `ConnectionLineComponentProps` | chưa port |  |
| `ConnectionLineType` | đã port | `ConnectionLineType` |
| `ConnectionMode` | đã port | `ConnectionMode` |
| `ConnectionState` | đã port | `ConnectionState` |
| `ConnectionStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `ControlButtonProps` | đã port | trường của `ControlButton` |
| `ControlLinePosition` | đã port | gộp vào `ControlPosition`, xem `XY_RESIZER_LINE_POSITIONS` |
| `ControlPosition` | đã port | `ControlPosition` |
| `ControlProps` | đã port | trường của `Controls` |
| `CoordinateExtent` | đã port | `CoordinateExtent` |
| `DefaultEdgeOptions` | chưa port | [#7](https://github.com/alexnguyen03/gpui-flow/issues/7) |
| `DeleteElementsOptions` | đã port | tham số của `delete_elements` |
| `DimensionChange` | đã port | `DimensionChange` |
| `Dimensions` | đã port | `Dimensions` |
| `Edge` | đã port | `Edge` |
| `EdgeChange` | đã port | `EdgeChange` |
| `EdgeChangeset` | đã port | `EdgeChangeset` |
| `EdgeComponentProps` | đã port | `EdgeProps` |
| `EdgeComponentWithPathOptions` | không áp dụng | Kiểu hỗ trợ TypeScript |
| `EdgeLabelOptions` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5) |
| `EdgeLabelRendererProps` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5) |
| `EdgeMarker` | đã port | `EdgeMarker` |
| `EdgeMarkerType` | đã port | `EdgeMarkerType` |
| `EdgeMouseHandler` | đã port | `FlowEvent::Edge*` |
| `EdgeProps` | đã port | `EdgeProps` |
| `EdgeTextProps` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5) |
| `EdgeToolbarProps` | đã port | trường của `EdgeToolbar` |
| `EdgeTypes` | đã port | `EdgeTypes` |
| `EdgeWrapperProps` | không áp dụng | Prop nội bộ của component React |
| `EdgesStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `FinalConnectionState` | đã port | `FinalConnectionState` |
| `FitBounds` | đã port | `ReactFlow::fit_bounds` |
| `FitBoundsOptions` | đã port | tham số của `fit_bounds` |
| `FitView` | đã port | `ReactFlow::fit_view` |
| `FitViewOptions` | đã port | `FitViewOptionsBase` |
| `FitViewParams` | đã port | tham số của `fit_viewport` |
| `GeneralHelpers` | đã port | phương thức của `ReactFlow` |
| `GetBezierPathParams` | đã port | `GetBezierPathParams` |
| `GetMiniMapNodeAttribute` | đã port | `NodeColor` |
| `GetSmoothStepPathParams` | đã port | `GetSmoothStepPathParams` |
| `GetStraightPathParams` | đã port | `GetStraightPathParams` |
| `HandleBounds` | đã port | `HandleBounds` |
| `HandleProps` | đã port | trường của `Handle` |
| `HandleType` | đã port | `HandleType` |
| `InternalNode` | đã port | `InternalNodeBase` |
| `IsValidConnection` | đã port | `IsValidConnection` |
| `KeyCode` | đã port | `SharedString` hoặc `Modifiers` |
| `MarkerType` | đã port | `MarkerType` |
| `MiniMapNodeProps` | đã port | `MiniMapNodeProps` |
| `MiniMapNodes` | đã port | `MiniMapNodeRenderer` |
| `MiniMapProps` | đã port | trường của `MiniMap` |
| `NoConnection` | đã port | `Option::None` |
| `Node` | đã port | `Node` |
| `NodeChange` | đã port | `NodeChange` |
| `NodeChangeset` | đã port | `NodeChangeset` |
| `NodeConnection` | đã port | `NodeConnection` |
| `NodeHandle` | đã port | `NodeHandle` |
| `NodeMouseHandler` | đã port | `FlowEvent::Node*` |
| `NodeOrigin` | đã port | `NodeOrigin` |
| `NodeProps` | đã port | `NodeProps` |
| `NodeResizerProps` | đã port | trường của `NodeResizer` |
| `NodeToolbarProps` | đã port | trường của `NodeToolbar` |
| `NodeTypes` | đã port | `NodeTypes` |
| `NodeWrapperProps` | không áp dụng | Prop nội bộ của component React |
| `NodesStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `OnBeforeDelete` | chưa port | [#7](https://github.com/alexnguyen03/gpui-flow/issues/7) |
| `OnConnect` | đã port | `FlowEvent::Connect` |
| `OnConnectEnd` | đã port | `FlowEvent::ConnectEnd` |
| `OnConnectStart` | đã port | `FlowEvent::ConnectStart` |
| `OnConnectStartParams` | đã port | `HandleRef` |
| `OnDelete` | đã port | `FlowEvent::Delete` |
| `OnEdgesChange` | đã port | `FlowEvent::EdgesChange` |
| `OnEdgesDelete` | đã port | `FlowEvent::Delete` |
| `OnError` | đã port | `OnError` |
| `OnInit` | không áp dụng | `ReactFlow::new` trả về flow ngay |
| `OnMove` | đã port | `FlowEvent::Move` |
| `OnMoveEnd` | đã port | `FlowEvent::MoveEnd` |
| `OnMoveStart` | đã port | `FlowEvent::MoveStart` |
| `OnNodeDrag` | đã port | `FlowEvent::NodeDrag*` |
| `OnNodesChange` | đã port | `FlowEvent::NodesChange` |
| `OnNodesDelete` | đã port | `FlowEvent::Delete` |
| `OnReconnect` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `OnResize` | đã port | `OnResize` |
| `OnResizeEnd` | đã port | `OnResizeParams` |
| `OnResizeStart` | đã port | `OnResizeParams` |
| `OnSelectionChangeFunc` | chưa port |  |
| `OnSelectionChangeParams` | chưa port |  |
| `OnSelectionDrag` | đã port | `FlowEvent::SelectionDrag*` |
| `PanOnScrollMode` | đã port | `PanOnScrollMode` |
| `PanelPosition` | đã port | `PanelPosition` |
| `PanelProps` | đã port | trường của `Panel` |
| `Position` | đã port | `Position` |
| `PositionChange` | đã port | `PositionChange` |
| `ProOptions` | chưa port |  |
| `ReactFlowActions` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowInstance` | đã port | phương thức của `ReactFlow` |
| `ReactFlowJsonObject` | đã port | `nodes()`, `edges()` và `viewport()`, chưa có serde |
| `ReactFlowProps` | đã port | `ReactFlowProps` |
| `ReactFlowState` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `ReactFlowStoreApi` | không áp dụng | Kiểu nội bộ của store zustand |
| `Rect` | đã port | `Rect` |
| `RemoveChange` | đã port | `RemoveChange` |
| `ReplaceChange` | đã port | `ReplaceChange` |
| `ResizeControlLineProps` | đã port | trường của `NodeResizeControl` |
| `ResizeControlProps` | đã port | trường của `NodeResizeControl` |
| `ResizeControlVariant` | đã port | `ResizeControlVariant` |
| `ResizeDragEvent` | không áp dụng | Bọc sự kiện của d3-drag |
| `ResizeParams` | đã port | `ResizeParams` |
| `ResizeParamsWithDirection` | đã port | `ResizeParams` và `[i8; 2]` |
| `SelectionChange` | đã port | `SelectionChange` |
| `SelectionDragHandler` | đã port | `FlowEvent::SelectionDrag*` |
| `SelectionMode` | đã port | `SelectionMode` |
| `SelectionRect` | đã port | `SelectionRect` |
| `SelectionStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `SetCenter` | đã port | `ReactFlow::set_center` |
| `SetCenterOptions` | đã port | tham số của `set_center` |
| `SetViewport` | đã port | `ReactFlow::set_viewport` |
| `ShouldResize` | đã port | `ShouldResize` |
| `SimpleBezierEdgeProps` | đã port | `EdgeProps` |
| `SmoothStepEdgeProps` | đã port | `EdgeProps` |
| `SmoothStepPathOptions` | chưa port | Cạnh có sẵn dùng giá trị mặc định; loại cạnh riêng tự truyền được |
| `SnapGrid` | đã port | `SnapGrid` |
| `StepEdgeProps` | đã port | `EdgeProps` |
| `StraightEdgeProps` | đã port | `EdgeProps` |
| `Transform` | đã port | `Transform` |
| `UnselectNodesAndEdgesParams` | chưa port |  |
| `UseNodeConnectionsParams` | đã port | tham số của `get_node_connections` |
| `UseNodesInitializedOptions` | chưa port |  |
| `UseOnSelectionChangeOptions` | chưa port |  |
| `UseOnViewportChangeOptions` | đã port | `FlowEvent::Move*` |
| `Viewport` | đã port | `Viewport` |
| `ViewportHelperFunctionOptions` | đã port | `TransitionOptions` |
| `ViewportHelperFunctions` | đã port | phương thức của `ReactFlow` |
| `ViewportStore` | không áp dụng | Kiểu nội bộ của store zustand |
| `XYPosition` | đã port | `XYPosition` |
| `XYZPosition` | chưa port |  |
| `ZIndexMode` | đã port | `ZIndexMode` |

## Prop của `ReactFlow`

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `nodes` | đã port | `nodes` |
| `edges` | đã port | `edges` |
| `defaultNodes` | đã port | `default_nodes` |
| `defaultEdges` | đã port | `default_edges` |
| `defaultEdgeOptions` | chưa port | [#7](https://github.com/alexnguyen03/gpui-flow/issues/7) |
| `onNodeClick` | đã port | `FlowEvent::NodeClick` |
| `onNodeDoubleClick` | đã port | `FlowEvent::NodeDoubleClick` |
| `onNodeMouseEnter` | đã port | `FlowEvent::NodeMouseEnter` |
| `onNodeMouseMove` | chưa port |  |
| `onNodeMouseLeave` | đã port | `FlowEvent::NodeMouseLeave` |
| `onNodeContextMenu` | đã port | `FlowEvent::NodeContextMenu` |
| `onNodeDragStart` | đã port | `FlowEvent::NodeDragStart` |
| `onNodeDrag` | đã port | `FlowEvent::NodeDrag` |
| `onNodeDragStop` | đã port | `FlowEvent::NodeDragStop` |
| `onEdgeClick` | đã port | `FlowEvent::EdgeClick` |
| `onEdgeContextMenu` | đã port | `FlowEvent::EdgeContextMenu` |
| `onEdgeMouseEnter` | đã port | `FlowEvent::EdgeMouseEnter` |
| `onEdgeMouseMove` | chưa port |  |
| `onEdgeMouseLeave` | đã port | `FlowEvent::EdgeMouseLeave` |
| `onEdgeDoubleClick` | đã port | `FlowEvent::EdgeDoubleClick` |
| `onReconnect` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `onReconnectStart` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `onReconnectEnd` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `onNodesChange` | đã port | `FlowEvent::NodesChange` |
| `onEdgesChange` | đã port | `FlowEvent::EdgesChange` |
| `onNodesDelete` | đã port | `FlowEvent::Delete` |
| `onEdgesDelete` | đã port | `FlowEvent::Delete` |
| `onDelete` | đã port | `FlowEvent::Delete` |
| `onSelectionDragStart` | đã port | `FlowEvent::SelectionDragStart` |
| `onSelectionDrag` | đã port | `FlowEvent::SelectionDrag` |
| `onSelectionDragStop` | đã port | `FlowEvent::SelectionDragStop` |
| `onSelectionStart` | đã port | `FlowEvent::SelectionStart` |
| `onSelectionEnd` | đã port | `FlowEvent::SelectionEnd` |
| `onSelectionContextMenu` | đã port | `FlowEvent::SelectionContextMenu` |
| `onConnect` | đã port | `FlowEvent::Connect` |
| `onConnectStart` | đã port | `FlowEvent::ConnectStart` |
| `onConnectEnd` | đã port | `FlowEvent::ConnectEnd` |
| `onClickConnectStart` | đã port | `FlowEvent::ClickConnectStart` |
| `onClickConnectEnd` | đã port | `FlowEvent::ClickConnectEnd` |
| `onInit` | không áp dụng | `ReactFlow::new` trả về flow ngay |
| `onMove` | đã port | `FlowEvent::Move` |
| `onMoveStart` | đã port | `FlowEvent::MoveStart` |
| `onMoveEnd` | đã port | `FlowEvent::MoveEnd` |
| `onSelectionChange` | chưa port |  |
| `onPaneScroll` | chưa port |  |
| `onPaneClick` | đã port | `FlowEvent::PaneClick` |
| `onPaneContextMenu` | đã port | `FlowEvent::PaneContextMenu` |
| `onPaneMouseEnter` | chưa port |  |
| `onPaneMouseMove` | chưa port |  |
| `onPaneMouseLeave` | chưa port |  |
| `paneDragThreshold` | đã port | `pan_zoom.pane_drag_threshold` |
| `onBeforeDelete` | chưa port | [#7](https://github.com/alexnguyen03/gpui-flow/issues/7) |
| `nodeTypes` | đã port | `node_types` |
| `edgeTypes` | đã port | `edge_types` |
| `connectionLineType` | đã port | `connection_line_type` |
| `connectionLineStyle` | đã port | `FlowTheme::connection_line`, chỉ có màu |
| `connectionLineComponent` | chưa port |  |
| `connectionLineContainerStyle` | không áp dụng | Không có thẻ svg bao ngoài |
| `connectionMode` | đã port | `connection_mode` |
| `deleteKeyCode` | đã port | `delete_key` |
| `selectionKeyCode` | đã port | `selection_key` |
| `selectionOnDrag` | đã port | `selection_on_drag` |
| `selectionMode` | đã port | `selection_mode` |
| `panActivationKeyCode` | đã port | `pan_activation_key` |
| `multiSelectionKeyCode` | đã port | `multi_selection_key` |
| `zoomActivationKeyCode` | đã port | `zoom_activation_key` |
| `snapToGrid` | đã port | `snap_to_grid` |
| `snapGrid` | đã port | `snap_grid` |
| `onlyRenderVisibleElements` | đã port | `only_render_visible_elements` |
| `nodesDraggable` | đã port | `nodes_draggable` |
| `autoPanOnNodeFocus` | chưa port |  |
| `nodesConnectable` | đã port | `nodes_connectable` |
| `nodesFocusable` | chưa port |  |
| `nodeOrigin` | đã port | `node_origin` |
| `edgesFocusable` | chưa port |  |
| `edgesReconnectable` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `elementsSelectable` | đã port | `elements_selectable` |
| `selectNodesOnDrag` | đã port | `select_nodes_on_drag` |
| `panOnDrag` | đã port | `pan_zoom.pan_on_drag` |
| `minZoom` | đã port | `min_zoom` |
| `maxZoom` | đã port | `max_zoom` |
| `viewport` | chưa port | [#8](https://github.com/alexnguyen03/gpui-flow/issues/8) |
| `defaultViewport` | đã port | `default_viewport` |
| `onViewportChange` | chưa port | [#8](https://github.com/alexnguyen03/gpui-flow/issues/8) |
| `translateExtent` | đã port | `translate_extent` |
| `preventScrolling` | không áp dụng | Không có trang web để cuộn |
| `nodeExtent` | đã port | `node_extent` |
| `defaultMarkerColor` | chưa port | [#5](https://github.com/alexnguyen03/gpui-flow/issues/5) |
| `zoomOnScroll` | đã port | `pan_zoom.zoom_on_scroll` |
| `zoomOnPinch` | đã port | `pan_zoom.zoom_on_pinch` |
| `panOnScroll` | đã port | `pan_zoom.pan_on_scroll` |
| `panOnScrollSpeed` | đã port | `pan_zoom.pan_on_scroll_speed` |
| `panOnScrollMode` | đã port | `pan_zoom.pan_on_scroll_mode` |
| `zoomOnDoubleClick` | đã port | `pan_zoom.zoom_on_double_click` |
| `reconnectRadius` | chưa port | [#6](https://github.com/alexnguyen03/gpui-flow/issues/6) |
| `noDragClassName` | không áp dụng | gpui không có class CSS; phần tử con tự chặn sự kiện |
| `noWheelClassName` | không áp dụng | như trên |
| `noPanClassName` | không áp dụng | như trên |
| `fitView` | đã port | `fit_view` |
| `fitViewOptions` | đã port | `fit_view_options` |
| `connectOnClick` | đã port | `connect_on_click` |
| `attributionPosition` | chưa port |  |
| `proOptions` | chưa port |  |
| `elevateNodesOnSelect` | đã port | `elevate_nodes_on_select` |
| `elevateEdgesOnSelect` | đã port | `elevate_edges_on_select` |
| `disableKeyboardA11y` | đã port | `disable_keyboard_a11y` |
| `autoPanOnNodeDrag` | đã port | `auto_pan_on_node_drag` |
| `autoPanOnConnect` | đã port | `auto_pan_on_connect` |
| `autoPanOnSelection` | đã port | `auto_pan_on_selection` |
| `autoPanSpeed` | đã port | `auto_pan_speed` |
| `connectionRadius` | đã port | `connection_radius` |
| `onError` | chưa port |  |
| `isValidConnection` | đã port | `is_valid_connection` |
| `nodeDragThreshold` | đã port | `node_drag_threshold` |
| `connectionDragThreshold` | đã port | `connection_drag_threshold` |
| `width` | không áp dụng | Kích thước theo phần tử cha trong gpui |
| `height` | không áp dụng | như trên |
| `forceColorMode` | đã port | `theme`, `FlowTheme::light()` và `dark()` |
| `debug` | không áp dụng | Dùng crate `log` |
| `ariaLabelConfig` | chưa port |  |
| `zIndexMode` | đã port | `z_index_mode` |

## Phương thức của `ReactFlowInstance`

| API gốc | Trạng thái | Rust / ghi chú |
|---|---|---|
| `getNodes` | đã port | `nodes()` |
| `setNodes` | đã port | `set_nodes()` |
| `addNodes` | đã port | `add_nodes()` |
| `getNode` | đã port | `node_lookup()` |
| `getInternalNode` | đã port | `node_lookup()` |
| `getEdges` | đã port | `edges()` |
| `setEdges` | đã port | `set_edges()` |
| `addEdges` | đã port | `add_edges()` |
| `getEdge` | đã port | `edge_lookup()` |
| `toObject` | đã port | `nodes()`, `edges()` và `viewport()` |
| `deleteElements` | đã port | `delete_elements()` |
| `getIntersectingNodes` | đã port | `get_intersecting_nodes()` |
| `isNodeIntersecting` | đã port | `is_node_intersecting()` |
| `updateNode` | đã port | `update_node()` |
| `updateNodeData` | đã port | `update_node_data()` |
| `changeParent` | đã port | `change_parent()` |
| `updateEdge` | đã port | `update_edge()` |
| `updateEdgeData` | đã port | `update_edge_data()` |
| `getNodesBounds` | đã port | `get_nodes_bounds` |
| `getNodeConnections` | đã port | `get_node_connections()` |
| `fitView` | đã port | `fit_view()` |
| `zoomIn` | đã port | `zoom_in()` |
| `zoomOut` | đã port | `zoom_out()` |
| `zoomTo` | đã port | `zoom_to()` |
| `getZoom` | đã port | `viewport().zoom` |
| `setViewport` | đã port | `set_viewport()` |
| `getViewport` | đã port | `viewport()` |
| `setCenter` | đã port | `set_center()` |
| `fitBounds` | đã port | `fit_bounds()` |
| `screenToFlowPosition` | đã port | `screen_to_flow_position()` |
| `flowToScreenPosition` | đã port | `flow_to_screen_position()` |
| `viewportInitialized` | đã port | `dimensions()` khác 0 |
