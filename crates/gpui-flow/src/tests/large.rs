//! What is far outside the pane is drawn with less, and still acts as if it were on it.

use super::*;
use crate::edges::PAINTED;
use gpui::{Bounds, ContentMask, PaintedPath, Primitive};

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
    // around both ends, which xyflow leaves to the browser
    press_keys(&mut test, "shift-tab");
    assert_eq!(focused(&mut test), Some("n9".into()));
    press_keys(&mut test, "tab");
    assert_eq!(focused(&mut test), Some("n0".into()));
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

/// One custom node at the top left, which `renderer` draws.
fn one_custom(renderer: NodeRenderer<()>) -> FlowProps<()> {
    FlowProps {
        default_nodes: Some(vec![Node {
            r#type: Some("custom".into()),
            ..node("a", 100.0, 100.0)
        }]),
        node_types: [("custom".to_string(), renderer)].into(),
        ..FlowProps::default()
    }
}

/// Pans so far that the node is far left of the pane, or back.
fn pan_away(test: &mut Test, away: bool) {
    let x = if away { -3000.0 } else { 0.0 };
    test.update(|flow, cx| {
        let viewport = Viewport {
            x,
            ..Viewport::default()
        };
        flow.set_viewport(viewport, TransitionOptions::default(), cx)
            .detach();
    });
    let right = test.read(|flow| {
        flow.flow_to_screen_position(XYPosition::new(200.0, 100.0))
            .x
    });
    assert_eq!(right < px(-500.0), away);
}

#[gpui::test]
fn state_in_a_node_outside_the_view_is_kept(cx: &mut TestAppContext) {
    let made = Rc::new(Cell::new(0));
    let count = made.clone();
    let renderer = move |_: NodeProps<()>, window: &mut Window, cx: &mut App| {
        let count = count.clone();
        window.use_keyed_state("state-of-a", cx, move |_, _| count.set(count.get() + 1));
        div().size_full().into_any_element()
    };
    let mut test = Test::new(one_custom(Rc::new(renderer)), cx);
    let before = made.get();
    pan_away(&mut test, true);
    pan_away(&mut test, false);
    assert_eq!(made.get(), before);
}

#[gpui::test]
fn a_focused_input_in_a_node_outside_the_view_gets_its_keys(cx: &mut TestAppContext) {
    let input = cx.update(|cx| cx.focus_handle());
    let typed = Rc::new(Cell::new(0));
    let (tracked, count) = (input.clone(), typed.clone());
    let renderer = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let count = count.clone();
        let child = div().id("input").track_focus(&tracked).size_full();
        child
            .on_key_down(move |_, _, _| count.set(count.get() + 1))
            .into_any_element()
    };
    let mut test = Test::new(one_custom(Rc::new(renderer)), cx);
    test.cx.update(|window, cx| window.focus(&input, cx));
    test.cx.run_until_parked();
    pan_away(&mut test, true);
    press_keys(&mut test, "x y");
    assert_eq!(typed.get(), 2);
}

/// A drag of an element in a node, such as a slider, not of the node.
#[gpui::test]
fn a_drag_inside_a_node_goes_on_when_the_node_leaves_the_view(cx: &mut TestAppContext) {
    struct Knob;
    let moves = Rc::new(Cell::new(0));
    let count = moves.clone();
    let renderer = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let count = count.clone();
        div()
            .id("knob")
            .occlude()
            .size_full()
            .on_drag(Knob, |_, _, _, cx| cx.new(|_| gpui::Empty))
            .on_drag_move::<Knob>(move |_, _, _| count.set(count.get() + 1))
            .into_any_element()
    };
    let mut test = Test::new(one_custom(Rc::new(renderer)), cx);
    test.press(at(150.0, 120.0), NONE);
    test.move_to(at(170.0, 120.0), NONE);
    test.move_to(at(180.0, 120.0), NONE);
    pan_away(&mut test, true);
    let before = moves.get();
    assert!(before > 0, "the drag did not start");
    test.move_to(at(400.0, 300.0), NONE);
    assert!(moves.get() > before);
}

/// The pane starts at 80, 50 of the window.
struct Inset(Entity<crate::Flow<()>>);

impl Render for Inset {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let inset = div().size_full().pl(px(80.0)).pt(px(50.0));
        inset.child(self.0.clone())
    }
}

