//! Methods for apps.

use super::*;

#[gpui::test]
fn queries_and_updates(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);

    let near_a = Rect {
        x: 150.0,
        y: 50.0,
        width: 100.0,
        height: 100.0,
    };
    let around_a = Rect {
        x: 0.0,
        y: 0.0,
        width: 250.0,
        height: 200.0,
    };
    test.read(|flow| {
        let intersecting =
            |rect, partially| flow.get_intersecting_nodes(NodeOrRect::Rect(rect), partially);
        assert_eq!(intersecting(near_a, true), ["a"]);
        assert!(intersecting(near_a, false).is_empty());
        assert_eq!(intersecting(around_a, false), ["a"]);
        let a = NodeOrRect::Node("a");
        assert!(flow.get_intersecting_nodes(a, true).is_empty());
        assert!(flow.is_node_intersecting(a, near_a, true));
        assert_eq!(flow.get_node_connections("a", None, None).len(), 1);
        assert!(flow.get_node_connections("c", None, None).is_empty());
    });

    test.update(|flow, cx| flow.change_parent("b", Some("a"), cx));
    assert_eq!(test.position("b"), (0.0, 200.0));
    assert_eq!(
        test.read(|flow| flow.node_lookup()["b"].internals.position_absolute),
        XYPosition { x: 100.0, y: 300.0 }
    );

    test.update(|flow, cx| flow.update_edge("a-b", |edge| edge.target = "c".into(), cx));
    assert_eq!(test.edges(), [("a".to_string(), "c".to_string())]);

    test.update(|flow, cx| {
        let padding = Padding::All(PaddingWithUnit::Px(0.0));
        flow.fit_bounds(around_a, padding, TransitionOptions::default(), cx)
            .detach();
    });
    // 800x600 for 250x200, limited by the default max_zoom of 2
    assert_eq!(test.viewport().zoom, 2.0);
    let center = test.read(|flow| flow.flow_to_screen_position(XYPosition::new(125.0, 100.0)));
    assert_eq!(center, at(400.0, 300.0));
}

/// `toObject` has the measured nodes, the edges and the viewport as they are now.
#[gpui::test]
fn to_object_gives_the_flow_as_it_is(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.drag(at(150.0, 120.0), at(180.0, 160.0), NONE);
    test.drag(at(600.0, 100.0), at(610.0, 90.0), NONE);
    let flow = test.read(|flow| flow.to_object());
    let ids: Vec<_> = flow.nodes.iter().map(|node| node.id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "c"]);
    assert_eq!(flow.nodes[0].position, XYPosition { x: 130.0, y: 140.0 });
    let measured = flow.nodes[1].measured.unwrap();
    assert_eq!((measured.width, measured.height), (Some(100.0), Some(40.0)));
    assert_eq!(flow.edges[0].id, "a-b");
    assert_eq!((flow.viewport.x, flow.viewport.y), (12.0, -10.0), "panned");
}
