//! Drives a flow in a test window with mouse and keyboard events.

mod components;
mod edges;
mod errors;
mod events;
mod gestures;
mod handles;
mod instance;
mod keys;
mod large;
mod middleware;
mod observe;
mod options;
mod promises;
mod proofs;
mod reconnect;
mod style;
mod touch;
mod viewport;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use gpui::{
    AnyElement, App, Context, Entity, Focusable, InputEvent, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, Render,
    ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, Window, div, point, prelude::*,
    px, size,
};

use crate::*;

type Flow = crate::Flow<()>;

struct Host(Entity<Flow>);

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

/// A 100x40 node.
fn node(id: &str, x: f64, y: f64) -> Node<()> {
    Node {
        width: Some(100.0),
        height: Some(40.0),
        ..Node::new(id, XYPosition { x, y }, ())
    }
}

/// `a` at the top left, `b` below it and `c` to the right, `a` is connected to `b`.
fn abc() -> FlowProps<()> {
    FlowProps {
        default_nodes: Some(vec![
            node("a", 100.0, 100.0),
            node("b", 100.0, 300.0),
            node("c", 400.0, 300.0),
        ]),
        default_edges: Some(vec![Edge::new("a-b", "a", "b")]),
        ..FlowProps::default()
    }
}

struct Test<'a> {
    flow: Entity<Flow>,
    events: Rc<RefCell<Vec<String>>>,
    cx: &'a mut VisualTestContext,
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

impl<'a> Test<'a> {
    /// Opens an 800x600 window.
    fn new(props: FlowProps<()>, cx: &'a mut TestAppContext) -> Self {
        Self::with_subscriber(props, cx, |_| {})
    }

    /// `subscriber` also hears what is reported while the flow mounts.
    fn with_subscriber(
        props: FlowProps<()>,
        cx: &'a mut TestAppContext,
        subscriber: impl Fn(&FlowEvent<()>) + 'static,
    ) -> Self {
        let events = Rc::new(RefCell::new(Vec::new()));
        let log = events.clone();
        let (host, cx) = cx.add_window_view(|window, cx| {
            let flow = cx.new(|cx| Flow::new(props, cx));
            window.focus(&flow.focus_handle(cx), cx);
            cx.subscribe(&flow, move |_, _, event, _| {
                subscriber(event);
                // the name of the event
                let event = format!("{event:?}");
                let end = event.find(['(', ' ']).unwrap_or(event.len());
                log.borrow_mut().push(event[..end].to_string());
            })
            .detach();
            Host(flow)
        });
        let flow = host.read_with(cx, |host, _| host.0.clone());
        cx.simulate_resize(size(px(800.0), px(600.0)));
        cx.run_until_parked();
        Self { flow, events, cx }
    }

    fn read<R>(&mut self, read: impl FnOnce(&Flow) -> R) -> R {
        self.flow.read_with(self.cx, |flow, _| read(flow))
    }

    fn update<R>(&mut self, update: impl FnOnce(&mut Flow, &mut Context<Flow>) -> R) -> R {
        let result = self.flow.update(self.cx, update);
        self.cx.run_until_parked();
        result
    }

    fn position(&mut self, id: &str) -> (f64, f64) {
        self.read(|flow| {
            let XYPosition { x, y } = flow.node_lookup()[id].position;
            (x, y)
        })
    }

    fn selected(&mut self) -> Vec<String> {
        self.read(|flow| {
            let nodes = flow.nodes().iter().filter(|n| n.selected == Some(true));
            let edges = flow.edges().iter().filter(|e| e.selected == Some(true));
            nodes
                .map(|node| node.id.clone())
                .chain(edges.map(|edge| edge.id.clone()))
                .collect()
        })
    }

    fn edges(&mut self) -> Vec<(String, String)> {
        self.read(|flow| {
            flow.edges()
                .iter()
                .map(|edge| (edge.source.clone(), edge.target.clone()))
                .collect()
        })
    }

    fn press(&mut self, from: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_mouse_move(from, None, modifiers);
        self.cx
            .simulate_mouse_down(from, MouseButton::Left, modifiers);
    }

