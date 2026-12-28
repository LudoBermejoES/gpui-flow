//! Proofs of the ledger rows that no recording covers: each test fails if what it names is
//! ignored. Expected values are those of React Flow's source and styles.

use std::collections::HashMap;

use gpui::{Background as Paint, Bounds, Hsla, Quad, StyleRefinement, blue, green, red, yellow};

use super::*;
use crate::edges::{MarkerLook, Markers, PathEnd, marker_look};

/// A painted rectangle in window pixels.
struct Painted {
    bounds: [f32; 4],
    quad: Quad,
}

impl Painted {
    fn radius(&self, scale: f32) -> f32 {
        self.quad.corner_radii.top_left.as_f32() / scale
    }
}

fn scale(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| window.scale_factor())
}

fn painted(cx: &mut VisualTestContext) -> Vec<Painted> {
    let scale = scale(cx);
    let quads = cx.update(|window, _| {
        window.refresh();
        window.painted_quads()
    });
    let painted = |quad: Quad| {
        let Bounds { origin, size } = quad.bounds;
        let bounds = [origin.x, origin.y, size.width, size.height];
        Painted {
            bounds: bounds.map(|length| length.as_f32() / scale),
            quad,
        }
    };
    // gpui can paint a quad in pieces, which have the same bounds
    let mut whole: Vec<Painted> = Vec::new();
    for piece in quads.into_iter().map(painted) {
        let same = whole.iter_mut().find(|other| {
            other.bounds == piece.bounds
                && other.quad.background == piece.quad.background
                && other.quad.border_color == piece.quad.border_color
        });
        match same {
            Some(other) => {
                let radius = &mut other.quad.corner_radii.top_left;
                if piece.quad.corner_radii.top_left.as_f32() > radius.as_f32() {
                    *radius = piece.quad.corner_radii.top_left;
                }
                let width = &mut other.quad.border_widths.top;
                if piece.quad.border_widths.top.as_f32() > width.as_f32() {
                    *width = piece.quad.border_widths.top;
                }
            }
            None => whole.push(piece),
        }
    }
    whole
}

fn filled(cx: &mut VisualTestContext, color: Hsla) -> Vec<Painted> {
    let mut quads = painted(cx);
    quads.retain(|painted| painted.quad.background == Paint::from(color));
    quads
}

fn outlined(cx: &mut VisualTestContext, color: Hsla) -> Vec<Painted> {
    let mut quads = painted(cx);
    quads.retain(|painted| painted.quad.border_color == color);
    quads
}

fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 0.5)
}

/// `abc` with the handles of the recordings, so that the ends of edges are known.
fn with_handles() -> FlowProps<()> {
    let mut props = abc();
    for node in props.default_nodes.as_mut().unwrap() {
        let handle = |r#type, position, y| NodeHandle {
            width: Some(6.0),
            height: Some(6.0),
            ..NodeHandle::new(r#type, position, XYPosition::new(47.0, y))
        };
        node.handles = Some(vec![
            handle(HandleType::Target, Position::Top, -3.0),
            handle(HandleType::Source, Position::Bottom, 37.0),
        ]);
    }
    props
}

/// `Background.tsx`: a cross is centered on the multiples of the gap and as large as `size`.
#[gpui::test]
fn the_background_paints_what_its_props_say(cx: &mut TestAppContext) {
    let layer = |styled: bool| {
        move |flow: &Entity<Flow>, _: &mut Window, cx: &mut App| {
            let background = Background {
                variant: BackgroundVariant::Cross,
                gap: [100.0, 50.0],
                size: Some(10.0),
                line_width: 2.0,
                color: Some(red()),
                bg_color: Some(blue()),
                ..Background::new(flow, cx)
            };
            if styled {
                // the layer still covers the pane, as `containerStyle` comes after `style`
                let style = background.bg(green()).relative().w(px(10.0)).left(px(30.0));
                style.into_any_element()
            } else {
                background.into_any_element()
            }
        }
    };
    let props = |styled| FlowProps {
        layers: vec![(LayerPosition::Background, Rc::new(layer(styled)))],
        ..FlowProps::default()
    };
    let pane = [0.0, 0.0, 800.0, 600.0];
    let mut alone = cx.clone();
    let test = Test::new(props(false), &mut alone);
    assert!(close(filled(test.cx, blue())[0].bounds, pane));
    let arms = filled(test.cx, red());
    for arm in [[99.0, 45.0, 2.0, 10.0], [95.0, 49.0, 10.0, 2.0]] {
        assert!(arms.iter().any(|quad| close(quad.bounds, arm)), "{arm:?}");
    }
    // a background of `style` wins over `bgColor`
    let test = Test::new(props(true), cx);
    assert!(close(filled(test.cx, green())[0].bounds, pane));
    assert!(filled(test.cx, blue()).is_empty());
}

