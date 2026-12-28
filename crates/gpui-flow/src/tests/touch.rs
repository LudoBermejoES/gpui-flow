//! What a finger does that `tools/gestures.mjs` does not record.

use gpui::{ScrollSource, TouchEvent, TouchId, TouchPhase};

use super::*;

fn touch(test: &mut Test, phase: TouchPhase, position: Point<Pixels>) {
    test.cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase,
        position,
        ..TouchEvent::default()
    });
    test.cx.run_until_parked();
}

fn swipe(test: &mut Test, from: Point<Pixels>, to: Point<Pixels>, end: TouchPhase) {
    touch(test, TouchPhase::Started, from);
    // as in React Flow, the event that starts a node drag does not move it: half of the way counts
    let halfway = from + point((to.x - from.x) / 2.0, (to.y - from.y) / 2.0);
    touch(test, TouchPhase::Moved, halfway);
    touch(test, TouchPhase::Moved, to);
    touch(test, end, to);
}

#[gpui::test]
fn a_tap_reaches_an_element_in_a_node_and_a_drag_does_not(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let renderer = move |_: NodeProps<()>, _: &mut Window, _: &mut App| {
        let counter = counter.clone();
        div()
            .id("button")
            .size_full()
            .on_click(move |_, _, _| counter.set(counter.get() + 1))
            .into_any_element()
    };
    let custom = Node {
        r#type: Some("button".into()),
        ..node("a", 100.0, 100.0)
    };
    let props = FlowProps {
        default_nodes: Some(vec![custom]),
        node_types: [("button".to_string(), Rc::new(renderer) as _)].into(),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let start = at(150.0, 120.0);
    swipe(&mut test, start, start, TouchPhase::Ended);
    assert_eq!(clicks.get(), 1);
    swipe(&mut test, start, at(200.0, 150.0), TouchPhase::Ended);
    assert_eq!(clicks.get(), 1);
    assert_eq!(test.position("a"), (125.0, 115.0));
}

#[gpui::test]
fn a_finger_drags_the_selection_it_drew(cx: &mut TestAppContext) {
    let mut props = abc();
    props.selection_on_drag = true;
    props.pan_zoom.pan_on_drag = PanOnDrag::Enabled(false);
    let mut test = Test::new(props, cx);
    swipe(
        &mut test,
        at(50.0, 50.0),
        at(250.0, 400.0),
        TouchPhase::Ended,
    );
    assert_eq!(test.selected(), ["a", "b", "a-b"]);
    // between the nodes, inside of the box around them
    swipe(
        &mut test,
        at(190.0, 200.0),
        at(200.0, 230.0),
        TouchPhase::Ended,
    );
    assert_eq!(test.position("a"), (105.0, 115.0));
    assert_eq!(test.position("b"), (105.0, 315.0));
    assert_eq!(test.position("c"), (400.0, 300.0));
}

#[gpui::test]
fn a_cancelled_finger_connects_and_clicks_nothing(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let (a_source, c_target) = (at(150.0, 139.0), at(450.0, 301.0));
    swipe(&mut test, a_source, c_target, TouchPhase::Cancelled);
    assert_eq!(test.edges().len(), 1);
    assert!(test.read(|flow| flow.connection().is_none()));
    let node = at(150.0, 120.0);
    swipe(&mut test, node, node, TouchPhase::Cancelled);
    assert!(test.selected().is_empty());
    // the next finger works
    swipe(&mut test, a_source, c_target, TouchPhase::Ended);
    assert_eq!(test.edges().len(), 2);
}

/// gpui sends these for a finger that catches the momentum of another list.
#[gpui::test]
fn a_scroll_of_a_finger_is_no_wheel(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let scroll = |source| ScrollEvent {
        position: at(500.0, 100.0),
        delta: ScrollDelta::Pixels(at(0.0, 100.0)),
        source,
        ..ScrollEvent::default()
    };
    test.cx.simulate_event(scroll(ScrollSource::Touch));
    assert_eq!(test.viewport(), Viewport::default());
    test.cx.simulate_event(scroll(ScrollSource::Pointer));
    assert_ne!(test.viewport(), Viewport::default());
}
