//! `experimental_useOnNodesChangeMiddleware` and `experimental_useOnEdgesChangeMiddleware`: a
//! middleware sees changes before they are applied and reported. The port runs it on every
//! reported change (`set_nodes`, `set_edges` and the edge of an uncontrolled connect report none),
//! React Flow only on those of drags, `setNodes` and `updateNode`, and on none of the edges.

use super::*;

type Middleware = Rc<dyn Fn(Vec<NodeChange<()>>) -> Vec<NodeChange<()>>>;

/// Keeps dragged nodes left of `max`, as the `RestrictExtent` example of React Flow.
fn max_x(max: f64) -> Middleware {
    Rc::new(move |mut changes| {
        for change in &mut changes {
            if let NodeChange::Position(change) = change
                && let Some(position) = &mut change.position
            {
                position.x = position.x.min(max);
            }
        }
        changes
    })
}

fn keep_nodes() -> Middleware {
    Rc::new(|mut changes| {
        changes.retain(|change| !matches!(change, NodeChange::Remove(_)));
        changes
    })
}

fn positions(events: &Rc<RefCell<Vec<f64>>>, test: &mut Test) {
    let log = events.clone();
    test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |_, event, _| {
            if let FlowEvent::NodesChange(changes) = event {
                for change in changes {
                    if let NodeChange::Position(change) = change {
                        log.borrow_mut().extend(change.position.map(|at| at.x));
                    }
                }
            }
        })
        .detach();
    });
}

#[gpui::test]
fn changes_a_change_before_it_is_applied_and_reported(cx: &mut TestAppContext) {
    for controlled in [false, true] {
        let mut props = abc();
        if controlled {
            props.nodes = props.default_nodes.take().unwrap();
        }
        // in the order of the list
        let double: Middleware = Rc::new(|mut changes| {
            for change in &mut changes {
                if let NodeChange::Position(change) = change
                    && let Some(position) = &mut change.position
                {
                    position.x *= 2.0;
                }
            }
            changes
        });
        props.on_nodes_change_middleware = vec![max_x(110.0), double];
        let mut cx = cx.clone();
        let mut test = Test::new(props, &mut cx);
        let reported = Rc::default();
        positions(&reported, &mut test);
        test.drag(at(150.0, 120.0), at(250.0, 120.0), NONE);
        assert_eq!(reported.borrow().last(), Some(&220.0), "{controlled}");
        let x = if controlled { 100.0 } else { 220.0 };
        assert_eq!(test.position("a").0, x);
    }
}

#[gpui::test]
fn a_dropped_remove_change_leaves_the_node_and_reports_nothing(cx: &mut TestAppContext) {
    let props = FlowProps {
        on_nodes_change_middleware: vec![keep_nodes()],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.take_events();
    test.update(|flow, cx| flow.delete_elements(&["c"], &[], cx));
    assert_eq!(test.read(|flow| flow.nodes().len()), 3);
    assert!(test.take_events().is_empty());

    // the edge of a node that stays is still removed, and only it is reported
    let deleted = Rc::new(RefCell::new(Vec::new()));
    let log = deleted.clone();
    test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |_, event, _| {
            if let FlowEvent::Delete { nodes, edges } = event {
                log.borrow_mut().push((nodes.len(), edges.len()));
            }
        })
        .detach();
    });
    test.update(|flow, cx| flow.delete_elements(&["a"], &[], cx));
    assert_eq!(*deleted.borrow(), [(0, 1)]);
    assert_eq!(test.read(|flow| flow.nodes().len()), 3);
    assert!(test.edges().is_empty());
}

#[gpui::test]
fn edge_changes_go_through_their_own_middleware(cx: &mut TestAppContext) {
    let props = FlowProps {
        on_edges_change_middleware: vec![Rc::new(|_| Vec::new())],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    test.take_events();
    test.update(|flow, cx| flow.delete_elements(&[], &["a-b"], cx));
    assert_eq!(test.edges().len(), 1);
    assert!(test.take_events().is_empty());
}
