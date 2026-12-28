//! Reading and writing the JSON of xyflow.

use gpui_flow_core::*;
use serde_json::{Value, json};

#[test]
fn nodes_and_edges_are_written_back_unchanged() {
    let node = json!({
        "id": "1", "type": "input", "position": {"x": 1.5, "y": -2}, "data": {"label": "a"},
        "parentId": "p", "extent": "parent", "sourcePosition": "right", "zIndex": 3,
        "origin": [0.5, 0.5], "measured": {"width": 10, "height": 20},
        "handles": [{"id": "h", "type": "source", "position": "top", "x": 1, "y": 2}],
    });
    let read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(read.extent, Some(NodeExtent::Parent));
    assert_eq!(serde_json::to_value(read).unwrap(), node);

    for (field, value) in [
        ("extent", json!([[0, 0], [5, 5]])),
        ("dragHandle", json!(".handle")),
    ] {
        let mut node = node.clone();
        node[field] = value;
        let read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), node);
    }

    for (reconnectable, marker) in [
        (json!(true), json!("my-marker")),
        (json!(false), json!({"type": "arrow", "strokeWidth": 2})),
        (
            json!("target"),
            json!({"type": "arrowclosed", "markerUnits": "userSpaceOnUse"}),
        ),
    ] {
        let edge = json!({
            "id": "e", "source": "1", "target": "2", "sourceHandle": "a", "data": {"x": 1},
            "reconnectable": reconnectable, "markerEnd": marker, "labelBgPadding": [2, 4],
            "pathOptions": {"curvature": 0.25, "offset": 5, "borderRadius": 0, "stepPosition": 0.5},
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

/// The JSON of `toObject`, recorded by `tools/to-object.mjs`.
const SAVED: &str = include_str!("recorded/to-object.json");

fn saved() -> (Value, FlowJsonObject<Value, Value>) {
    let json = serde_json::from_str(SAVED).unwrap();
    (json, serde_json::from_str(SAVED).unwrap())
}

#[test]
fn a_saved_flow_is_written_back_unchanged() {
    let (json, flow) = saved();
    assert_eq!(serde_json::to_value(&flow).unwrap(), json);
    // no key is written twice
    let text = serde_json::to_string(&flow).unwrap();
    serde_json::from_str::<FlowJsonObject<Value, Value>>(&text).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json);
}

#[test]
fn what_a_saved_flow_says_is_read() {
    let (_, flow) = saved();
    let [group, child, free, half] = &flow.nodes[..] else {
        panic!("four nodes");
    };
    // kept, not applied
    assert_eq!(group.extra["className"], "dark");
    assert_eq!(group.extra["style"]["opacity"], 0.5);
    assert_eq!(child.extent, Some(NodeExtent::Parent));
    assert_eq!(child.extra["owner"]["since"], 2026);
    let inf = f64::INFINITY;
    let any = [[-inf, -inf], [inf, inf]];
    assert_eq!(free.extent, Some(NodeExtent::Coordinate(any)));
    let half_open = [[0.0, -inf], [inf, 900.0]];
    assert_eq!(half.extent, Some(NodeExtent::Coordinate(half_open)));
    assert_eq!(flow.edges[0].data, Value::Null);
    // kept, not applied
    assert_eq!(flow.edges[1].label, None);
    assert_eq!(flow.edges[2].data["weight"], 2);
    assert_eq!(flow.viewport.y, -20.5);
    // what the fields cannot hold is kept
    assert_eq!(half.z_index, None);
    assert_eq!(half.extra["zIndex"], 1.5);
    let routed = &flow.edges[3];
    assert_eq!(routed.z_index, None);
    assert_eq!(routed.extra["zIndex"], 2.5);
    let options = routed.path_options.unwrap();
    assert_eq!(options.border_radius, Some(4.0));
    assert_eq!((options.curvature, options.offset), (None, None));
    assert_eq!(routed.extra["pathOptions"]["points"], json!([[1, 2.5]]));
}

#[test]
fn a_path_option_that_is_set_wins_over_what_was_read() {
    let (_, flow) = saved();
    let mut edge = (*flow.edges[3]).clone();
    edge.path_options.as_mut().unwrap().offset = Some(7.0);
    let written = serde_json::to_value(&edge).unwrap();
    assert_eq!(written["pathOptions"]["offset"], 7);
    assert_eq!(written["pathOptions"]["points"], json!([[1, 2.5]]));
}

#[test]
fn path_options_of_any_shape_are_written_back() {
    for options in [json!(null), json!("tight"), json!([1, 2]), json!({})] {
        let edge = json!({"id": "e", "source": "1", "target": "2", "pathOptions": options});
        let read: EdgeBase = serde_json::from_value(edge.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), edge);
    }
    // a node has no `pathOptions` of its own
    let node = json!({"id": "1", "position": {"x": 0, "y": 0}, "data": null,
        "pathOptions": {"curvature": 1, "x": 2}});
    let read: NodeBase = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), node);
}

