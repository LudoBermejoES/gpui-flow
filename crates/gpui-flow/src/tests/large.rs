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

/// Presses and returns what took the focus, and whether gpui finds it within the flow before the
/// next frame, for `contains_focused` and for the actions that are dispatched.
fn press_before_a_frame(test: &mut Test, position: Point<Pixels>) -> (Option<String>, bool) {
    let flow = test.flow.clone();
    test.cx.update(|window, cx| {
        let press = MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: NONE,
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(press.to_platform_input(), cx);
        let focused = match flow.read(cx).focused_element(window) {
            Some(Target::Node(id) | Target::Edge(id)) => Some(id),
            _ => None,
        };
        (focused, flow.focus_handle(cx).contains_focused(window, cx))
    })
}

#[gpui::test]
fn a_pressed_node_is_within_the_flow_before_the_next_frame(cx: &mut TestAppContext) {
    // `n4` and `n5` are in view, away from both ends of the order
    let mut props = row();
    props.default_viewport.x = -1600.0;
    let mut test = Test::new(props, cx);
    let pressed = press_before_a_frame(&mut test, at(150.0, 120.0));
    assert_eq!(pressed, (Some("n4".into()), true));
}

/// `edge` among three edges and six nodes far to the right, so that it is at neither end of the
/// order. Its ends `s` and `t` are 500 above the pane.
fn above_the_pane(edge: Edge<()>) -> FlowProps<()> {
    let mut nodes: Vec<_> = (0..6)
        .map(|i| node(&format!("f{i}"), 3000.0 + 200.0 * f64::from(i), 100.0))
        .collect();
    for (id, x) in [("s", 100.0), ("t", 500.0)] {
        nodes.push(Node {
            source_position: Some(Position::Bottom),
            target_position: Some(Position::Bottom),
            ..node(id, x, -500.0)
        });
    }
    let filler = |i: usize| Edge::new(format!("e{i}"), format!("f{i}"), format!("f{}", i + 1));
    FlowProps {
        default_nodes: Some(nodes),
        default_edges: Some(vec![filler(0), filler(1), edge, filler(2)]),
        ..FlowProps::default()
    }
}

fn far_edge() -> Edge<()> {
    Edge::new("far", "s", "t")
}

#[gpui::test]
fn a_step_edge_that_reaches_into_the_view_can_be_pressed(cx: &mut TestAppContext) {
    let edge = Edge {
        r#type: Some("smoothstep".into()),
        path_options: Some(PathOptions {
            offset: Some(700.0),
            ..PathOptions::default()
        }),
        ..far_edge()
    };
    let mut test = Test::new(above_the_pane(edge), cx);
    // the path goes 700 down from the handles at -460
    let pressed = press_before_a_frame(&mut test, at(350.0, 240.0));
    assert_eq!(pressed, (Some("far".into()), true));
}

#[gpui::test]
fn the_label_of_an_edge_can_be_pressed_far_from_its_path(cx: &mut TestAppContext) {
    let renderer: EdgeRenderer<()> = Rc::new(|props: &EdgeProps<()>, _: &crate::Flow<()>| {
        let path = get_edge_path(ConnectionLineType::Straight, props.position);
        BaseEdge {
            label: Some(EdgeText::new(350.0, 200.0, "label")),
            ..BaseEdge::new(path)
        }
    });
    let edge = Edge {
        r#type: Some("away".into()),
        ..far_edge()
    };
    let mut props = above_the_pane(edge);
    props.edge_types.insert("away".into(), renderer);
    let mut test = Test::new(props, cx);
    let pressed = press_before_a_frame(&mut test, at(350.0, 200.0));
    assert_eq!(pressed, (Some("far".into()), true));
}

#[gpui::test]
fn the_end_of_a_reconnectable_edge_can_be_pressed_far_from_the_node(cx: &mut TestAppContext) {
    let edge = Edge {
        r#type: Some("straight".into()),
        ..far_edge()
    };
    let mut props = above_the_pane(edge);
    props.edges_reconnectable = true;
    // the circle at the source reaches 600 down from its handle at -460
    props.reconnect_radius = 300.0;
    let mut test = Test::new(props, cx);
    let pressed = press_before_a_frame(&mut test, at(150.0, 100.0));
    assert_eq!(pressed, (Some("far".into()), true));
}

#[gpui::test]
fn the_handle_of_a_node_without_a_width_can_be_pressed(cx: &mut TestAppContext) {
    let mut props = above_the_pane(far_edge());
    let flat = Node {
        width: Some(0.0),
        ..node("flat", 300.0, 100.0)
    };
    props.default_nodes.as_mut().unwrap().insert(3, flat);
    let mut test = Test::new(props, cx);
    let pressed = press_before_a_frame(&mut test, at(300.0, 101.0));
    assert_eq!(pressed, (Some("flat".into()), true));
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
