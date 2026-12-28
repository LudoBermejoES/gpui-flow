//! `viewport.spec.ts`: a viewport call reports whether it reached its target.

use gpui::{Task, TestAppContext};

use super::*;

type Call = fn(&mut Flow, TransitionOptions, &mut Context<Flow>) -> Task<bool>;

/// The calls that the spec interrupts, and `fitBounds`.
fn calls() -> [(&'static str, Call); 6] {
    [
        ("fit view", |flow, transition, cx| {
            flow.fit_view(FitViewOptionsBase::default(), transition, cx)
        }),
        ("set center", |flow, transition, cx| {
            flow.set_center(XYPosition::new(1000.0, 1000.0), None, transition, cx)
        }),
        ("zoom to", |flow, transition, cx| {
            flow.zoom_to(2.0, transition, cx)
        }),
        ("zoom in", |flow, transition, cx| {
            flow.zoom_in(transition, cx)
        }),
        ("zoom out", |flow, transition, cx| {
            flow.zoom_out(transition, cx)
        }),
        ("fit bounds", |flow, transition, cx| {
            let bounds = Rect {
                x: 0.0,
                y: 0.0,
                width: 50.0,
                height: 50.0,
            };
            flow.fit_bounds(
                bounds,
                Padding::All(PaddingWithUnit::Px(0.0)),
                transition,
                cx,
            )
        }),
    ]
}

fn long() -> TransitionOptions {
    TransitionOptions::duration(Duration::from_secs(5))
}

type Status = Rc<Cell<Option<bool>>>;

/// Makes a call and tells what it resolved with.
fn start(
    test: &mut Test,
    call: impl FnOnce(&mut Flow, &mut Context<Flow>) -> Task<bool>,
) -> Status {
    let task = test.update(call);
    let status = Status::default();
    let result = status.clone();
    test.cx
        .spawn(|_| async move { result.set(Some(task.await)) })
        .detach();
    test.cx.run_until_parked();
    status
}

fn frames(test: &mut Test, count: usize) {
    for _ in 0..count {
        test.cx.executor().advance_clock(Duration::from_millis(50));
        test.update(|flow, cx| {
            if flow.needs_frame() {
                flow.tick(cx);
            }
        });
    }
}

fn scroll(test: &mut Test) {
    test.cx.simulate_event(ScrollEvent {
        position: at(10.0, 10.0),
        delta: ScrollDelta::Pixels(at(0.0, -100.0)),
        ..ScrollEvent::default()
    });
    test.cx.run_until_parked();
}

#[gpui::test]
fn a_scroll_interrupts_a_transition(cx: &mut TestAppContext) {
    for (name, call) in calls() {
        let mut cx = cx.clone();
        let mut test = Test::new(abc(), &mut cx);
        let status = start(&mut test, |flow, cx| call(flow, long(), cx));
        frames(&mut test, 3);
        assert_eq!(status.get(), None, "{name} is running");
        assert_ne!(test.viewport(), Viewport::default(), "{name} moves");
        scroll(&mut test);
        assert_eq!(status.get(), Some(false), "{name}");
    }
}

#[gpui::test]
fn a_transition_that_runs_to_the_end_resolves_with_true(cx: &mut TestAppContext) {
    for (name, call) in calls() {
        let mut cx = cx.clone();
        let mut test = Test::new(abc(), &mut cx);
        let brief = TransitionOptions::duration(Duration::from_millis(100));
        let status = start(&mut test, |flow, cx| call(flow, brief, cx));
        frames(&mut test, 4);
        assert_eq!(status.get(), Some(true), "{name}");

        // without a duration it is there at once
        let instant = start(&mut test, |flow, cx| {
            call(flow, TransitionOptions::default(), cx)
        });
        frames(&mut test, 1);
        assert_eq!(instant.get(), Some(true), "{name} without duration");
    }
}

#[gpui::test]
fn a_viewport_change_cancels_a_transition_before_it_starts(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let status = start(&mut test, |flow, cx| {
        let task = flow.set_center(XYPosition::new(1000.0, 1000.0), None, long(), cx);
        flow.set_viewport(Viewport::default(), TransitionOptions::default(), cx)
            .detach();
        task
    });
    assert_eq!(status.get(), Some(false));
}

#[gpui::test]
fn a_call_that_nobody_waits_for_still_arrives(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let brief = TransitionOptions::duration(Duration::from_millis(100));
    drop(test.update(|flow, cx| flow.zoom_to(2.0, brief, cx)));
    frames(&mut test, 4);
    assert_eq!(test.viewport().zoom, 2.0);
    drop(test.update(|flow, cx| flow.fit_view(FitViewOptionsBase::default(), brief, cx)));
    frames(&mut test, 4);
    assert_ne!(test.viewport().zoom, 2.0);
}

/// The calls share one promise in React Flow, so both settle when the last fit ends.
#[gpui::test]
fn fit_view_called_again_settles_when_the_last_fit_ends(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let transition = TransitionOptions::duration(Duration::from_millis(500));
    let fit = |flow: &mut Flow, cx: &mut Context<Flow>| {
        flow.fit_view(FitViewOptionsBase::default(), transition, cx)
    };
    let first = start(&mut test, fit);
    frames(&mut test, 3);
    let second = start(&mut test, fit);
    frames(&mut test, 3);
    assert_eq!((first.get(), second.get()), (None, None));
    frames(&mut test, 12);
    assert_eq!((first.get(), second.get()), (Some(true), Some(true)));
    let settled = test.viewport();
    frames(&mut test, 3);
    assert_eq!(test.viewport(), settled);
}

#[gpui::test]
fn an_interrupted_fit_view_does_not_run_again(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let status = start(&mut test, |flow, cx| {
        flow.fit_view(FitViewOptionsBase::default(), long(), cx)
    });
    frames(&mut test, 3);
    scroll(&mut test);
    assert_eq!(status.get(), Some(false));
    let a = test.read(|flow| flow.flow_to_screen_position(XYPosition::new(150.0, 120.0)));
    let before = test.position("a");
    test.drag(a, a + at(25.0, 25.0), NONE);
    assert_ne!(test.position("a"), before);
    let viewport = test.viewport();
    frames(&mut test, 6);
    assert_eq!(test.viewport(), viewport);
}

/// `fitView` of an empty flow waits for nodes, as in React Flow.
#[gpui::test]
fn fit_view_waits_for_nodes(cx: &mut TestAppContext) {
    let props = FlowProps {
        default_nodes: Some(Vec::new()),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let status = start(&mut test, |flow, cx| {
        flow.fit_view(
            FitViewOptionsBase::default(),
            TransitionOptions::default(),
            cx,
        )
    });
    assert_eq!(status.get(), None);
    test.update(|flow, cx| flow.add_nodes(vec![node("a", 0.0, 0.0)], cx));
    assert_eq!(status.get(), Some(true));
}

/// `panBy` of `@xyflow/system` reports whether the viewport moved within `translateExtent`.
#[gpui::test]
fn pan_by_reports_whether_the_viewport_moved(cx: &mut TestAppContext) {
    let props = FlowProps {
        translate_extent: [[0.0, 0.0], [3000.0, 3000.0]],
        ..abc()
    };
    let mut test = Test::new(props, cx);
    let mut pan = |x, y| test.update(|flow, cx| flow.pan_by(XYPosition { x, y }, cx));
    assert!(!pan(0.0, 0.0));
    assert!(!pan(10.0, 10.0), "already at the extent");
    assert!(pan(-10.0, 0.0));
}

/// A fit without nodes to fit ends at once and leaves the running transition to its caller.
#[gpui::test]
fn fit_view_without_nodes_to_fit_leaves_a_transition_alone(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let brief = TransitionOptions::duration(Duration::from_millis(200));
    let zoom = start(&mut test, |flow, cx| flow.zoom_to(2.0, brief, cx));
    let fit = start(&mut test, |flow, cx| {
        let options = FitViewOptionsBase {
            nodes: Some(vec!["missing".into()]),
            ..FitViewOptionsBase::default()
        };
        flow.fit_view(options, TransitionOptions::default(), cx)
    });
    assert_eq!((zoom.get(), fit.get()), (None, Some(true)));
    frames(&mut test, 6);
    assert_eq!(zoom.get(), Some(true));
}