    fn move_to(&mut self, to: Point<Pixels>, modifiers: Modifiers) {
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, modifiers);
    }

    fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>, modifiers: Modifiers) {
        // a drag starts where the pointer passes the threshold
        let start = at(2.0, 0.0);
        let to = to + start;
        self.press(from, modifiers);
        self.move_to(from + start, modifiers);
        self.move_to(to, modifiers);
        self.cx.simulate_mouse_up(to, MouseButton::Left, modifiers);
    }

    fn click(&mut self, position: Point<Pixels>, modifiers: Modifiers) {
        self.cx.simulate_click(position, modifiers);
    }

    /// Presses and releases one key after the other; `simulate_keystrokes` sends no keyup.
    fn type_keys(&mut self, keys: &'static str) {
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse(key).unwrap();
            self.cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            self.cx.simulate_event(KeyUpEvent { keystroke });
        }
    }

    fn take_events(&mut self) -> Vec<String> {
        self.events.take()
    }

    fn viewport(&mut self) -> Viewport {
        self.read(|flow| flow.viewport())
    }
}

const NONE: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

#[gpui::test]
fn measures_nodes_and_handles_without_zoom(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            default_viewport: Viewport {
                x: 10.0,
                y: 20.0,
                zoom: 2.0,
            },
            default_nodes: Some(vec![
                node("a", 0.0, 0.0),
                Node::new("auto", XYPosition { x: 0.0, y: 100.0 }, ()),
            ]),
            ..FlowProps::default()
        },
        cx,
    );
    test.read(|flow| {
        let node = &flow.node_lookup()["a"];
        assert_eq!(node.measured.width, Some(100.0));
        assert_eq!(node.measured.height, Some(40.0));
        // 6x6, centered on the inner side of the border
        let handles = node.internals.handle_bounds.as_ref().unwrap();
        let (source, target) = (&handles.source[0], &handles.target[0]);
        assert_eq!((source.x + 3.0, source.y + 3.0), (50.0, 39.0));
        assert_eq!((target.x + 3.0, target.y + 3.0), (50.0, 1.0));
        assert_eq!((target.width, target.height), (6.0, 6.0));
        assert_eq!(flow.node_lookup()["auto"].measured.width, Some(150.0));
    });
    // 10 + 50 * 2, 20 + 20 * 2
    let target = test.read(|flow| flow.target_at(XYPosition { x: 110.0, y: 60.0 }));
    assert_eq!(target, Target::Node("a".into()));
}

#[gpui::test]
fn fit_view_waits_for_the_measurement(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            fit_view: true,
            ..abc()
        },
        cx,
    );
    // the nodes cover 100..500 and 100..340
    let center = test.read(|flow| flow.flow_to_screen_position(XYPosition { x: 300.0, y: 220.0 }));
    // it ran in the first frame, when the test window was 1920x1080
    assert!((center.x - px(960.0)).abs() < px(1.0), "{center:?}");
    assert!((center.y - px(540.0)).abs() < px(1.0), "{center:?}");
    assert!(test.viewport().zoom > 1.0);
}

#[gpui::test]
fn drags_a_node_at_any_zoom(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            default_viewport: Viewport {
                x: 0.0,
                y: 0.0,
                zoom: 2.0,
            },
            ..abc()
        },
        cx,
    );
    test.take_events();
    test.drag(at(300.0, 240.0), at(340.0, 300.0), NONE);
    assert_eq!(test.position("a"), (120.0, 130.0));
    assert_eq!(test.position("b"), (100.0, 300.0));
    assert_eq!(test.selected(), ["a"]);
    let events = test.take_events();
    for event in ["NodeDragStart", "NodeDrag", "NodeDragStop", "NodesChange"] {
        assert!(
            events.iter().any(|name| name == event),
            "{event}: {events:?}"
        );
    }
    assert!(!events.iter().any(|name| name == "NodeClick"), "{events:?}");
    assert_eq!(test.viewport().zoom, 2.0);
    assert_eq!(test.viewport().x, 0.0, "the pane must not move");
}

