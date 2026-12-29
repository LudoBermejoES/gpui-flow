# Saving

Turn on the `serde` feature of `gpui-flow`:

```toml
gpui-flow = { git = "https://github.com/LudoBermejoES/gpui-flow", features = ["serde"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

`to_object()` gives nodes, edges and viewport as a `FlowJsonObject`. Its JSON is that of React Flow's `toObject()`, in both directions.

```rust
use gpui::SharedString;
use gpui_flow::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
struct Card {
    label: String,
}

impl NodeData for Card {
    fn label(&self) -> Option<SharedString> {
        Some(self.label.clone().into())
    }
}

fn save(flow: &Flow<Card>) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&flow.to_object())
}

/// For a new flow.
fn open(json: &str) -> serde_json::Result<FlowProps<Card>> {
    let FlowJsonObject { nodes, edges, viewport } = serde_json::from_str::<FlowJsonObject<Card>>(json)?;
    Ok(FlowProps {
        default_nodes: Some(nodes.iter().map(|node| Node::clone(node)).collect()),
        default_edges: Some(edges.iter().map(|edge| Edge::clone(edge)).collect()),
        default_viewport: viewport,
        ..FlowProps::default()
    })
}

let json = r#"{
    "nodes": [{ "id": "a", "position": { "x": 0, "y": 0 }, "data": { "label": "A" } }],
    "edges": [],
    "viewport": { "x": 10, "y": 20, "zoom": 1.5 }
}"#;
let props = open(json).unwrap();
assert_eq!(props.default_viewport.zoom, 1.5);
assert_eq!(props.default_nodes.unwrap()[0].data.label, "A");
```

Into a flow that is already open:

```rust
use gpui::{App, Entity, SharedString};
use gpui_flow::*;

fn load(flow: &Entity<Flow<SharedString>>, saved: FlowJsonObject<SharedString>, cx: &mut App) {
    flow.update(cx, |flow, cx| {
        flow.set_nodes(saved.nodes, cx);
        flow.set_edges(saved.edges, cx);
        flow.set_viewport(saved.viewport, TransitionOptions::default(), cx).detach();
    });
}
```

## What is kept

- **Unknown fields** of nodes, edges, handles and markers stay in `extra` and are written back. That includes `style` and `className`, which gpui-flow does not apply.
- **Unknown fields in `data`** are only kept if your type keeps them. Add `#[serde(flatten)] extra: serde_json::Map<String, serde_json::Value>`, or use `serde_json::Value` as the data.
- **gpui styles** (`Node::style`, `Edge::style`, label styles) are not saved. Store what you need in `data` and set the style when loading, or in a custom type.
- **Missing data.** A node without `data` reads as `null`. Use `Option<Data>` if files can lack it.

This program checks a file without a window, which is how to find out whether your type loses something:

```rust
use gpui_flow::FlowJsonObject;
use serde_json::{Value, json};

/// Whether reading and writing changes nothing. Use your own types instead of `Value`.
fn survives(file: &str) -> bool {
    let flow: FlowJsonObject<Value, Value> = serde_json::from_str(file).unwrap();
    serde_json::to_value(flow).unwrap() == serde_json::from_str::<Value>(file).unwrap()
}

let file = json!({
    "nodes": [{
        "id": "a", "position": { "x": 0, "y": 0 }, "data": { "label": "A", "mine": [1, 2] },
        "className": "dark", "someday": true
    }],
    "edges": [],
    "viewport": { "x": 0, "y": 0, "zoom": 1 }
});
assert!(survives(&file.to_string()));
```

## When to save

`NodesChange` also reports selection and measuring. Save on the events that end something: `NodeDragStop`, `Connect`, `Delete`, `on_resize_end` and your own edits. [Undo and redo](recipes.md#undo-and-redo) uses the same ones.
