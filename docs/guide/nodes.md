# Nodes

- [Fields](#fields)
- [Built-in types](#built-in-types)
- [Style of one node](#style-of-one-node)
- [Custom nodes](#custom-nodes)
- [Handles](#handles)
- [Inputs and buttons in a node](#inputs-and-buttons-in-a-node)
- [Drag handles](#drag-handles)
- [Size](#size)
- [Origin](#origin)

## Fields

`Node::new(id, position, data)` sets the three that are needed. Set others with the struct update syntax:

```rust
use gpui::SharedString;
use gpui_flow::*;

fn start() -> Node<SharedString> {
    Node {
        r#type: Some("input".into()),
        deletable: Some(false),
        source_position: Some(Position::Right),
        ..Node::new("start", XYPosition::new(0.0, 0.0), "Start".into())
    }
}
```

| Field | Meaning | If `None` |
|---|---|---|
| `id` | Unique in the flow | |
| `position` | In flow units, relative to the parent if there is one | |
| `data` | Yours | |
| `r#type` | `"default"`, `"input"`, `"output"`, `"group"` or a name in `node_types` | `"default"` |
| `source_position`, `target_position` | Side of the handles of the built-in types | `Bottom`, `Top` |
| `hidden` | Not drawn. Neither are its edges | visible |
| `selected` | | not selected |
| `draggable`, `selectable`, `connectable`, `focusable` | Win over `nodes_draggable`, `elements_selectable`, `nodes_connectable`, `nodes_focusable` of the flow | the flow decides |
| `deletable` | `Some(false)` survives the delete key and `delete_elements` | deletable |
| `drag_handle` | Name of the elements that drag it, see [Drag handles](#drag-handles) | all of it drags |
| `width`, `height` | Fixed size, see [Size](#size) | the size of its content |
| `initial_width`, `initial_height` | Size until it is measured | |
| `measured` | Written by the flow | |
| `parent_id`, `extent`, `expand_parent` | See [Sub flows](sub-flows.md) | |
| `z_index` | See [Stacking](sub-flows.md#what-is-above-what) | 0 |
| `origin` | See [Origin](#origin) | `node_origin` of the flow |
| `handles` | Handles known before the node is drawn: `Vec<NodeHandle>`, from `NodeHandle::new(type, position, at)` | measured |
| `aria_label`, `aria_role` | See [Accessibility](accessibility.md) | |
| `style` | See [Style of one node](#style-of-one-node) | the look of its type |
| `dragging`, `resizing` | Written by the flow during the gesture | |
| `extra` | With `serde`: fields of the JSON that gpui-flow does not know | |

## Built-in types

| Type | Handles | Shows |
|---|---|---|
| `default` | target and source | `NodeData::label` |
| `input` | source | `NodeData::label` |
| `output` | target | `NodeData::label` |
| `group` | none | an empty box for [child nodes](sub-flows.md) |

An unknown type is drawn as `default` and reported as error 003.

## Style of one node

A `Node` has all methods of `gpui::Styled`. Lengths are flow units. This works for the built-in types; a custom node [applies it itself](#custom-nodes).

```rust
use gpui::{SharedString, Styled, px, rgb};
use gpui_flow::*;

fn warning(id: &str, at: XYPosition) -> Node<SharedString> {
    Node::new(id, at, "Careful".into())
        .bg(rgb(0xfef3c7))
        .border_2()
        .border_color(rgb(0xd97706))
        .rounded_lg()
        .p(px(16.0))
}
```

To change all nodes of a built-in type, or to follow their state, register a renderer with the name of the type and return a `BuiltInNode`. Children come after the label.

```rust
use std::rc::Rc;

use gpui::{AnyElement, App, SharedString, StyleRefinement, Window, prelude::*, px, rgb};
use gpui_flow::*;

fn default_node(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
    let selected = props.selected;
    BuiltInNode::new("default", props)
        .rounded_lg()
        .handle_style(StyleRefinement::default().size(px(10.0)))
        .when(selected, |node| node.border_color(rgb(0xff0072)))
        .into_any_element()
}

fn props() -> FlowProps<SharedString> {
    FlowProps {
        node_types: [("default".to_string(), Rc::new(default_node) as _)].into(),
        ..FlowProps::default()
    }
}
```

## Custom nodes

A renderer is a function from `NodeProps` to an element. Register it in `node_types` and name it in `Node::r#type`.

```rust
use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use gpui_flow::*;

#[derive(Clone)]
struct Task {
    title: String,
    done: bool,
}

impl NodeData for Task {}

fn task_node(props: NodeProps<Task>, _: &mut Window, _: &mut App) -> AnyElement {
    let theme = props.theme;
    let task = &props.node.data;
    let highlighted = props.selected || props.focused;
    let mut node = div()
        // the handles are placed relative to it
        .relative()
        .w(props.px(180.0))
        .p_2()
        .text_sm()
        .rounded_md()
        .bg(theme.node)
        .text_color(theme.node_text)
        .shadow_md()
        .when(highlighted, |this| this.bg(theme.selection.blend(theme.node)))
        .when(task.done, |this| this.opacity(0.5));
    // `Node::style`, if this type should follow it
    node.style().refine(&props.style());
    node.child(task.title.clone())
        .child(props.handle(HandleType::Target, Position::Top))
        .child(props.handle(HandleType::Source, Position::Bottom))
        .into_any_element()
}

fn props() -> FlowProps<Task> {
    let task = Task { title: "Write the guide".into(), done: false };
    FlowProps {
        default_nodes: Some(vec![Node {
            r#type: Some("task".into()),
            ..Node::new("1", XYPosition::default(), task)
        }]),
        node_types: [("task".to_string(), Rc::new(task_node) as _)].into(),
        ..FlowProps::default()
    }
}
```

`NodeProps` has:

| Field or method | |
|---|---|
| `id`, `node` | The node, with `node.data` |
| `selected`, `focused`, `dragging` | Its state |
| `selectable`, `draggable`, `is_connectable` | What is allowed, from the node and the flow |
| `position_absolute`, `z_index`, `zoom` | |
| `theme` | The colors of the flow |
| `flow` | The `Entity<Flow>`, to read anything else, such as `connection()` |
| `px(length)` | Flow units at the current zoom |
| `style()` | `Node::style` at the current zoom |
| `handle(type, position)` | A [handle](#handles) |
| `drag_handle(name)` | Marks a [drag handle](#drag-handles) |

Rules that avoid surprises:

- **Lengths.** gpui cannot scale elements, so a node is drawn at the current zoom. Use rem (`p_2`, `text_sm`, `w_40`) or `props.px(..)`, not `px(..)`.
- **Borders.** gpui paints the border of an element above its children, so it covers the handles. Draw the frame as an `absolute().inset_0()` child before the handles, as the `workflow` example does.
- **No side effects.** The renderer runs again for each drawn frame, and once more to measure a node that changed.
- **State.** Keep it in `data` or in an entity that the closure captures. `window.use_keyed_state` works too: each node has its own id scope.

A custom node that changes its size or handles without a change to its `Node`, for example because an entity it shows changed, is not measured again by itself:

```rust
use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn content_changed(flow: &Entity<Flow<SharedString>>, id: &str, cx: &mut App) {
    flow.update(cx, |flow, cx| flow.update_node_internals(&[id], cx));
}
```

## Handles

A handle is where edges start and end. Give each one an `id` if a node has several of one type, and name it in `Edge::source_handle` or `target_handle`. Style it like a `div`, and give it children, such as an icon.

```rust
use gpui::{AnyElement, App, SharedString, Window, div, prelude::*, relative, rgb};
use gpui_flow::*;

fn branch_node(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
    let out = |id: &str, left: f32, color: u32| {
        props
            .handle(HandleType::Source, Position::Bottom)
            .id(id)
            // along the side, from 0 to 1
            .left(relative(left))
            .size(props.px(10.0))
            .bg(rgb(color))
    };
    div()
        .relative()
        .p_3()
        .bg(props.theme.node)
        .child(props.node.data.clone())
        .child(props.handle(HandleType::Target, Position::Top))
        .child(out("yes", 0.25, 0x16a34a))
        .child(out("no", 0.75, 0xdc2626))
        .into_any_element()
}

fn edges() -> Vec<Edge> {
    vec![
        Edge { source_handle: Some("yes".into()), ..Edge::new("1", "branch", "a") },
        Edge { source_handle: Some("no".into()), ..Edge::new("2", "branch", "b") },
    ]
}
```

| Method of `Handle` | |
|---|---|
| `id(..)` | Name, unique among the handles of the same type in its node |
| `is_connectable(bool)` | Turns it on or off. Follows the node if not set |
| `is_connectable_start(bool)`, `is_connectable_end(bool)` | Only where connections start, or end |
| `is_valid_connection(closure)` | Replaces the check of the flow, see [Connections](connections.md#which-connections-are-allowed) |
| `on_connect(closure)` | Runs after `FlowEvent::Connect` |

`Position` is also the direction in which an edge leaves the handle.

## Inputs and buttons in a node

A press in a node selects and drags it. Add `.occlude()` to an element that has its own use for the mouse: pressing it does not drag the node, and the wheel over it does not zoom.

```rust
use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use gpui_flow::*;

fn node_with_button(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
    let (flow, id) = (props.flow.downgrade(), props.id.clone());
    div()
        .relative()
        .p_3()
        .bg(props.theme.node)
        .child(props.node.data.clone())
        .child(
            div()
                .id("rename")
                .occlude()
                .cursor_pointer()
                .child("Rename")
                .on_click(move |_, _, cx| {
                    let rename = |label: &mut SharedString| *label = "Renamed".into();
                    flow.update(cx, |flow, cx| flow.update_node_data(&id, rename, cx)).ok();
                }),
        )
        .into_any_element()
}
```

A click on such an element still selects the node; stop the mouse down if it should not. While an input in a node has the focus, the flow hears no keys, so Backspace edits the text. gpui has no text field of its own: `examples/flowchart.rs` has a small one with support for input methods.

## Drag handles

`Node::drag_handle` limits dragging to the elements that carry its name. The marked element needs `relative()`.

```rust
use gpui::{AnyElement, App, SharedString, Window, div, prelude::*};
use gpui_flow::*;

fn window_node(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
    let title = div()
        .relative()
        .p_1()
        .child(props.node.data.clone())
        .child(props.drag_handle("title"));
    div()
        .relative()
        .bg(props.theme.node)
        .child(title)
        .child(div().p_4().child("This part does not drag"))
        .into_any_element()
}

fn node() -> Node<SharedString> {
    Node {
        r#type: Some("window".into()),
        drag_handle: Some("title".into()),
        ..Node::new("w", XYPosition::default(), "Title".into())
    }
}
```

## Size

A node without `width` and `height` is as large as its content. The flow lays it out once, before it is first drawn and again after each change, and keeps the result in `measured`. Edges need that size, so they appear with it.

- `width` and `height` fix the size. A custom node fills it with `size_full()`. The [resizer](components.md#noderesizer) writes these fields.
- `flow.node_lookup().get(id)` has the measured size and the absolute position.
- `flow.nodes_initialized(false)` tells whether every visible node is measured.

```rust
use gpui::SharedString;
use gpui_flow::*;

fn size_of(flow: &Flow<SharedString>, id: &str) -> Option<Rect> {
    let node = flow.node_lookup().get(id)?;
    let at = node.internals.position_absolute;
    let Dimensions { width, height } = get_node_dimensions(node);
    Some(Rect { x: at.x, y: at.y, width, height })
}
```

## Origin

`node_origin`, or `Node::origin` for one node, says which point of the node `position` is: `[0.0, 0.0]` the top left corner (the default), `[0.5, 0.5]` the center, `[1.0, 1.0]` the bottom right corner.

`node_extent` keeps all nodes inside an area: `[[left, top], [right, bottom]]` in flow units.
