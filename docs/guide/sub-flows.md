# Sub flows and stacking

## Parents

A node with a `parent_id` is a child: its `position` is relative to the parent, it moves with it, and it is deleted with it. Any node can be a parent; the type `group` is an empty box for it. Parents may come before or after their children in the list.

```rust
use gpui::SharedString;
use gpui_flow::*;

fn nodes() -> Vec<Node<SharedString>> {
    vec![
        Node {
            r#type: Some("group".into()),
            width: Some(300.0),
            height: Some(200.0),
            ..Node::new("group", XYPosition::new(100.0, 100.0), "".into())
        },
        Node {
            parent_id: Some("group".into()),
            // cannot be dragged out
            extent: Some(NodeExtent::Parent),
            // at 120, 140 of the flow
            ..Node::new("child", XYPosition::new(20.0, 40.0), "Child".into())
        },
    ]
}
```

A child is not cut off at the border of its parent. The absolute position is `internals.position_absolute` in `node_lookup()`.

## Limits

| | |
|---|---|
| `extent: Some(NodeExtent::Parent)` | Stays inside the parent |
| `extent: Some(NodeExtent::Coordinate([[l, t], [r, b]]))` | Stays inside this area, relative to the parent |
| `expand_parent: Some(true)` | The parent grows when the child is dragged or resized over its border |
| `node_extent` of the flow | For all nodes without their own |

`NodeExtent::Parent` without a parent is reported as error 005.

## Moving a node into a group

`change_parent` keeps the node where it is on the pane and changes its relative position. `None` takes it out.

```rust
use gpui::{Context, Entity, SharedString};
use gpui_flow::*;

/// Dropping a node on a group puts it in, dropping it elsewhere takes it out.
fn drop_into_groups<T: 'static>(flow: &Entity<Flow<SharedString>>, cx: &mut Context<T>) {
    cx.subscribe(flow, |_, flow, event, cx| {
        let FlowEvent::NodeDragStop { nodes, .. } = event else { return };
        flow.update(cx, |flow, cx| {
            for node in nodes.iter().filter(|node| node.r#type.as_deref() != Some("group")) {
                let below = flow.get_intersecting_nodes(NodeOrRect::Node(&node.id), true, None);
                let group = below.into_iter().find(|id| {
                    flow.node_lookup()[id].r#type.as_deref() == Some("group")
                });
                if group != node.parent_id {
                    flow.change_parent(&node.id, group.as_deref(), cx);
                }
            }
        });
    })
    .detach();
}
```

## What is above what

Nodes and edges share one order. The higher z is painted above and gets the click. At the same z, nodes are above edges, and later ones above earlier ones.

z is `z_index`, plus what `z_index_mode` adds:

| `ZIndexMode` | |
|---|---|
| `Basic` (default) | 1000 for what is selected |
| `Auto` | The same, and 10 more for each group, so that groups with their children do not mix |
| `Manual` | Nothing |

- `elevate_nodes_on_select` and `elevate_edges_on_select` turn off the 1000 for selected ones.
- A child is always above its parent.
- An edge of a child is as high as the child, else it would be below the group.
