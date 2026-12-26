//! The additional components, driven through layers of a flow.

use gpui::Bounds;

use super::*;

/// The flow of [`abc`] with one layer in the foreground.
fn with_layer<Element: IntoElement>(
    render: impl Fn(&Entity<Flow>) -> Element + 'static,
) -> ReactFlowProps<()> {
    ReactFlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| render(flow).into_any_element()),
        )],
        ..abc()
    }
}

/// Stands for the content of a toolbar.
fn content() -> gpui::Div {
    div()
        .w(px(60.0))
        .h(px(20.0))
        .debug_selector(|| "content".into())
}

fn size_of(test: &mut Test, id: &str) -> (f64, f64) {
    test.read(|flow| {
        let size = get_node_dimensions(&flow.node_lookup()[id]);
        (size.width, size.height)
    })
}

#[gpui::test]
fn controls_change_the_flow(cx: &mut TestAppContext) {
    let mut test = Test::new(with_layer(Controls::new), cx);
    // four buttons of 26 pixels above the margin of 15 pixels
    let button = |index: f32| at(28.0, 600.0 - 15.0 - 104.0 + 13.0 + 26.0 * index);

    test.click(button(0.0), NONE);
    assert!((test.viewport().zoom - 1.2).abs() < 1e-9);
    test.click(button(1.0), NONE);
    assert!((test.viewport().zoom - 1.0).abs() < 1e-9);
    test.click(button(2.0), NONE);
    assert!(test.viewport().zoom > 1.0);

    test.click(button(3.0), NONE);
    assert!(!test.read(|flow| flow.props.nodes_draggable));
    test.click(button(3.0), NONE);
    assert!(test.read(|flow| flow.props.nodes_draggable));
}

#[gpui::test]
fn minimap_clicks_pans_and_zooms(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let log = clicks.clone();
    let mut test = Test::new(
        with_layer(move |flow| {
            let (nodes, positions) = (log.clone(), log.clone());
            MiniMap {
                pannable: true,
                zoomable: true,
                on_node_click: Some(Rc::new(move |node, _, _| {
                    nodes.borrow_mut().push(node.id.clone());
                })),
                on_click: Some(Rc::new(move |at, _, _| {
                    positions
                        .borrow_mut()
                        .push(format!("{:.0} {:.0}", at.x, at.y));
                })),
                ..MiniMap::new(flow)
            }
        }),
        cx,
    );
    // The view is 800x600 plus 5 * 4 on each side, 200x150 pixels: 4.2 flow units per pixel.
    // The minimap ends 15 pixels before the corner of the window.
    let on_minimap = |x: f32, y: f32| {
        let center = at(800.0 - 15.0 - 100.0, 600.0 - 15.0 - 75.0);
        center + at((x - 400.0) / 4.2, (y - 300.0) / 4.2)
    };
    test.click(on_minimap(150.0, 120.0), NONE);
    assert_eq!(clicks.take()[0], "a");
    test.click(on_minimap(400.0, 300.0), NONE);
    assert_eq!(clicks.take(), ["c", "400 300"]);

    let start = on_minimap(400.0, 100.0);
    test.press(start, NONE);
    test.move_to(start + at(10.0, 0.0), NONE);
    test.cx
        .simulate_mouse_up(start + at(10.0, 0.0), MouseButton::Left, NONE);
    // the space around the flow does not count for the speed, like upstream
    let Viewport { x, y, .. } = test.viewport();
    assert!((x + 40.0).abs() < 0.01 && y == 0.0, "{x} {y}");
    assert!(clicks.take().is_empty(), "a drag is no click");

    test.cx.simulate_event(ScrollEvent {
        position: start,
        delta: ScrollDelta::Pixels(at(0.0, 100.0)),
        ..ScrollEvent::default()
    });
    assert!(test.viewport().zoom > 1.0);
}

#[gpui::test]
fn node_toolbar_follows_the_selection(cx: &mut TestAppContext) {
    let mut test = Test::new(
        with_layer(|flow| NodeToolbar::new(flow, ["a"]).child(content())),
        cx,
    );
    assert_eq!(test.cx.debug_bounds("content"), None);
    test.click(at(150.0, 120.0), NONE);
    // centered on 100..200, 10 pixels above 100
    let expected = Bounds::new(at(120.0, 70.0), size(px(60.0), px(20.0)));
    assert_eq!(test.cx.debug_bounds("content"), Some(expected));
    test.click(at(700.0, 100.0), NONE);
    assert_eq!(test.cx.debug_bounds("content"), None);
}

#[gpui::test]
fn node_toolbar_keeps_its_size_when_zoomed(cx: &mut TestAppContext) {
    let props = with_layer(|flow| {
        NodeToolbar {
            is_visible: Some(true),
            position: Position::Right,
            align: Align::End,
            ..NodeToolbar::new(flow, ["a", "b"])
        }
        .child(content())
    });
    let mut test = Test::new(props, cx);
    test.update(|flow, cx| {
        let viewport = Viewport {
            x: 10.0,
            y: 20.0,
            zoom: 0.5,
        };
        flow.set_viewport(viewport, TransitionOptions::default(), cx);
    });
    // right of 200 and ending at 340, the bounds of both nodes
    let expected = Bounds::new(at(120.0, 170.0), size(px(60.0), px(20.0)));
    assert_eq!(test.cx.debug_bounds("content"), Some(expected));
}

#[gpui::test]
fn edge_toolbar_is_at_the_center(cx: &mut TestAppContext) {
    let props = with_layer(|flow| {
        EdgeToolbar {
            is_visible: Some(true),
            ..EdgeToolbar::new(flow, "a-b")
        }
        .child(content())
    });
    let test = Test::new(props, cx);
    let bounds = test.cx.debug_bounds("content").unwrap();
    // from the bottom of a at 140 to the top of b at 300
    assert_eq!(bounds.center(), at(150.0, 220.0));
}

#[gpui::test]
fn resizer_changes_size_and_position(cx: &mut TestAppContext) {
    let ends = Rc::new(RefCell::new(Vec::new()));
    let log = ends.clone();
    let props = with_layer(move |flow| {
        let log = log.clone();
        NodeResizer {
            on_resize_end: Some(Rc::new(move |params, _, _| {
                log.borrow_mut().push((params.width, params.height));
            })),
            ..NodeResizer::new(flow, "a")
        }
    });
    let mut test = Test::new(props, cx);

    // handle at the bottom right
    test.press(at(200.0, 140.0), NONE);
    test.move_to(at(230.0, 160.0), NONE);
    assert_eq!(
        test.read(|flow| flow.node_lookup()["a"].resizing),
        Some(true)
    );
    test.cx
        .simulate_mouse_up(at(230.0, 160.0), MouseButton::Left, NONE);
    assert_eq!(size_of(&mut test, "a"), (130.0, 60.0));
    assert_eq!(test.position("a"), (100.0, 100.0));
    assert_eq!(
        test.read(|flow| flow.node_lookup()["a"].resizing),
        Some(false)
    );
    assert_eq!(ends.take(), [(130.0, 60.0)]);

    // line on the left
    test.press(at(100.0, 115.0), NONE);
    test.move_to(at(80.0, 150.0), NONE);
    test.cx
        .simulate_mouse_up(at(80.0, 150.0), MouseButton::Left, NONE);
    assert_eq!(size_of(&mut test, "a"), (150.0, 60.0));
    assert_eq!(test.position("a"), (80.0, 100.0));

    // the resize is over
    test.move_to(at(300.0, 300.0), NONE);
    assert_eq!(size_of(&mut test, "a"), (150.0, 60.0));
}
