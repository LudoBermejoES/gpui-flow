//! Labels and elements on edges.

use super::*;

#[gpui::test]
fn the_label_belongs_to_its_edge(cx: &mut TestAppContext) {
    let edge = |id: &str, target: &str, show_bg| Edge {
        label: Some("a long label of an edge".into()),
        label_show_bg: Some(show_bg),
        ..Edge::new(id, "a", target)
    };
    let props = ReactFlowProps {
        default_edges: Some(vec![edge("a-b", "b", true)]),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    // the edge goes down at x = 150, this is farther away than its interaction width
    let beside = at(175.0, 220.0);
    test.click(beside, Modifiers::default());
    assert_eq!(test.selected(), ["a-b"]);

    test.click(at(600.0, 100.0), Modifiers::default());
    assert!(test.selected().is_empty());
    test.update(|flow, cx| flow.set_edges(vec![Arc::new(edge("a-b", "b", false))], cx));
    test.click(beside, Modifiers::default());
    assert!(test.selected().is_empty(), "without background");
}

#[gpui::test]
fn custom_edges_render_elements_that_scale_and_take_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(0));
    let counter = clicks.clone();
    let renderer: EdgeRenderer<()> = Rc::new(move |props, _| {
        let path = get_edge_path(ConnectionLineType::Bezier, props.position);
        let counter = counter.clone();
        BaseEdge {
            label_renderers: vec![EdgeLabelRenderer::new(
                path.label_x,
                path.label_y,
                move |_, _| {
                    let counter = counter.clone();
                    div()
                        .id("button")
                        .occlude()
                        .w_16()
                        .h_4()
                        .debug_selector(|| "button".into())
                        .on_click(move |_, _, _| *counter.borrow_mut() += 1)
                },
            )],
            ..BaseEdge::new(path)
        }
    });
    let mut edges = abc().default_edges.unwrap();
    edges[0].r#type = Some("button".into());
    let props = ReactFlowProps {
        default_edges: Some(edges),
        edge_types: [("button".to_string(), renderer)].into(),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    for zoom in [1.0, 2.0] {
        test.update(|flow, cx| {
            let viewport = Viewport {
                x: 0.0,
                y: 0.0,
                zoom,
            };
            flow.set_viewport(viewport, TransitionOptions::default(), cx);
        });
        let zoom = zoom as f32;
        let bounds = test.cx.debug_bounds("button").unwrap();
        assert_eq!(bounds.center(), at(150.0 * zoom, 220.0 * zoom));
        assert_eq!(bounds.size, size(px(64.0 * zoom), px(16.0 * zoom)));
        test.click(bounds.center(), Modifiers::default());
    }
    assert_eq!(*clicks.borrow(), 2);
    assert!(test.selected().is_empty(), "the button keeps the pointer");
}

#[gpui::test]
fn edges_end_at_the_drawn_handles(cx: &mut TestAppContext) {
    // the line height of the title is a different part of a pixel at every zoom
    let renderer = |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let row = div().relative().h(props.px(25.3));
        let row = match &*props.id {
            "a" => row
                .debug_selector(|| "source".into())
                .child(props.handle(HandleType::Source, Position::Right)),
            _ => row
                .debug_selector(|| "target".into())
                .child(props.handle(HandleType::Target, Position::Left)),
        };
        let title = || div().py(props.px(5.3)).child("title");
        div()
            .w(props.px(100.0))
            .text_size(props.px(12.0))
            .children([title(), title(), title()])
            .child(row)
            .into_any_element()
    };
    let custom = |id: &str, x| Node {
        r#type: Some("custom".into()),
        ..Node::new(id, XYPosition { x, y: 0.0 }, ())
    };
    let props = ReactFlowProps {
        default_nodes: Some(vec![custom("a", 0.0), custom("b", 200.0)]),
        default_edges: Some(vec![Edge::new("a-b", "a", "b")]),
        node_types: [("custom".to_string(), Rc::new(renderer) as _)].into(),
        ..ReactFlowProps::default()
    };
    let mut test = Test::new(props, cx);
    for zoom in [1.0, 0.518, 0.785, 1.189, 1.32, 1.625, 1.803, 2.0] {
        let viewport = Viewport {
            x: 3.4,
            y: 7.7,
            zoom,
        };
        test.update(|flow, cx| flow.set_viewport(viewport, TransitionOptions::default(), cx));
        let (source, target) = test.read(|flow| {
            let position = flow.edge_position(&flow.edges()[0]).unwrap();
            (
                flow.flow_to_screen_position(XYPosition::new(position.source_x, position.source_y)),
                flow.flow_to_screen_position(XYPosition::new(position.target_x, position.target_y)),
            )
        });
        for (end, selector) in [(source, "source"), (target, "target")] {
            let row = test.cx.debug_bounds(selector).unwrap();
            let distance = (end.y - row.center().y).abs();
            assert!(distance <= px(1.0), "{selector} at {zoom}: {distance:?}");
        }
    }
}