#[test]
fn null_data_of_an_edge_reads_as_the_default() {
    #[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Weight {
        weight: u32,
    }
    let edge = json!({"id": "e", "source": "1", "target": "2", "data": null});
    let read: EdgeBase<Weight> = serde_json::from_value(edge.clone()).unwrap();
    assert_eq!(read.data, Weight::default());
    // `Value` and `Option` keep the `null`
    let read: EdgeBase<Value> = serde_json::from_value(edge.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), edge);
    let read: EdgeBase<Option<Weight>> = serde_json::from_value(edge.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), edge);
}

#[test]
fn a_value_that_was_null_can_be_set() {
    let (_, flow) = saved();
    let mut edge = (*flow.edges[2]).clone();
    edge.source_handle = Some("a".into());
    let text = serde_json::to_string(&edge).unwrap();
    assert_eq!(text.matches("sourceHandle").count(), 1, "{text}");
    let read: EdgeBase<Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(read.source_handle.as_deref(), Some("a"));
}

/// Without the feature to tell them apart, `()` is the data of most nodes.
#[test]
fn nodes_without_data_of_their_own_are_read_back() {
    let node = NodeBase::new("a", XYPosition::default(), ());
    let text = serde_json::to_string(&node).unwrap();
    serde_json::from_str::<NodeBase>(&text).unwrap();
    let edge: EdgeBase = EdgeBase::new("e", "a", "a");
    let text = serde_json::to_string(&edge).unwrap();
    assert!(!text.contains("data"), "{text}");
    serde_json::from_str::<EdgeBase>(&text).unwrap();
}

/// `JSON.stringify` leaves `data: undefined` out.
#[test]
fn a_node_without_data_stays_without_it() {
    let node = json!({"id": "1", "position": {"x": 0, "y": 0}});
    let read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(read.data, Value::Null);
    assert_eq!(serde_json::to_value(read).unwrap(), node);
    let read: NodeBase = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), node);
    let read: NodeBase<Option<u32>> = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), node);
}

#[test]
fn unknown_keys_of_position_and_measured_are_written_back() {
    let node = json!({"id": "1", "position": {"x": 1, "y": 2, "z": 3, "by": null}, "data": {},
        "measured": {"width": 10, "height": 20, "depth": {"n": 1}}});
    let mut read: NodeBase<Value> = serde_json::from_value(node.clone()).unwrap();
    assert_eq!(serde_json::to_value(&read).unwrap(), node);
    // what is set wins
    read.position.x = 9.0;
    let written = serde_json::to_value(&read).unwrap();
    assert_eq!(
        written["position"],
        json!({"x": 9, "y": 2, "z": 3, "by": null})
    );
}

#[test]
fn the_names_and_roles_for_screen_readers_keep_null_apart_from_missing() {
    let edge = |fields: &str| {
        let json = format!(r#"{{"id":"e","source":"a","target":"b"{fields}}}"#);
        let edge: EdgeBase<serde_json::Value> = serde_json::from_str(&json).unwrap();
        let written = serde_json::to_value(&edge).unwrap();
        assert_eq!(
            written,
            serde_json::from_str::<serde_json::Value>(&json).unwrap()
        );
        edge
    };
    assert_eq!(edge("").aria_label, None);
    assert_eq!(edge(r#","ariaLabel":null"#).aria_label, Some(None));
    let named = edge(r#","ariaLabel":"x","ariaRole":"button""#);
    assert_eq!(named.aria_label, Some(Some("x".into())));
    assert_eq!(named.aria_role.as_deref(), Some("button"));

    // `{ ...defaultEdgeOptions, ...edge }`
    let options = DefaultEdgeOptions {
        aria_label: Some(Some("shared".into())),
        aria_role: Some("link".into()),
        ..DefaultEdgeOptions::default()
    };
    let applied = options.apply_to(&edge(r#","ariaLabel":null"#));
    assert_eq!(applied.aria_label, Some(None));
    assert_eq!(applied.aria_role.as_deref(), Some("link"));
}