#[gpui::test]
fn clicks_select_and_the_multi_selection_key_toggles(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let secondary = if cfg!(target_os = "macos") {
        Modifiers::command()
    } else {
        Modifiers::control()
    };
    test.click(at(150.0, 120.0), NONE);
    assert_eq!(test.selected(), ["a"]);
    test.click(at(150.0, 320.0), secondary);
    assert_eq!(test.selected(), ["a", "b"]);
    test.click(at(150.0, 120.0), secondary);
    assert_eq!(test.selected(), ["b"]);
    // the edge from a to b, 8px beside its center
    test.click(at(158.0, 220.0), NONE);
    assert_eq!(test.selected(), ["a-b"]);
    test.click(at(600.0, 100.0), NONE);
    assert!(test.selected().is_empty());
}

#[gpui::test]
fn draws_a_selection_and_drags_it(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let shift = Modifiers::shift();
    test.drag(at(50.0, 50.0), at(250.0, 400.0), shift);
    assert_eq!(test.selected(), ["a", "b", "a-b"]);
    assert_eq!(test.viewport(), Viewport::default());
    // between the nodes, inside of the box around them
    test.take_events();
    test.drag(at(190.0, 200.0), at(200.0, 230.0), NONE);
    assert_eq!(test.position("a"), (110.0, 130.0));
    assert_eq!(test.position("b"), (110.0, 330.0));
    assert_eq!(test.position("c"), (400.0, 300.0));
    assert!(
        test.take_events()
            .contains(&"SelectionDragStop".to_string())
    );

    // full mode ignores a node that is only partly inside
    test.click(at(700.0, 50.0), NONE);
    test.drag(at(350.0, 250.0), at(450.0, 400.0), shift);
    assert!(test.selected().is_empty());
}

#[gpui::test]
fn connects_handles_by_dragging(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let (a_source, c_target) = (at(150.0, 139.0), at(450.0, 301.0));
    test.press(a_source, NONE);
    test.move_to(at(300.0, 200.0), NONE);
    let is_valid = test.read(|flow| flow.connection().unwrap().is_valid);
    assert_eq!(is_valid, None);
    // within the connection radius but not on the handle
    test.move_to(c_target - at(10.0, 10.0), NONE);
    let (is_valid, to) = test.read(|flow| {
        let connection = flow.connection().unwrap();
        (connection.is_valid, connection.to)
    });
    assert_eq!(is_valid, Some(true));
    assert_eq!((to.x, to.y), (450.0, 301.0), "snaps to the handle");
    test.cx
        .simulate_mouse_up(c_target - at(10.0, 10.0), MouseButton::Left, NONE);
    assert_eq!(
        test.edges(),
        [("a".into(), "b".into()), ("a".into(), "c".into())]
    );
    assert!(test.read(|flow| flow.connection().is_none()));
    assert_eq!(test.position("a"), (100.0, 100.0));

    // from target to source gives the edge the same direction, a duplicate is not added
    test.drag(c_target, a_source, NONE);
    assert_eq!(test.edges().len(), 2);
    // source to source, and the pane
    test.drag(a_source, at(450.0, 339.0), NONE);
    test.drag(a_source, at(600.0, 100.0), NONE);
    assert_eq!(test.edges().len(), 2);
}

#[gpui::test]
fn is_valid_connection_can_refuse(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            is_valid_connection: Some(Rc::new(|connection| connection.target != "c")),
            ..abc()
        },
        cx,
    );
    test.drag(at(150.0, 139.0), at(450.0, 301.0), NONE);
    assert_eq!(test.edges().len(), 1);
    assert_eq!(
        test.take_events().last().map(String::as_str),
        Some("ConnectEnd")
    );
}

#[gpui::test]
fn connects_handles_with_two_clicks(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.click(at(150.0, 139.0), NONE);
    test.click(at(450.0, 301.0), NONE);
    assert_eq!(test.edges().len(), 2);
}