/// `EdgeText.tsx` with the label props of a `BaseEdge`, an edge and `defaultEdgeOptions`.
#[gpui::test]
fn edge_labels_take_their_props(cx: &mut TestAppContext) {
    let text = |label: &str, show| EdgeText {
        label_style: StyleRefinement::default().text_size(px(20.0)),
        label_bg_style: StyleRefinement::default().bg(red()),
        label_bg_padding: [10.0, 6.0],
        label_bg_border_radius: 7.0,
        label_show_bg: show,
        ..EdgeText::new(300.0, 200.0, label.to_string())
    };
    let custom: EdgeRenderer<()> = Rc::new(move |props, _| BaseEdge {
        label: Some(text(&props.edge.id, props.edge.selectable != Some(false))),
        ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
    });
    let label = |edge: Edge, options: Option<DefaultEdgeOptions>| {
        let mut props = abc();
        props.edge_types = [("custom".to_string(), custom.clone())].into();
        props.default_edges = Some(vec![edge]);
        props.default_edge_options = options;
        props
    };
    let own = Edge {
        label: Some("aaaa".into()),
        label_style: Some(StyleRefinement::default().text_size(px(20.0))),
        label_bg_style: Some(StyleRefinement::default().bg(red())),
        label_bg_padding: Some([10.0, 6.0]),
        label_bg_border_radius: Some(7.0),
        ..Edge::new("e", "a", "b")
    };
    let defaults = DefaultEdgeOptions {
        label: own.label.clone(),
        label_style: own.label_style.clone(),
        label_bg_style: own.label_bg_style.clone(),
        label_bg_padding: own.label_bg_padding,
        label_bg_border_radius: own.label_bg_border_radius,
        ..DefaultEdgeOptions::default()
    };
    let custom_edge = |id: &str| Edge {
        r#type: Some("custom".into()),
        ..Edge::new(id, "a", "b")
    };
    let background = |props, cx: &mut TestAppContext| {
        let test = Test::new(props, cx);
        let scale = scale(test.cx);
        let quads = filled(test.cx, red());
        quads.first().map(|quad| (quad.bounds, quad.radius(scale)))
    };
    let (mut widths, mut heights) = (Vec::new(), Vec::new());
    for props in [
        label(custom_edge("aaaa"), None),
        label(own.clone(), None),
        label(Edge::new("e", "a", "b"), Some(defaults.clone())),
    ] {
        let ([x, y, width, height], radius) = background(props, &mut cx.clone()).unwrap();
        assert_eq!(radius, 7.0);
        heights.push(height);
        if widths.is_empty() {
            // the custom edge is centered at its label position
            assert!((x + width / 2.0 - 300.0).abs() <= 0.5, "{x} {width}");
            assert!((y + height / 2.0 - 200.0).abs() <= 0.5, "{y}");
        }
        widths.push(width);
    }
    assert!(widths.iter().all(|width| *width == widths[0]), "{widths:?}");
    let padded = Edge {
        label_bg_padding: Some([25.0, 16.0]),
        ..own.clone()
    };
    let (padded, _) = background(label(padded, None), &mut cx.clone()).unwrap();
    assert!((padded[2] - widths[0] - 30.0).abs() <= 0.5, "{padded:?}");
    let same_height = |height: &f32| (padded[3] - height - 20.0).abs() <= 0.5;
    assert!(heights.iter().all(same_height), "{padded:?} {heights:?}");
    let (short, _) = background(label(custom_edge("a"), None), &mut cx.clone()).unwrap();
    assert!(
        short[2] < widths[0],
        "the background is as wide as the text"
    );

    let hidden_bg = Edge {
        label_show_bg: Some(false),
        ..own.clone()
    };
    let hidden_default = DefaultEdgeOptions {
        label_show_bg: Some(false),
        ..defaults
    };
    let custom_hidden = Edge {
        selectable: Some(false),
        ..custom_edge("aaaa")
    };
    for props in [
        label(hidden_bg, None),
        label(Edge::new("e", "a", "b"), Some(hidden_default)),
        label(custom_hidden, None),
    ] {
        assert_eq!(background(props, &mut cx.clone()), None);
    }
}

/// `MarkerDefinitions.tsx` and `MarkerSymbols.tsx`: a view box of 20 units with the points
/// `-5,-4 0,0 -5,4`, in units of the stroke of the edge by default.
#[gpui::test]
fn markers_are_painted_as_their_props_say(cx: &mut TestAppContext) {
    let marker = EdgeMarker {
        color: Some("#0000ff".into()),
        width: Some(40.0),
        height: Some(20.0),
        marker_units: Some("userSpaceOnUse".into()),
        orient: Some("90deg".into()),
        stroke_width: Some(3.0),
        ..EdgeMarker::new(MarkerType::ArrowClosed)
    };
    let plain = EdgeMarker::new(MarkerType::Arrow);
    let of = |marker: &EdgeMarker| Some(EdgeMarkerType::Marker(marker.clone()));
    let path = || {
        get_edge_path(
            ConnectionLineType::Straight,
            EdgePosition {
                source_x: 0.0,
                source_y: 0.0,
                target_x: 100.0,
                target_y: 0.0,
                source_position: Position::Right,
                target_position: Position::Left,
            },
        )
    };
    let custom: EdgeRenderer<()> = {
        let (start, end) = (of(&marker), of(&plain));
        Rc::new(move |_, _| BaseEdge {
            marker_start: start.clone(),
            marker_end: end.clone(),
            stroke_width: 2.0,
            ..BaseEdge::new(path())
        })
    };
    let props = FlowProps {
        edge_types: [("custom".to_string(), custom)].into(),
        default_marker_color: Some(green()),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    let look = |flow: &Flow, edge: Edge, end| {
        let base = flow.base_edge(&Arc::new(edge)).unwrap();
        marker_look(&base, red(), end, &Markers::of(&flow.props))
    };
    let custom = Edge {
        r#type: Some("custom".into()),
        ..Edge::new("a-b", "a", "b")
    };
    let straight = |start, end| Edge {
        marker_start: start,
        marker_end: end,
        ..Edge::new("a-b", "a", "b")
    };
    let near = |look: &MarkerLook, expected: [(f64, f64); 3]| {
        let off = |(point, (x, y)): (&XYPosition, (f64, f64))| (point.x - x).hypot(point.y - y);
        assert!(
            look.points
                .iter()
                .zip(expected)
                .map(off)
                .all(|off| off < 1e-9),
            "{:?}",
            look.points
        );
    };
    test.update(|flow, _| {
        let start = look(flow, custom.clone(), PathEnd::Start).unwrap();
        // 20 pixels of 20 units, turned to point down
        near(&start, [(4.0, -5.0), (0.0, 0.0), (-4.0, -5.0)]);
        assert_eq!((start.width, start.closed), (3.0, true));
        assert_eq!(start.color, Hsla::from(gpui::rgb(0x0000ff)));
        let end = look(flow, custom.clone(), PathEnd::End).unwrap();
        // 12.5 wide, in strokes of 2: 1.25 per unit
        near(&end, [(93.75, -5.0), (100.0, 0.0), (93.75, 5.0)]);
        assert_eq!((end.width, end.closed), (1.25, false));
        assert_eq!(end.color, green(), "default_marker_color");

        let edge = straight(of(&marker), None);
        assert!(look(flow, edge.clone(), PathEnd::Start).is_some());
        assert!(look(flow, edge, PathEnd::End).is_none());
        flow.props.default_edge_options = Some(DefaultEdgeOptions {
            marker_start: of(&plain),
            marker_end: of(&marker),
            ..DefaultEdgeOptions::default()
        });
        let edge = straight(None, None);
        assert!(!look(flow, edge.clone(), PathEnd::Start).unwrap().closed);
        assert!(look(flow, edge, PathEnd::End).unwrap().closed);
        flow.props.default_marker_color = None;
        let edge = straight(None, None);
        assert_eq!(look(flow, edge, PathEnd::Start).unwrap().color, red());
    });
}

/// What the line of an edge is painted with: `.animated` and the style of the edge.
#[gpui::test]
fn animated_edges_and_their_styles_reach_the_painter(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(HashMap::new()));
    let log = seen.clone();
    let renderer: EdgeRenderer<()> = Rc::new(move |props, _| {
        let (log, id) = (log.clone(), props.edge.id.clone());
        let path = get_edge_path(ConnectionLineType::Straight, props.position);
        BaseEdge {
            painter: Some(EdgePainter::new(move |props, _, _| {
                let look = (props.animated.is_some(), props.style.stroke_width);
                log.borrow_mut().insert(id.clone(), look);
            })),
            ..BaseEdge::from_edge(&props.edge, path)
        }
    });
    let edge = |id: &str, animated, width: Option<f64>| Edge {
        animated,
        style: width.map(|width| EdgeStyle {
            stroke_width: Some(width),
            ..EdgeStyle::default()
        }),
        ..Edge::new(id, "a", "b")
    };
    let props = FlowProps {
        edge_types: [("default".to_string(), renderer)].into(),
        default_edges: Some(vec![
            edge("own", Some(true), Some(3.0)),
            edge("still", Some(false), None),
            edge("default", None, None),
        ]),
        default_edge_options: Some(DefaultEdgeOptions {
            animated: Some(true),
            ..DefaultEdgeOptions::default()
        }),
        ..abc()
    };
    Test::new(props, cx);
    let seen = seen.borrow();
    assert_eq!(seen["own"], (true, Some(3.0)));
    assert_eq!(seen["still"], (false, Some(1.0)));
    assert!(seen["default"].0);
}

