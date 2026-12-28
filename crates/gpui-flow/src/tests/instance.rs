//! Methods for apps.

use super::*;

#[gpui::test]
fn queries_and_updates(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);

    let near_a = Rect {
        x: 150.0,
        y: 50.0,
        width: 100.0,
        height: 100.0,
    };
    let around_a = Rect {
        x: 0.0,
        y: 0.0,
        width: 250.0,
        height: 200.0,
    };
    test.read(|flow| {
        let intersecting =
            |rect, partially| flow.get_intersecting_nodes(NodeOrRect::Rect(rect), partially, None);
        assert_eq!(intersecting(near_a, true), ["a"]);
        assert!(intersecting(near_a, false).is_empty());
        assert_eq!(intersecting(around_a, false), ["a"]);
        let a = NodeOrRect::Node("a");
        assert!(flow.get_intersecting_nodes(a, true, None).is_empty());
        assert!(flow.is_node_intersecting(a, near_a, true));
        assert_eq!(flow.get_node_connections("a", None, None).len(), 1);
        assert!(flow.get_node_connections("c", None, None).is_empty());
    });

    test.update(|flow, cx| flow.change_parent("b", Some("a"), cx));
    assert_eq!(test.position("b"), (0.0, 200.0));
    assert_eq!(
        test.read(|flow| flow.node_lookup()["b"].internals.position_absolute),
        XYPosition { x: 100.0, y: 300.0 }
    );

    test.update(|flow, cx| flow.update_edge("a-b", |edge| edge.target = "c".into(), cx));
    assert_eq!(test.edges(), [("a".to_string(), "c".to_string())]);

    test.update(|flow, cx| {
        let padding = Padding::All(PaddingWithUnit::Px(0.0));
        flow.fit_bounds(around_a, padding, TransitionOptions::default(), cx)
            .detach();
    });
    // 800x600 for 250x200, limited by the default max_zoom of 2
    assert_eq!(test.viewport().zoom, 2.0);
    let center = test.read(|flow| flow.flow_to_screen_position(XYPosition::new(125.0, 100.0)));
    assert_eq!(center, at(400.0, 300.0));
}

/// `toObject` has the measured nodes, the edges and the viewport as they are now.
#[gpui::test]
fn to_object_gives_the_flow_as_it_is(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.drag(at(150.0, 120.0), at(180.0, 160.0), NONE);
    test.drag(at(600.0, 100.0), at(610.0, 90.0), NONE);
    let flow = test.read(|flow| flow.to_object());
    let ids: Vec<_> = flow.nodes.iter().map(|node| node.id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "c"]);
    assert_eq!(flow.nodes[0].position, XYPosition { x: 130.0, y: 140.0 });
    let measured = flow.nodes[1].measured.unwrap();
    assert_eq!((measured.width, measured.height), (Some(100.0), Some(40.0)));
    assert_eq!(flow.edges[0].id, "a-b");
    assert_eq!((flow.viewport.x, flow.viewport.y), (12.0, -10.0), "panned");
}

fn rect(x: f64, y: f64, size: f64) -> Rect {
    Rect {
        x,
        y,
        width: size,
        height: size,
    }
}