/// The bounds that gpui gives a path, at a scale of 1 and without clipping.
fn bounds_of(path: gpui::Path) -> Bounds<Pixels> {
    let far = Bounds {
        origin: at(-1e5, -1e5),
        size: size(px(2e5), px(2e5)),
    };
    let painted = PaintedPath::new(path, 1.0, ContentMask { bounds: far }, gpui::black().into());
    let bounds = *Primitive::from(painted).bounds();
    let length = |length: gpui::ScaledPixels| px(length.as_f32());
    Bounds {
        origin: point(length(bounds.origin.x), length(bounds.origin.y)),
        size: size(length(bounds.size.width), length(bounds.size.height)),
    }
}

/// Lines and markers at the border of an 800x600 pane, in pane coordinates, panned by 1000, 500.
#[gpui::test]
fn what_shows_of_an_edge_at_the_border_is_painted(cx: &mut TestAppContext) {
    let renderer: EdgeRenderer<()> = Rc::new(|props: &EdgeProps<()>, _: &crate::Flow<()>| {
        let at = |x: f64, y: f64| XYPosition::new(x + 1000.0, y + 500.0);
        let line = |from: (f64, f64), to: (f64, f64)| {
            vec![
                PathCommand::MoveTo(at(from.0, from.1)),
                PathCommand::LineTo(at(to.0, to.1)),
            ]
        };
        let arrow = EdgeMarker {
            width: Some(200.0),
            height: Some(200.0),
            // to the right, so that it lies left of the end
            orient: Some("0".into()),
            ..EdgeMarker::new(MarkerType::ArrowClosed)
        };
        let (commands, marker, stroke_width) = match props.edge.id.as_str() {
            "out on the right" => (line((900.0, 40.0), (1100.0, 40.0)), None, 1.0),
            "across the right" => (line((700.0, 80.0), (900.0, 80.0)), None, 1.0),
            "out on the left" => (line((-70.0, 120.0), (-30.0, 120.0)), None, 1.0),
            "across the left" => (line((-70.0, 160.0), (30.0, 160.0)), None, 1.0),
            "out below" => (line((100.0, 640.0), (300.0, 640.0)), None, 1.0),
            "arrow in" => (
                line((1000.0, 240.0), (830.0, 240.0)),
                Some(EdgeMarkerType::Marker(arrow)),
                1.0,
            ),
            "arrow out" => (
                line((1200.0, 300.0), (1000.0, 300.0)),
                Some(EdgeMarkerType::Marker(arrow)),
                1.0,
            ),
            "custom in" => (
                line((1000.0, 360.0), (850.0, 360.0)),
                Some(EdgeMarkerType::Custom("bar".into())),
                1.0,
            ),
            "custom out" => (
                line((1200.0, 420.0), (1000.0, 420.0)),
                Some(EdgeMarkerType::Custom("bar".into())),
                1.0,
            ),
            // only the miter of the corner shows
            "corner" => {
                let mut commands = line((930.0, 452.0), (830.0, 480.0));
                commands.push(PathCommand::LineTo(at(930.0, 508.0)));
                (commands, None, 20.0)
            }
            other => panic!("unknown edge {other}"),
        };
        BaseEdge {
            marker_end: marker,
            stroke_width,
            ..BaseEdge::new(EdgePath {
                path: Path(commands),
                label_x: 0.0,
                label_y: 0.0,
                offset_x: 0.0,
                offset_y: 0.0,
            })
        }
    });
    // from the end of the path 100 back into it
    let bar = CustomMarker::new(Path(vec![
        PathCommand::MoveTo(XYPosition::new(0.0, -5.0)),
        PathCommand::LineTo(XYPosition::new(100.0, -5.0)),
        PathCommand::LineTo(XYPosition::new(100.0, 5.0)),
        PathCommand::LineTo(XYPosition::new(0.0, 5.0)),
    ]));
    let ids = [
        "out on the right",
        "across the right",
        "out on the left",
        "across the left",
        "out below",
        "arrow in",
        "arrow out",
        "custom in",
        "custom out",
        "corner",
    ];
    let edges = ids.map(|id| Edge {
        r#type: Some("shape".into()),
        ..Edge::new(id, "s", "t")
    });
    let props = FlowProps {
        default_nodes: Some(vec![node("s", 0.0, 0.0), node("t", 0.0, 100.0)]),
        default_edges: Some(edges.into()),
        default_viewport: Viewport {
            x: -1000.0,
            y: -500.0,
            zoom: 1.0,
        },
        edge_types: [("shape".to_string(), renderer)].into(),
        markers: Rc::new([("bar".to_string(), bar)].into()),
        ..FlowProps::default()
    };
    let (_, cx) = cx.add_window_view(|_, cx| Inset(cx.new(|cx| crate::Flow::new(props, cx))));
    cx.simulate_resize(size(px(880.0), px(650.0)));
    cx.run_until_parked();
    PAINTED.take();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let painted: Vec<_> = PAINTED.take().into_iter().map(bounds_of).collect();
    // the paths around the height of each case, from left to right in window coordinates
    let around = |y: f32| {
        let y = px(y + 50.0);
        let near = painted
            .iter()
            .filter(|path| path.top() <= y + px(9.0) && path.bottom() >= y - px(9.0));
        near.map(|path| (path.left(), path.right()))
            .collect::<Vec<_>>()
    };
    let (left, right) = (px(80.0), px(880.0));
    for y in [40.0, 120.0, 640.0, 300.0, 420.0] {
        assert_eq!(around(y), [], "{y}");
    }
    for y in [80.0, 160.0] {
        let [(from, to)] = around(y)[..] else {
            panic!("{y}: {:?}", around(y));
        };
        assert!(from < right && to > left, "{y}");
    }
    // the markers without their lines, which are outside: fill and stroke of the arrow
    for (y, count) in [(240.0, 2), (360.0, 1)] {
        let paths = around(y);
        assert_eq!(paths.len(), count, "{y}: {paths:?}");
        for (from, to) in paths {
            assert!(from < right && to < right + px(60.0), "{y}: {from} {to}");
        }
    }
    let [(from, _)] = around(480.0)[..] else {
        panic!("{:?}", around(480.0));
    };
    assert!(from < right, "{from}");
}