#[gpui::test]
fn keys_delete_move_and_unselect(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.click(at(150.0, 120.0), NONE);
    test.type_keys("right shift-down");
    assert_eq!(test.position("a"), (105.0, 120.0));
    test.type_keys("escape backspace");
    assert_eq!(test.read(|flow| flow.nodes().len()), 3);
    test.click(at(150.0, 140.0), NONE);
    test.type_keys("backspace");
    assert_eq!(test.read(|flow| flow.nodes().len()), 2);
    assert!(
        test.edges().is_empty(),
        "the edge of a deleted node goes too"
    );
    assert!(test.take_events().contains(&"Delete".to_string()));
}

#[gpui::test]
fn escape_is_left_to_the_app_when_nothing_is_selected(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.click(at(150.0, 120.0), NONE);
    let mut reaches_app = || {
        let event = KeyDownEvent {
            keystroke: Keystroke::parse("escape").unwrap(),
            is_held: false,
            prefer_character_input: false,
        };
        let result = test
            .cx
            .update(|window, cx| window.dispatch_event(event.to_platform_input(), cx));
        result.propagate
    };
    assert_eq!([reaches_app(), reaches_app()], [false, true]);
}

#[gpui::test]
fn wheel_zooms_and_dragging_the_pane_pans(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let pointer = at(600.0, 200.0);
    let before = test.read(|flow| flow.screen_to_flow_position(pointer));
    test.cx.simulate_event(ScrollEvent {
        position: pointer,
        delta: ScrollDelta::Pixels(at(0.0, 200.0)),
        ..ScrollEvent::default()
    });
    let after = test.read(|flow| flow.screen_to_flow_position(pointer));
    assert!(test.viewport().zoom > 1.0, "scrolling up zooms in");
    assert!((before.x - after.x).abs() < 1e-6 && (before.y - after.y).abs() < 1e-6);

    let before = test.viewport();
    test.drag(pointer, at(650.0, 170.0), NONE);
    let after = test.viewport();
    // unlike a node, the pane also moves by the 2px before the drag started
    assert!((after.x - before.x - 52.0).abs() < 1e-6);
    assert!((after.y - before.y + 30.0).abs() < 1e-6);
    assert_eq!(after.zoom, before.zoom);
}

#[gpui::test]
fn a_controlled_flow_only_reports_changes(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            nodes: vec![node("a", 100.0, 100.0)],
            ..FlowProps::default()
        },
        cx,
    );
    test.drag(at(150.0, 120.0), at(200.0, 120.0), NONE);
    assert_eq!(test.position("a"), (100.0, 100.0));
    assert!(test.selected().is_empty());
    assert!(test.take_events().contains(&"NodesChange".to_string()));
    test.update(|flow, cx| flow.set_nodes(vec![Arc::new(node("a", 300.0, 0.0))], cx));
    assert_eq!(test.position("a"), (300.0, 0.0));
}

#[gpui::test]
fn a_controlled_flow_leaves_the_nodes_where_they_are_on_arrow_keys(cx: &mut TestAppContext) {
    let selected = Node {
        selected: Some(true),
        ..node("a", 100.0, 100.0)
    };
    let mut test = Test::new(
        FlowProps {
            nodes: vec![selected],
            ..FlowProps::default()
        },
        cx,
    );
    // takes the focus; the owner ignores what the click selects
    test.click(at(150.0, 120.0), NONE);
    test.take_events();
    test.cx.simulate_keystrokes("right");
    assert!(test.take_events().contains(&"NodesChange".to_string()));
    let drawn = test.update(|flow, _| flow.node_lookup["a"].internals.position_absolute);
    assert_eq!((drawn.x, drawn.y), (100.0, 100.0));
}

#[gpui::test]
fn elements_in_a_custom_node_can_keep_the_pointer(cx: &mut TestAppContext) {
    fn render(props: NodeProps<()>, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .size_full()
            .child(div().id("nodrag").occlude().h(props.px(20.0)).w_full())
            .into_any_element()
    }
    let mut props = abc();
    props.node_types.insert("custom".into(), Rc::new(render));
    let nodes = props.default_nodes.as_mut().unwrap();
    nodes[0].r#type = Some("custom".into());
    let mut test = Test::new(props, cx);
    test.drag(at(150.0, 110.0), at(200.0, 110.0), NONE);
    assert_eq!(test.position("a"), (100.0, 100.0));
    test.drag(at(150.0, 130.0), at(200.0, 130.0), NONE);
    assert_eq!(test.position("a"), (150.0, 100.0));
}