#[gpui::test]
fn a_base_edge_sets_its_own_interaction_width(cx: &mut TestAppContext) {
    let renderer: EdgeRenderer<()> = Rc::new(|props, _| BaseEdge {
        interaction_width: Some(60.0),
        ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
    });
    let props = FlowProps {
        edge_types: [("default".to_string(), renderer)].into(),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.click(at(175.0, 220.0), NONE);
    assert_eq!(test.selected(), ["a-b"]);
}

/// The frame that finds a handle elsewhere renders the edge again, with its new width too.
#[gpui::test]
fn the_interaction_width_follows_a_moved_handle(cx: &mut TestAppContext) {
    let right = Rc::new(std::cell::Cell::new(false));
    let moved = right.clone();
    let node = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let side = if moved.get() {
            Position::Right
        } else {
            Position::Bottom
        };
        div()
            .relative()
            .size_full()
            .child(props.handle(HandleType::Target, Position::Top))
            .child(props.handle(HandleType::Source, side))
            .into_any_element()
    };
    let edge: EdgeRenderer<()> = Rc::new(|props, _| {
        let right = props.position.source_position == Position::Right;
        BaseEdge {
            interaction_width: Some(if right { 60.0 } else { 2.0 }),
            ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
        }
    });
    let mut props = abc();
    props.node_types.insert("custom".into(), Rc::new(node));
    props.edge_types = [("default".to_string(), edge)].into();
    for node in props.default_nodes.as_mut().unwrap() {
        node.r#type = Some("custom".into());
    }
    let mut test = Test::new(props, cx);
    right.set(true);
    test.update(|_, cx| cx.notify());
    let target = test.read(|flow| {
        let position = flow.edge_position(&flow.edges()[0]).unwrap();
        assert_eq!(position.source_position, Position::Right);
        // 20px beside the middle of the line
        let (x, y) = (
            (position.source_x + position.target_x) / 2.0,
            (position.source_y + position.target_y) / 2.0,
        );
        let (dx, dy) = (
            position.target_x - position.source_x,
            position.target_y - position.source_y,
        );
        let length = dx.hypot(dy);
        let beside = XYPosition::new(x - 20.0 * dy / length, y + 20.0 * dx / length);
        flow.target_at(beside)
    });
    assert_eq!(target, Target::Edge("a-b".into()));
}

/// `edgeToRender = { ...defaultEdgeOptions, ...edge }` and the edge of a new connection.
#[gpui::test]
fn default_edge_options_reconnect_and_raise_edges(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_edge_options: Some(DefaultEdgeOptions {
            reconnectable: Some(Reconnectable::Both),
            z_index: Some(5000),
            ..DefaultEdgeOptions::default()
        }),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.read(|flow| {
        let last = flow.rendered.last();
        assert!(
            matches!(last, Some(crate::flow::RenderedItem::Edge { .. })),
            "{last:?}"
        );
    });
    test.take_events();
    // the end at `b` moves to `c`
    test.drag(at(150.0, 288.0), at(450.0, 301.0), NONE);
    assert!(test.take_events().contains(&"Reconnect".to_string()));
}

#[gpui::test]
fn a_new_edge_gets_the_default_data(cx: &mut TestAppContext) {
    let abc = abc();
    let props: FlowProps<(), u32> = FlowProps {
        default_nodes: abc.default_nodes,
        default_edges: Some(Vec::new()),
        default_edge_options: Some(DefaultEdgeOptions {
            data: Some(7),
            ..DefaultEdgeOptions::default()
        }),
        ..FlowProps::default()
    };
    let (flow, cx) = cx.add_window_view(|_, cx| crate::Flow::new(props, cx));
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();
    cx.simulate_mouse_down(at(150.0, 139.0), MouseButton::Left, NONE);
    cx.simulate_mouse_move(at(300.0, 200.0), MouseButton::Left, NONE);
    cx.simulate_mouse_move(at(450.0, 301.0), MouseButton::Left, NONE);
    cx.simulate_mouse_up(at(450.0, 301.0), MouseButton::Left, NONE);
    let data = flow.read_with(cx, |flow, _| {
        flow.edges()
            .iter()
            .map(|edge| edge.data)
            .collect::<Vec<_>>()
    });
    assert_eq!(data, [7]);
}

/// `EdgeWrapper` passes the edge with its defaults and the positions of its handles on.
#[gpui::test]
fn an_edge_renderer_gets_the_props_of_the_edge(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let renderer: EdgeRenderer<(), u32> = Rc::new(move |props, _| {
        *log.borrow_mut() = Some((props.edge.clone(), props.position, props.selected));
        BaseEdge::from_edge(
            &props.edge,
            get_edge_path(ConnectionLineType::Straight, props.position),
        )
    });
    let edge: Edge<u32> = Edge {
        data: 7,
        r#type: Some("seen".into()),
        animated: Some(true),
        selected: Some(true),
        deletable: Some(false),
        interaction_width: Some(9.0),
        label: Some("label".into()),
        label_show_bg: Some(false),
        label_bg_padding: Some([1.0, 2.0]),
        label_bg_border_radius: Some(3.0),
        label_style: Some(StyleRefinement::default().text_color(red())),
        label_bg_style: Some(StyleRefinement::default().bg(red())),
        marker_start: Some(EdgeMarkerType::Marker(EdgeMarker::new(MarkerType::Arrow))),
        marker_end: Some(EdgeMarkerType::Marker(EdgeMarker::new(
            MarkerType::ArrowClosed,
        ))),
        style: Some(EdgeStyle {
            stroke_width: Some(2.0),
            ..EdgeStyle::default()
        }),
        source_handle: Some("out".into()),
        target_handle: Some("in".into()),
        ..Edge::new("e", "a", "b")
    };
    let mut nodes = with_handles().default_nodes.unwrap();
    for node in &mut nodes {
        let handles = node.handles.as_mut().unwrap();
        for index in 0..2 {
            let mut named = handles[index].clone();
            named.id = Some(["in", "out"][index].into());
            named.x = 67.0;
            handles.push(named);
        }
    }
    let props: FlowProps<(), u32> = FlowProps {
        edge_types: [("seen".to_string(), renderer)].into(),
        default_nodes: Some(nodes),
        default_edges: Some(vec![edge.clone()]),
        ..FlowProps::default()
    };
    let (_, cx) = cx.add_window_view(|_, cx| crate::Flow::new(props, cx));
    cx.run_until_parked();
    let (passed, position, selected) = seen.take().unwrap();
    assert_eq!(*passed, edge);
    assert!(selected);
    let expected = EdgePosition {
        source_x: 170.0,
        source_y: 143.0,
        target_x: 170.0,
        target_y: 297.0,
        source_position: Position::Bottom,
        target_position: Position::Top,
    };
    assert_eq!(position, expected);
}

