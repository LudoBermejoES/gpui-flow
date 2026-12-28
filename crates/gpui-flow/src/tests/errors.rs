//! Every error of xyflow that can happen here, with the text of its `errorMessages`.

use super::*;

type Errors = Rc<RefCell<Vec<(String, String)>>>;

/// Also what was reported while the flow mounted: the subscription comes before the first draw.
fn open(props: FlowProps<()>, cx: &mut TestAppContext) -> (Test<'_>, Errors) {
    let errors = Errors::default();
    let log = errors.clone();
    let test = Test::with_subscriber(props, cx, move |event| {
        if let FlowEvent::Error { id, message } = event {
            log.borrow_mut().push((id.clone(), message.clone()));
        }
    });
    (test, errors)
}

fn error(id: &str, message: &str) -> (String, String) {
    (id.into(), message.into())
}

fn release(position: Point<Pixels>) -> MouseUpEvent {
    MouseUpEvent {
        position,
        button: MouseButton::Left,
        modifiers: NONE,
        click_count: 1,
    }
}

fn nodes(nodes: Vec<Node<()>>) -> FlowProps<()> {
    FlowProps {
        default_nodes: Some(nodes),
        ..FlowProps::default()
    }
}

#[gpui::test]
fn reports_003_and_draws_the_default_node(cx: &mut TestAppContext) {
    let unknown = Node {
        r#type: Some("nope".into()),
        ..Node::new("a", XYPosition { x: 100.0, y: 100.0 }, ())
    };
    let (mut test, errors) = open(nodes(vec![unknown]), cx);
    let expected = error(
        "003",
        "Node type \"nope\" not found. Using fallback type \"default\".",
    );
    assert_eq!(errors.take(), [expected]);
    // the default node is 150 wide and has its two handles
    test.read(|flow| {
        let node = &flow.node_lookup()["a"];
        assert_eq!(node.measured.width, Some(150.0));
        let handles = node.internals.handle_bounds.as_ref().unwrap();
        assert_eq!((handles.source.len(), handles.target.len()), (1, 1));
    });
    // once, not for every frame
    test.update(|_, cx| cx.notify());
    assert_eq!(errors.take(), []);
}

#[gpui::test]
fn reports_011_and_draws_the_default_edge(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_edges: Some(vec![Edge {
            r#type: Some("nope".into()),
            ..Edge::new("a-b", "a", "b")
        }]),
        ..abc()
    };
    let (mut test, errors) = open(props, cx);
    let expected = error(
        "011",
        "Edge type \"nope\" not found. Using fallback type \"default\".",
    );
    assert_eq!(errors.take(), [expected]);
    assert!(test.read(|flow| flow.base_edge(&flow.edges()[0]).is_some()));
}

#[gpui::test]
fn reports_008_for_a_missing_handle(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_edges: Some(vec![Edge {
            source_handle: Some("x".into()),
            ..Edge::new("a-b", "a", "b")
        }]),
        ..abc()
    };
    let (_, errors) = open(props, cx);
    let expected = error(
        "008",
        "Couldn't create edge for source handle id: \"x\", edge id: a-b.",
    );
    assert_eq!(errors.take(), [expected]);
}

#[gpui::test]
fn reports_005_for_a_parent_extent_without_a_parent(cx: &mut TestAppContext) {
    let child = Node {
        extent: Some(NodeExtent::Parent),
        ..node("a", 100.0, 100.0)
    };
    let (mut test, errors) = open(nodes(vec![child]), cx);
    assert_eq!(errors.take(), []);
    test.drag(at(150.0, 120.0), at(200.0, 160.0), NONE);
    // once, when the node moves after the start of the drag: `node-drag.json`
    let expected = error("005", "Only child nodes can use a parent extent.");
    assert_eq!(errors.take(), [expected]);
}

#[gpui::test]
fn reports_015_for_moving_a_node_without_a_size(cx: &mut TestAppContext) {
    // a hidden node is never measured, but the arrow keys move it while it is selected
    let hidden = Node {
        hidden: Some(true),
        selected: Some(true),
        ..Node::new("a", XYPosition { x: 0.0, y: 0.0 }, ())
    };
    let (test, errors) = open(nodes(vec![hidden]), cx);
    test.cx.simulate_keystrokes("right");
    let expected = error(
        "015",
        "It seems that you are trying to drag a node that is not initialized. Please use onNodesChange as explained in the docs.",
    );
    assert_eq!(errors.take(), [expected]);
}

