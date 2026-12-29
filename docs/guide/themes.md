# Themes

`FlowProps::theme` has the colors of everything the flow draws: `FlowTheme::light()` (the default), `FlowTheme::dark()`, or one made from the theme of your app.

## From the theme of an app

`ThemeTokens` are the seven values that most themes have. `FlowTheme::from` makes the rest.

```rust
use gpui::{px, rgb};
use gpui_flow::*;

fn nord() -> FlowTheme {
    let tokens = ThemeTokens {
        // the pane
        background: rgb(0x2e3440).into(),
        // nodes, controls, minimap
        surface: rgb(0x3b4252).into(),
        border: rgb(0x4c566a).into(),
        text: rgb(0xeceff4).into(),
        // edges and handles, visible on both backgrounds
        muted: rgb(0x81a1c1).into(),
        // what is selected or being changed
        accent: rgb(0x88c0d0).into(),
        radius: px(6.0),
    };
    FlowTheme {
        // any part can still have its own color
        edge_selected: rgb(0xebcb8b).into(),
        ..FlowTheme::from(tokens)
    }
}
```

The flow does not follow the system. Set the theme again when that of the app changes:

```rust
use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn set_dark(flow: &Entity<Flow<SharedString>>, dark: bool, cx: &mut App) {
    flow.update(cx, |flow, cx| {
        flow.props.theme = if dark { FlowTheme::dark() } else { FlowTheme::light() };
        cx.notify();
    });
}
```

The font comes from the elements around the flow.

## Fields of `FlowTheme`

| Part | Fields |
|---|---|
| Pane | `background`, `background_dots`, `background_lines`, `background_cross` |
| Nodes | `node`, `node_group`, `node_border`, `node_text`, `node_radius`, `node_selected_border`, `node_selected_shadow`, `shadow` |
| Handles | `handle`, `handle_border` |
| Edges | `edge`, `edge_selected`, `edge_updating`, `edge_label`, `edge_label_background`, `connection_line` |
| Selection box | `selection`, `selection_border` |
| Minimap | `minimap`, `minimap_mask`, `minimap_node` |
| Controls | `controls_button`, `controls_button_hover`, `controls_button_text`, `controls_button_border`, `tooltip`, `tooltip_text` |
| Controls and minimap | `panel_radius` |
| Resizer | `resize_control`, `resize_control_border` |

Custom nodes read the theme from `NodeProps::theme`, custom edges and layers from `flow.props.theme`.

## What wins

The more specific: theme, then the renderer of the type, then the element (`Node::style`, `Edge::style`). `BuiltInNode` is the exception: what the renderer sets on it wins over `Node::style`.

`FlowProps::style` is the look of the whole pane, such as its border or font.