/// `ConnectionLine/index.tsx`. The type and the style of the line are not among the props here,
/// a component reads them from the flow.
#[gpui::test]
fn a_connection_line_component_gets_its_props(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let component: ConnectionLineRenderer<()> = Rc::new(move |props, flow| {
        let connection = props.connection;
        *log.borrow_mut() = Some((
            props.position,
            props.is_valid,
            (
                connection.from_node.id.clone(),
                connection.from_handle.r#type,
                connection.to_node.as_ref().map(|node| node.id.clone()),
                connection.to_handle.as_ref().map(|handle| handle.r#type),
                connection.pointer,
            ),
            (
                flow.props.connection_line_type,
                flow.props.connection_line_style.stroke_width,
            ),
        ));
        BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
    });
    let props = FlowProps {
        connection_line_component: Some(component),
        connection_line_type: ConnectionLineType::Step,
        connection_line_style: EdgeStyle {
            stroke_width: Some(4.0),
            ..EdgeStyle::default()
        },
        ..with_handles()
    };
    let mut test = Test::new(props, cx);
    assert!(test.read(|flow| flow.connection().is_none()));
    test.press(at(150.0, 140.0), NONE);
    test.move_to(at(300.0, 200.0), NONE);
    test.move_to(at(452.0, 301.0), NONE);
    let (position, is_valid, ends, look) = seen.take().unwrap();
    let expected = EdgePosition {
        source_x: 150.0,
        source_y: 140.0,
        target_x: 450.0,
        target_y: 300.0,
        source_position: Position::Bottom,
        target_position: Position::Top,
    };
    assert_eq!((position, is_valid), (expected, Some(true)));
    let pointer = XYPosition::new(452.0, 301.0);
    let (source, target) = (HandleType::Source, HandleType::Target);
    let expected = ("a".into(), source, Some("c".into()), Some(target), pointer);
    assert_eq!(ends, expected);
    assert_eq!(look, (ConnectionLineType::Step, Some(4.0)));
}

/// The built-in line takes the type and the style of the flow.
#[gpui::test]
fn the_connection_line_has_the_type_and_style_of_the_props(cx: &mut TestAppContext) {
    let props = FlowProps {
        connection_line_type: ConnectionLineType::Straight,
        connection_line_style: EdgeStyle {
            stroke_width: Some(4.0),
            ..EdgeStyle::default()
        },
        ..with_handles()
    };
    let mut test = Test::new(props, cx);
    test.press(at(150.0, 140.0), NONE);
    test.move_to(at(300.0, 200.0), NONE);
    let line = test.read(|flow| flow.connection_line().unwrap());
    assert_eq!(line.stroke_width, 4.0);
    assert_eq!(line.path.path.to_string(), "M150,140 L300,200");
}

/// `SimpleBezierEdge.tsx` and `StraightEdge.tsx`
#[test]
fn the_straight_and_simple_bezier_edges_have_the_paths_of_xyflow() {
    let position = EdgePosition {
        source_x: 10.0,
        source_y: 20.0,
        target_x: 210.0,
        target_y: 120.0,
        source_position: Position::Right,
        target_position: Position::Top,
    };
    // `getSimpleBezierPath` of `@xyflow/react`
    let path = get_simple_bezier_path(position);
    assert_eq!((path.label_x, path.label_y), (147.5, 51.25));
    assert_eq!((path.offset_x, path.offset_y), (137.5, 31.25));
    let built_in = get_edge_path(ConnectionLineType::SimpleBezier, position);
    assert_eq!(built_in, path);
    let straight = get_edge_path(ConnectionLineType::Straight, position);
    assert_eq!(straight.path.to_string(), "M10,20 L210,120");
}

/// `NodeWrapper` passes these on.
#[gpui::test]
fn a_node_renderer_gets_the_props_of_the_node(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(HashMap::new()));
    let log = seen.clone();
    let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let flags = (
            props.selected,
            props.selectable,
            props.draggable,
            props.is_connectable,
            props.dragging,
        );
        let measured = props
            .node
            .measured
            .and_then(|size| size.width.zip(size.height));
        let at = (props.position_absolute, props.z_index);
        let node = (props.node.clone(), measured);
        log.borrow_mut().insert(props.id.clone(), (flags, at, node));
        BuiltInNode::new("default", props).into_any_element()
    };
    let full = Node {
        r#type: Some("seen".into()),
        width: Some(120.0),
        height: Some(50.0),
        selected: Some(true),
        z_index: Some(5),
        drag_handle: None,
        source_position: Some(Position::Right),
        target_position: Some(Position::Left),
        deletable: Some(false),
        ..node("a", 100.0, 100.0)
    };
    let child = Node {
        r#type: Some("seen".into()),
        parent_id: Some("a".into()),
        draggable: Some(false),
        selectable: Some(false),
        connectable: Some(false),
        width: None,
        height: None,
        ..node("b", 10.0, 200.0)
    };
    let props = FlowProps {
        node_types: [("seen".to_string(), Rc::new(renderer) as _)].into(),
        default_nodes: Some(vec![full, child]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    {
        let seen = seen.borrow();
        let (flags, at, (user, _)) = &seen["a"];
        assert_eq!(*flags, (true, true, true, true, false));
        // selected nodes are raised by 1000
        assert_eq!(*at, (XYPosition::new(100.0, 100.0), 1005));
        assert_eq!((user.width, user.height), (Some(120.0), Some(50.0)));
        assert_eq!(user.deletable, Some(false));
        let (flags, at, (user, measured)) = &seen["b"];
        assert_eq!(*flags, (false, false, false, false, false));
        assert_eq!(at.0, XYPosition::new(110.0, 300.0));
        assert_eq!(user.parent_id.as_deref(), Some("a"));
        assert_eq!(measured.map(|(width, _)| width), Some(150.0));
    }
    // the handles of the built-in node are at the positions of the node
    test.read(|flow| {
        let handles = flow.node_lookup()["a"]
            .internals
            .handle_bounds
            .clone()
            .unwrap();
        let sides = (handles.source[0].position, handles.target[0].position);
        assert_eq!(sides, (Position::Right, Position::Left));
        assert!(handles.source[0].x > 100.0 && handles.target[0].x < 0.0);
    });
    test.press(at(150.0, 120.0), NONE);
    test.move_to(at(180.0, 140.0), NONE);
    test.move_to(at(200.0, 150.0), NONE);
    assert!(seen.borrow()["a"].0.4, "dragging");
}

#[gpui::test]
fn the_z_index_mode_decides_who_is_raised(cx: &mut TestAppContext) {
    for (mode, z) in [(ZIndexMode::Basic, 1000), (ZIndexMode::Manual, 0)] {
        let mut props = abc();
        props.z_index_mode = mode;
        props.default_nodes.as_mut().unwrap()[0].selected = Some(true);
        let mut context1 = cx.clone();
        let mut test = Test::new(props, &mut context1);
        assert_eq!(test.read(|flow| flow.node_lookup()["a"].internals.z), z);
    }
}

/// `noPanClassName` and `noWheelClassName`: an element that occludes keeps both.
#[gpui::test]
fn an_occluding_element_keeps_the_drag_and_the_wheel(cx: &mut TestAppContext) {
    let layer = |_: &Entity<Flow>, _: &mut Window, _: &mut App| {
        let cover = div()
            .absolute()
            .left(px(550.0))
            .top(px(50.0))
            .size(px(100.0));
        div().child(cover.occlude()).into_any_element()
    };
    let props = FlowProps {
        layers: vec![(LayerPosition::Foreground, Rc::new(layer))],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    let scroll = |test: &mut Test, position| {
        test.cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(at(0.0, 100.0)),
            ..ScrollEvent::default()
        });
    };
    test.drag(at(600.0, 100.0), at(620.0, 120.0), NONE);
    scroll(&mut test, at(600.0, 100.0));
    assert_eq!(test.viewport(), Viewport::default());
    scroll(&mut test, at(700.0, 100.0));
    assert!(test.viewport().zoom > 1.0);
    let zoomed = test.viewport();
    test.drag(at(700.0, 100.0), at(720.0, 120.0), NONE);
    assert_ne!(test.viewport(), zoomed);
}

