# Functions without a window

These work on nodes and edges alone. They are in `gpui-flow-core`, which `gpui_flow` exports whole; a program without a user interface can depend on that crate only. Without gpui, `Node` and `Edge` are called `NodeBase` and `EdgeBase` there.

- [Edge paths](#edge-paths)
- [Graph queries](#graph-queries)
- [Adding and moving edges](#adding-and-moving-edges)
- [Geometry](#geometry)
- [Building blocks](#building-blocks)

## Edge paths

| Function | Path |
|---|---|
| `get_edge_path(type, position)` | Any of the built-in ones, from the `EdgePosition` that renderers get |
| `get_bezier_path(params)` | With `curvature` |
| `get_simple_bezier_path(position)` | |
| `get_smooth_step_path(params)` | With `border_radius`, `offset`, `step_position`, `center_x`, `center_y` |
| `get_straight_path(params)` | |

Each returns an `EdgePath`: the `path`, the place for a label in `label_x` and `label_y`, and its distance to the source in `offset_x` and `offset_y`.

```rust
use gpui_flow::*;

let path = get_smooth_step_path(GetSmoothStepPathParams {
    source_x: 0.0,
    source_y: 0.0,
    source_position: Position::Bottom,
    target_x: 0.0,
    target_y: 100.0,
    target_position: Position::Top,
    ..GetSmoothStepPathParams::default()
});
assert_eq!((path.label_x, path.label_y), (0.0, 50.0));

// an SVG path
let line = get_straight_path(GetStraightPathParams {
    source_x: 0.0,
    source_y: 0.0,
    target_x: 30.0,
    target_y: 40.0,
});
assert_eq!(line.path.to_string(), "M0,0 L30,40");

// a path is a list of commands that can be changed
let lower = line.path.map(|at| XYPosition::new(at.x, at.y + 10.0));
assert_eq!(lower.to_string(), "M0,10 L30,50");
```

`get_edge_center` and `get_bezier_edge_center` give the middle of an edge.

## Graph queries

```rust
use std::sync::Arc;

use gpui_flow::*;

let nodes: Vec<Arc<Node<()>>> = ["a", "b", "c"]
    .map(|id| Arc::new(Node::new(id, XYPosition::default(), ())))
    .into();
let edges: Vec<Arc<Edge>> = vec![
    Arc::new(Edge::new("a-b", "a", "b")),
    Arc::new(Edge::new("b-c", "b", "c")),
];
let ids = |nodes: Vec<Arc<Node<()>>>| -> Vec<String> {
    nodes.iter().map(|node| node.id.clone()).collect()
};

assert_eq!(ids(get_outgoers("a", &nodes, &edges)), ["b"]);
assert_eq!(ids(get_incomers("c", &nodes, &edges)), ["b"]);
assert_eq!(get_connected_edges(&nodes[..1], &edges).len(), 1);
```

`get_elements_to_remove` gives what deleting some ids would delete, with children and connected edges.

## Adding and moving edges

```rust
use gpui_flow::*;

let edges = add_edge(Edge::<()>::new("1", "a", "b"), &[], AddEdgeOptions::default());

// a connection gets an id made of its ends
let connection = Connection {
    source: "b".into(),
    target: "c".into(),
    source_handle: None,
    target_handle: None,
};
let edges = add_edge(connection.clone(), &edges, AddEdgeOptions::default());
assert_eq!(edges[1].id, get_edge_id(&connection));

// the same two handles are not connected twice
assert_eq!(add_edge(connection, &edges, AddEdgeOptions::default()).len(), 2);

// the first edge now goes to d
let to_d = Connection { source: "a".into(), target: "d".into(), source_handle: None, target_handle: None };
let options = ReconnectEdgeOptions { should_replace_id: false, ..ReconnectEdgeOptions::default() };
let edges = reconnect_edge(&edges[0].clone(), to_d, &edges, options);
let moved = edges.iter().find(|edge| edge.id == "1").unwrap();
assert_eq!(moved.target, "d");
```

Both options have `get_edge_id` for ids of your own and `on_error`.

## Geometry

| Function | |
|---|---|
| `get_nodes_bounds(nodes, origin, lookup)` | The box around nodes. With a `lookup` also for ids and child nodes |
| `get_viewport_for_bounds(bounds, width, height, min_zoom, max_zoom, padding)` | The viewport that shows a box, e.g. to export an image |
| `get_nodes_inside(lookup, rect, transform, partially, exclude_non_selectable)` | Nodes in a part of the pane |
| `get_overlapping_area`, `get_bounds_of_rects`, `rect_to_box`, `box_to_rect` | Rectangles |
| `snap_position(position, grid)` | The nearest point of a grid |
| `clamp`, `clamp_position(position, extent, size)` | Keeps a value or a node inside |
| `point_to_renderer_point`, `renderer_point_to_point` | Pane pixels to flow units and back |
| `node_to_rect`, `get_node_dimensions`, `node_has_dimensions` | Of one node |

```rust
use gpui_flow::*;

let box_around = Rect { x: 0.0, y: 0.0, width: 400.0, height: 200.0 };
let padding = Padding::All(PaddingWithUnit::Px(0.0));
let viewport = get_viewport_for_bounds(box_around, 800.0, 400.0, 0.5, 4.0, padding);
assert_eq!(viewport, Viewport { x: 0.0, y: 0.0, zoom: 2.0 });

assert_eq!(snap_position(XYPosition::new(12.0, 18.0), [10.0, 10.0]), XYPosition::new(10.0, 20.0));
```

## Building blocks

`Flow` is made of these. An app needs them only for a view or a gesture of its own; `cargo doc -p gpui-flow-core --open` describes each.

| For | |
|---|---|
| Changes | `NodeChangeset`, `EdgeChangeset`, `apply_node_changes`, `apply_edge_changes`, see [Changes](state.md#changes) |
| Lookups | `adopt_user_nodes`, `update_connection_lookup`, `update_node_internals`, `update_absolute_positions`, `handle_expand_parent`, `change_parent_node` |
| Pan and zoom | `PanZoom`, `wheel_delta`, `calc_auto_pan`, `fit_viewport` |
| Dragging | `NodeDrag`, `get_drag_items`, `move_selected_nodes`, `calculate_node_position` |
| Handles | `get_closest_handle`, `get_handle`, `handle_at`, `is_valid_handle`, `get_handle_position`, `get_edge_position` |
| Resizing | `XYResizer`, `get_dimensions_after_resize`, `get_resize_node_changes` |
| Minimap | `MiniMapView`, `minimap_pan` |
| Toolbars | `get_node_toolbar_placement`, `get_edge_toolbar_placement` |
| Keys | `KeyMatcher`, `parse_key_combination` |
| Stacking | `get_elevated_edge_z_index`, `is_edge_visible` |
