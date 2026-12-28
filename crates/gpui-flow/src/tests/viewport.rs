//! A viewport that the app controls.

use super::*;

type Answer = fn(Viewport) -> Option<Viewport>;

/// A flow at the default viewport. The app writes back what `answer` makes of a change.
fn controlled(cx: &mut TestAppContext, answer: Answer) -> Test<'_> {
    let props = FlowProps {
        viewport: Some(Viewport::default()),
        ..abc()
    };
    let test = Test::new(props, cx);
    test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |flow, event, cx| {
            if let FlowEvent::ViewportChange(viewport) = event
                && let Some(viewport) = answer(*viewport)
            {
                flow.update(cx, |flow, cx| {
                    flow.props.viewport = Some(viewport);
                    cx.notify();
                });
            }
        })
        .detach();
    });
    test
}

fn wheel(test: &mut Test) {
    test.cx.simulate_event(ScrollEvent {
        position: at(600.0, 200.0),
        delta: ScrollDelta::Pixels(at(0.0, 200.0)),
        ..ScrollEvent::default()
    });
}

fn slow() -> TransitionOptions {
    TransitionOptions::duration(Duration::from_millis(100))
}

fn finish_transition(test: &mut Test) {
    for _ in 0..20 {
        test.cx.executor().advance_clock(Duration::from_millis(16));
        test.update(|flow, cx| {
            if flow.needs_frame() {
                flow.tick(cx);
            }
        });
    }
}

/// `fitViewOptions` with a `duration`, of the flow and of `Controls`.
#[gpui::test]
fn the_first_fit_and_that_of_the_controls_take_a_transition(cx: &mut TestAppContext) {
    let fitted = |fit_view_transition| FlowProps {
        fit_view: true,
        fit_view_transition,
        ..abc()
    };
    let target = Test::new(fitted(TransitionOptions::default()), &mut cx.clone()).viewport();
    assert_ne!(target, Viewport::default());
    let mut own = cx.clone();
    let mut test = Test::new(fitted(slow()), &mut own);
    assert_ne!(test.viewport(), target);
    finish_transition(&mut test);
    assert_eq!(test.viewport(), target);

    let controls = |flow: &Entity<Flow>| Controls {
        show_zoom: false,
        position: PanelPosition::TopLeft,
        fit_view_transition: slow(),
        ..Controls::new(flow)
    };
    let props = FlowProps {
        layers: vec![(
            LayerPosition::Foreground,
            Rc::new(move |flow, _, _| controls(flow).into_any_element()),
        )],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    // the window has another size than at the first fit
    test.update(|flow, cx| {
        flow.fit_view(
            FitViewOptionsBase::default(),
            TransitionOptions::default(),
            cx,
        )
        .detach()
    });
    let target = test.viewport();
    test.update(|flow, cx| {
        flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
            .detach()
    });
    test.click(at(28.0, 28.0), NONE);
    assert_ne!(test.viewport(), target);
    finish_transition(&mut test);
    assert_eq!(test.viewport(), target);
}

#[gpui::test]
fn an_app_that_accepts_changes_gets_the_uncontrolled_behavior(cx: &mut TestAppContext) {
    let steps = |mut test: Test| {
        let mut viewports = Vec::new();
        wheel(&mut test);
        viewports.push(test.viewport());
        test.drag(at(600.0, 200.0), at(650.0, 170.0), NONE);
        viewports.push(test.viewport());
        test.update(|flow, cx| {
            flow.fit_view(FitViewOptionsBase::default(), slow(), cx)
                .detach()
        });
        finish_transition(&mut test);
        viewports.push(test.viewport());
        test.update(|flow, cx| flow.zoom_out(TransitionOptions::default(), cx).detach());
        viewports.push(test.viewport());
        viewports
    };
    let expected = steps(Test::new(abc(), &mut cx.clone()));
    assert!(expected.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(steps(controlled(cx, Some)), expected);
}

#[gpui::test]
fn an_app_can_reject_changes(cx: &mut TestAppContext) {
    let mut test = controlled(cx, |_| None);
    // every change starts from the viewport of the app, so rejected ones do not add up
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |_, event, _| {
            if let FlowEvent::ViewportChange(viewport) = event {
                log.borrow_mut().push(*viewport);
            }
        })
        .detach();
    });
    wheel(&mut test);
    wheel(&mut test);
    let asked = asked.take();
    assert_eq!(asked.len(), 2);
    assert_eq!(asked[0], asked[1]);

    test.drag(at(600.0, 200.0), at(650.0, 170.0), NONE);
    test.take_events();
    test.update(|flow, cx| {
        flow.fit_view(FitViewOptionsBase::default(), slow(), cx)
            .detach()
    });
    finish_transition(&mut test);
    let events = test.take_events();
    assert!(events.contains(&"ViewportChange".to_string()));
    assert_eq!(events.last().unwrap(), "MoveEnd");
    assert_eq!(test.viewport(), Viewport::default());
    let pointer = test.read(|flow| flow.screen_to_flow_position(at(10.0, 20.0)));
    assert_eq!(pointer, XYPosition { x: 10.0, y: 20.0 });
}