/// The nodes and edges of a controlled flow.
#[gpui::test]
fn a_controlled_flow_shows_its_nodes_and_edges(cx: &mut TestAppContext) {
    let abc = abc();
    let props = FlowProps {
        nodes: abc.default_nodes.unwrap(),
        edges: abc.default_edges.unwrap(),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    test.click(at(150.0, 220.0), NONE);
    assert!(test.take_events().contains(&"EdgesChange".to_string()));
    assert_eq!(
        test.read(|flow| (flow.nodes().len(), flow.edges().len())),
        (3, 1)
    );
}

/// `useUpdateNodeInternals`: a node that resized itself without a change to the node.
#[gpui::test]
fn update_node_internals_measures_a_node_again(cx: &mut TestAppContext) {
    let height = Rc::new(Cell::new(30.0));
    let shown = height.clone();
    let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        div()
            .w(props.px(50.0))
            .h(props.px(shown.get()))
            .into_any_element()
    };
    let mut props = abc();
    props.node_types.insert("growing".into(), Rc::new(renderer));
    let node = &mut props.default_nodes.as_mut().unwrap()[0];
    *node = Node {
        r#type: Some("growing".into()),
        ..Node::new("a", XYPosition::new(100.0, 100.0), ())
    };
    let mut test = Test::new(props, cx);
    let measured = |test: &mut Test| test.read(|flow| flow.node_lookup()["a"].measured.height);
    height.set(70.0);
    test.update(|_, cx| cx.notify());
    assert_eq!(measured(&mut test), Some(30.0));
    test.update(|flow, cx| flow.update_node_internals(&["a"], cx));
    assert_eq!(measured(&mut test), Some(70.0));
}

/// `duration`, `ease` and `interpolate` of the viewport calls and of `fitView`.
#[gpui::test]
fn a_transition_takes_its_options(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let halfway = |test: &mut Test, interpolate, ease| {
        let options = TransitionOptions {
            duration: Duration::from_millis(100),
            interpolate,
            ease,
        };
        test.update(|flow, cx| {
            flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
                .detach();
            let target = Viewport {
                x: -1000.0,
                y: 0.0,
                zoom: 1.0,
            };
            flow.set_viewport(target, options, cx).detach();
        });
        for ms in [0, 50] {
            test.cx.executor().advance_clock(Duration::from_millis(ms));
            test.update(|flow, cx| flow.tick(cx));
        }
        test.viewport()
    };
    let linear = ViewportInterpolation::Linear;
    // the first frame of the first transition has a nominal length of its own
    halfway(&mut test, linear, None);
    let straight = halfway(&mut test, linear, Some(|t| t));
    assert_eq!((straight.x, straight.zoom), (-500.0, 1.0));
    let eased = halfway(&mut test, linear, Some(|t| t * t));
    assert_eq!(eased.x, -250.0);
    // `interpolateZoom` zooms out on the way
    let smooth = halfway(&mut test, ViewportInterpolation::Smooth, Some(|t| t));
    assert!(smooth.zoom < 1.0, "{smooth:?}");

    // `fitView` takes the same options
    let fit = |test: &mut Test, options: TransitionOptions, frames: &[u64]| {
        test.update(|flow, cx| {
            flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
                .detach();
            flow.fit_view(FitViewOptionsBase::default(), options, cx)
                .detach();
        });
        for &ms in frames {
            test.cx.executor().advance_clock(Duration::from_millis(ms));
            test.update(|flow, cx| flow.tick(cx));
        }
        test.viewport()
    };
    let target = fit(&mut test, TransitionOptions::default(), &[]).zoom;
    assert!(target > 1.0);
    let mut halfway_to_fit = |interpolate, ease: fn(f64) -> f64| {
        let options = TransitionOptions {
            duration: Duration::from_millis(100),
            interpolate,
            ease: Some(ease),
        };
        fit(&mut test, options, &[0, 50]).zoom
    };
    // the linear interpolation is one of the width of the view, which gives the progress
    let progress = |zoom: f64| (1.0 / zoom - 1.0) / (1.0 / target - 1.0);
    halfway_to_fit(linear, |t| t);
    let straight = halfway_to_fit(linear, |t| t);
    let p = progress(straight);
    assert!(p > 0.0 && p < 1.0, "{straight}");
    let eased = halfway_to_fit(linear, |t| t * t);
    assert!((progress(eased) - p * p).abs() < 1e-9, "{eased} {p}");
    let smooth = halfway_to_fit(ViewportInterpolation::Smooth, |t| t);
    assert!((smooth - straight).abs() > 1e-3, "{smooth} {straight}");
}

