//! What is far outside the pane is drawn with less, and still acts as if it were on it.

use super::*;

/// `n0` to `n9` in a row, the pane shows the first two.
fn row() -> FlowProps<()> {
    let nodes = (0..10).map(|i| node(&format!("n{i}"), 100.0 + 400.0 * f64::from(i), 100.0));
    FlowProps {
        default_nodes: Some(nodes.collect()),
        // the view stays, so that the focus goes to nodes outside of it
        auto_pan_on_node_focus: false,
        ..FlowProps::default()
    }
}

fn focused(test: &mut Test) -> Option<String> {
    let flow = test.flow.clone();
    test.cx
        .update(|window, cx| match flow.read(cx).focused_element(window) {
            Some(Target::Node(id) | Target::Edge(id)) => Some(id),
            _ => None,
        })
}

fn press_keys(test: &mut Test, keys: &str) {
    test.cx.simulate_keystrokes(keys);
    test.cx.run_until_parked();
}

#[gpui::test]
fn tab_goes_through_the_nodes_outside_the_view(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    for i in 0..10 {
        press_keys(&mut test, "tab");
        assert_eq!(focused(&mut test), Some(format!("n{i}")));
    }
    for i in (0..9).rev() {
        press_keys(&mut test, "shift-tab");
        assert_eq!(focused(&mut test), Some(format!("n{i}")));
    }
}

#[gpui::test]
fn shift_tab_from_the_flow_goes_to_the_last_node(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    press_keys(&mut test, "shift-tab");
    assert_eq!(focused(&mut test), Some("n9".into()));
}

#[gpui::test]
fn tab_goes_on_from_a_node_outside_the_view(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    press_keys(&mut test, "tab tab tab tab tab tab");
    // selected and unselected, the focus goes to the flow
    press_keys(&mut test, "enter escape");
    assert_eq!(focused(&mut test), None);
    press_keys(&mut test, "tab");
    assert_eq!(focused(&mut test), Some("n6".into()));
    press_keys(&mut test, "enter backspace tab");
    assert_eq!(focused(&mut test), Some("n7".into()));
}

#[gpui::test]
fn a_screen_reader_gets_the_nodes_outside_the_view(cx: &mut TestAppContext) {
    let test = Test::new(row(), cx);
    test.cx.simulate_accessibility_activation();
    test.cx.run_until_parked();
    let tree = test.cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("a tree");
    assert_eq!(tree.matches("\"role_description\": \"node\"").count(), 10);
}

#[gpui::test]
fn a_painter_of_an_edge_outside_the_view_still_runs(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let seen = painted.clone();
    let paint = move |_: &EdgePaintProps, _: &mut Window, _: &mut App| seen.set(true);
    let renderer: EdgeRenderer<()> =
        Rc::new(move |props: &EdgeProps<()>, _: &crate::Flow<()>| BaseEdge {
            painter: Some(EdgePainter::new(paint.clone())),
            ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
        });
    let mut props = row();
    props.default_edges = Some(vec![Edge {
        r#type: Some("own".into()),
        ..Edge::new("far", "n8", "n9")
    }]);
    props.edge_types.insert("own".into(), renderer);
    Test::new(props, cx);
    assert!(painted.get());
}

/// Before the next frame, gpui looks for the focused element in the last one: for
/// `contains_focused` and for the actions that are dispatched.
#[gpui::test]
fn a_pressed_node_is_within_the_flow_before_the_next_frame(cx: &mut TestAppContext) {
    // `n4` and `n5` are in view, away from both ends of the order
    let mut props = row();
    props.default_viewport.x = -1600.0;
    let test = Test::new(props, cx);
    let flow = test.flow.clone();
    let within = test.cx.update(|window, cx| {
        let press = MouseDownEvent {
            position: at(150.0, 120.0),
            button: MouseButton::Left,
            modifiers: NONE,
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(press.to_platform_input(), cx);
        let handle = flow.focus_handle(cx);
        assert!(!handle.is_focused(window), "the node takes the focus");
        handle.contains_focused(window, cx)
    });
    assert!(within);
}

/// Two edges with one id have one element, also in front of an edge that is reconnected and not
/// drawn.
#[gpui::test]
fn a_reconnected_edge_that_is_not_drawn_keeps_its_place(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            default_nodes: Some(vec![
                node("a", 100.0, 100.0),
                node("b", 100.0, 300.0),
                node("c", 400.0, 100.0),
                node("d", 400.0, 300.0),
            ]),
            default_edges: Some(vec![
                Edge::new("twice", "a", "b"),
                Edge::new("twice", "a", "b"),
                Edge::new("far", "c", "d"),
            ]),
            edges_reconnectable: true,
            only_render_visible_elements: true,
            ..FlowProps::default()
        },
        cx,
    );
    // the end of `far` at `d`
    test.press(at(450.0, 295.0), NONE);
    test.move_to(at(600.0, 400.0), NONE);
    // `c` and `d` leave the view
    test.update(|flow, cx| {
        let viewport = Viewport {
            x: 450.0,
            ..Viewport::default()
        };
        flow.set_viewport(viewport, TransitionOptions::default(), cx)
            .detach();
    });
    let place = test.read(|flow| {
        assert!(flow.reconnecting_edge().is_some());
        let far = &flow.focus_stops[&Target::Edge("far".into())];
        flow.stop_order.iter().position(|stop| stop == far)
    });
    assert_eq!(place, Some(1));
}
