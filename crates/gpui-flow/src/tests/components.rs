//! The additional components, driven through layers of a flow.

use gpui::{Bounds, TouchDragEvent, TouchPhase};

use super::{touch::touch, *};

/// The flow of [`abc`] with one layer in the foreground.
fn with_layer<Element: IntoElement>(
    render: impl Fn(&Entity<Flow>) -> Element + 'static,
) -> FlowProps<()> {
    FlowProps {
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
    // the space around the flow does not count for the speed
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
        flow.set_viewport(viewport, TransitionOptions::default(), cx)
            .detach();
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

/// The minimap cases of `minimap.spec.ts`: a third node is hidden.
#[gpui::test]
fn minimap_shows_the_visible_nodes_and_viewport(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_nodes: Some(vec![
            node("a", 100.0, 100.0),
            node("b", 400.0, 300.0),
            Node {
                hidden: Some(true),
                ..node("hidden", 700.0, 100.0)
            },
        ]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let flow = test.flow.clone();
    let shown = |test: &mut Test| {
        test.cx.update(|_, cx| {
            let nodes = MiniMap::new(&flow).nodes(cx);
            let at = |(node, rect): (Arc<Node<()>>, Rect)| (node.id.clone(), rect.x, rect.y);
            nodes.into_iter().map(at).collect::<Vec<_>>()
        })
    };
    let visible = |test: &mut Test| test.cx.update(|_, cx| MiniMap::new(&flow).view(cx).view_bb);
    let rect = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    let a = ("a".to_string(), 100.0, 100.0);
    let b = ("b".to_string(), 400.0, 300.0);
    assert_eq!(shown(&mut test), [a, b.clone()]);
    assert_eq!(visible(&mut test), rect(0.0, 0.0, 800.0, 600.0));

    test.drag(at(150.0, 120.0), at(250.0, 170.0), NONE);
    assert_eq!(shown(&mut test), [("a".to_string(), 200.0, 150.0), b]);

    test.press(at(700.0, 500.0), NONE);
    test.move_to(at(800.0, 550.0), NONE);
    test.cx
        .simulate_mouse_up(at(800.0, 550.0), MouseButton::Left, NONE);
    assert_eq!(visible(&mut test), rect(-100.0, -50.0, 800.0, 600.0));
    test.update(|flow, cx| flow.zoom_to(2.0, TransitionOptions::default(), cx).detach());
    // zoomed around the center of the pane
    assert_eq!(visible(&mut test), rect(100.0, 100.0, 400.0, 300.0));
}

/// `minimap-size.ts`: the size is the one of the element, and the view box keeps its ratio.
#[gpui::test]
fn minimap_takes_its_width_and_height(cx: &mut TestAppContext) {
    let minimap = |flow: &Entity<Flow>| MiniMap {
        width: 240.0,
        height: 180.0,
        ..MiniMap::new(flow)
    };
    let mut test = Test::new(with_layer(minimap), cx);
    let flow = test.flow.clone();
    let view = test.cx.update(|_, cx| minimap(&flow).view(cx));
    // the pane is in view: 800 / 240 flow units per pixel and 5 of those pixels around it
    let around = 5.0 * 800.0 / 240.0;
    let expected = [-around, -around, 800.0 + 2.0 * around, 600.0 + 2.0 * around];
    let Rect {
        x,
        y,
        width,
        height,
    } = view.view_box;
    for (value, expected) in [x, y, width, height].into_iter().zip(expected) {
        assert!((value - expected).abs() < 1e-9, "{value} {expected}");
    }
    // the bottom right corner of a panel, 15 pixels from the one of the window
    let inside = at(800.0 - 15.0 - 239.0, 600.0 - 15.0 - 179.0);
    let outside = at(800.0 - 15.0 - 242.0, 600.0 - 15.0 - 179.0);
    test.drag(outside, outside - at(20.0, 0.0), NONE);
    assert_ne!(
        test.viewport(),
        Viewport::default(),
        "beside it is the pane"
    );
    test.update(|flow, cx| {
        flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
            .detach()
    });
    test.drag(inside, inside + at(20.0, 20.0), NONE);
    assert_eq!(
        test.viewport(),
        Viewport::default(),
        "the minimap keeps the drag"
    );
}

/// `toggles the interactivity` and the disabled zoom buttons.
#[gpui::test]
fn controls_lock_the_flow_and_disable_zoom(cx: &mut TestAppContext) {
    let zooms = Rc::new(Cell::new(0));
    let zooms_out = Rc::new(Cell::new(0));
    let (log, log_out) = (zooms.clone(), zooms_out.clone());
    let controls = move |flow: &Entity<Flow>| {
        let (log, log_out) = (log.clone(), log_out.clone());
        Controls {
            on_zoom_in: Some(Rc::new(move |_, _| log.set(log.get() + 1))),
            on_zoom_out: Some(Rc::new(move |_, _| log_out.set(log_out.get() + 1))),
            ..Controls::new(flow)
        }
    };
    let mut test = Test::new(with_layer(controls), cx);
    let button = |index: f32| at(28.0, 600.0 - 15.0 - 104.0 + 13.0 + 26.0 * index);
    let node = at(150.0, 120.0);

    test.click(button(3.0), NONE);
    test.click(node, NONE);
    test.drag(node, node + at(100.0, 100.0), NONE);
    assert!(test.selected().is_empty());
    assert_eq!(test.position("a"), (100.0, 100.0));
    // the drag panned the pane instead
    test.update(|flow, cx| {
        flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
            .detach()
    });

    test.click(button(3.0), NONE);
    test.click(node, NONE);
    assert_eq!(test.selected(), ["a"]);
    test.drag(node, node + at(100.0, 100.0), NONE);
    assert_eq!(test.position("a"), (200.0, 200.0));

    test.update(|flow, cx| flow.zoom_to(2.0, TransitionOptions::default(), cx).detach());
    test.click(button(0.0), NONE);
    assert_eq!((zooms.get(), test.viewport().zoom), (0, 2.0));
    test.update(|flow, cx| flow.zoom_to(0.5, TransitionOptions::default(), cx).detach());
    test.click(button(1.0), NONE);
    assert_eq!((zooms_out.get(), test.viewport().zoom), (0, 0.5));
    test.click(button(0.0), NONE);
    assert_eq!(zooms.get(), 1);
    test.click(button(1.0), NONE);
    assert_eq!(zooms_out.get(), 1);
}

/// `fits the view`: `b` starts outside of the pane.
#[gpui::test]
fn controls_fit_the_view(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_nodes: Some(vec![node("a", 300.0, 100.0), node("b", 1500.0, 900.0)]),
        default_edges: Some(Vec::new()),
        ..with_layer(Controls::new)
    };
    let mut test = Test::new(props, cx);
    test.click(at(28.0, 600.0 - 15.0 - 104.0 + 13.0 + 52.0), NONE);
    let viewport = test.viewport();
    for (x, y) in [(300.0, 100.0), (1600.0, 940.0)] {
        let (x, y) = (
            x * viewport.zoom + viewport.x,
            y * viewport.zoom + viewport.y,
        );
        assert!(
            (0.0..=800.0).contains(&x) && (0.0..=600.0).contains(&y),
            "{x} {y}"
        );
    }
}

/// `resize-expand-parent.ts`: drags the top left handle of the child `distance` to the left and
/// returns parent and child as `[x, width]`, the child relative to its parent.
fn resize_child_to_the_left(distance: f32, cx: &mut TestAppContext) -> [[f64; 2]; 2] {
    let parent = Node {
        width: Some(400.0),
        height: Some(300.0),
        ..node("parent", 100.0, 100.0)
    };
    let child = Node {
        parent_id: Some("parent".into()),
        expand_parent: Some(true),
        height: Some(60.0),
        ..node("child", 20.0, 20.0)
    };
    let props = FlowProps {
        default_nodes: Some(vec![parent, child]),
        default_edges: Some(Vec::new()),
        snap_to_grid: true,
        snap_grid: [20.0, 20.0],
        ..with_layer(|flow| NodeResizer {
            boundaries: ResizeBoundaries {
                min_width: 20.0,
                min_height: 20.0,
                ..ResizeBoundaries::default()
            },
            ..NodeResizer::new(flow, "child")
        })
    };
    let mut test = Test::new(props, cx);
    let start = at(120.0, 120.0);
    test.press(start, NONE);
    // in ten steps like the spec, so that moves follow the one that grew the parent
    for step in 1..=10 {
        test.move_to(start - at(distance * step as f32 / 10.0, 0.0), NONE);
    }
    test.cx
        .simulate_mouse_up(start - at(distance, 0.0), MouseButton::Left, NONE);
    ["parent", "child"].map(|id| [test.position(id).0, size_of(&mut test, id).0])
}

#[gpui::test]
fn a_child_resized_to_the_edge_of_its_parent_stays_inside(cx: &mut TestAppContext) {
    let [parent, child] = resize_child_to_the_left(20.0, cx);
    assert_eq!(parent, [100.0, 400.0]);
    assert_eq!(child, [0.0, 120.0]);
}

#[gpui::test]
fn a_child_resized_past_the_edge_grows_its_parent(cx: &mut TestAppContext) {
    let [parent, child] = resize_child_to_the_left(40.0, cx);
    // the parent grows to the left and keeps its right edge at 500
    assert_eq!(parent, [80.0, 420.0]);
    assert_eq!(child, [0.0, 140.0]);
}

/// `node-toolbar.spec.ts`: every position and alignment, with the checks of the spec.
#[gpui::test]
fn node_toolbars_are_at_their_side_and_alignment(cx: &mut TestAppContext) {
    const POSITIONS: [Position; 4] = [
        Position::Top,
        Position::Right,
        Position::Bottom,
        Position::Left,
    ];
    const ALIGNS: [Align; 3] = [Align::Start, Align::Center, Align::End];
    // the content of the toolbar is 60x20
    for position in POSITIONS {
        for align in ALIGNS {
            let props = with_layer(move |flow| {
                NodeToolbar {
                    is_visible: Some(true),
                    position,
                    align,
                    ..NodeToolbar::new(flow, ["a"])
                }
                .child(content())
            });
            let test = Test::new(props, cx);
            let toolbar = test.cx.debug_bounds("content").unwrap();
            let node = Bounds::new(at(100.0, 100.0), size(px(100.0), px(40.0)));
            let (x, y) = (toolbar.origin.x, toolbar.origin.y);
            let (beside, along) = match position {
                Position::Top => (y < node.top(), true),
                Position::Bottom => (y > node.top(), true),
                Position::Right => (x > node.left(), false),
                Position::Left => (x < node.left(), false),
            };
            assert!(beside, "{position:?} {align:?}: {toolbar:?}");
            let of = |bounds: Bounds<Pixels>| {
                let (start, length) = if along {
                    (bounds.left(), bounds.size.width)
                } else {
                    (bounds.top(), bounds.size.height)
                };
                match align {
                    Align::Start => start,
                    Align::Center => start + length / 2.0,
                    Align::End => start + length,
                }
            };
            assert_eq!(of(toolbar), of(node), "{position:?} {align:?}");
        }
    }
}

#[gpui::test]
fn the_attribution_is_off_by_default_and_can_be_hidden(cx: &mut TestAppContext) {
    let test = Test::new(abc(), cx);
    assert_eq!(test.cx.debug_bounds("attribution"), None);
    let props = FlowProps {
        attribution_position: Some(PanelPosition::BottomRight),
        hide_attribution: true,
        ..abc()
    };
    let test = Test::new(props, cx);
    assert_eq!(test.cx.debug_bounds("attribution"), None);
}

#[gpui::test]
fn the_attribution_sits_at_its_position(cx: &mut TestAppContext) {
    use PanelPosition::*;
    // where it starts and ends, as parts of the space that it leaves free in the pane
    for (position, x, y) in [
        (TopLeft, 0.0, 0.0),
        (TopCenter, 0.5, 0.0),
        (TopRight, 1.0, 0.0),
        (CenterLeft, 0.0, 0.5),
        (CenterRight, 1.0, 0.5),
        (BottomLeft, 0.0, 1.0),
        (BottomCenter, 0.5, 1.0),
        (BottomRight, 1.0, 1.0),
    ] {
        let props = FlowProps {
            attribution_position: Some(position),
            ..abc()
        };
        let mut test = Test::new(props, cx);
        let bounds = test.cx.debug_bounds("attribution").unwrap();
        let expected = (
            (px(800.0) - bounds.size.width) * x,
            (px(600.0) - bounds.size.height) * y,
        );
        let off = |a: Pixels, b: Pixels| (a - b).abs() > px(1.0);
        assert!(
            !off(bounds.origin.x, expected.0) && !off(bounds.origin.y, expected.1),
            "{position:?}: {bounds:?}"
        );
        // it keeps the click from the pane and opens the page of React Flow
        test.take_events();
        test.click(bounds.center(), NONE);
        assert!(test.take_events().is_empty(), "{position:?}");
        let url = test.cx.opened_url();
        assert_eq!(
            url.as_deref(),
            Some("https://reactflow.dev?utm_source=attribution"),
            "{position:?}"
        );
    }
}

/// xyresizer takes touches through d3-drag: the same paths as with the mouse.
#[gpui::test]
fn a_finger_resizes_a_node(cx: &mut TestAppContext) {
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

    // a tap that shakes resizes nothing
    touch(&mut test, TouchPhase::Started, at(200.0, 140.0));
    touch(&mut test, TouchPhase::Moved, at(203.0, 141.0));
    touch(&mut test, TouchPhase::Ended, at(203.0, 141.0));
    assert_eq!(size_of(&mut test, "a"), (100.0, 40.0));
    ends.take();

    // on the border of the handle at the bottom right
    touch(&mut test, TouchPhase::Started, at(202.0, 140.0));
    touch(&mut test, TouchPhase::Moved, at(232.0, 160.0));
    assert_eq!(size_of(&mut test, "a"), (130.0, 60.0));
    // back near the start, the resize still follows
    touch(&mut test, TouchPhase::Moved, at(203.0, 141.0));
    assert_eq!(size_of(&mut test, "a"), (101.0, 41.0));
    touch(&mut test, TouchPhase::Moved, at(232.0, 160.0));
    // a mouse without a button is not the finger
    test.cx.simulate_mouse_move(at(600.0, 500.0), None, NONE);
    assert_eq!(size_of(&mut test, "a"), (130.0, 60.0));
    touch(&mut test, TouchPhase::Cancelled, at(232.0, 160.0));
    assert_eq!(ends.take(), [(130.0, 60.0)]);
    assert_eq!(
        test.read(|flow| flow.node_lookup()["a"].resizing),
        Some(false)
    );
    assert_eq!(test.position("a"), (100.0, 100.0));
    assert_eq!(test.viewport(), Viewport::default());
}

/// xyminimap takes touches through d3-zoom, and a tap is a click.
#[gpui::test]
fn a_finger_pans_and_clicks_the_minimap(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let props = with_layer(move |flow| {
        let counter = counter.clone();
        MiniMap {
            pannable: true,
            on_click: Some(Rc::new(move |_, _, _| counter.set(counter.get() + 1))),
            ..MiniMap::new(flow)
        }
    });
    let mut test = Test::new(props, cx);
    let flow = test.flow.clone();
    let visible = |test: &mut Test| test.cx.update(|_, cx| MiniMap::new(&flow).view(cx).view_bb);
    let before = visible(&mut test);

    touch(&mut test, TouchPhase::Started, at(700.0, 500.0));
    touch(&mut test, TouchPhase::Moved, at(703.0, 501.0));
    touch(&mut test, TouchPhase::Ended, at(703.0, 501.0));
    assert_eq!((clicks.get(), visible(&mut test)), (1, before));

    touch(&mut test, TouchPhase::Started, at(700.0, 500.0));
    touch(&mut test, TouchPhase::Cancelled, at(700.0, 500.0));
    assert_eq!(clicks.get(), 1);

    // as far as the mouse on the same path
    test.press(at(700.0, 500.0), NONE);
    test.move_to(at(725.0, 512.0), NONE);
    test.move_to(at(750.0, 525.0), NONE);
    test.cx
        .simulate_mouse_up(at(750.0, 525.0), MouseButton::Left, NONE);
    let by_mouse = visible(&mut test);
    assert_ne!(by_mouse, before);
    test.update(|flow, cx| {
        flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
            .detach();
    });

    touch(&mut test, TouchPhase::Started, at(700.0, 500.0));
    touch(&mut test, TouchPhase::Moved, at(725.0, 512.0));
    test.cx.simulate_mouse_move(at(100.0, 100.0), None, NONE);
    touch(&mut test, TouchPhase::Moved, at(750.0, 525.0));
    touch(&mut test, TouchPhase::Ended, at(750.0, 525.0));
    assert_eq!(visible(&mut test), by_mouse);
    assert_eq!(clicks.get(), 1);
}

/// The minimap claims the next finger before the flow hears of it.
#[gpui::test]
fn a_finger_on_the_minimap_ends_a_lost_one(cx: &mut TestAppContext) {
    let props = with_layer(|flow| MiniMap {
        pannable: true,
        ..MiniMap::new(flow)
    });
    let mut test = Test::new(props, cx);
    // past the recognizer of gpui, which would ignore a finger while it knows of another one
    let finger = |test: &mut Test, phase, start_position, position| {
        test.cx.simulate_event(TouchDragEvent {
            phase,
            start_position,
            position,
        });
        test.cx.run_until_parked();
    };
    let on_a = at(150.0, 120.0);
    finger(&mut test, TouchPhase::Started, on_a, on_a);
    finger(&mut test, TouchPhase::Moved, on_a, at(175.0, 135.0));
    let dragged = test.position("a");
    let on_map = at(700.0, 500.0);
    finger(&mut test, TouchPhase::Started, on_map, on_map);
    finger(&mut test, TouchPhase::Moved, on_map, at(750.0, 525.0));
    finger(&mut test, TouchPhase::Ended, on_map, at(750.0, 525.0));
    assert_eq!(test.position("a"), dragged);
}