#[gpui::test]
fn a_screen_reader_gets_the_edges_and_handles_outside_the_view(cx: &mut TestAppContext) {
    let mut props = row();
    let edges = (1..10).map(|i| Edge::new(format!("e{i}"), format!("n{}", i - 1), format!("n{i}")));
    props.default_edges = Some(edges.collect());
    let test = Test::new(props, cx);
    test.cx.simulate_accessibility_activation();
    test.cx.run_until_parked();
    let tree = test.cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("a tree");
    let count = |what: &str| tree.matches(what).count();
    assert_eq!(count("\"role_description\": \"edge\""), 9);
    assert_eq!(count("\"role_description\": \"node\""), 10);
    assert_eq!(count("\"label\": \"Handle\""), 20);
}

#[gpui::test]
fn a_handle_far_from_its_node_can_be_pressed(cx: &mut TestAppContext) {
    let renderer = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let handle = props.handle(HandleType::Source, Position::Left);
        let handle = handle.left(px(-700.0));
        div()
            .size_full()
            .relative()
            .child(handle)
            .into_any_element()
    };
    let mut props = above_the_pane(far_edge());
    let long = Node {
        r#type: Some("long".into()),
        ..node("long", 1000.0, 100.0)
    };
    props.default_nodes.as_mut().unwrap().insert(3, long);
    props.node_types.insert("long".into(), Rc::new(renderer));
    let mut test = Test::new(props, cx);
    // 700 left of the node, at the middle of its height
    let pressed = press_before_a_frame(&mut test, at(300.0, 120.0));
    assert_eq!(pressed, (Some("long".into()), true));
}

/// gpui keeps the offset with the element, so the element has to be laid out in every frame.
#[gpui::test]
fn the_scroll_position_in_a_node_outside_the_view_is_kept(cx: &mut TestAppContext) {
    let top = Rc::new(Cell::new(px(0.0)));
    let seen = top.clone();
    let renderer = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let seen = seen.clone();
        let record = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            seen.set(bounds.top());
        };
        let content = gpui::canvas(record, |_, _, _, _| {}).w_full().h(px(200.0));
        div()
            .id("scroller")
            .occlude()
            .overflow_y_scroll()
            .size_full()
            .child(content)
            .into_any_element()
    };
    let mut test = Test::new(one_custom(Rc::new(renderer)), cx);
    let start = top.get();
    test.cx.simulate_event(ScrollEvent {
        position: at(150.0, 120.0),
        delta: ScrollDelta::Pixels(at(0.0, -50.0)),
        ..ScrollEvent::default()
    });
    test.cx.run_until_parked();
    let scrolled = top.get();
    assert_eq!(scrolled, start - px(50.0), "the content did not scroll");
    pan_away(&mut test, true);
    pan_away(&mut test, false);
    assert_eq!(top.get(), scrolled);
}
