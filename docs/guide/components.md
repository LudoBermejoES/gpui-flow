# Components

- [Layers](#layers)
- [Background](#background)
- [Controls](#controls)
- [MiniMap](#minimap)
- [Panel](#panel)
- [NodeToolbar](#nodetoolbar)
- [EdgeToolbar](#edgetoolbar)
- [NodeResizer](#noderesizer)
- [NodeResizeControl](#noderesizecontrol)
- [ViewportPortal](#viewportportal)
- [Your own layer](#your-own-layer)
- [Attribution](#attribution)

## Layers

Everything around the nodes is a layer: a function in `FlowProps::layers` that gets the flow and returns an element covering the pane.

| `LayerPosition` | Painted |
|---|---|
| `Background` | Below edges and nodes |
| `EdgeLabels` | Between edges and nodes |
| `Foreground` | Above everything |

```rust
use std::rc::Rc;

use gpui::{App, Entity, IntoElement, SharedString};
use gpui_flow::*;

/// Shortens the closures below.
fn layer<Element: IntoElement>(
    render: impl Fn(&Entity<Flow<SharedString>>, &App) -> Element + 'static,
) -> LayerRenderer<SharedString, ()> {
    Rc::new(move |flow, _, cx| render(flow, cx).into_any_element())
}

fn props() -> FlowProps<SharedString> {
    FlowProps {
        layers: vec![
            (LayerPosition::Background, layer(|flow, cx| Background::new(flow, cx))),
            (LayerPosition::Foreground, layer(|flow, _| Controls::new(flow))),
            (LayerPosition::Foreground, layer(|flow, _| MiniMap::new(flow))),
        ],
        ..FlowProps::default()
    }
}
```

Each component has public fields for its options, set with the struct update syntax, and the methods of `gpui::Styled` for its look. The examples below are functions to use in a layer.

## Background

```rust
use gpui::{App, Entity, SharedString, prelude::*, rgb};
use gpui_flow::*;

fn background(flow: &Entity<Flow<SharedString>>, cx: &App) -> impl IntoElement + use<> {
    Background {
        variant: BackgroundVariant::Lines,
        gap: [20.0, 20.0],
        color: Some(rgb(0xe5e7eb).into()),
        ..Background::new(flow, cx)
    }
}
```

| Field | Default | |
|---|---|---|
| `variant` | `Dots` | `Lines`, `Cross` |
| `gap` | `[20.0, 20.0]` | Distance on each axis, in flow units |
| `size` | 1 for dots, 6 for crosses | |
| `offset` | `[0.0, 0.0]` | |
| `line_width` | 1 | Of lines and crosses, in pixels |
| `color`, `bg_color` | theme, none | |

Two layers with different gaps make a fine and a coarse grid.

## Controls

Buttons to zoom, fit the view and lock the flow.

```rust
use std::rc::Rc;

use gpui::{App, Entity, SharedString, div, prelude::*, px};
use gpui_flow::*;

fn controls(flow: &Entity<Flow<SharedString>>, _: &App) -> impl IntoElement + use<> {
    let target = flow.clone();
    Controls {
        position: PanelPosition::TopLeft,
        orientation: Orientation::Horizontal,
        show_interactive: false,
        fit_view_transition: TransitionOptions::duration(std::time::Duration::from_millis(200)),
        buttons: vec![ControlButton {
            id: "actual-size".into(),
            title: "Actual size".into(),
            disabled: false,
            on_click: Rc::new(move |_, cx| {
                target.update(cx, |flow, cx| {
                    flow.zoom_to(1.0, TransitionOptions::default(), cx).detach();
                });
            }),
            icon: Rc::new(|color| {
                div().text_xs().text_color(color).child("1:1").into_any_element()
            }),
        }],
        ..Controls::new(flow)
    }
    .rounded(px(8.0))
}
```

| Field | Default | |
|---|---|---|
| `show_zoom`, `show_fit_view`, `show_interactive` | `true` | The lock switches `nodes_draggable`, `nodes_connectable` and `elements_selectable` |
| `fit_view_options`, `fit_view_transition` | | Of the fit button |
| `on_zoom_in`, `on_zoom_out`, `on_fit_view`, `on_interactive_change` | `None` | Called after the button did its work |
| `position`, `orientation` | `BottomLeft`, `Vertical` | |
| `buttons` | | Yours, after the built-in ones |
| `button_style` | | Look of every button |
| `tooltip` | | Renders the title of a hovered button |
| `aria_label` | | Name for screen readers |

## MiniMap

```rust
use std::rc::Rc;

use gpui::{App, Entity, SharedString, prelude::*, rgb};
use gpui_flow::*;

fn minimap(flow: &Entity<Flow<SharedString>>, _: &App) -> impl IntoElement + use<> {
    MiniMap {
        pannable: true,
        zoomable: true,
        width: 160.0,
        height: 120.0,
        node_color: Some(Rc::new(|node: &Node<SharedString>| match node.r#type.as_deref() {
            Some("input") => Some(rgb(0x0041d0).into()),
            // the color of the theme
            _ => None,
        })),
        ..MiniMap::new(flow)
    }
    .border_1()
    .border_color(rgb(0xd4d4d8))
}
```

| Field | Default | |
|---|---|---|
| `pannable`, `zoomable` | `false` | Drag or scroll in the map to move the flow |
| `inverse_pan`, `zoom_step` | `false`, 1 | |
| `width`, `height`, `position` | 200, 150, `BottomRight` | |
| `node_color`, `node_stroke_color` | theme, none | Functions of the node |
| `node_border_radius`, `node_stroke_width` | 5, 2 | In flow units |
| `node_component` | `None` | Paints a node itself, with `MiniMapNodeProps` and the `Window` |
| `bg_color`, `mask_color`, `mask_stroke_color`, `mask_stroke_width` | theme | The mask covers what is outside the view |
| `offset_scale` | 5 | Space around the flow |
| `on_click`, `on_node_click` | `None` | Get the flow position, or the node |
| `aria_label` | | Name for screen readers |

## Panel

Anything at a side or corner of the pane: `TopLeft`, `TopCenter`, `TopRight`, `CenterLeft`, `CenterRight`, `BottomLeft`, `BottomCenter` or `BottomRight`.

```rust
use gpui::{App, Entity, SharedString, prelude::*};
use gpui_flow::*;

fn status(flow: &Entity<Flow<SharedString>>, cx: &App) -> impl IntoElement + use<> {
    let flow = flow.read(cx);
    let zoom = flow.viewport().zoom * 100.0;
    Panel::new(PanelPosition::TopCenter)
        .text_sm()
        .child(format!("{} nodes, {zoom:.0} %", flow.nodes().len()))
}
```

## NodeToolbar

Content beside a node that does not scale with the zoom. It shows while its node is the only selected one, unless `is_visible` says otherwise.

```rust
use gpui::{App, Entity, SharedString, div, prelude::*};
use gpui_flow::*;

/// A toolbar for whichever node is selected.
fn toolbar(flow: &Entity<Flow<SharedString>>, cx: &App) -> impl IntoElement + use<> {
    let nodes = flow.read(cx).nodes().iter();
    let selected = nodes.filter(|node| node.selected == Some(true)).map(|node| node.id.clone());
    div().children(selected.map(|id| {
        let target = flow.clone();
        NodeToolbar {
            position: Position::Top,
            align: Align::Start,
            offset: 8.0,
            ..NodeToolbar::new(flow, [id.clone()])
        }
        .child(div().id("delete").cursor_pointer().child("Delete").on_click(move |_, _, cx| {
            target.update(cx, |flow, cx| flow.delete_elements(&[&id], &[], cx));
        }))
    }))
}
```

`NodeToolbar::new` takes several ids for one toolbar around a group of nodes; set `is_visible: Some(true)` then. `position` is the side, `align` where along it: `Start`, `Center` or `End`.

## EdgeToolbar

The same for an edge, at its center or at the flow position in `at`. It shows while the edge is selected.

```rust
use gpui::{App, Entity, SharedString, div, prelude::*};
use gpui_flow::*;

fn toolbar(flow: &Entity<Flow<SharedString>>, _: &App) -> impl IntoElement + use<> {
    EdgeToolbar {
        align_x: AlignX::Center,
        align_y: AlignY::Bottom,
        ..EdgeToolbar::new(flow, "a-b")
    }
    .child(div().child("Weight: 3"))
}
```

## NodeResizer

Lines and corners around a node to resize it. Like the toolbars it is a layer, not a child of the node. A resize writes `width`, `height` and, at the top and left, `position`. It keeps to the `extent` of the node and to its children.

```rust
use std::rc::Rc;

use gpui::{App, Entity, SharedString, div, prelude::*};
use gpui_flow::*;

fn resizers(flow: &Entity<Flow<SharedString>>, cx: &App) -> impl IntoElement + use<> {
    let nodes = flow.read(cx).nodes().iter();
    let selected = nodes.filter(|node| node.selected == Some(true)).map(|node| node.id.clone());
    div().children(selected.map(|id| NodeResizer {
        boundaries: ResizeBoundaries {
            min_width: 100.0,
            min_height: 50.0,
            ..ResizeBoundaries::default()
        },
        on_resize_end: Some(Rc::new(|size, _, _| println!("{} x {}", size.width, size.height))),
        ..NodeResizer::new(flow, id)
    }))
}
```

| Field | Default | |
|---|---|---|
| `is_visible` | `true` | |
| `boundaries` | 10 to unlimited | `min_width`, `min_height`, `max_width`, `max_height` |
| `keep_aspect_ratio` | `false` | |
| `should_resize` | `None` | Refuses a step: gets the new geometry and the direction |
| `on_resize_start`, `on_resize`, `on_resize_end` | `None` | Get `ResizeParams { x, y, width, height }`; `on_resize` also the direction |
| `color`, `handle_style`, `line_style` | theme | |
| `auto_scale` | `true` | Keeps the corners large enough to grab when zoomed out |

## NodeResizeControl

One control of a resizer, with an icon or a look of its own.

```rust
use gpui::{App, Entity, SharedString, div, prelude::*, px};
use gpui_flow::*;

/// Only the right side, only sideways.
fn control(flow: &Entity<Flow<SharedString>>, _: &App) -> impl IntoElement + use<> {
    NodeResizeControl {
        position: ControlPosition::Right,
        variant: ResizeControlVariant::Handle,
        resize_direction: Some(ResizeControlDirection::Horizontal),
        ..NodeResizeControl::new(flow, "a")
    }
    .size(px(14.0))
    .child(div().child("↔"))
}
```

It has the fields of `NodeResizer` except `is_visible`, `handle_style` and `line_style`, and is styled with the methods of `Styled`. `position` stays `BottomRight` until you set it: give a `variant: ResizeControlVariant::Line` a side.

## ViewportPortal

Elements at flow positions that move and zoom with the nodes, without being nodes. Lengths in rem scale, pixels do not.

```rust
use gpui::{App, Entity, SharedString, div, prelude::*};
use gpui_flow::*;

fn notes(flow: &Entity<Flow<SharedString>>, _: &App) -> impl IntoElement + use<> {
    ViewportPortal::new(flow)
        .child_at(XYPosition::new(0.0, -60.0), div().text_xl().child("Inputs"))
        .child_at(XYPosition::new(300.0, -60.0), div().text_xl().child("Outputs"))
}
```

## Your own layer

A layer can read everything and paint anything, in pane coordinates. Elements that should keep the pointer from the flow need `.occlude()`.

```rust
use gpui::{App, Entity, SharedString, div, prelude::*, px, rgb};
use gpui_flow::*;

/// The position of each selected node above it, in pixels of the pane.
fn positions(flow: &Entity<Flow<SharedString>>, cx: &App) -> impl IntoElement + use<> {
    let flow = flow.read(cx);
    let Viewport { x, y, zoom } = flow.viewport();
    let selected = flow.node_lookup().values().filter(|node| node.selected == Some(true));
    div().size_full().children(selected.map(|node| {
        let at = node.internals.position_absolute;
        div()
            .absolute()
            .left(px((at.x * zoom + x) as f32))
            .top(px((at.y * zoom + y) as f32 - 18.0))
            .text_xs()
            .text_color(rgb(0x71717a))
            .child(format!("{:.0}, {:.0}", at.x, at.y))
    }))
}
```

Change layers later like any option: replace them in `flow.props.layers` and call `cx.notify()`.

## Attribution

`attribution_position: Some(PanelPosition::BottomRight)` shows the "React Flow" link of the xyflow authors. `hide_attribution` hides it again.