#[gpui::test]
fn reports_006_for_a_connection_without_a_source(cx: &mut TestAppContext) {
    let props = nodes(vec![node("", 100.0, 100.0), node("b", 100.0, 300.0)]);
    let props = FlowProps {
        default_edges: Some(Vec::new()),
        ..props
    };
    let (mut test, errors) = open(props, cx);
    test.click(at(150.0, 139.0), NONE);
    test.click(at(150.0, 301.0), NONE);
    let expected = error(
        "006",
        "Can't create edge. An edge needs a source and a target.",
    );
    assert_eq!(errors.take(), [expected]);
    assert!(test.edges().is_empty());
}

/// Presses `a`, drags it by `by`, then deletes it and releases in one update, so that it is still
/// drawn. Returns the errors and the clicked nodes in their order.
fn click_a_deleted_node(props: FlowProps<()>, by: f32, cx: &mut TestAppContext) -> Vec<String> {
    delete_and_release(props, at(150.0, 120.0), by, cx)
}

fn delete_and_release(
    props: FlowProps<()>,
    from: Point<Pixels>,
    by: f32,
    cx: &mut TestAppContext,
) -> Vec<String> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let seen = log.clone();
    let mut test = Test::with_subscriber(props, cx, move |event| match event {
        FlowEvent::Error { id, message } => seen.borrow_mut().push(format!("{id}: {message}")),
        FlowEvent::NodeClick(node) => seen.borrow_mut().push(format!("click {}", node.id)),
        FlowEvent::ClickConnectStart(_) => seen.borrow_mut().push("connect start".into()),
        _ => {}
    });
    let to = from + at(by, 0.0);
    test.press(from, NONE);
    if by != 0.0 {
        test.move_to(from + at(2.0, 0.0), NONE);
        test.move_to(to, NONE);
    }
    let release = release(to);
    test.update(|flow, cx| {
        flow.delete_elements(&["a"], &[], cx);
        let target = flow.target_at(flow.window_to_pane(release.position));
        flow.on_mouse_up(&release, Some((target, false)), cx);
    });
    log.take()
}

const DELETED: &str = "012: Node with id \"a\" does not exist, it may have been removed. This can happen when a node is deleted before the \"onNodeClick\" handler is called.";

/// `onSelectNodeHandler`: `onClick` runs after `handleNodeClick`.
#[gpui::test]
fn reports_012_for_a_node_that_was_deleted_before_it_is_selected(cx: &mut TestAppContext) {
    assert_eq!(click_a_deleted_node(abc(), 0.0, cx), [DELETED, "click a"]);
}

/// The handle's `onClick` runs before the node's.
#[gpui::test]
fn a_click_on_a_handle_of_a_deleted_node_is_one_on_the_node_too(cx: &mut TestAppContext) {
    assert_eq!(
        delete_and_release(abc(), at(150.0, 139.0), 0.0, cx),
        ["connect start", DELETED, "click a"]
    );
}

/// With a drag threshold of 0 the press selected the node, so the click does not look for it.
#[gpui::test]
fn a_click_that_does_not_select_reports_no_012(cx: &mut TestAppContext) {
    let props = FlowProps {
        node_drag_threshold: 0.0,
        ..abc()
    };
    assert_eq!(click_a_deleted_node(props, 0.0, cx), ["click a"]);
}

#[gpui::test]
fn a_node_that_cannot_be_selected_reports_no_012(cx: &mut TestAppContext) {
    let props = FlowProps {
        elements_selectable: false,
        ..abc()
    };
    assert_eq!(click_a_deleted_node(props, 0.0, cx), ["click a"]);
}

#[gpui::test]
fn a_drag_of_a_deleted_node_is_not_a_click(cx: &mut TestAppContext) {
    assert_eq!(click_a_deleted_node(abc(), 40.0, cx), [""; 0]);
}

/// Neither a drag nor a release on the node: the browser clicks the pane.
#[gpui::test]
fn a_release_outside_of_a_deleted_node_is_not_a_click_on_it(cx: &mut TestAppContext) {
    let mut props = abc();
    props.nodes_draggable = false;
    props.pan_zoom.pan_on_drag = PanOnDrag::Enabled(false);
    assert_eq!(click_a_deleted_node(props, 100.0, cx), [""; 0]);
}