/// `MiniMap.tsx` and `MiniMapNodes.tsx`
#[gpui::test]
fn the_minimap_paints_what_its_props_say(cx: &mut TestAppContext) {
    let minimap = |flow: &Entity<Flow>| MiniMap {
        node_color: Some(Rc::new(|_| Some(red()))),
        node_stroke_color: Some(Rc::new(|_| Some(green()))),
        node_stroke_width: 8.0,
        node_border_radius: 12.0,
        bg_color: Some(blue()),
        mask_color: Some(yellow()),
        mask_stroke_color: Some(gpui::rgb(0x123456).into()),
        mask_stroke_width: 3.0,
        position: PanelPosition::TopLeft,
        aria_label: Some("overview".into()),
        ..MiniMap::new(flow)
    };
    let props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| minimap(flow).into_any_element()),
        )],
        ..abc()
    };
    let test = Test::new(props, cx);
    let scale = scale(test.cx);
    assert!(close(
        filled(test.cx, blue())[0].bounds,
        [15.0, 15.0, 200.0, 150.0]
    ));
    // 840x640 flow units on 200x150 pixels, 5 pixels of them around the pane
    let unit = 640.0 / 150.0;
    let nodes = filled(test.cx, red());
    assert_eq!(nodes.len(), 3);
    assert!((nodes[0].bounds[2] - 100.0 / unit).abs() <= 0.5);
    assert!((nodes[0].radius(scale) - 12.0 / unit).abs() < 0.1);
    let strokes = outlined(test.cx, green());
    assert_eq!(strokes.len(), 3);
    let width = strokes[0].quad.border_widths.top.as_f32() / scale;
    // snapped to device pixels
    assert!((width - 8.0 / unit).abs() <= 0.25, "{width}");
    assert!(!filled(test.cx, yellow()).is_empty());
    // gpui paints a thin outline as strips: quads of its color, clipped by their content mask
    let color = Paint::from(Hsla::from(gpui::rgb(0x123456)));
    let quads = test.cx.update(|window, _| window.painted_quads());
    let strips = quads.iter().filter(|quad| quad.background == color);
    let thickness = strips.map(|quad| {
        let strip = quad.bounds.intersect(&quad.content_mask.bounds).size;
        strip.width.as_f32().min(strip.height.as_f32()) / scale
    });
    assert_eq!(thickness.fold(f32::INFINITY, f32::min), 3.0);
    test.cx.simulate_accessibility_activation();
    test.cx.update(|window, _| window.refresh());
    test.cx.run_until_parked();
    let tree = test.cx.update(|window, _| window.debug_a11y_tree_json());
    assert!(tree.unwrap().contains("overview"));
}

/// `offsetScale`, `inversePan` and `zoomStep` of `MiniMap.tsx`.
#[gpui::test]
fn the_minimap_pans_and_zooms_as_its_props_say(cx: &mut TestAppContext) {
    let minimap = |flow: &Entity<Flow>| MiniMap {
        offset_scale: 10.0,
        pannable: true,
        zoomable: true,
        inverse_pan: true,
        zoom_step: 2.0,
        ..MiniMap::new(flow)
    };
    let props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| minimap(flow).into_any_element()),
        )],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    let flow = test.flow.clone();
    let view = test.cx.update(|_, cx| minimap(&flow).view(cx));
    let Rect {
        x,
        y,
        width,
        height,
    } = view.view_box;
    // 4 flow units per pixel and 10 of those pixels around the pane
    assert_eq!([x, y, width, height], [-40.0, -40.0, 880.0, 680.0]);
    let inside = at(700.0, 500.0);
    test.press(inside, NONE);
    test.move_to(inside + at(10.0, 0.0), NONE);
    test.cx
        .simulate_mouse_up(inside + at(10.0, 0.0), MouseButton::Left, NONE);
    assert!(test.viewport().x > 0.0, "{:?}", test.viewport());
    test.cx.simulate_event(ScrollEvent {
        position: inside,
        delta: ScrollDelta::Pixels(at(0.0, 100.0)),
        ..ScrollEvent::default()
    });
    // `-deltaY * 0.002 * zoomStep`, as a power of 2
    let zoom = test.viewport().zoom;
    assert!((zoom - 0.4_f64.exp2()).abs() < 1e-9, "{zoom}");
}

#[gpui::test]
fn a_minimap_node_component_gets_the_props_of_a_node(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(HashMap::new()));
    let log = seen.clone();
    let minimap = move |flow: &Entity<Flow>| {
        let log = log.clone();
        MiniMap {
            node_color: Some(Rc::new(|_| Some(red()))),
            node_stroke_color: Some(Rc::new(|_| Some(green()))),
            node_stroke_width: 8.0,
            node_border_radius: 12.0,
            node_component: Some(Rc::new(move |props, _, _| {
                let size = props.bounds.size;
                let at = props.bounds.origin;
                let look = (props.color, props.stroke_color, props.selected);
                let lengths = [
                    props.border_radius,
                    props.stroke_width,
                    size.width,
                    size.height,
                ];
                let id = props.node.id.clone();
                log.borrow_mut()
                    .insert(id, (at, look, lengths, props.node.style.clone()));
            })),
            ..MiniMap::new(flow)
        }
    };
    let mut props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| minimap(flow).into_any_element()),
        )],
        ..abc()
    };
    let nodes = props.default_nodes.as_mut().unwrap();
    nodes[0].selected = Some(true);
    nodes[0].style = StyleRefinement::default().bg(blue());
    Test::new(props, cx);
    let seen = seen.borrow();
    let (at_a, look, lengths, style) = &seen["a"];
    assert_eq!(*look, (red(), green(), true));
    assert_eq!(*style, StyleRefinement::default().bg(blue()));
    // 640 flow units on 150 pixels
    for (length, units) in lengths.iter().zip([12.0, 8.0, 100.0, 40.0]) {
        let expected = units * 150.0 / 640.0;
        assert!(
            (length.as_f32() - expected).abs() < 0.01,
            "{length:?} {units}"
        );
    }
    let (at_b, ..) = &seen["b"];
    let (at_c, ..) = &seen["c"];
    assert!((at_c.x - at_a.x - px(300.0 * 150.0 / 640.0)).abs() < px(0.01));
    assert_eq!(at_a.x, at_b.x);
    assert!((at_b.y - at_a.y - px(200.0 * 150.0 / 640.0)).abs() < px(0.01));
}

