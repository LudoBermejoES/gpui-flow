//! `isValidConnection` and `onConnect` of a `Handle`. As in `Handle/index.tsx`, a drag asks the
//! handle where it starts and two clicks ask the handle of the second click.

use super::*;

type Log = Rc<RefCell<Vec<&'static str>>>;

/// What the source handle of `a` and the target handle of `c` answer, `None` leaves it to the flow.
fn open(
    flow: bool,
    source: Option<bool>,
    target: Option<bool>,
    cx: &mut TestAppContext,
) -> (Test<'_>, Log) {
    let log = Log::default();
    let calls = log.clone();
    let render = move |props: NodeProps<()>, _: &mut Window, _: &mut App| {
        let with = |handle: Handle, answer: Option<bool>, name: &'static str| {
            let calls = calls.clone();
            let handle = handle.on_connect(move |_, _| calls.borrow_mut().push(name));
            match answer {
                Some(answer) => handle.is_valid_connection(move |_| answer),
                None => handle,
            }
        };
        let mut top = props.handle(HandleType::Target, Position::Top);
        let mut bottom = props.handle(HandleType::Source, Position::Bottom);
        match props.id.as_str() {
            "a" => bottom = with(bottom, source, "source"),
            "c" => top = with(top, target, "target"),
            _ => {}
        }
        div()
            .relative()
            .size_full()
            .child(top)
            .child(bottom)
            .into_any_element()
    };
    let mut props = FlowProps {
        is_valid_connection: Some(Rc::new(move |_| flow)),
        ..abc()
    };
    props.node_types.insert("custom".into(), Rc::new(render));
    for node in props.default_nodes.as_mut().unwrap() {
        node.r#type = Some("custom".into());
    }
    let events = log.clone();
    let test = Test::with_subscriber(props, cx, move |event| {
        if let FlowEvent::Connect(_) = event {
            events.borrow_mut().push("flow");
        }
    });
    (test, log)
}

fn a_out() -> Point<Pixels> {
    at(150.0, 139.0)
}

fn c_in() -> Point<Pixels> {
    at(450.0, 301.0)
}

#[gpui::test]
fn a_drag_asks_the_handle_where_it_starts(cx: &mut TestAppContext) {
    let (mut test, log) = open(true, Some(false), None, cx);
    test.drag(a_out(), c_in(), NONE);
    assert_eq!(test.edges().len(), 1);
    assert!(log.borrow().is_empty());
}

#[gpui::test]
fn a_handle_replaces_the_validator_of_the_flow(cx: &mut TestAppContext) {
    let (mut test, log) = open(false, Some(true), Some(false), cx);
    test.drag(a_out(), c_in(), NONE);
    assert_eq!(test.edges().len(), 2);
    // the handle's `onConnect` runs after the flow's, and only that of the handle that was asked
    assert_eq!(log.take(), ["flow", "source"]);
}

#[gpui::test]
fn two_clicks_ask_the_handle_of_the_second(cx: &mut TestAppContext) {
    let (mut test, log) = open(true, None, Some(false), cx);
    test.click(a_out(), NONE);
    test.click(c_in(), NONE);
    assert_eq!(test.edges().len(), 1);
    assert!(log.borrow().is_empty());
}

#[gpui::test]
fn the_handle_of_the_first_click_is_not_asked(cx: &mut TestAppContext) {
    let (mut test, log) = open(false, Some(false), Some(true), cx);
    test.click(a_out(), NONE);
    test.click(c_in(), NONE);
    assert_eq!(test.edges().len(), 2);
    assert_eq!(log.take(), ["flow", "target"]);
}

/// `EdgeUpdateAnchors` asks the flow, and runs `onReconnect` only.
#[gpui::test]
fn a_reconnection_does_not_ask_the_handle(cx: &mut TestAppContext) {
    let (mut test, log) = open(true, Some(false), None, cx);
    test.update(|flow, cx| {
        let edge = Edge {
            reconnectable: Some(Reconnectable::Both),
            ..Edge::new("a-b", "a", "b")
        };
        flow.set_edges(vec![Arc::new(edge)], cx);
    });
    test.take_events();
    // the end at `b` moves to `c`, the handle of `a` stays
    test.drag(at(150.0, 288.0), c_in(), NONE);
    let events = test.take_events();
    assert!(
        events.iter().any(|event| event == "Reconnect"),
        "{events:?}"
    );
    assert!(log.borrow().is_empty());
}
