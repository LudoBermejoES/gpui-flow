//! `drag_handle`, `default_edge_options` and `on_before_delete`.

use std::time::Duration;

use super::*;

#[gpui::test]
fn a_node_is_only_dragged_by_its_drag_handle(cx: &mut TestAppContext) {
    fn render(props: NodeProps<()>, _: &mut Window, _: &mut App) -> AnyElement {
        let grip = div()
            .relative()
            .h(props.px(20.0))
            .w_full()
            .child(props.drag_handle("grip"));
        div().size_full().child(grip).into_any_element()
    }
    let mut props = abc();
    props.node_types.insert("custom".into(), Rc::new(render));
    props.default_viewport.zoom = 2.0;
    for (node, name) in props.default_nodes.iter_mut().flatten().zip(["grip", "x"]) {
        node.r#type = Some("custom".into());
        node.drag_handle = Some(name.into());
    }
    let mut test = Test::new(props, cx);
    // below the handle: neither the node nor the pane moves, a click still selects
    test.drag(at(300.0, 260.0), at(340.0, 260.0), NONE);
    assert_eq!(test.position("a"), (100.0, 100.0));
    assert_eq!(test.viewport().x, 0.0);
    test.click(at(300.0, 260.0), NONE);
    assert_eq!(test.selected(), ["a"]);

    test.drag(at(300.0, 220.0), at(340.0, 220.0), NONE);
    assert_eq!(test.position("a"), (120.0, 100.0));
    // the handle moved with the node
    test.drag(at(430.0, 220.0), at(450.0, 220.0), NONE);
    assert_eq!(test.position("a"), (130.0, 100.0));

    // an element with another name is no handle
    test.update(|flow, cx| flow.pan_by(XYPosition::new(0.0, -300.0), cx));
    test.drag(at(300.0, 320.0), at(340.0, 320.0), NONE);
    assert_eq!(test.position("b"), (100.0, 300.0));
}

