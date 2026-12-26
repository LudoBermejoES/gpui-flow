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
    let renderer: EdgeRenderer<()> = Rc::new(move |props| {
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
