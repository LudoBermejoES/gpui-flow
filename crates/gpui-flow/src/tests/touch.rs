//! What a finger does that `tools/gestures.mjs` does not record.

use gpui::{ScrollSource, TouchEvent, TouchId, TouchPhase};

use super::*;

pub(super) fn touch(test: &mut Test, phase: TouchPhase, position: Point<Pixels>) {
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

/// React Flow does not listen to `touchcancel` while it connects.
#[gpui::test]
fn a_cancelled_finger_connects_and_clicks_nothing(cx: &mut TestAppContext) {
    let ends = Rc::new(RefCell::new(Vec::new()));
    let log = ends.clone();
    let mut test = Test::with_subscriber(abc(), cx, move |event| {
        if let FlowEvent::ConnectEnd(state) = event {
            let to_handle = state.to_handle.is_some();
            let to_node = state.to_node.is_some();
            log.borrow_mut().push((state.is_valid, to_handle, to_node));
        }
    });
    let (a_source, c_target) = (at(150.0, 139.0), at(450.0, 301.0));
    swipe(&mut test, a_source, c_target, TouchPhase::Cancelled);
    assert_eq!(test.edges().len(), 1);
    assert!(test.read(|flow| flow.connection().is_none()));
    // the end is at no handle: an app that reads `is_valid` sees no made connection
    assert_eq!(ends.take(), [(None, false, false)]);
    let node = at(150.0, 120.0);
    swipe(&mut test, node, node, TouchPhase::Cancelled);
    assert!(test.selected().is_empty());
    // the next finger works
    swipe(&mut test, a_source, c_target, TouchPhase::Ended);
    assert_eq!(test.edges().len(), 2);
}

/// Unlike in React Flow, where it ends the drag and two fingers zoom: gpui 0.3.0 reports one finger.
/// When this fails, gpui reports the second one too.
#[gpui::test]
fn a_second_finger_is_ignored(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let second = |test: &mut Test, phase, position| {
        test.cx.simulate_event(TouchEvent {
            id: TouchId(2),
            phase,
            position,
            ..TouchEvent::default()
        });
        test.cx.run_until_parked();
    };
    touch(&mut test, TouchPhase::Started, at(150.0, 120.0));
    touch(&mut test, TouchPhase::Moved, at(175.0, 135.0));
    second(&mut test, TouchPhase::Started, at(150.0, 320.0));
    second(&mut test, TouchPhase::Moved, at(250.0, 420.0));
    touch(&mut test, TouchPhase::Moved, at(200.0, 150.0));
    second(&mut test, TouchPhase::Ended, at(250.0, 420.0));
    touch(&mut test, TouchPhase::Ended, at(200.0, 150.0));
    assert_eq!(test.position("a"), (125.0, 115.0));
    assert_eq!(test.position("b"), (100.0, 300.0));
    assert_eq!(test.viewport(), Viewport::default());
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

#[gpui::test]
fn a_mouse_that_moves_does_not_end_the_drag_of_a_finger(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    touch(&mut test, TouchPhase::Started, at(150.0, 120.0));
    touch(&mut test, TouchPhase::Moved, at(175.0, 135.0));
    test.cx.simulate_mouse_move(at(600.0, 500.0), None, NONE);
    touch(&mut test, TouchPhase::Moved, at(200.0, 150.0));
    touch(&mut test, TouchPhase::Ended, at(200.0, 150.0));
    assert_eq!(test.position("a"), (125.0, 115.0));
}

/// React Flow hears keys on the document, the port only while the flow has the focus.
#[gpui::test]
fn keys_reach_a_node_that_a_finger_dragged(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.cx.update(|window, cx| window.blur(cx));
    swipe(
        &mut test,
        at(150.0, 120.0),
        at(200.0, 150.0),
        TouchPhase::Ended,
    );
    test.type_keys("backspace");
    assert!(test.read(|flow| !flow.node_lookup().contains_key("a")));
}

#[gpui::test]
fn the_mouse_takes_over_from_a_finger_that_got_lost(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    touch(&mut test, TouchPhase::Started, at(150.0, 120.0));
    touch(&mut test, TouchPhase::Moved, at(175.0, 135.0));
    test.drag(at(150.0, 320.0), at(200.0, 350.0), NONE);
    assert_eq!(test.position("b"), (150.0, 330.0));
}

/// d3-zoom needs both taps on the pane, so the second one is a click and a `dblclick` of the
/// browser. Chromium moves such a tap onto the node: it cannot be recorded.
#[gpui::test]
fn a_tap_on_a_node_and_one_next_to_it_are_no_double_tap_of_the_pane(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let counter = clicks.clone();
    let mut test = Test::with_subscriber(abc(), cx, move |event| {
        if let FlowEvent::PaneClick = event {
            counter.set(counter.get() + 1);
        }
    });
    for x in [199.0, 208.0] {
        swipe(&mut test, at(x, 120.0), at(x, 120.0), TouchPhase::Ended);
    }
    assert_eq!(clicks.get(), 1);
}

fn log_pane(
    props: FlowProps<(), ()>,
    cx: &mut TestAppContext,
) -> (Test<'_>, Rc<RefCell<Vec<&'static str>>>) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    let test = Test::with_subscriber(props, cx, move |event| {
        let name = match event {
            FlowEvent::PaneMouseEnter => "enter",
            FlowEvent::PaneMouseLeave => "leave",
            _ => return,
        };
        log.borrow_mut().push(name);
    });
    (test, events)
}

/// The pane was left with the finger: a mouse enters it again, and leaves it once.
#[gpui::test]
fn a_mouse_enters_the_pane_again_after_a_tap(cx: &mut TestAppContext) {
    let (mut test, events) = log_pane(abc(), cx);
    let pane = at(600.0, 500.0);
    for outside in [at(-10.0, -10.0), pane] {
        swipe(&mut test, pane, pane, TouchPhase::Ended);
        assert_eq!(events.take(), ["enter", "leave"]);
        test.cx.simulate_mouse_move(outside, None, NONE);
        let entered: &[&str] = if outside == pane { &["enter"] } else { &[] };
        assert_eq!(events.take(), entered);
    }
}

/// Each pointer enters and leaves for itself: the mouse stays on the pane while a finger taps.
#[gpui::test]
fn a_mouse_on_the_pane_leaves_it_once_after_a_tap(cx: &mut TestAppContext) {
    let (mut test, events) = log_pane(abc(), cx);
    let pane = at(600.0, 500.0);
    test.cx.simulate_mouse_move(pane, None, NONE);
    swipe(&mut test, pane, pane, TouchPhase::Ended);
    swipe(&mut test, pane, pane, TouchPhase::Ended);
    events.take();
    test.cx.simulate_mouse_move(at(590.0, 500.0), None, NONE);
    assert!(events.take().is_empty());
    test.cx.simulate_mouse_move(at(-10.0, -10.0), None, NONE);
    assert_eq!(events.take(), ["leave"]);
}

#[gpui::test]
fn a_mouse_leaves_no_pane_twice_that_draws_boxes(cx: &mut TestAppContext) {
    let mut props = abc();
    props.selection_on_drag = true;
    props.pan_zoom.pan_on_drag = PanOnDrag::Enabled(false);
    let (mut test, events) = log_pane(props, cx);
    let pane = at(600.0, 500.0);
    swipe(&mut test, pane, pane, TouchPhase::Ended);
    events.take();
    test.cx.simulate_mouse_move(at(-10.0, -10.0), None, NONE);
    assert!(events.take().is_empty());
}

/// The button was pressed where it starts no gesture, and is released during the drag.
#[gpui::test]
fn a_mouse_that_is_released_does_not_end_the_drag_of_a_finger(cx: &mut TestAppContext) {
    let mut props = abc();
    props.pan_zoom.pan_on_drag = PanOnDrag::Enabled(false);
    let mut test = Test::new(props, cx);
    let pane = at(600.0, 500.0);
    test.cx.simulate_mouse_down(pane, MouseButton::Left, NONE);
    touch(&mut test, TouchPhase::Started, at(150.0, 120.0));
    touch(&mut test, TouchPhase::Moved, at(175.0, 135.0));
    test.cx.simulate_mouse_up(pane, MouseButton::Left, NONE);
    touch(&mut test, TouchPhase::Moved, at(200.0, 150.0));
    touch(&mut test, TouchPhase::Ended, at(200.0, 150.0));
    assert_eq!(test.position("a"), (125.0, 115.0));
}
