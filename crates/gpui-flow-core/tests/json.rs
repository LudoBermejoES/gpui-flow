//! Reading and writing the JSON of xyflow.

use gpui_flow_core::*;
use serde_json::{Value, json};

#[test]
fn nodes_and_edges_are_written_back_unchanged() {
    let node = json!({
        "id": "1", "type": "input", "position": {"x": 1.5, "y": -2.0}, "data": {"label": "a"},
        "parentId": "p", "extent": "parent", "sourcePosition": "right", "zIndex": 3,
        "origin": [0.5, 0.5], "measured": {"width": 10.0, "height": 20.0},
        "handles": [{"id": "h", "type": "source", "position": "top", "x": 1.0, "y": 2.0}],
    });
    let read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(read.extent, Some(NodeExtent::Parent));
    assert_eq!(serde_json::to_value(read).unwrap(), node);

    for (field, value) in [
        ("extent", json!([[0.0, 0.0], [5.0, 5.0]])),
        ("dragHandle", json!(".handle")),
    ] {
        let mut node = node.clone();
        node[field] = value;
        let read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), node);
    }

    for (reconnectable, marker) in [
        (json!(true), json!("my-marker")),
        (json!(false), json!({"type": "arrow", "strokeWidth": 2.0})),
        (
            json!("target"),
            json!({"type": "arrowclosed", "markerUnits": "userSpaceOnUse"}),
        ),
    ] {
        let edge = json!({
            "id": "e", "source": "1", "target": "2", "sourceHandle": "a", "data": {"x": 1},
            "reconnectable": reconnectable, "markerEnd": marker, "labelBgPadding": [2.0, 4.0],
            "pathOptions": {"curvature": 0.25, "offset": 5.0, "borderRadius": 0.0, "stepPosition": 0.5},
        });
        let read: EdgeBase<Value> = serde_json::from_value(edge.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), edge);
    }
}

#[test]
fn paddings_have_units() {
    let read = |json: Value| serde_json::from_value::<PaddingWithUnit>(json).ok();
    assert_eq!(read(json!(5)), Some(PaddingWithUnit::Px(5.0)));
    assert_eq!(read(json!("5px")), Some(PaddingWithUnit::Px(5.0)));
    assert_eq!(read(json!("5%")), Some(PaddingWithUnit::Percent(5.0)));
    assert_eq!(read(json!("5em")), None);
}
