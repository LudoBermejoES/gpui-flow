//! The events that the recordings of `gestures.rs` do not show: they happen without a gesture.

use super::*;

/// The ids of each `SelectionChange`, and the number of `Init`.
fn open(props: FlowProps<()>, cx: &mut TestAppContext) -> (Test<'_>, Rc<RefCell<Vec<String>>>) {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let test = Test::with_subscriber(props, cx, move |event| match event {
        FlowEvent::Init => log.borrow_mut().push("init".into()),
        FlowEvent::SelectionChange { nodes, edges } => {
            let nodes = nodes.iter().map(|node| node.id.as_str());
            let edges = edges.iter().map(|edge| edge.id.as_str());
            let ids: Vec<_> = nodes.chain(edges).collect();
            log.borrow_mut().push(ids.join(","));
        }
        _ => {}
    });
    (test, seen)
}

#[gpui::test]
fn init_and_the_first_selection_are_reported_once(cx: &mut TestAppContext) {
    let (mut test, seen) = open(abc(), cx);
    test.update(|_, cx| cx.notify());
    // `SelectionListener` reports in an effect, `useOnInitHandler` after a timeout
    assert_eq!(seen.take(), ["", "init"]);
}

#[gpui::test]
fn a_controlled_flow_reports_the_selection_it_is_given(cx: &mut TestAppContext) {
    let props = FlowProps {
        nodes: vec![node("a", 0.0, 0.0), node("b", 0.0, 100.0)],
        ..FlowProps::default()
    };
    let (mut test, seen) = open(props, cx);
    seen.take();
    let selected = |id: &str| {
        Arc::new(Node {
            selected: Some(true),
            ..node(id, 0.0, 0.0)
        })
    };
    test.update(|flow, cx| flow.set_nodes(vec![selected("a")], cx));
    // the same selection in new objects
    test.update(|flow, cx| flow.set_nodes(vec![selected("a")], cx));
    assert_eq!(seen.take(), ["a"]);
}
