//! Dragging the ends of edges to other handles.

use super::*;

/// Ends of the edge from `a` to `b`, inside the areas next to the handles.
const SOURCE_END: (f32, f32) = (150.0, 152.0);
const TARGET_END: (f32, f32) = (150.0, 288.0);

fn reconnectable() -> ReactFlowProps<()> {
    ReactFlowProps {
        edges_reconnectable: true,
        ..abc()
    }
}

/// Moves reconnected edges like an app does.
fn apply_reconnects(test: &mut Test) {
    let flow = test.flow.clone();
    test.cx.update(|_, cx| {
        cx.subscribe(&flow, |flow, event, cx| {
            if let FlowEvent::Reconnect { edge, connection } = event {
                flow.update(cx, |flow, cx| {
                    let options = ReconnectEdgeOptions::default();
                    let edges = reconnect_edge(edge, connection.clone(), flow.edges(), options);
                    flow.set_edges(edges, cx);
                });
            }
        })
        .detach();
    });
}

fn connect_events(test: &mut Test) -> Vec<String> {
    let mut events = test.take_events();
    events.retain(|event| event.contains("onnect"));
    events
}

#[gpui::test]
fn drags_the_target_end_to_another_node(cx: &mut TestAppContext) {
    let mut test = Test::new(reconnectable(), cx);
    apply_reconnects(&mut test);
    let (x, y) = TARGET_END;
    test.press(at(x, y), NONE);
    test.move_to(at(x + 2.0, y), NONE);
    test.move_to(at(300.0, 200.0), NONE);
    test.read(|flow| {
        assert_eq!(flow.connection().unwrap().from_handle.node_id, "a");
        assert!(
            flow.base_edge(&flow.edges()[0]).is_none(),
            "the connection line replaces the edge"
        );
    });
    test.move_to(at(450.0, 301.0), NONE);
    test.cx
        .simulate_mouse_up(at(450.0, 301.0), MouseButton::Left, NONE);
    assert_eq!(test.edges(), [("a".into(), "c".into())]);
    assert!(test.read(|flow| flow.base_edge(&flow.edges()[0]).is_some()));
    assert_eq!(
        connect_events(&mut test),
        [
            "ReconnectStart",
            "ConnectStart",
            "Reconnect",
            "ConnectEnd",
            "ReconnectEnd"
        ]
    );
}

#[gpui::test]
fn drags_the_source_end_at_any_zoom(cx: &mut TestAppContext) {
    let mut test = Test::new(
        ReactFlowProps {
            default_viewport: Viewport {
                x: 0.0,
                y: -100.0,
                zoom: 1.5,
            },
            ..reconnectable()
        },
        cx,
    );
    apply_reconnects(&mut test);
    let screen = |x: f32, y: f32| at(x * 1.5, y * 1.5 - 100.0);
    let (x, y) = SOURCE_END;
    // to the source handle of c, the areas grow with the zoom
    test.drag(screen(x + 9.0, y), screen(450.0, 339.0), NONE);
    assert_eq!(test.edges(), [("c".into(), "b".into())]);
}

#[gpui::test]
fn dropping_an_end_on_the_pane_keeps_the_edge(cx: &mut TestAppContext) {
    let mut test = Test::new(reconnectable(), cx);
    apply_reconnects(&mut test);
    let (x, y) = TARGET_END;
    test.drag(at(x, y), at(600.0, 100.0), NONE);
    assert_eq!(test.edges(), [("a".into(), "b".into())]);
    assert_eq!(
        connect_events(&mut test),
        [
            "ReconnectStart",
            "ConnectStart",
            "ConnectEnd",
            "ReconnectEnd"
        ]
    );
    // without a drag it is a click on the edge
    test.click(at(x, y), NONE);
    assert_eq!(test.selected(), ["a-b"]);
    assert!(connect_events(&mut test).is_empty());
}

#[gpui::test]
fn ends_when_the_fixed_node_is_deleted(cx: &mut TestAppContext) {
    let mut test = Test::new(reconnectable(), cx);
    apply_reconnects(&mut test);
    let (x, y) = TARGET_END;
    test.press(at(x, y), NONE);
    test.move_to(at(300.0, 200.0), NONE);
    test.update(|flow, cx| flow.delete_elements(&["a"], &[], cx));
    test.move_to(at(450.0, 301.0), NONE);
    test.cx
        .simulate_mouse_up(at(450.0, 301.0), MouseButton::Left, NONE);
    let events = connect_events(&mut test);
    assert_eq!(
        events,
        [
            "ReconnectStart",
            "ConnectStart",
            "ConnectEnd",
            "ReconnectEnd"
        ]
    );
}

#[gpui::test]
fn the_edge_overrides_the_flow(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let anchors = |test: &mut Test, edges_reconnectable, reconnectable| {
        test.update(|flow, cx| {
            flow.props.edges_reconnectable = edges_reconnectable;
            let edge = Edge {
                reconnectable,
                ..Edge::new("a-b", "a", "b")
            };
            flow.set_edges(vec![Arc::new(edge)], cx);
        });
        [SOURCE_END, TARGET_END].map(|(x, y)| {
            let at = XYPosition::new(x.into(), y.into());
            matches!(
                test.read(|flow| flow.target_at(at)),
                Target::EdgeAnchor { .. }
            )
        })
    };
    use Reconnectable::{Both, Neither, Only};
    assert_eq!(
        anchors(&mut test, false, None),
        [false, false],
        "the default"
    );
    assert_eq!(anchors(&mut test, true, None), [true, true]);
    assert_eq!(anchors(&mut test, true, Some(Neither)), [false, false]);
    assert_eq!(anchors(&mut test, false, Some(Both)), [true, true]);
    assert_eq!(
        anchors(&mut test, false, Some(Only(HandleType::Source))),
        [true, false]
    );
    assert_eq!(
        anchors(&mut test, true, Some(Only(HandleType::Target))),
        [false, true]
    );

    test.update(|flow, _| {
        flow.props.default_edge_options = Some(DefaultEdgeOptions {
            reconnectable: Some(Both),
            ..DefaultEdgeOptions::default()
        });
    });
    assert_eq!(anchors(&mut test, false, None), [true, true]);
    assert_eq!(anchors(&mut test, false, Some(Neither)), [false, false]);
}
