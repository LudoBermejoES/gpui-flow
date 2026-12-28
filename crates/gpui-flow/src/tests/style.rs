//! Own looks for everything the flow draws.

use std::collections::HashMap;

use gpui::{StyleRefinement, red};

use super::*;

fn viewport(zoom: f64) -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        zoom,
    }
}

#[gpui::test]
fn the_style_of_a_node_is_in_flow_units(cx: &mut TestAppContext) {
    let styled = Node::new("a", XYPosition::default(), ())
        .w(px(200.0))
        .h(px(60.0))
        .border_4();
    let minimum = Node::new("b", XYPosition { x: 0.0, y: 100.0 }, ()).min_w(px(300.0));
    let props = FlowProps {
        default_nodes: Some(vec![styled, minimum]),
        default_viewport: viewport(2.0),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let measured = |test: &mut Test, id: &str| {
        test.read(|flow| {
            let size = get_node_dimensions(&flow.node_lookup()[id]);
            (size.width, size.height)
        })
    };
    assert_eq!(measured(&mut test, "a"), (200.0, 60.0));
    assert_eq!(measured(&mut test, "b").0, 300.0);
    // the handles stay in the middle of the sides
    let center = test.read(|flow| {
        let handles = flow.node_lookup()["a"].internals.handle_bounds.clone();
        let source = &handles.unwrap().source[0];
        source.x + source.width / 2.0
    });
    assert_eq!(center, 100.0);
}

#[gpui::test]
fn built_in_nodes_can_be_extended(cx: &mut TestAppContext) {
    let renderer = |props: NodeProps<()>, _: &mut Window, cx: &mut App| {
        let connecting = props.flow.read(cx).connection().is_some();
        let badge = if connecting { 20.0 } else { 10.0 };
        BuiltInNode::new("default", props)
            .handle_style(StyleRefinement::default().size(px(20.0)).m(px(-10.0)))
            .child(div().size(px(badge)).debug_selector(|| "badge".into()))
            .into_any_element()
    };
    let props = FlowProps {
        node_types: [("default".to_string(), Rc::new(renderer) as _)].into(),
        default_nodes: Some(vec![node("a", 100.0, 100.0), node("c", 400.0, 300.0)]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let badge = |test: &mut Test| test.cx.debug_bounds("badge").unwrap().size.width;
    assert_eq!(badge(&mut test), px(10.0));
    // starts at the border of the larger handle
    test.press(at(158.0, 140.0), NONE);
    test.move_to(at(300.0, 250.0), NONE);
    assert_eq!(badge(&mut test), px(20.0));
    test.move_to(at(450.0, 300.0), NONE);
    test.cx
        .simulate_mouse_up(at(450.0, 300.0), MouseButton::Left, NONE);
    assert_eq!(badge(&mut test), px(10.0));
    assert!(test.take_events().contains(&"Connect".to_string()));
}

#[gpui::test]
fn edges_take_the_style_of_the_edge_then_of_the_defaults(cx: &mut TestAppContext) {
    let style = |width| EdgeStyle {
        stroke_width: Some(width),
        stroke_dasharray: Some(vec![8.0, 4.0]),
        ..EdgeStyle::default()
    };
    let edge = |id: &str, style| Edge {
        style,
        label: Some("label".into()),
        ..Edge::new(id, "a", "b")
    };
    let props = FlowProps {
        default_edges: Some(vec![edge("own", Some(style(3.0))), edge("default", None)]),
        default_edge_options: Some(DefaultEdgeOptions {
            style: Some(style(2.0)),
            label_style: Some(StyleRefinement::default().text_color(red())),
            ..DefaultEdgeOptions::default()
        }),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.read(|flow| {
        let base = |index: usize| flow.base_edge(&flow.edges()[index]).unwrap();
        assert_eq!(base(0).stroke_width, 3.0);
        assert_eq!(base(1).stroke_width, 2.0);
        assert_eq!(base(1).stroke_dasharray, Some(vec![8.0, 4.0]));
        let label = base(0).label.unwrap();
        assert_eq!(label.label_style.text.color, Some(red()));
    });
}

#[gpui::test]
fn edges_can_read_the_flow_and_paint_themselves(cx: &mut TestAppContext) {
    let painted = Rc::new(RefCell::new(None));
    let log = painted.clone();
    let renderer: EdgeRenderer<()> = Rc::new(move |props, flow| {
        let source = &flow.node_lookup()[&props.edge.source];
        let log = log.clone();
        let width = source.measured.width.unwrap() / 10.0;
        BaseEdge {
            stroke_width: width,
            painter: Some(EdgePainter::new(move |props, window, _| {
                let start = props.to_window(XYPosition::new(150.0, 140.0));
                *log.borrow_mut() = Some((props.style.stroke_width, start));
                props.paint_path(props.path, EdgeStyle::default(), window);
            })),
            ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
        }
    });
    let props = FlowProps {
        edge_types: [("default".to_string(), renderer)].into(),
        default_viewport: viewport(2.0),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    assert_eq!(painted.take(), Some((Some(10.0), at(300.0, 280.0))));
    // clicks go by the path
    test.click(at(300.0, 440.0), NONE);
    assert_eq!(test.selected(), ["a-b"]);
}

#[gpui::test]
fn the_connection_line_can_be_replaced(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let component: ConnectionLineRenderer<()> = Rc::new(move |props, _| {
        let to = props.connection.to_node.as_ref();
        log.borrow_mut()
            .push((props.is_valid, to.map(|node| node.id.clone())));
        let EdgePosition {
            target_x, target_y, ..
        } = props.position;
        BaseEdge {
            label_renderers: vec![EdgeLabelRenderer::new(target_x, target_y, |_, _| {
                div().size_4().debug_selector(|| "end".into())
            })],
            ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
        }
    });
    let props = FlowProps {
        connection_line_component: Some(component),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    assert_eq!(test.cx.debug_bounds("end"), None);
    test.press(at(150.0, 139.0), NONE);
    test.move_to(at(300.0, 200.0), NONE);
    assert_eq!(seen.take().pop(), Some((None, None)));
    let end = test.cx.debug_bounds("end").unwrap();
    assert_eq!((end.center(), end.size.width), (at(300.0, 200.0), px(16.0)));
    test.move_to(at(450.0, 301.0), NONE);
    assert_eq!(seen.take().pop(), Some((Some(true), Some("c".into()))));
}

#[gpui::test]
fn the_viewport_portal_moves_and_zooms_with_the_flow(cx: &mut TestAppContext) {
    let layer = |flow: &Entity<Flow>, _: &mut Window, _: &mut App| {
        let content = div().w_16().h_4().debug_selector(|| "content".into());
        ViewportPortal::new(flow)
            .child_at(XYPosition { x: 50.0, y: 20.0 }, content)
            .into_any_element()
    };
    let props = FlowProps {
        layers: vec![(LayerPosition::Background, Rc::new(layer))],
        default_viewport: Viewport {
            x: 10.0,
            y: 0.0,
            zoom: 2.0,
        },
        ..abc()
    };
    let test = Test::new(props, cx);
    let bounds = test.cx.debug_bounds("content").unwrap();
    assert_eq!(bounds.origin, at(110.0, 40.0));
    assert_eq!(bounds.size, size(px(128.0), px(32.0)));
}

#[gpui::test]
fn controls_take_styles(cx: &mut TestAppContext) {
    let layer = |flow: &Entity<Flow>, _: &mut Window, _: &mut App| {
        Controls {
            button_style: StyleRefinement::default().size(px(40.0)),
            ..Controls::new(flow)
        }
        .m(px(0.0))
        .rounded_lg()
        .into_any_element()
    };
    let props = FlowProps {
        layers: vec![(LayerPosition::Foreground, Rc::new(layer))],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    // four buttons without a margin, the second one zooms out
    // without the margin they start at the border of the pane
    test.click(at(5.0, 600.0 - 160.0 + 42.0), NONE);
    assert!((test.viewport().zoom - 1.0 / 1.2).abs() < 1e-9);
}

#[gpui::test]
fn the_theme_can_change_while_running(cx: &mut TestAppContext) {
    let tokens = ThemeTokens {
        background: gpui::white(),
        surface: gpui::white(),
        border: gpui::black(),
        text: gpui::black(),
        muted: gpui::black(),
        accent: red(),
        radius: px(6.0),
    };
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        *log.borrow_mut() = Some(props.theme);
        BuiltInNode::new("default", props).into_any_element()
    };
    let props = FlowProps {
        node_types: [("default".to_string(), Rc::new(renderer) as _)].into(),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    assert_eq!(seen.take(), Some(FlowTheme::light()));
    test.update(|flow, cx| {
        flow.props.theme = tokens.into();
        cx.notify();
    });
    let theme = seen.take().unwrap();
    assert_eq!(theme, FlowTheme::from(tokens));
    assert_eq!((theme.edge_selected, theme.node_radius), (red(), px(6.0)));
}

/// `Node-1` of `nodes.spec.ts` has a red background.
#[gpui::test]
fn the_style_of_a_node_wins_over_the_theme(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(HashMap::new()));
    let log = seen.clone();
    let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let id = props.id.clone();
        let node = BuiltInNode::new("default", props);
        log.borrow_mut().insert(id, node.look().background);
        node.into_any_element()
    };
    let styled = node("a", 100.0, 100.0).bg(red());
    let props = FlowProps {
        node_types: [("default".to_string(), Rc::new(renderer) as _)].into(),
        default_nodes: Some(vec![styled, node("b", 100.0, 300.0)]),
        ..FlowProps::default()
    };
    Test::new(props, cx);
    assert_eq!(seen.borrow()["a"], Some(red().into()));
    assert_eq!(seen.borrow()["b"], Some(FlowTheme::light().node.into()));
}

/// `.selectable:focus` of `style.css`: only a selectable node shows the focus.
#[gpui::test]
fn a_focused_node_looks_selected(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(HashMap::new()));
    let log = seen.clone();
    let renderer = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let (id, focused) = (props.id.clone(), props.focused);
        let node = BuiltInNode::new("default", props);
        let border = node.look().border_color;
        log.borrow_mut().insert(id, (focused, border));
        node.into_any_element()
    };
    let mut fixed = node("b", 100.0, 300.0);
    fixed.selectable = Some(false);
    let props = FlowProps {
        node_types: [("default".to_string(), Rc::new(renderer) as _)].into(),
        default_nodes: Some(vec![node("a", 100.0, 100.0), fixed]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let theme = FlowTheme::light();
    test.type_keys("tab");
    assert_eq!(seen.borrow()["a"], (true, Some(theme.node_selected_border)));
    test.type_keys("tab");
    assert_eq!(seen.borrow()["a"], (false, Some(theme.node_border)));
    assert_eq!(seen.borrow()["b"], (true, Some(theme.node_border)));
}
