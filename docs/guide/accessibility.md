# Accessibility

The flow works with the keyboard and with a screen reader without any setup. The keys are in [Keys](interaction.md#keys).

## Focus

Tab goes through the edges and then the nodes, each in the order of their list. A node outside the view is centered when it takes the focus.

| | |
|---|---|
| `nodes_focusable`, `edges_focusable` | Whether Tab stops at them, `true` by default |
| `focusable` of a node or edge | Wins over the flow |
| `auto_pan_on_node_focus` | `false` keeps the view where it is |
| `disable_keyboard_a11y` | Turns off selecting and moving with the keys |

A custom node shows the focus itself, with `NodeProps::focused`; the built-in types look selected. Inputs in nodes come after all nodes and edges in the order of Tab.

## Names

| Element | Name | Role |
|---|---|---|
| Node | `Node::aria_label`, and `NodeData::label` as text | `aria_role`, else group |
| Edge | `Edge::aria_label`, else "Edge from a to b" | `aria_role`, else group, or image if it cannot take the focus |
| Handle | `handle_aria_label` | button |
| Controls, minimap | `aria_label` of the component, else the texts below | |

Give custom nodes an `aria_label` or implement `NodeData::label`; gpui does not pass plain text on to a screen reader.

```rust
use gpui::SharedString;
use gpui_flow::*;

fn node() -> Node<SharedString> {
    Node {
        aria_label: Some("Payment, waiting for approval".into()),
        ..Node::new("pay", XYPosition::default(), "Payment".into())
    }
}

fn edges() -> [Edge; 2] {
    [
        Edge { aria_label: Some(Some("Payment to invoice".into())), ..Edge::new("1", "pay", "bill") },
        // no name at all
        Edge { aria_label: Some(None), ..Edge::new("2", "pay", "log") },
    ]
}
```

`aria_role` takes the names of ARIA, such as `"button"` or `"treeitem"`. An unknown one counts as not set.

## Texts

`aria_label_config` replaces the built-in English texts, to translate them:

```rust
use std::sync::Arc;

use gpui::SharedString;
use gpui_flow::*;

fn props() -> FlowProps<SharedString> {
    FlowProps {
        aria_label_config: PartialAriaLabelConfig {
            controls_zoom_in_aria_label: Some("Acercar".into()),
            controls_zoom_out_aria_label: Some("Alejar".into()),
            node_a11y_description_aria_live_message: Some(Arc::new(|direction, x, y| {
                let direction = match direction {
                    "up" => "arriba",
                    "down" => "abajo",
                    "left" => "a la izquierda",
                    _ => "a la derecha",
                };
                format!("Nodo movido {direction}. Posición: {x}, {y}")
            })),
            ..PartialAriaLabelConfig::default()
        },
        ..FlowProps::default()
    }
}
```

| Field | Default |
|---|---|
| `node_a11y_description_default`, `edge_a11y_description_default` | How to select, move and delete it |
| `node_a11y_description_keyboard_disabled` | Not used, as in React Flow |
| `node_a11y_description_aria_live_message` | Said after a key moved a node |
| `controls_aria_label` | Control Panel |
| `controls_zoom_in_aria_label`, `controls_zoom_out_aria_label` | Zoom In, Zoom Out |
| `controls_fit_view_aria_label` | Fit View |
| `controls_interactive_aria_label` | Toggle Interactivity |
| `minimap_aria_label` | Mini Map |
| `handle_aria_label` | Handle |

The titles of the controls are also their tooltips. `flow.aria_labels()` gives the texts in use.