/// DOM `click` and `mouseleave` take a child that keeps the pointer for a part of its node, what
/// lies over the pane is not one.
#[gpui::test]
fn an_occluded_child_is_a_part_of_its_node(cx: &mut TestAppContext) {
    fn render(props: NodeProps<()>, _: &mut Window, _: &mut App) -> AnyElement {
        div()
            .size_full()
            .child(div().id("nodrag").occlude().h(props.px(20.0)).w_full())
            .into_any_element()
    }
    let mut props = abc();
    props.node_types.insert("custom".into(), Rc::new(render));
    let nodes = props.default_nodes.as_mut().unwrap();
    nodes[0].r#type = Some("custom".into());
    // over the right half of `a`
    props.layers.push((
        LayerPosition::Foreground,
        Rc::new(|_, _, _| {
            let cover = div().absolute().occlude().left(px(150.0)).top(px(100.0));
            cover.w(px(50.0)).h(px(40.0)).into_any_element()
        }),
    ));
    // the release has to end a press, not a drag
    props.node_drag_threshold = 100.0;
    let mut test = Test::new(props, cx);
    let (body, child, cover) = (at(120.0, 130.0), at(120.0, 110.0), at(170.0, 130.0));
    let seen = |events: Vec<String>, name: &str| events.iter().any(|event| event == name);

    test.press(body, NONE);
    test.take_events();
    test.move_to(child, NONE);
    test.cx.simulate_mouse_up(child, MouseButton::Left, NONE);
    let events = test.take_events();
    assert!(!seen(events.clone(), "NodeMouseLeave"), "{events:?}");
    assert!(seen(events.clone(), "NodeClick"), "{events:?}");
    assert_eq!(test.selected(), ["a"]);

    test.click(at(600.0, 100.0), NONE);
    test.press(body, NONE);
    test.take_events();
    test.move_to(cover, NONE);
    test.cx.simulate_mouse_up(cover, MouseButton::Left, NONE);
    let events = test.take_events();
    assert!(seen(events.clone(), "NodeMouseLeave"), "{events:?}");
    assert!(!seen(events.clone(), "NodeClick"), "{events:?}");
    assert!(test.selected().is_empty());
}

#[gpui::test]
fn rem_lengths_follow_the_window_and_are_measured_again(cx: &mut TestAppContext) {
    fn render(_: NodeProps<()>, _: &mut Window, _: &mut App) -> AnyElement {
        div().w_40().h_10().into_any_element()
    }
    let mut test = Test::new(
        FlowProps {
            node_types: [("custom".to_string(), Rc::new(render) as _)].into(),
            default_nodes: Some(vec![Node {
                r#type: Some("custom".into()),
                ..Node::new("a", XYPosition::default(), ())
            }]),
            default_viewport: Viewport {
                zoom: 2.0,
                ..Viewport::default()
            },
            ..FlowProps::default()
        },
        cx,
    );
    let width = |test: &mut Test| test.read(|flow| flow.node_lookup()["a"].measured.width);
    assert_eq!(width(&mut test), Some(160.0));
    test.cx.update(|window, _| {
        window.set_rem_size(px(14.0));
        window.refresh();
    });
    test.cx.run_until_parked();
    assert_eq!(width(&mut test), Some(140.0));
}

#[gpui::test]
fn dragging_at_the_border_pans_the_pane(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.press(at(150.0, 120.0), NONE);
    test.move_to(at(152.0, 120.0), NONE);
    test.move_to(at(7.0, 120.0), NONE);
    assert_eq!(test.position("a").0, -45.0);
    test.update(|flow, cx| flow.tick(cx));
    let viewport = test.viewport();
    assert!(viewport.x > 0.0);
    // the node stays under the pointer
    let expected = -45.0 - viewport.x;
    assert!((test.position("a").0 - expected).abs() < 1e-6);
}