#[gpui::test]
fn reports_016_for_an_edge_that_was_deleted_before_the_click(cx: &mut TestAppContext) {
    let (mut test, errors) = open(abc(), cx);
    test.press(at(150.0, 220.0), NONE);
    let release = release(at(150.0, 220.0));
    // in one update, so that the edge is still drawn
    test.update(|flow, cx| {
        flow.delete_elements(&[], &["a-b"], cx);
        let target = flow.target_at(flow.window_to_pane(release.position));
        flow.on_mouse_up(&release, Some((target, false)), cx);
    });
    let expected = error(
        "016",
        "Edge with id \"a-b\" does not exist, it may have been removed. This can happen when an edge is deleted before the \"onEdgeClick\" handler is called.",
    );
    assert_eq!(errors.take(), [expected]);
}

// xyflow takes a string marker for the id of an SVG and says nothing; here the flow knows the ids
#[gpui::test]
fn reports_009_for_a_marker_that_is_not_registered(cx: &mut TestAppContext) {
    let edge = |marker: &str| Edge {
        marker_end: Some(EdgeMarkerType::Custom(marker.into())),
        ..Edge::new("a-b", "a", "b")
    };
    let props = FlowProps {
        default_edges: Some(vec![edge("nope")]),
        markers: Rc::new([("known".into(), CustomMarker::new(Path(Vec::new())))].into()),
        ..abc()
    };
    let (mut test, errors) = open(props, cx);
    let expected = error("009", "Marker type \"nope\" doesn't exist.");
    assert_eq!(errors.take(), [expected]);
    test.update(|_, cx| cx.notify());
    test.update(|flow, cx| flow.set_edges(vec![Arc::new(edge("known"))], cx));
    assert_eq!(errors.take(), []);
}

fn missing_handle(hidden: bool) -> Edge<()> {
    Edge {
        r#type: Some("nope".into()),
        source_handle: Some("x".into()),
        hidden: Some(hidden),
        ..Edge::new("a-b", "a", "b")
    }
}

const NO_EDGE_TYPE: &str = "Edge type \"nope\" not found. Using fallback type \"default\".";

/// `EdgeWrapper` looks for the type, then for the handles, then whether the edge is hidden.
#[gpui::test]
fn reports_011_before_008_also_for_a_hidden_edge(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let props = FlowProps {
            default_edges: Some(vec![missing_handle(hidden)]),
            ..abc()
        };
        let (mut test, errors) = open(props, cx);
        let expected = [
            error("011", NO_EDGE_TYPE),
            error(
                "008",
                "Couldn't create edge for source handle id: \"x\", edge id: a-b.",
            ),
        ];
        assert_eq!(errors.take(), expected, "hidden: {hidden}");
        test.update(|_, cx| cx.notify());
        assert_eq!(errors.take(), []);
    }
}

/// `NodeWrapper` looks for the type before whether the node is hidden.
#[gpui::test]
fn reports_003_for_a_hidden_node(cx: &mut TestAppContext) {
    let hidden = Node {
        r#type: Some("nope".into()),
        hidden: Some(true),
        ..node("a", 100.0, 100.0)
    };
    // `getNodesInside` leaves hidden nodes out, they have no wrapper then
    let missing = error(
        "003",
        "Node type \"nope\" not found. Using fallback type \"default\".",
    );
    for (only_visible, expected) in [(false, vec![missing]), (true, vec![])] {
        let props = FlowProps {
            only_render_visible_elements: only_visible,
            ..nodes(vec![hidden.clone()])
        };
        let (_, errors) = open(props, cx);
        assert_eq!(errors.take(), expected);
    }
}

/// An edge without its source node has a wrapper too.
#[gpui::test]
fn reports_011_for_an_edge_without_a_node(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_edges: Some(vec![Edge {
            r#type: Some("nope".into()),
            ..Edge::new("x-b", "x", "b")
        }]),
        ..abc()
    };
    let (_, errors) = open(props, cx);
    assert_eq!(errors.take(), [error("011", NO_EDGE_TYPE)]);
}

/// `node.type || 'default'` and `edge.type || 'default'`.
#[gpui::test]
fn an_empty_type_is_the_default_one(cx: &mut TestAppContext) {
    let empty = Node {
        r#type: Some(String::new()),
        ..Node::new("a", XYPosition { x: 100.0, y: 100.0 }, ())
    };
    let props = FlowProps {
        default_nodes: Some(vec![empty, node("b", 100.0, 300.0)]),
        default_edges: Some(vec![Edge {
            r#type: Some(String::new()),
            ..Edge::new("a-b", "a", "b")
        }]),
        ..FlowProps::default()
    };
    let (mut test, errors) = open(props, cx);
    assert_eq!(errors.take(), []);
    // the default node is 150 wide
    test.read(|flow| {
        assert_eq!(flow.node_lookup()["a"].measured.width, Some(150.0));
    });
}