/// `Controls.tsx`
#[gpui::test]
fn controls_take_their_props(cx: &mut TestAppContext) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = calls.clone();
    let controls = move |flow: &Entity<Flow>| {
        let [fit, own] = [log.clone(), log.clone()];
        Controls {
            show_zoom: false,
            show_interactive: false,
            fit_view_options: FitViewOptionsBase {
                max_zoom: Some(0.5),
                ..FitViewOptionsBase::default()
            },
            on_fit_view: Some(Rc::new(move |_, _| fit.borrow_mut().push("fit"))),
            position: PanelPosition::TopLeft,
            orientation: Orientation::Horizontal,
            aria_label: Some("tools".into()),
            buttons: vec![ControlButton {
                id: "own".into(),
                title: "Own".into(),
                disabled: false,
                on_click: Rc::new(move |_, _| own.borrow_mut().push("own")),
                icon: Rc::new(|_| div().into_any_element()),
            }],
            ..Controls::new(flow)
        }
    };
    let props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| controls(flow).into_any_element()),
        )],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    // two buttons of 26 pixels side by side, 15 pixels from the corner
    test.click(at(28.0, 28.0), NONE);
    test.click(at(54.0, 28.0), NONE);
    assert_eq!(calls.take(), ["fit", "own"]);
    assert_eq!(test.viewport().zoom, 0.5);
    test.cx.simulate_accessibility_activation();
    test.cx.update(|window, _| window.refresh());
    test.cx.run_until_parked();
    let tree = test.cx.update(|window, _| window.debug_a11y_tree_json());
    assert!(tree.unwrap().contains("tools"));
}

#[gpui::test]
fn controls_report_that_the_flow_was_locked(cx: &mut TestAppContext) {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = calls.clone();
    let controls = move |flow: &Entity<Flow>| {
        let log = log.clone();
        Controls {
            show_zoom: false,
            show_fit_view: false,
            position: PanelPosition::TopLeft,
            on_interactive_change: Some(Rc::new(move |on, _, _| log.borrow_mut().push(on))),
            ..Controls::new(flow)
        }
    };
    let props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| controls(flow).into_any_element()),
        )],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.click(at(28.0, 28.0), NONE);
    assert_eq!(calls.take(), [false]);
}

/// `getEdgeToolbarTransform` and the `offset` of `NodeToolbar.tsx`.
#[gpui::test]
fn toolbars_take_their_position_props(cx: &mut TestAppContext) {
    let content = |name: &'static str| {
        div()
            .w(px(60.0))
            .h(px(20.0))
            .debug_selector(move || name.into())
    };
    let layer = move |flow: &Entity<Flow>, _: &mut Window, _: &mut App| {
        let edge = EdgeToolbar {
            is_visible: Some(true),
            at: Some(XYPosition::new(300.0, 200.0)),
            align_x: AlignX::Left,
            align_y: AlignY::Bottom,
            ..EdgeToolbar::new(flow, "a-b")
        };
        let node = NodeToolbar {
            is_visible: Some(true),
            offset: 30.0,
            ..NodeToolbar::new(flow, ["a"])
        };
        div()
            .child(edge.child(content("edge")))
            .child(node.child(content("node")))
            .into_any_element()
    };
    let props = FlowProps {
        layers: vec![(LayerPosition::Foreground, Rc::new(layer))],
        ..abc()
    };
    let test = Test::new(props, cx);
    assert_eq!(
        test.cx.debug_bounds("edge").unwrap().origin,
        at(300.0, 180.0)
    );
    assert_eq!(
        test.cx.debug_bounds("node").unwrap().origin,
        at(120.0, 50.0)
    );
}

type Resizes = Rc<RefCell<Vec<(&'static str, f64, f64)>>>;

/// What both resize components take, from the same values.
macro_rules! resize_props {
    ($component:expr, $log:ident, $allow:ident) => {{
        let [start, moved, end] = [$log.clone(), $log.clone(), $log.clone()];
        let mut component = $component;
        component.color = Some(red());
        component.boundaries = ResizeBoundaries {
            min_width: 80.0,
            min_height: 30.0,
            max_width: 150.0,
            max_height: 60.0,
        };
        let allow = $allow.clone();
        component.should_resize = Some(Rc::new(move |_, _| allow.get()));
        component.on_resize_start = Some(Rc::new(move |p, _, _| {
            start.borrow_mut().push(("start", p.width, p.height))
        }));
        component.on_resize = Some(Rc::new(move |p, _, _, _| {
            moved.borrow_mut().push(("resize", p.width, p.height))
        }));
        component.on_resize_end = Some(Rc::new(move |p, _, _| {
            end.borrow_mut().push(("end", p.width, p.height))
        }));
        component
    }};
}

/// Drags from `from` by `by` and returns the size of `a`.
fn resize(test: &mut Test, from: Point<Pixels>, by: Point<Pixels>) -> (f64, f64) {
    test.press(from, NONE);
    test.move_to(from + by, NONE);
    test.cx
        .simulate_mouse_up(from + by, MouseButton::Left, NONE);
    test.read(|flow| {
        let size = get_node_dimensions(&flow.node_lookup()["a"]);
        (size.width, size.height)
    })
}

fn layer(render: impl Fn(&Entity<Flow>) -> AnyElement + 'static) -> FlowProps<()> {
    FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| render(flow)),
        )],
        ..abc()
    }
}

/// `NodeResizer.tsx` passes its props on to every control.
#[gpui::test]
fn the_node_resizer_takes_its_props(cx: &mut TestAppContext) {
    let log = Resizes::default();
    let allow = Rc::new(Cell::new(true));
    let (calls, allowed) = (log.clone(), allow.clone());
    let props = layer(move |flow| {
        let mut resizer = resize_props!(NodeResizer::new(flow, "a"), calls, allowed);
        resizer.handle_style = StyleRefinement::default().size(px(9.0));
        resizer.line_style = StyleRefinement::default().bg(green());
        resizer.into_any_element()
    });
    let mut test = Test::new(props, cx);
    let handles = filled(test.cx, red());
    assert_eq!(handles.len(), 4);
    assert_eq!(handles[0].bounds[2], 9.0);
    assert_eq!(filled(test.cx, green()).len(), 4);
    allow.set(false);
    let corner = at(200.0, 140.0);
    assert_eq!(resize(&mut test, corner, at(20.0, 10.0)), (100.0, 40.0));
    allow.set(true);
    log.borrow_mut().clear();
    assert_eq!(resize(&mut test, corner, at(100.0, 100.0)), (150.0, 60.0));
    let expected = [
        ("start", 100.0, 40.0),
        ("resize", 150.0, 60.0),
        ("end", 150.0, 60.0),
    ];
    assert_eq!(log.take(), expected);
    let corner = at(250.0, 160.0);
    assert_eq!(resize(&mut test, corner, at(-200.0, -100.0)), (80.0, 30.0));
}

