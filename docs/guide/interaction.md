# Selection, dragging and keys

- [Selecting](#selecting)
- [Dragging nodes](#dragging-nodes)
- [Snapping](#snapping)
- [Deleting](#deleting)
- [Keys](#keys)
- [Touch](#touch)
- [Panning at the border](#panning-at-the-border)
- [Cursors](#cursors)

## Selecting

| Gesture | Selects |
|---|---|
| Click on a node or edge | only that one |
| Click with `multi_selection_key_code` (Cmd on macOS, else Ctrl) | adds it, or takes it out |
| Drag on the pane with `selection_key_code` (Shift) | everything in the box |
| Click on the pane, or Escape | nothing |
| Enter or Space on a focused node or edge | it |

| Field of `FlowProps` | Default | |
|---|---|---|
| `elements_selectable` | `true` | `selectable` of a node or edge wins |
| `selection_on_drag` | `false` | A drag draws the box without a key. Combine it with a `pan_on_drag` that leaves out the left button |
| `selection_mode` | `Full` | `Partial` takes nodes that the box only touches |
| `select_nodes_on_drag` | `true` | `false` drags a node without selecting it |
| `elevate_nodes_on_select`, `elevate_edges_on_select` | `true` | Draws what is selected above the rest |
| `selection_style`, `nodes_selection_style` | | Look of the box while drawing, and around the selected nodes |

From code:

```rust
use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn select(flow: &Entity<Flow<SharedString>>, cx: &mut App) {
    flow.update(cx, |flow, cx| {
        // only these two; the edges stay as they are
        flow.add_selected_nodes(&["a", "b"], cx);
        flow.add_selected_edges(&["a-b"], cx);
        flow.unselect_all(cx);
    });
}

fn selected(flow: &Flow<SharedString>) -> Vec<String> {
    let nodes = flow.nodes().iter();
    nodes.filter(|node| node.selected == Some(true)).map(|node| node.id.clone()).collect()
}
```

`FlowEvent::SelectionChange { nodes, edges }` reports every new selection, `SelectionStart` and `SelectionEnd` the drawing of the box. `user_selection_rect()` is that box in pane pixels while it is drawn, `nodes_selection_bounds()` the box around the selected nodes in flow units.

## Dragging nodes

Dragging a selected node moves the whole selection. `NodeDragStart`, `NodeDrag` and `NodeDragStop` have the grabbed node and all that move. Dragging the box around a selection also reports `SelectionDragStart`, `SelectionDrag` and `SelectionDragStop`.

| Field of `FlowProps` | Default | |
|---|---|---|
| `nodes_draggable` | `true` | `Node::draggable` wins |
| `node_drag_threshold` | 1 | Pixels before a press is a drag |
| `node_extent` | `INFINITE_EXTENT` | The area that nodes cannot leave. For one node, [`Node::extent`](sub-flows.md#limits) |

## Snapping

```rust
use gpui::SharedString;
use gpui_flow::*;

fn props() -> FlowProps<SharedString> {
    FlowProps {
        snap_to_grid: true,
        snap_grid: [20.0, 20.0],
        ..FlowProps::default()
    }
}
```

It applies to dragging, resizing, the arrow keys and `screen_to_flow_position`. Give the [background](components.md#background) the same `gap` to show the grid.

## Deleting

`delete_key_code` (Backspace) deletes the selection. From code, `delete_selected_elements(cx)` or `delete_elements(node_ids, edge_ids, cx)`. Children and connected edges go with a node; elements with `deletable: Some(false)` stay.

`EdgesDelete`, `NodesDelete` and `Delete { nodes, edges }` report what was deleted.

`on_before_delete` is asked first. It answers with a task, so it can wait for a dialog: `Delete`, `Cancel`, or `Elements(..)` to delete others instead.

```rust
use std::rc::Rc;

use gpui::{SharedString, Task};
use gpui_flow::*;

/// Edges can be deleted, nodes cannot.
fn props() -> FlowProps<SharedString> {
    FlowProps {
        delete_key_code: ["Backspace", "Delete"].into(),
        on_before_delete: Some(Rc::new(|elements: DeleteElements<SharedString, ()>, _| {
            Task::ready(OnBeforeDeleteResult::Elements(DeleteElements {
                nodes: Vec::new(),
                edges: elements.edges,
            }))
        })),
        ..FlowProps::default()
    }
}
```

[Confirm a deletion](recipes.md#confirm-a-deletion) shows it with a dialog.

## Keys

Keys are heard only while the flow, or a node or edge in it, has the focus. A click gives it the focus; at the start do it yourself:

```rust
use gpui::{App, Entity, Focusable, SharedString, Window};
use gpui_flow::*;

fn focus(flow: &Entity<Flow<SharedString>>, window: &mut Window, cx: &mut App) {
    window.focus(&flow.focus_handle(cx), cx);
}
```

| Field of `FlowProps` | Default |
|---|---|
| `delete_key_code` | `Backspace` |
| `selection_key_code` | `Shift` |
| `multi_selection_key_code` | `Meta` on macOS, else `Control` |
| `pan_activation_key_code` | `Space` |
| `zoom_activation_key_code` | `Meta` on macOS, else `Control` |

A `KeyCode` is a key with the name of the DOM, a combination, or a list of which one is enough:

```rust
use gpui_flow::KeyCode;

let one: KeyCode = "Backspace".into();
let together: KeyCode = "Meta+Shift+x".into();
let either: KeyCode = ["Backspace", "Delete"].into();
let none = KeyCode::default();
```

Fixed keys:

| Key | |
|---|---|
| Tab, Shift+Tab | The next or previous edge or node |
| Enter, Space | Selects the focused element |
| Escape | Unselects. Without a selection the app gets the key |
| Arrows | Move the selected nodes by 5 units, or one step of the snap grid. With Shift four times that |

`disable_keyboard_a11y: true` turns off selecting and moving with them, Tab still works. For keys of your own, such as copy or undo, use actions and key bindings of gpui on the element around the flow, as in [Recipes](recipes.md#undo-and-redo).

## Touch

One finger does what the left button does: it drags nodes, connects, pans, resizes and moves the minimap. It draws a selection box with the selection key, or with `selection_on_drag` when `pan_on_drag` is off. A second finger is ignored, so there is no pinch on a touch screen: gpui 0.3.0 does not report it. A finger cannot reconnect edges and has no context menu.

## Panning at the border

While something is dragged to the border, the pane moves along.

| Field of `FlowProps` | Default |
|---|---|
| `auto_pan_on_node_drag`, `auto_pan_on_connect`, `auto_pan_on_selection` | `true` |
| `auto_pan_on_node_focus` | `true`: Tab to a node outside the view centers it |
| `auto_pan_speed` | 15 pixels per 60th of a second |

## Cursors

`FlowProps::cursors` has one `CursorStyle` for each place: `pane`, `pane_dragging`, `node`, `node_dragging`, `selectable`, `handle`, `connecting`, `edge_anchor`, `selecting`, `nodes_selection` and `default`. Elements in nodes set their own with `.cursor(..)`.

```rust
use gpui::{CursorStyle, SharedString};
use gpui_flow::*;

fn props() -> FlowProps<SharedString> {
    FlowProps {
        cursors: FlowCursors { pane: CursorStyle::Arrow, ..FlowCursors::default() },
        ..FlowProps::default()
    }
}
```