/// `intersections.spec.ts`
#[gpui::test]
fn a_node_without_a_size_intersects_nothing(cx: &mut TestAppContext) {
    let hidden = Node {
        hidden: Some(true),
        ..Node::new("hidden", XYPosition::new(1000.0, 1000.0), ())
    };
    let props = FlowProps {
        default_nodes: Some(vec![
            node("target", 0.0, 150.0),
            node("overlapping", 50.0, 170.0),
            node("far", 600.0, 150.0),
            hidden,
        ]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    test.read(|flow| {
        let target = NodeOrRect::Node("target");
        assert_eq!(
            flow.get_intersecting_nodes(target, true, None),
            ["overlapping"]
        );
        let around = Rect {
            x: 0.0,
            y: 150.0,
            width: 100.0,
            height: 40.0,
        };
        assert!(!flow.is_node_intersecting(NodeOrRect::Node("hidden"), around, true));
        // not even an area around where it is
        let all = rect(0.0, 0.0, 2000.0);
        assert!(!flow.is_node_intersecting(NodeOrRect::Node("hidden"), all, true));
        assert_eq!(
            flow.get_intersecting_nodes(NodeOrRect::Rect(all), true, None)
                .len(),
            3
        );
    });
}

/// `intersection-origin.spec.ts`
#[gpui::test]
fn intersections_follow_the_node_origin(cx: &mut TestAppContext) {
    let sized = |id, x, y, size| Node {
        width: Some(size),
        height: Some(size),
        ..Node::new(id, XYPosition::new(x, y), ())
    };
    let props = FlowProps {
        node_origin: [0.5, 0.5],
        default_nodes: Some(vec![
            sized("root", 100.0, 100.0, 100.0),
            Node {
                origin: Some([0.0, 0.0]),
                ..sized("own-origin", 300.0, 300.0, 100.0)
            },
            sized("parent", 500.0, 500.0, 200.0),
            Node {
                parent_id: Some("parent".into()),
                ..sized("child", 50.0, 50.0, 50.0)
            },
        ]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    test.read(|flow| {
        let area = rect(55.0, 55.0, 5.0);
        let root = NodeOrRect::Node("root");
        assert!(flow.is_node_intersecting(root, area, true));
        let targets = [flow.nodes()[0].clone()];
        let explicit = flow.get_intersecting_nodes(NodeOrRect::Rect(area), true, Some(&targets));
        assert_eq!(explicit, ["root"]);
        let implicit = flow.get_intersecting_nodes(NodeOrRect::Rect(area), true, None);
        assert_eq!(implicit, ["root"]);
        // `rootObject`: the node as an object is its rect
        let object = NodeOrRect::Rect(rect(50.0, 50.0, 100.0));
        assert!(flow.is_node_intersecting(object, area, true));
        let own = NodeOrRect::Node("own-origin");
        assert!(!flow.is_node_intersecting(own, rect(295.0, 295.0, 2.0), true));
        let child = NodeOrRect::Node("child");
        assert!(flow.is_node_intersecting(child, rect(426.0, 426.0, 5.0), true));
        // `getNodesBounds` of the entity, with the origin and the parent applied
        assert_eq!(flow.get_nodes_bounds(&["child"]), rect(425.0, 425.0, 50.0));
        assert_eq!(
            flow.get_nodes_bounds(&["root", "child"]),
            rect(50.0, 50.0, 425.0)
        );
    });
}

/// Explicit targets count with what they say, not with what the flow has under their id.
#[gpui::test]
fn intersects_with_the_given_nodes(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.read(|flow| {
        let area = NodeOrRect::Rect(rect(150.0, 100.0, 40.0));
        let moved = Arc::new(Node {
            position: XYPosition::new(900.0, 900.0),
            ..(*flow.nodes()[0]).clone()
        });
        let new = Arc::new(node("new", 160.0, 110.0));
        let found = flow.get_intersecting_nodes(area, true, Some(&[moved, new.clone()]));
        assert_eq!(found, ["new"]);
        let a = NodeOrRect::Node("a");
        let same = flow.nodes()[0].clone();
        assert_eq!(
            flow.get_intersecting_nodes(a, true, Some(&[same, new])),
            ["new"]
        );
    });
}

/// Values of `pointToRendererPoint` for the viewport `[10, 20, 2]`.
#[gpui::test]
fn screen_positions_snap(cx: &mut TestAppContext) {
    let flow = |snap_to_grid| FlowProps {
        default_viewport: Viewport {
            x: 10.0,
            y: 20.0,
            zoom: 2.0,
        },
        snap_to_grid,
        ..FlowProps::default()
    };
    let screen = at(100.0, 100.0);
    let pos = XYPosition::new;

    let mut other = cx.clone();
    let mut test = Test::new(flow(false), &mut other);
    test.read(|flow| {
        assert_eq!(flow.screen_to_flow_position(screen), pos(45.0, 40.0));
        let on = SnapOptions {
            snap_to_grid: Some(true),
            snap_grid: None,
        };
        assert_eq!(
            flow.screen_to_flow_position_with(screen, on),
            pos(45.0, 45.0)
        );
    });

    let mut test = Test::new(flow(true), cx);
    test.read(|flow| {
        assert_eq!(flow.screen_to_flow_position(screen), pos(45.0, 45.0));
        let off = SnapOptions {
            snap_to_grid: Some(false),
            snap_grid: None,
        };
        assert_eq!(
            flow.screen_to_flow_position_with(screen, off),
            pos(45.0, 40.0)
        );
        let coarse = SnapOptions {
            snap_to_grid: None,
            snap_grid: Some([20.0, 20.0]),
        };
        assert_eq!(
            flow.screen_to_flow_position_with(screen, coarse),
            pos(40.0, 40.0)
        );
    });
}

/// `viewportInitialized` and `useNodesInitialized`
#[gpui::test]
fn tells_when_viewport_and_nodes_are_initialized(cx: &mut TestAppContext) {
    let auto = || Node::new("a", XYPosition::default(), ());
    let hidden = Node {
        hidden: Some(true),
        ..Node::new("hidden", XYPosition::default(), ())
    };
    let props = FlowProps {
        default_nodes: Some(vec![auto(), hidden]),
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| Flow::new(props, cx));
    flow.read_with(cx, |flow, _| {
        assert!(!flow.viewport_initialized());
        assert!(!flow.nodes_initialized(false));
    });

    let mut test = Test::new(
        FlowProps {
            default_nodes: Some(Vec::new()),
            ..FlowProps::default()
        },
        cx,
    );
    test.read(|flow| {
        assert!(flow.viewport_initialized());
        assert!(!flow.nodes_initialized(false), "no nodes");
        assert!(!flow.nodes_initialized(true), "no nodes");
    });
    test.update(|flow, cx| flow.add_nodes(vec![auto()], cx));
    test.read(|flow| {
        assert!(flow.nodes_initialized(false));
        assert!(flow.nodes_initialized(true));
    });
    let hidden = Node {
        hidden: Some(true),
        ..Node::new("hidden", XYPosition::default(), ())
    };
    test.update(|flow, cx| flow.add_nodes(vec![hidden], cx));
    test.read(|flow| {
        assert!(flow.nodes_initialized(false));
        assert!(
            !flow.nodes_initialized(true),
            "a hidden node is never measured"
        );
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Job {
    name: String,
    runs: u32,
}

impl NodeData for Job {}

/// `replace` of `updateNode`, `updateNodeData`, `updateEdge` and `updateEdgeData`: without it the
/// update merges into what is there, with it the new value takes its place.
#[gpui::test]
fn updates_can_replace(cx: &mut TestAppContext) {
    let job = |name: &str, runs| Job {
        name: name.into(),
        runs,
    };
    let at_start = XYPosition::default();
    let props: FlowProps<Job, Job> = FlowProps {
        default_nodes: Some(vec![Node {
            selected: Some(true),
            ..Node::new("a", at_start, job("a", 1))
        }]),
        default_edges: Some(vec![Edge {
            animated: Some(true),
            data: job("e", 1),
            ..Edge::new("e", "a", "a")
        }]),
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| crate::Flow::new(props, cx));
    let replaced = Rc::new(Cell::new(0));
    let count = replaced.clone();
    cx.update(|cx| {
        cx.subscribe(&flow, move |_, event, _| {
            let replaces = match event {
                FlowEvent::NodesChange(changes) => {
                    changes.iter().any(|c| matches!(c, NodeChange::Replace(_)))
                }
                FlowEvent::EdgesChange(changes) => {
                    changes.iter().any(|c| matches!(c, EdgeChange::Replace(_)))
                }
                _ => false,
            };
            count.set(count.get() + u32::from(replaces));
        })
        .detach();
    });

    flow.update(cx, |flow, cx| {
        flow.update_node_data("a", |data| data.runs = 2, cx);
        flow.update_edge_data("e", |data| data.runs = 2, cx);
        assert_eq!(flow.nodes()[0].data, job("a", 2));
        assert_eq!(flow.edges()[0].data, job("e", 2));

        flow.replace_node_data("a", job("b", 0), cx);
        flow.replace_edge_data("e", job("f", 0), cx);
        assert_eq!(flow.nodes()[0].data, job("b", 0));
        assert_eq!(flow.nodes()[0].selected, Some(true));
        assert_eq!(flow.edges()[0].data, job("f", 0));
        assert_eq!(flow.edges()[0].animated, Some(true));

        flow.replace_node("a", Node::new("a", at_start, job("c", 0)), cx);
        flow.replace_edge("e", Edge::new("e", "a", "a"), cx);
        assert_eq!(flow.nodes()[0].selected, None);
        assert_eq!(flow.edges()[0].animated, None);
    });
    cx.run_until_parked();
    assert_eq!(replaced.get(), 2);
}

#[gpui::test]
fn the_first_layout_of_an_empty_flow_is_observed(cx: &mut TestAppContext) {
    let seen = Rc::new(RefCell::new(false));
    let log = seen.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| {
        let flow = cx.new(|cx| Flow::new(FlowProps::default(), cx));
        cx.observe(&flow, move |_, flow, cx| {
            *log.borrow_mut() |= flow.read(cx).viewport_initialized();
        })
        .detach();
        Host(flow)
    });
    cx.run_until_parked();
    assert!(*seen.borrow());
}

/// `updateNode` finds no difference for an unknown id, so `onNodesChange` is not called.
#[gpui::test]
fn an_unknown_id_reports_no_change(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.take_events();
    test.update(|flow, cx| {
        flow.update_node("missing", |node| node.position.x = 1.0, cx);
        flow.update_node_data("missing", |_| {}, cx);
        flow.replace_node("missing", node("missing", 0.0, 0.0), cx);
        flow.replace_node_data("missing", (), cx);
        flow.update_edge("missing", |edge| edge.animated = Some(true), cx);
        flow.update_edge_data("missing", |_| {}, cx);
        flow.replace_edge("missing", Edge::new("missing", "a", "b"), cx);
        flow.replace_edge_data("missing", (), cx);
    });
    let events = test.take_events();
    assert!(
        !events.iter().any(|name| name.ends_with("Change")),
        "{events:?}"
    );
    // one that was just added is known
    test.update(|flow, cx| {
        flow.add_nodes(vec![node("d", 0.0, 0.0)], cx);
        flow.update_node("d", |node| node.position.x = 7.0, cx);
    });
    assert_eq!(test.position("d").0, 7.0);
}
