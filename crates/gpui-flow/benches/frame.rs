//! Time per frame while dragging, panning and zooming, see `docs/benchmarks.md`.
//!
//! `cargo bench -p gpui-flow --bench frame`
//!
//! In gpui's test window one mouse event runs the handlers and draws the dirty frames (render,
//! layout, prepaint and paint) before it returns. There is no display, no GPU and no text shaping.

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Context, Entity, InputEvent, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, Window, div, point, prelude::*, px, size,
};
use gpui_flow::{BuiltInNode, Edge, Flow, FlowProps, Node, NodeTypes, Viewport, XYPosition};

/// How long each gesture is measured: 18 of them take about a minute with the setup.
const BUDGET: Duration = Duration::from_secs(3);
/// Also when the budget is used up.
const MIN_FRAMES: usize = 20;

struct Host {
    flow: Entity<Flow<()>>,
    frames: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.frames.set(self.frames.get() + 1);
        div().size_full().child(self.flow.clone())
    }
}

/// A square grid, each node connected to the next one of its row. With `custom` the app renders
/// the nodes, which look the same.
fn props(count: usize, only_render_visible_elements: bool, custom: bool) -> FlowProps<()> {
    let columns = (count as f64).sqrt().ceil() as usize;
    let nodes = (0..count).map(|i| {
        let position = XYPosition {
            x: 20.0 + 200.0 * (i % columns) as f64,
            y: 20.0 + 100.0 * (i / columns) as f64,
        };
        Node {
            width: Some(150.0),
            height: Some(40.0),
            ..Node::new(i.to_string(), position, ())
        }
    });
    let edges = (1..count).filter(|i| i % columns != 0).map(|i| {
        let (source, target) = ((i - 1).to_string(), i.to_string());
        Edge::new(format!("e{i}"), source, target)
    });
    let mut node_types = NodeTypes::new();
    if custom {
        let built_in = |props, _: &mut Window, _: &mut App| {
            BuiltInNode::new("default", props).into_any_element()
        };
        node_types.insert("default".into(), Rc::new(built_in));
    }
    FlowProps {
        node_types,
        default_nodes: Some(nodes.collect()),
        default_edges: Some(edges.collect()),
        only_render_visible_elements,
        ..FlowProps::default()
    }
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

/// 0, 1, .. 10, 9, .. 1, 0, ..: the pointer goes back and forth.
fn swing(step: usize) -> f32 {
    let step = step % 20;
    step.min(20 - step) as f32
}

fn pointer_to(position: Point<Pixels>) -> MouseMoveEvent {
    MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    }
}

struct Times {
    /// Per event, sorted.
    events: Vec<Duration>,
    frames_per_event: f64,
}

/// Sends one event after the other and measures each.
fn measure<E: InputEvent>(
    cx: &mut VisualTestContext,
    frames: &Cell<usize>,
    event: impl Fn(usize) -> E,
) -> Times {
    let start = Instant::now();
    let mut times = Vec::new();
    // the first one starts the gesture
    cx.simulate_event(event(1));
    let drawn = frames.get();
    let mut step = 2;
    while start.elapsed() < BUDGET || times.len() < MIN_FRAMES {
        let event = event(step);
        let before = Instant::now();
        cx.simulate_event(event);
        times.push(before.elapsed());
        step += 1;
    }
    let drawn = frames.get() - drawn;
    assert!(drawn >= times.len(), "an event drew no frame");
    let frames_per_event = drawn as f64 / times.len() as f64;
    times.sort();
    Times {
        events: times,
        frames_per_event,
    }
}

fn report(nodes: &str, only_visible: bool, gesture: &str, times: &Times) {
    let events = &times.events;
    let ms = |percent: usize| events[(events.len() - 1) * percent / 100].as_secs_f64() * 1000.0;
    println!(
        "| {nodes} | {} | {gesture} | {:.0} | {:.2} | {:.2} | {:.2} |",
        if only_visible { "on" } else { "off" },
        times.frames_per_event,
        ms(50),
        ms(95),
        ms(50) / times.frames_per_event,
    );
}

fn run(count: usize, only_visible: bool, custom: bool) {
    let nodes = format!("{count}{}", if custom { " custom" } else { "" });
    let mut cx = TestAppContext::single();
    let frames = Rc::new(Cell::new(0));
    let (host, cx) = cx.add_window_view({
        let frames = frames.clone();
        |_, cx| Host {
            flow: cx.new(|cx| Flow::new(props(count, only_visible, custom), cx)),
            frames,
        }
    });
    let flow = host.read_with(cx, |host, _| host.flow.clone());
    cx.simulate_resize(size(px(1280.0), px(800.0)));
    cx.run_until_parked();

    let press = |cx: &mut VisualTestContext, position| {
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        });
    };
    let release = |cx: &mut VisualTestContext, position| {
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            click_count: 1,
        });
    };

    // the middle of the third node of the fourth row
    let columns = (count as f64).sqrt().ceil() as usize;
    let id = (3 * columns + 2).to_string();
    let grab = at(495.0, 340.0);
    let position =
        |cx: &VisualTestContext| flow.read_with(cx, |flow, _| flow.node_lookup()[&id].position);
    let before = position(cx);
    press(cx, grab);
    let drag = |step| pointer_to(grab + at(5.0 * swing(step), 3.0 * swing(step)));
    let times = measure(cx, &frames, drag);
    // one step more, so that it does not end where it started
    cx.simulate_event(drag(5));
    assert_ne!(position(cx), before, "the node was not dragged");
    release(cx, grab + at(25.0, 15.0));
    report(&nodes, only_visible, "drag", &times);

    // between the columns and rows
    let grab = at(595.0, 290.0);
    let viewport = |cx: &VisualTestContext| flow.read_with(cx, |flow, _| flow.viewport());
    let before: Viewport = viewport(cx);
    press(cx, grab);
    let pan = |step| pointer_to(grab - at(20.0 * swing(step), 10.0 * swing(step)));
    let times = measure(cx, &frames, pan);
    cx.simulate_event(pan(5));
    assert_ne!(viewport(cx), before, "the pane was not panned");
    release(cx, grab - at(100.0, 50.0));
    report(&nodes, only_visible, "pan", &times);

    // ten steps out to zoom 0.5, ten steps back in
    let zoom = |step: usize| ScrollEvent {
        position: at(640.0, 400.0),
        delta: ScrollDelta::Pixels(at(0.0, if (step - 1) % 20 < 10 { -50.0 } else { 50.0 })),
        ..ScrollEvent::default()
    };
    let before = viewport(cx).zoom;
    let times = measure(cx, &frames, zoom);
    let zoomed = (0..20).any(|step| {
        cx.simulate_event(zoom(step + 1));
        viewport(cx).zoom != before
    });
    assert!(zoomed, "the flow did not zoom");
    report(&nodes, only_visible, "zoom", &times);
}

fn main() {
    println!(
        "| nodes | only_render_visible_elements | gesture | frames per event | median ms | p95 ms | median ms per frame |"
    );
    println!("|---|---|---|---|---|---|---|");
    for count in [1000, 5000] {
        for only_visible in [false, true] {
            run(count, only_visible, false);
        }
        run(count, false, true);
    }
}
