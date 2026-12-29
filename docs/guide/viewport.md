# Viewport

- [What moves it](#what-moves-it)
- [Limits](#limits)
- [Fitting nodes into the view](#fitting-nodes-into-the-view)
- [Moving it from code](#moving-it-from-code)
- [Coordinates](#coordinates)
- [Events](#events)
- [Controlled viewport](#controlled-viewport)

`Viewport { x, y, zoom }` says where the flow position 0, 0 is in the pane, in pixels, and how large a flow unit is. Read it with `flow.viewport()`, and the size of the pane with `flow.dimensions()`. `default_viewport` is the one at the start.

## What moves it

The gestures are in `FlowProps::pan_zoom`:

| Field of `PanZoomOptions` | Default | |
|---|---|---|
| `pan_on_drag` | `Enabled(true)`: left and middle button | `Enabled(false)`, or `Buttons(vec![1, 2])`: 0 left, 1 middle, 2 right |
| `pan_on_scroll` | `false` | The wheel pans instead of zooming |
| `pan_on_scroll_mode` | `Free` | `Vertical` or `Horizontal` |
| `pan_on_scroll_speed` | 0.5 | |
| `zoom_on_scroll` | `true` | |
| `zoom_on_pinch` | `true` | Trackpad pinch, and the wheel with Ctrl |
| `zoom_on_double_click` | `true` | With Shift it zooms out |
| `pane_drag_threshold` | 1 | Pixels before a press on the pane is a drag |
| `prevent_scrolling` | `true` | `false` leaves a wheel that would zoom to what the flow is in, e.g. a scrolling page |

While `pan_activation_key_code` (Space) is down, any drag and the wheel pan. While `zoom_activation_key_code` (Cmd on macOS, else Ctrl) is down, the wheel zooms.

As in design tools: the wheel pans, a pinch zooms, a drag selects.

```rust
use gpui::SharedString;
use gpui_flow::*;

fn props() -> FlowProps<SharedString> {
    FlowProps {
        pan_zoom: PanZoomOptions {
            pan_on_scroll: true,
            // the middle and the right button still pan
            pan_on_drag: PanOnDrag::Buttons(vec![1, 2]),
            ..PanZoomOptions::default()
        },
        selection_on_drag: true,
        selection_mode: SelectionMode::Partial,
        ..FlowProps::default()
    }
}
```

## Limits

- `min_zoom` (0.5) and `max_zoom` (2.0).
- `translate_extent`: the area, `[[left, top], [right, bottom]]` in flow units, that the view cannot leave. `INFINITE_EXTENT` by default.

`set_viewport` ignores both, `set_viewport_constrained` applies `translate_extent`.

## Fitting nodes into the view

`fit_view: true` fits all nodes once at the start, with `fit_view_options` and `fit_view_transition`. Later, call `fit_view`:

```rust
use std::time::Duration;

use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn show(flow: &Entity<Flow<SharedString>>, ids: Vec<String>, cx: &mut App) {
    let options = FitViewOptionsBase {
        nodes: Some(ids),
        padding: Some(Padding::All(PaddingWithUnit::Px(40.0))),
        max_zoom: Some(1.0),
        ..FitViewOptionsBase::default()
    };
    let animation = TransitionOptions::duration(Duration::from_millis(300));
    flow.update(cx, |flow, cx| flow.fit_view(options, animation, cx).detach());
}
```

| Field of `FitViewOptionsBase` | |
|---|---|
| `nodes` | Ids of the nodes to fit, `None` for all |
| `padding` | `Padding::All(..)`, or `Padding::Sides(PaddingSides { .. })` with `top`, `right`, `bottom`, `left`, or `x` and `y`. In `Px` or `Percent` of the pane |
| `min_zoom`, `max_zoom` | Instead of those of the flow |
| `include_hidden_nodes` | |

The fit happens with the next frame, after new nodes are measured, so it can follow `add_nodes` directly.

## Moving it from code

| Method | |
|---|---|
| `set_viewport(viewport, options, cx)` | |
| `set_center(position, zoom, options, cx)` | Centers a flow position. `zoom: None` is `max_zoom` |
| `fit_view(fit, options, cx)`, `fit_bounds(rect, padding, options, cx)` | Nodes, or any area |
| `zoom_in`, `zoom_out`, `zoom_by(factor, ..)`, `zoom_to(zoom, ..)` | Around the center of the pane |
| `pan_by(delta, cx)` | In pixels, at once. Returns whether it moved |
| `set_viewport_constrained(viewport, cx)` | At once, inside `translate_extent` |

`TransitionOptions` has the `duration` (zero by default), an `ease` function (cubic in and out by default) and `interpolate`: `Smooth`, which zooms out on long ways, or `Linear`.

Except for the last two, they return a `Task<bool>`: `true` when the target is reached, `false` if something interrupted it, or if the pane has no size yet. **Dropping the task is a compiler warning, so call `.detach()`** or wait for it:

```rust
use std::time::Duration;

use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn tour(flow: &Entity<Flow<SharedString>>, stops: Vec<XYPosition>, cx: &mut App) {
    let flow = flow.downgrade();
    cx.spawn(async move |cx| {
        for stop in stops {
            let options = TransitionOptions {
                ease: Some(|t| t),
                ..TransitionOptions::duration(Duration::from_millis(600))
            };
            let Ok(arrived) =
                flow.update(cx, |flow, cx| flow.set_center(stop, Some(1.0), options, cx))
            else {
                return;
            };
            // the user took over
            if !arrived.await {
                return;
            }
        }
    })
    .detach();
}
```

## Coordinates

```rust
use gpui::{Pixels, Point, SharedString};
use gpui_flow::*;

fn examples(flow: &Flow<SharedString>, mouse: Point<Pixels>) {
    // a window position, e.g. of a mouse event, as a flow position
    let at = flow.screen_to_flow_position(mouse);
    // without the snap grid that the flow may have
    let options = SnapOptions { snap_to_grid: Some(false), ..SnapOptions::default() };
    let exact = flow.screen_to_flow_position_with(mouse, options);
    // and back
    let in_window = flow.flow_to_screen_position(exact);
    println!("{at:?} {in_window:?}");
}
```

`flow.target_at(position)` says what is at a position relative to the pane, in pixels: `Target::Pane`, `Node`, `Edge`, `EdgeAnchor`, `Handle` or `NodesSelection`. `flow.hovered()` is the same for the pointer.

## Events

`MoveStart`, `Move` and `MoveEnd` for gestures and animations, `ViewportChange` for every new viewport. Each has the `Viewport`.

## Controlled viewport

Set `FlowProps::viewport` and the flow shows only that one. Pan, zoom and `fit_view` report what they ask for with `ViewportChange`; write it back **while handling the event**, unchanged, limited, or not at all.

```rust
use gpui::{App, AppContext, Context, Entity, SharedString};
use gpui_flow::*;

/// Moves only up and down.
fn flow<T: 'static>(cx: &mut Context<T>) -> Entity<Flow<SharedString>> {
    let props = FlowProps {
        default_nodes: Some(Vec::new()),
        default_edges: Some(Vec::new()),
        viewport: Some(Viewport::default()),
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| Flow::new(props, cx));
    cx.subscribe(&flow, |_, flow, event, cx| {
        if let FlowEvent::ViewportChange(viewport) = event {
            flow.update(cx, |flow, cx| {
                flow.props.viewport = Some(Viewport { x: 0.0, ..*viewport });
                cx.notify();
            });
        }
    })
    .detach();
    flow
}
```
