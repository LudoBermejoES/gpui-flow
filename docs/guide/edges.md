# Edges

- [Fields](#fields)
- [Types](#types)
- [Line](#line)
- [Labels](#labels)
- [Markers](#markers)
- [Defaults for all edges](#defaults-for-all-edges)
- [Custom edges](#custom-edges)

## Fields

`Edge::new(id, source, target)` connects two nodes by id.

| Field | Meaning | If `None` |
|---|---|---|
| `id`, `source`, `target` | | |
| `source_handle`, `target_handle` | Id of the handle, needed if the node has several of that type | the first one |
| `r#type` | See [Types](#types) | `"default"` |
| `data` | Yours, of type `E` | |
| `animated` | Moving dashes | still |
| `hidden`, `selected` | | |
| `selectable`, `focusable` | Win over `elements_selectable`, `edges_focusable` of the flow | the flow decides |
| `deletable` | `Some(false)` survives the delete key, and the deletion of its nodes cannot remove it | deletable |
| `reconnectable` | `Reconnectable::Both`, `Neither` or `Only(HandleType)`, see [Reconnecting](connections.md#moving-the-end-of-an-edge) | `edges_reconnectable` of the flow |
| `style` | See [Line](#line) | the theme |
| `path_options` | `curvature`, `offset`, `border_radius`, `step_position` | |
| `interaction_width` | Width of the area that takes clicks, in flow units | 20 |
| `label`, `label_style`, `label_show_bg`, `label_bg_style`, `label_bg_padding`, `label_bg_border_radius` | See [Labels](#labels) | |
| `marker_start`, `marker_end` | See [Markers](#markers) | none |
| `z_index` | See [Stacking](sub-flows.md#what-is-above-what) | 0 |
| `aria_label`, `aria_role` | See [Accessibility](accessibility.md) | |
| `extra` | With `serde`: fields of the JSON that gpui-flow does not know | |

## Types

| `r#type` | Path | `path_options` it uses |
|---|---|---|
| `default` | Bezier curve | `curvature` (0.25) |
| `simplebezier` | Bezier curve with its control points halfway | |
| `smoothstep` | Right angles with round corners | `offset` (20), `border_radius` (5), `step_position` (0.5) |
| `step` | Right angles | `offset` |
| `straight` | A line | |

```rust
use gpui_flow::*;

fn detour() -> Edge {
    Edge {
        r#type: Some("smoothstep".into()),
        path_options: Some(PathOptions {
            border_radius: Some(12.0),
            offset: Some(40.0),
            // the bend is nearer to the source
            step_position: Some(0.25),
            ..PathOptions::default()
        }),
        ..Edge::new("a-b", "a", "b")
    }
}
```

An unknown type is drawn as `default` and reported as error 011. An edge to a handle that does not exist is not drawn, and reported as error 008.

## Line

```rust
use gpui::{LineCap, rgb};
use gpui_flow::*;

fn dotted() -> Edge {
    Edge {
        animated: Some(true),
        style: Some(EdgeStyle {
            stroke: Some(rgb(0x16a34a).into()),
            stroke_width: Some(3.0),
            // dash, gap, dash, gap, ...
            stroke_dasharray: Some(vec![0.1, 7.0]),
            stroke_linecap: Some(LineCap::Round),
        }),
        ..Edge::new("a-b", "a", "b")
    }
}
```

`stroke` also wins over the color of a selected edge. Leave it out to keep `edge` and `edge_selected` of the theme.

## Labels

```rust
use gpui::{StyleRefinement, Styled, rgb};
use gpui_flow::*;

fn labelled() -> Edge {
    Edge {
        label: Some("on error".into()),
        label_style: Some(StyleRefinement::default().text_color(rgb(0xffffff))),
        label_bg_style: Some(StyleRefinement::default().bg(rgb(0xdc2626))),
        label_bg_padding: Some([8.0, 4.0]),
        label_bg_border_radius: Some(6.0),
        ..Edge::new("a-b", "a", "b")
    }
}
```

`label_show_bg: Some(false)` leaves the background out. A click on the background is a click on the edge. For buttons or any other element on an edge, use a [custom edge](#custom-edges) or an [`EdgeToolbar`](components.md#edgetoolbar).

## Markers

```rust
use gpui_flow::*;

fn arrow() -> Edge {
    Edge {
        marker_end: Some(EdgeMarkerType::Marker(EdgeMarker {
            color: Some("#ff0072".into()),
            width: Some(20.0),
            height: Some(20.0),
            ..EdgeMarker::new(MarkerType::ArrowClosed)
        })),
        ..Edge::new("a-b", "a", "b")
    }
}
```

`MarkerType` is `Arrow` (open) or `ArrowClosed`.

| Field of `EdgeMarker` | Meaning | If `None` |
|---|---|---|
| `color` | A hex color | `default_marker_color` of the flow, else the color of the edge |
| `width`, `height` | | 12.5 |
| `marker_units` | `"strokeWidth"`: the size grows with the width of the edge. `"userSpaceOnUse"`: it does not | `strokeWidth` |
| `orient` | `"auto-start-reverse"`, `"auto"` or degrees | `auto-start-reverse` |
| `stroke_width` | Of the outline | |

Your own markers go into `markers` of the flow, by id. The path is in flow units: the edge ends at 0, 0 and comes from the left.

```rust
use std::{collections::HashMap, rc::Rc};

use gpui::SharedString;
use gpui_flow::*;

fn diamond() -> Path {
    let at = XYPosition::new;
    Path(vec![
        PathCommand::MoveTo(at(0.0, 0.0)),
        PathCommand::LineTo(at(-9.0, -6.0)),
        PathCommand::LineTo(at(-18.0, 0.0)),
        PathCommand::LineTo(at(-9.0, 6.0)),
        PathCommand::LineTo(at(0.0, 0.0)),
    ])
}

fn props() -> FlowProps<SharedString> {
    let hollow = CustomMarker {
        fill: MarkerPaint::None,
        stroke: MarkerPaint::Edge,
        stroke_width: 2.0,
        ..CustomMarker::new(diamond())
    };
    FlowProps {
        markers: Rc::new(HashMap::from([
            // filled with the color of the edge
            ("diamond".to_string(), CustomMarker::new(diamond())),
            ("hollow".to_string(), hollow),
        ])),
        default_edges: Some(vec![Edge {
            marker_end: Some(EdgeMarkerType::Custom("diamond".into())),
            ..Edge::new("a-b", "a", "b")
        }]),
        ..FlowProps::default()
    }
}
```

## Defaults for all edges

`default_edge_options` has the same fields as an edge and fills in what an edge leaves out. Edges drawn by the user get it too.

```rust
use gpui::SharedString;
use gpui_flow::*;

fn props() -> FlowProps<SharedString> {
    FlowProps {
        default_edge_options: Some(DefaultEdgeOptions {
            r#type: Some("smoothstep".into()),
            marker_end: Some(EdgeMarkerType::Marker(EdgeMarker::new(MarkerType::ArrowClosed))),
            ..DefaultEdgeOptions::default()
        }),
        ..FlowProps::default()
    }
}
```

`data` and `deletable` only get into new edges.

## Custom edges

A renderer returns a `BaseEdge`: a path and how to draw it. Register it in `edge_types`. `BaseEdge::from_edge` passes on the style, markers and label of the edge; `BaseEdge::new` starts without them.

```rust
use std::rc::Rc;

use gpui::{App, SharedString, Window, div, prelude::*, rgb};
use gpui_flow::*;

/// A curve with a button that deletes it. It is thicker while the pointer is over it.
fn button_edge(props: &EdgeProps<()>, flow: &Flow<SharedString>) -> BaseEdge {
    let id = props.edge.id.clone();
    let hovered = flow.hovered() == Some(&Target::Edge(id.clone()));
    let path = get_edge_path(ConnectionLineType::Bezier, props.position);
    let (x, y) = (path.label_x, path.label_y);
    let button = move |_: &mut Window, _: &mut App| {
        div()
            .id("delete")
            .occlude()
            .px_2()
            .rounded_full()
            .bg(rgb(0xffcc00))
            .text_xs()
            .cursor_pointer()
            .child("×")
    };
    BaseEdge {
        stroke_width: if hovered { 3.0 } else { 1.0 },
        label_renderers: vec![EdgeLabelRenderer::new(x, y, button)],
        ..BaseEdge::from_edge(&props.edge, path)
    }
}

fn props() -> FlowProps<SharedString> {
    FlowProps {
        edge_types: [("button".to_string(), Rc::new(button_edge) as _)].into(),
        // a selected edge would be painted above its button
        elevate_edges_on_select: false,
        ..FlowProps::default()
    }
}
```

To act on a click, capture a weak handle to the entity that owns the flow, see [Buttons on edges](recipes.md#buttons-on-edges).

`EdgeProps` has `edge`, `position` (both ends and their sides), `selected`, `selectable` and `deletable`.

| Field of `BaseEdge` | |
|---|---|
| `path` | An `EdgePath`, from a [path function](functions.md#edge-paths) or your own `PathCommand`s |
| `color`, `stroke_width`, `stroke_dasharray`, `stroke_linecap` | The line. `with_style(&EdgeStyle)` sets them at once |
| `interaction_width` | Width of the area that takes clicks |
| `marker_start`, `marker_end` | |
| `label` | An `EdgeText`: `EdgeText::new(x, y, text)` or `EdgeText::from_edge(&edge, &path)` |
| `label_renderers` | Any elements, centered at a flow position, above the edges and below the nodes |
| `painter` | Paints the line instead of the flow |

An `EdgePainter` can draw the path several times, or anything else. Clicks still follow `path`.

```rust
use gpui::{SharedString, rgb};
use gpui_flow::*;

/// Two lines side by side.
fn double_edge(props: &EdgeProps<()>, _: &Flow<SharedString>) -> BaseEdge {
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    let line = |color, width| EdgeStyle {
        stroke: Some(rgb(color).into()),
        stroke_width: Some(width),
        ..EdgeStyle::default()
    };
    BaseEdge {
        painter: Some(EdgePainter::new(move |props, window, _| {
            props.paint_path(props.path, line(0xf472b6, 6.0), window);
            props.paint_path(props.path, line(0xffffff, 3.0), window);
        })),
        ..BaseEdge::from_edge(&props.edge, path)
    }
}
```

In a painter, `props.style` is the line as the flow would paint it, and `props.to_window(position)` converts flow positions for the painting methods of gpui's `Window`.

`flow.base_edge(&edge)` gives the finished path and style of any edge, for example to export it: `base.path.path.to_string()` is an SVG path.