#[gpui::test]
fn an_app_can_limit_changes(cx: &mut TestAppContext) {
    let mut test = controlled(cx, |viewport| {
        Some(Viewport {
            x: viewport.x.min(20.0),
            ..viewport
        })
    });
    test.drag(at(600.0, 200.0), at(650.0, 170.0), NONE);
    let limited = Viewport {
        x: 20.0,
        y: -30.0,
        zoom: 1.0,
    };
    assert_eq!(test.viewport(), limited);
    let by = |x| XYPosition { x, y: 0.0 };
    test.update(|flow, cx| flow.pan_by(by(100.0), cx));
    test.update(|flow, cx| flow.pan_by(by(-5.0), cx));
    assert_eq!(test.viewport().x, 15.0, "the way back starts at the limit");
}

#[gpui::test]
fn the_app_can_move_the_viewport_itself(cx: &mut TestAppContext) {
    let mut test = controlled(cx, Some);
    test.update(|flow, cx| flow.zoom_to(2.0, slow(), cx).detach());
    test.take_events();
    let viewport = Viewport {
        x: 30.0,
        y: 40.0,
        zoom: 1.5,
    };
    test.update(|flow, cx| {
        flow.props.viewport = Some(viewport);
        cx.notify();
    });
    finish_transition(&mut test);
    assert_eq!(test.viewport(), viewport, "this ends the transition");
    assert_eq!(test.take_events(), ["MoveEnd"]);

    // also before the next frame
    test.update(|flow, cx| {
        flow.props.viewport = Some(Viewport::default());
        flow.pan_by(XYPosition { x: 5.0, y: 0.0 }, cx);
    });
    assert_eq!(test.viewport().x, 5.0);
}

#[gpui::test]
fn dragged_nodes_follow_only_an_accepted_auto_pan(cx: &mut TestAppContext) {
    let auto_pan = |mut test: Test| {
        test.press(at(150.0, 120.0), NONE);
        test.move_to(at(152.0, 120.0), NONE);
        test.move_to(at(7.0, 120.0), NONE);
        assert_eq!(test.position("a").0, -45.0);
        test.update(|flow, cx| flow.tick(cx));
        (test.viewport().x, test.position("a").0)
    };
    let (x, position) = auto_pan(controlled(&mut cx.clone(), Some));
    assert!(x > 0.0);
    assert!((position - (-45.0 - x)).abs() < 1e-6);
    assert_eq!(auto_pan(controlled(cx, |_| None)), (0.0, -45.0));
}

#[gpui::test]
fn only_visible_nodes_are_rendered(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_nodes: Some(vec![node("a", 0.0, 0.0), node("b", 1000.0, 0.0)]),
        only_render_visible_elements: true,
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    assert_eq!(test.read(|flow| flow.rendered.len()), 1);
    // zooming out brings the other node into view
    let zoomed_out = Viewport {
        zoom: 0.5,
        ..Viewport::default()
    };
    test.update(|flow, cx| {
        flow.set_viewport(zoomed_out, TransitionOptions::default(), cx)
            .detach()
    });
    assert_eq!(test.read(|flow| flow.rendered.len()), 2);
}