#[gpui::test]
fn default_edge_options_apply_to_new_and_existing_edges(cx: &mut TestAppContext) {
    let options = DefaultEdgeOptions {
        r#type: Some("straight".into()),
        deletable: Some(false),
        interaction_width: Some(60.0),
        ..DefaultEdgeOptions::default()
    };
    let mut test = Test::new(
        FlowProps {
            default_edge_options: Some(options),
            ..abc()
        },
        cx,
    );
    test.drag(at(150.0, 139.0), at(450.0, 301.0), NONE);
    test.read(|flow| {
        let [old, new] = flow.edges() else {
            panic!("{:?}", flow.edges());
        };
        assert_eq!((&old.r#type, old.deletable), (&None, None));
        assert_eq!(new.r#type.as_deref(), Some("straight"));
        assert_eq!(new.deletable, Some(false));
        assert_eq!((new.source.as_str(), new.target.as_str()), ("a", "c"));
        assert_eq!(
            new.id,
            get_edge_id(&Connection {
                source: "a".into(),
                target: "c".into(),
                source_handle: None,
                target_handle: None,
            })
        );
    });
    // 25px beside the old edge
    test.click(at(125.0, 220.0), NONE);
    assert_eq!(test.selected(), ["a-b"]);

    test.click(at(700.0, 50.0), NONE);
    test.update(|flow, cx| {
        let options = flow.props.default_edge_options.as_mut().unwrap();
        options.selectable = Some(false);
        cx.notify();
    });
    test.click(at(125.0, 220.0), NONE);
    assert!(test.selected().is_empty());
    test.drag(at(50.0, 50.0), at(250.0, 400.0), Modifiers::shift());
    assert_eq!(test.selected(), ["a", "b"], "the edge is not selectable");

    // drops the selection box, which lies over the edge
    test.click(at(700.0, 50.0), NONE);
    let target = |test: &mut Test| test.read(|flow| flow.target_at(XYPosition::new(150.0, 220.0)));
    assert_eq!(target(&mut test), Target::Edge("a-b".into()));
    test.update(|flow, cx| {
        let options = flow.props.default_edge_options.as_mut().unwrap();
        options.hidden = Some(true);
        cx.notify();
    });
    assert_eq!(target(&mut test), Target::Pane);
}

#[gpui::test]
fn on_before_delete_can_wait_cancel_and_change(cx: &mut TestAppContext) {
    let answer = Rc::new(RefCell::new(OnBeforeDeleteResult::Cancel));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let flow: Rc<RefCell<Option<Entity<Flow>>>> = Rc::default();
    let on_before_delete: OnBeforeDelete<(), ()> = {
        let (answer, asked, flow) = (answer.clone(), asked.clone(), flow.clone());
        Rc::new(move |elements, cx| {
            // the callback may use the flow
            let count = flow.borrow().as_ref().unwrap().read(cx).nodes().len();
            asked
                .borrow_mut()
                .push((elements.nodes.len(), elements.edges.len(), count));
            let answer = answer.borrow().clone();
            let timer = cx.background_executor().timer(Duration::from_secs(1));
            cx.spawn(async move |_| {
                timer.await;
                answer
            })
        })
    };
    let mut test = Test::new(
        FlowProps {
            on_before_delete: Some(on_before_delete),
            ..abc()
        },
        cx,
    );
    *flow.borrow_mut() = Some(test.flow.clone());
    let wait = |test: &mut Test| {
        test.cx.executor().advance_clock(Duration::from_secs(2));
        test.cx.run_until_parked();
        test.read(|flow| (flow.nodes().len(), flow.edges().len()))
    };

    test.click(at(150.0, 120.0), NONE);
    test.take_events();
    test.cx.simulate_keystrokes("backspace");
    assert_eq!(wait(&mut test), (3, 1), "canceled");
    assert!(test.take_events().is_empty());
    assert_eq!(asked.take(), [(1, 1, 3)]);

    // only the edge
    let edges = test.read(|flow| flow.edges().to_vec());
    *answer.borrow_mut() = OnBeforeDeleteResult::Elements(DeleteElements {
        nodes: Vec::new(),
        edges,
    });
    test.cx.simulate_keystrokes("backspace");
    assert_eq!(wait(&mut test), (3, 0));

    *answer.borrow_mut() = OnBeforeDeleteResult::Delete;
    test.update(|flow, cx| flow.delete_elements(&["a"], &[], cx));
    let before = test.read(|flow| flow.nodes().len());
    assert_eq!(before, 3, "waits for the answer");
    assert_eq!(wait(&mut test), (2, 0));
    assert!(test.take_events().contains(&"Delete".to_string()));
}

thread_local! {
    static LOGGED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Keeps what the thread of a test logs.
struct Logger;

impl log::Log for Logger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        LOGGED.with_borrow_mut(|lines| lines.push(record.args().to_string()));
    }

    fn flush(&self) {}
}

/// `emitNodeChanges` and `emitEdgeChanges` of React Flow log the changes with `debug`.
#[gpui::test]
fn debug_logs_the_changes(cx: &mut TestAppContext) {
    // a test can run more than once in a process
    static LOGGER: std::sync::Once = std::sync::Once::new();
    LOGGER.call_once(|| log::set_logger(&Logger).unwrap());
    log::set_max_level(log::LevelFilter::Info);
    let mut test = Test::new(abc(), cx);
    let logged = || LOGGED.take().join("\n");
    logged();
    test.click(at(150.0, 120.0), NONE);
    assert_eq!(logged(), "");
    test.update(|flow, _| flow.props.debug = true);
    test.click(at(150.0, 220.0), NONE);
    assert_eq!(
        logged(),
        "React Flow: queue edge changes a-b Select\nReact Flow: queue node changes a Select"
    );
}

/// `EdgeWrapper` passes on whether the edge can be selected and deleted, with the defaults.
#[gpui::test]
fn a_custom_edge_knows_if_it_can_be_selected_and_deleted(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let renderer: EdgeRenderer<()> = Rc::new(move |props, _| {
        *log.borrow_mut() = Some((props.selectable, props.deletable));
        BaseEdge::new(get_edge_path(ConnectionLineType::Bezier, props.position))
    });
    let mut edges = abc().default_edges.unwrap();
    edges[0].r#type = Some("seen".into());
    let props = FlowProps {
        default_edges: Some(edges.clone()),
        edge_types: [("seen".to_string(), renderer)].into(),
        ..abc()
    };
    let mut test = Test::new(props, cx);
    let mut props_of = |selectable, deletable, elements_selectable, defaults| {
        let mut edge = Edge::clone(&edges[0]);
        (edge.selectable, edge.deletable) = (selectable, deletable);
        test.update(|flow, cx| {
            flow.props.elements_selectable = elements_selectable;
            flow.props.default_edge_options = defaults;
            flow.set_edges(vec![Arc::new(edge)], cx);
        });
        seen.take().unwrap()
    };
    assert_eq!(props_of(None, None, true, None), (true, true));
    assert_eq!(props_of(None, None, false, None), (false, true));
    assert_eq!(
        props_of(Some(true), Some(false), false, None),
        (true, false)
    );
    let defaults = DefaultEdgeOptions {
        selectable: Some(false),
        deletable: Some(false),
        ..DefaultEdgeOptions::default()
    };
    assert_eq!(props_of(None, None, true, Some(defaults)), (false, false));
}

#[gpui::test]
fn a_hidden_node_is_not_drawn(cx: &mut TestAppContext) {
    let mut props = abc();
    props.default_nodes.as_mut().unwrap()[0].hidden = Some(true);
    let mut test = Test::new(props, cx);
    let drawn = test.read(|flow| {
        let drawn = flow.rendered.iter().filter_map(|item| match item {
            crate::flow::RenderedItem::Node { id } => Some(id.clone()),
            _ => None,
        });
        drawn.collect::<Vec<_>>()
    });
    assert_eq!(drawn, ["b", "c"]);
    // where it would be is the pane
    test.take_events();
    test.click(at(150.0, 120.0), NONE);
    let events = test.take_events();
    assert!(events.contains(&"PaneClick".to_string()), "{events:?}");
    assert!(!events.contains(&"NodeClick".to_string()), "{events:?}");
}