#[gpui::test]
fn the_node_resizer_can_keep_the_ratio_hide_and_not_scale(cx: &mut TestAppContext) {
    let resizer = |visible, keep, scale| {
        layer(move |flow| {
            NodeResizer {
                is_visible: visible,
                keep_aspect_ratio: keep,
                auto_scale: scale,
                color: Some(red()),
                ..NodeResizer::new(flow, "a")
            }
            .into_any_element()
        })
    };
    let corner = at(200.0, 140.0);
    let mut context2 = cx.clone();
    let mut test = Test::new(resizer(true, true, true), &mut context2);
    assert_eq!(resize(&mut test, corner, at(50.0, 0.0)), (150.0, 60.0));
    let mut context3 = cx.clone();
    let mut test = Test::new(resizer(false, false, true), &mut context3);
    assert!(filled(test.cx, red()).is_empty());
    assert_eq!(resize(&mut test, corner, at(50.0, 0.0)), (100.0, 40.0));
    for (scale, size) in [(true, 5.0), (false, 2.5)] {
        let props = FlowProps {
            default_viewport: Viewport {
                x: 0.0,
                y: 0.0,
                zoom: 0.5,
            },
            ..resizer(true, false, scale)
        };
        let mut context4 = cx.clone();
        let test = Test::new(props, &mut context4);
        assert!(
            filled(test.cx, red())
                .iter()
                .any(|quad| quad.bounds[2] == size)
        );
    }
}

/// `ResizeControl.tsx`
#[gpui::test]
fn a_resize_control_takes_its_props(cx: &mut TestAppContext) {
    let log = Resizes::default();
    let allow = Rc::new(Cell::new(true));
    let (calls, allowed) = (log.clone(), allow.clone());
    let props = layer(move |flow| {
        let mut control = resize_props!(NodeResizeControl::new(flow, "a"), calls, allowed);
        control.position = ControlPosition::TopLeft;
        control
            .size(px(9.0))
            .child(div().size_1().debug_selector(|| "icon".into()))
            .into_any_element()
    });
    let mut test = Test::new(props, cx);
    let handle = &filled(test.cx, red())[0];
    assert!(
        close(handle.bounds, [95.5, 95.5, 9.0, 9.0]),
        "{:?}",
        handle.bounds
    );
    assert!(test.cx.debug_bounds("icon").is_some());
    let corner = at(100.0, 100.0);
    allow.set(false);
    assert_eq!(resize(&mut test, corner, at(-20.0, -10.0)), (100.0, 40.0));
    allow.set(true);
    log.borrow_mut().clear();
    assert_eq!(resize(&mut test, corner, at(-100.0, -100.0)), (150.0, 60.0));
    let expected = [
        ("start", 100.0, 40.0),
        ("resize", 150.0, 60.0),
        ("end", 150.0, 60.0),
    ];
    assert_eq!(log.take(), expected);
    assert_eq!(test.position("a"), (50.0, 80.0));
    let corner = at(50.0, 80.0);
    assert_eq!(resize(&mut test, corner, at(200.0, 100.0)), (80.0, 30.0));
}

#[gpui::test]
fn a_resize_control_can_be_a_line_keep_the_ratio_and_one_direction(cx: &mut TestAppContext) {
    let control = |variant, position, direction, keep, scale| {
        layer(move |flow| {
            NodeResizeControl {
                variant,
                position,
                resize_direction: direction,
                keep_aspect_ratio: keep,
                auto_scale: scale,
                color: Some(red()),
                ..NodeResizeControl::new(flow, "a")
            }
            .into_any_element()
        })
    };
    let handle = ResizeControlVariant::Handle;
    let corner = ControlPosition::BottomRight;
    let at_corner = at(200.0, 140.0);
    let props = control(
        handle,
        corner,
        Some(ResizeControlDirection::Horizontal),
        false,
        true,
    );
    let mut context5 = cx.clone();
    let mut test = Test::new(props, &mut context5);
    assert_eq!(resize(&mut test, at_corner, at(30.0, 30.0)), (130.0, 40.0));
    let mut context6 = cx.clone();
    let mut test = Test::new(control(handle, corner, None, true, true), &mut context6);
    assert_eq!(resize(&mut test, at_corner, at(50.0, 0.0)), (150.0, 60.0));
    let line = ResizeControlVariant::Line;
    let props = control(line, ControlPosition::Right, None, false, true);
    let mut context7 = cx.clone();
    let mut test = Test::new(props, &mut context7);
    assert!(close(
        filled(test.cx, red())[0].bounds,
        [199.5, 100.0, 1.0, 40.0]
    ));
    assert_eq!(
        resize(&mut test, at(200.0, 110.0), at(30.0, 30.0)),
        (130.0, 40.0)
    );
    for (scale, size) in [(true, 5.0), (false, 2.5)] {
        let props = FlowProps {
            default_viewport: Viewport {
                x: 0.0,
                y: 0.0,
                zoom: 0.5,
            },
            ..control(handle, corner, None, false, scale)
        };
        let mut context8 = cx.clone();
        let test = Test::new(props, &mut context8);
        assert_eq!(filled(test.cx, red())[0].bounds[2], size);
    }
}

#[gpui::test]
fn a_node_renderer_gets_the_data_of_its_node(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let renderer = move |props: NodeProps<gpui::SharedString>, _: &mut Window, _: &mut App| {
        *log.borrow_mut() = Some(props.node.data.clone());
        div().into_any_element()
    };
    let props: FlowProps<gpui::SharedString> = FlowProps {
        node_types: [("default".to_string(), Rc::new(renderer) as _)].into(),
        default_nodes: Some(vec![Node::new("a", XYPosition::default(), "data".into())]),
        ..FlowProps::default()
    };
    let (_, cx) = cx.add_window_view(|_, cx| crate::Flow::new(props, cx));
    cx.run_until_parked();
    assert_eq!(seen.take(), Some("data".into()));
}

#[gpui::test]
fn nodes_connectable_false_refuses_a_connection(cx: &mut TestAppContext) {
    let props = FlowProps {
        nodes_connectable: false,
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.drag(at(150.0, 139.0), at(450.0, 301.0), NONE);
    assert_eq!(test.edges().len(), 1);
}
