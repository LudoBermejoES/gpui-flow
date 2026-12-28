//! What the hooks of React Flow give a component, observed on the entity: `cx.observe` for nodes,
//! edges and derived values, `FlowEvent` for changes and the viewport.
//! `hooks`, `nodes-data-hooks`, `edges-data-hooks`, `viewport-change-hooks`, `react-wiring` and
//! `measurement-race` specs.

use gpui::{Entity, Subscription, TestAppContext};

use super::*;

/// What `read` gives, once at the start and then whenever it changes.
fn watch<T: Clone + PartialEq + 'static>(
    test: &mut Test,
    read: impl Fn(&Flow) -> T + 'static,
) -> Rc<RefCell<Vec<T>>> {
    let seen = Rc::new(RefCell::new(vec![test.read(&read)]));
    let log = seen.clone();
    test.cx.update(|_, cx| {
        cx.observe(&test.flow, move |flow, cx| {
            let value = read(flow.read(cx));
            if log.borrow().last() != Some(&value) {
                log.borrow_mut().push(value);
            }
        })
        .detach();
    });
    seen
}

/// `a@100,100:measured;...`
fn nodes(flow: &Flow) -> String {
    let node = |node: &Arc<Node<()>>| {
        let measured = node.measured.and_then(|measured| measured.width);
        let measured = measured.map_or("", |_| ":measured");
        let XYPosition { x, y } = node.position;
        format!("{}@{x},{y}{measured}", node.id)
    };
    flow.nodes().iter().map(node).collect::<Vec<_>>().join(";")
}

fn edges(flow: &Flow) -> String {
    let ids = flow.edges().iter().map(|edge| edge.id.as_str());
    ids.collect::<Vec<_>>().join(";")
}

#[gpui::test]
fn observes_nodes_and_edges(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let nodes = watch(&mut test, nodes);
    let edges = watch(&mut test, edges);
    let last = |seen: &Rc<RefCell<Vec<String>>>| seen.borrow().last().unwrap().clone();
    assert_eq!(
        last(&nodes),
        "a@100,100:measured;b@100,300:measured;c@400,300:measured"
    );
    assert_eq!(last(&edges), "a-b");

    test.drag(at(150.0, 120.0), at(250.0, 170.0), NONE);
    assert!(last(&nodes).starts_with("a@200,150:measured"));

    test.update(|flow, cx| flow.add_nodes(vec![node("d", 500.0, 200.0)], cx));
    assert!(last(&nodes).contains("d@500,200"));

    test.update(|flow, cx| flow.delete_elements(&[], &["a-b"], cx));
    assert_eq!(last(&edges), "");
}

#[gpui::test]
fn observes_whether_the_nodes_are_initialized(cx: &mut TestAppContext) {
    // not measured before the first layout
    let props = FlowProps {
        default_nodes: abc().default_nodes,
        ..FlowProps::default()
    };
    let flow = cx.new(|cx| Flow::new(props, cx));
    flow.read_with(cx, |flow, _| assert!(!flow.nodes_initialized(false)));

    let mut test = Test::new(abc(), cx);
    let seen = watch(&mut test, |flow| flow.nodes_initialized(false));
    assert_eq!(*seen.borrow(), [true]);
    test.update(|flow, cx| {
        flow.add_nodes(vec![Node::new("d", XYPosition::new(500.0, 200.0), ())], cx)
    });
    assert_eq!(*seen.borrow(), [true, false, true]);
}

/// The nodes of the app, which it updates with the changes, or does not.
fn owned(apply: bool, cx: &mut TestAppContext) -> Test<'_> {
    let nodes = abc().default_nodes.unwrap();
    let props = FlowProps {
        nodes: nodes.clone(),
        ..FlowProps::default()
    };
    let test = Test::new(props, cx);
    if apply {
        test.cx.update(|_, cx| {
            cx.subscribe(&test.flow, |flow, event, cx| {
                if let FlowEvent::NodesChange(changes) = event {
                    let changes = NodeChangeset::new(changes.iter().cloned());
                    flow.update(cx, |flow, cx| {
                        flow.set_nodes(apply_node_changes(flow.nodes(), &changes), cx)
                    });
                }
            })
            .detach();
        });
        // the dimensions of the first frame were reported before the app listened
        let fresh = nodes.into_iter().map(Arc::new).collect();
        test.flow
            .update(test.cx, |flow, cx| flow.set_nodes(fresh, cx));
        test.cx.run_until_parked();
    }
    test
}

#[gpui::test]
fn the_owner_of_the_nodes_decides(cx: &mut TestAppContext) {
    for apply in [true, false] {
        let mut cx = cx.clone();
        let mut test = owned(apply, &mut cx);
        let seen = watch(&mut test, nodes);
        let initialized = watch(&mut test, |flow| flow.nodes_initialized(false));
        assert_eq!(*initialized.borrow(), [apply]);
        test.drag(at(150.0, 120.0), at(350.0, 145.0), NONE);
        let x = if apply { 300.0 } else { 100.0 };
        assert_eq!(test.position("a").0, x);
        assert_eq!(seen.borrow().len() > 1, apply);
    }
}

#[gpui::test]
fn stays_uninitialized_without_nodes(cx: &mut TestAppContext) {
    let mut test = Test::new(FlowProps::default(), cx);
    let seen = watch(&mut test, |flow| flow.nodes_initialized(false));
    test.cx.run_until_parked();
    assert_eq!(*seen.borrow(), [false]);
}

/// `receives the initial dimensions change`, `replace`, `select`, `position` and `remove`
#[gpui::test]
fn reports_the_changes_of_nodes(cx: &mut TestAppContext) {
    let props = FlowProps {
        nodes: Vec::new(),
        default_nodes: Some(Vec::new()),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |_, event, _| {
            if let FlowEvent::NodesChange(changes) = event {
                log.borrow_mut().push(changes.clone());
            }
        })
        .detach();
    });
    test.update(|flow, cx| {
        flow.set_nodes(vec![Arc::new(node("1", 0.0, 0.0))], cx);
    });
    let dimensions = |changes: &[NodeChange<()>]| match changes {
        [NodeChange::Dimensions(change)] => change.dimensions.map(|d| (d.width, d.height)),
        _ => None,
    };
    assert_eq!(dimensions(&changes.take()[0]), Some((100.0, 40.0)));

    let bigger = Node {
        width: Some(200.0),
        height: Some(100.0),
        ..node("1", 0.0, 0.0)
    };
    test.update(|flow, cx| flow.replace_node("1", bigger, cx));
    let reported = changes.take();
    assert!(matches!(reported[0][..], [NodeChange::Replace(_)]));
    assert_eq!(dimensions(&reported[1]), Some((200.0, 100.0)));

    let select = |changes: &[Vec<NodeChange<()>>]| -> Vec<bool> {
        let selected = |change: &NodeChange<()>| match change {
            NodeChange::Select(change) => Some(change.selected),
            _ => None,
        };
        changes.iter().flatten().filter_map(selected).collect()
    };
    test.click(at(50.0, 50.0), NONE);
    assert_eq!(select(&changes.take()), [true]);
    test.click(at(700.0, 500.0), NONE);
    assert_eq!(select(&changes.take()), [false]);

    test.drag(at(100.0, 50.0), at(300.0, 75.0), NONE);
    let last = changes
        .borrow()
        .iter()
        .flatten()
        .rev()
        .find_map(|change| match change {
            NodeChange::Position(change) => Some((change.position, change.dragging)),
            _ => None,
        });
    assert_eq!(
        last,
        Some((Some(XYPosition::new(200.0, 25.0)), Some(false)))
    );

    changes.take();
    test.cx.simulate_keystrokes("backspace");
    let removed = |change: &NodeChange<()>| matches!(change, NodeChange::Remove(_));
    assert!(changes.borrow().iter().flatten().any(removed));
}

/// `falls back to the default node and edge type for unknown types`
#[gpui::test]
fn unknown_types_are_drawn_as_the_default(cx: &mut TestAppContext) {
    let typed = |id, y, r#type: Option<&str>| Node {
        r#type: r#type.map(String::from),
        ..Node::new(id, XYPosition::new(0.0, y), ())
    };
    let props = FlowProps {
        default_nodes: Some(vec![
            typed("a", 0.0, None),
            typed("unknown", 200.0, Some("unknown")),
        ]),
        default_edges: Some(vec![
            Edge::new("plain", "a", "unknown"),
            Edge {
                r#type: Some("unknown".into()),
                ..Edge::new("a-unknown", "a", "unknown")
            },
        ]),
        ..FlowProps::default()
    };
    let mut test = Test::new(props, cx);
    test.read(|flow| {
        let [a, unknown] = [&flow.node_lookup()["a"], &flow.node_lookup()["unknown"]];
        assert_eq!(a.measured, unknown.measured);
        let path = |index: usize| flow.base_edge(&flow.edges()[index]).unwrap().path.path;
        assert_eq!(path(0), path(1));
    });
}

/// `useOnViewportChange`: start, change and end of a pan and of a zoom. Without the subscription
/// nothing is called any more.
#[gpui::test]
fn observes_viewport_changes(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let calls = Rc::new(RefCell::new(Vec::new()));
    let log = calls.clone();
    let subscription: Subscription = test.cx.update(|_, cx| {
        cx.subscribe(&test.flow, move |_, event, _| {
            let call = match event {
                FlowEvent::MoveStart(viewport) => ("start", *viewport),
                FlowEvent::ViewportChange(viewport) => ("change", *viewport),
                FlowEvent::MoveEnd(viewport) => ("end", *viewport),
                _ => return,
            };
            log.borrow_mut().push(call);
        })
    });
    let ends = |calls: Vec<(&'static str, Viewport)>| {
        let (first, last) = (calls[0], calls[calls.len() - 1]);
        assert!(calls.iter().any(|(name, _)| *name == "change"));
        assert_eq!((first.0, last.0), ("start", "end"));
        (first.1, last.1)
    };

    test.drag(at(700.0, 500.0), at(798.0, 550.0), NONE);
    let moved = Viewport {
        x: 100.0,
        y: 50.0,
        zoom: 1.0,
    };
    assert_eq!(ends(calls.take()), (Viewport::default(), moved));
    assert_eq!(test.viewport(), moved);

    test.cx.simulate_event(ScrollEvent {
        position: at(700.0, 500.0),
        delta: ScrollDelta::Pixels(at(0.0, 100.0)),
        ..ScrollEvent::default()
    });
    test.cx.executor().advance_clock(Duration::from_millis(500));
    test.cx.run_until_parked();
    let (start, end) = ends(calls.take());
    assert_eq!(start, moved);
    assert!(end.zoom > 1.0);

    drop(subscription);
    test.drag(at(700.0, 500.0), at(600.0, 450.0), NONE);
    assert!(calls.borrow().is_empty());
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Value(u32);

impl NodeData for Value {}

type ValueFlow = crate::Flow<Value, Value>;
type Seen = Rc<RefCell<Vec<Vec<(String, u32)>>>>;

fn values() -> FlowProps<Value, Value> {
    let node = |id, value| Node::new(id, XYPosition::default(), Value(value));
    let edge = |id, value| Edge {
        data: Value(value),
        ..Edge::new(id, "a", "b")
    };
    FlowProps {
        default_nodes: Some(vec![node("a", 1), node("b", 2)]),
        default_edges: Some(vec![edge("a-b", 0), edge("b-c", 5)]),
        ..FlowProps::default()
    }
}

fn pairs(data: &[ElementData<Value>]) -> Vec<(String, u32)> {
    let pair = |element: &ElementData<Value>| (element.id.clone(), element.data.0);
    data.iter().map(pair).collect()
}

struct Probe;

fn probe(
    cx: &mut TestAppContext,
    observe: impl FnOnce(&mut Context<Probe>) -> Subscription,
) -> Entity<Probe> {
    cx.new(|cx| {
        observe(cx).detach();
        Probe
    })
}

fn entry(id: &str, value: u32) -> (String, u32) {
    (id.to_string(), value)
}

/// `useNodesData`
#[gpui::test]
fn observes_the_data_of_nodes(cx: &mut TestAppContext) {
    let flow: Entity<ValueFlow> = cx.new(|cx| crate::Flow::new(values(), cx));
    flow.read_with(cx, |flow, _| {
        assert_eq!(pairs(&flow.get_nodes_data(&["a"])), [entry("a", 1)]);
        assert!(flow.get_nodes_data(&[]).is_empty());
        assert!(flow.get_nodes_data(&["missing"]).is_empty());
    });
    let seen = Seen::default();
    let log = seen.clone();
    let _probe = probe(cx, |cx| {
        ValueFlow::observe_nodes_data(&flow, &["a"], cx, move |_, data, _| {
            log.borrow_mut().push(pairs(&data))
        })
    });

    flow.update(cx, |flow, cx| {
        flow.update_node("a", |node| node.position = XYPosition::new(10.0, 150.0), cx)
    });
    flow.update(cx, |flow, cx| flow.add_selected_nodes(&["a"], cx));
    flow.update(cx, |flow, cx| {
        flow.update_node_data("b", |data| data.0 = 9, cx)
    });
    assert!(seen.borrow().is_empty());

    flow.update(cx, |flow, cx| {
        flow.update_node_data("a", |data| data.0 = 3, cx)
    });
    assert_eq!(seen.take(), [[entry("a", 3)]]);
    flow.update(cx, |flow, cx| {
        flow.update_node("a", |node| node.r#type = Some("input".into()), cx)
    });
    assert_eq!(seen.take(), [[entry("a", 3)]]);
    flow.update(cx, |flow, cx| flow.delete_elements(&["a"], &[], cx));
    assert_eq!(seen.take(), [Vec::new()]);
    flow.update(cx, |flow, cx| {
        flow.add_nodes(vec![Node::new("a", XYPosition::default(), Value(3))], cx)
    });
    assert_eq!(seen.take(), [[entry("a", 3)]]);
}

/// `useEdgesData`
#[gpui::test]
fn observes_the_data_of_edges(cx: &mut TestAppContext) {
    let flow: Entity<ValueFlow> = cx.new(|cx| crate::Flow::new(values(), cx));
    flow.read_with(cx, |flow, _| {
        assert!(flow.get_edges_data(&["missing"]).is_empty());
    });
    let seen = Seen::default();
    let log = seen.clone();
    let _probe = probe(cx, |cx| {
        ValueFlow::observe_edges_data(&flow, &["a-b", "b-c"], cx, move |_, data, _| {
            log.borrow_mut().push(pairs(&data))
        })
    });
    flow.update(cx, |flow, cx| flow.add_selected_edges(&["a-b"], cx));
    assert!(seen.borrow().is_empty());
    flow.update(cx, |flow, cx| {
        flow.update_edge_data("a-b", |data| data.0 += 1, cx)
    });
    assert_eq!(seen.take(), [[entry("a-b", 1), entry("b-c", 5)]]);
}

/// The data of a flow whose owner does not apply the changes does not change.
#[gpui::test]
fn data_stays_without_the_owner(cx: &mut TestAppContext) {
    let mut props = values();
    props.nodes = props.default_nodes.take().unwrap();
    let flow: Entity<ValueFlow> = cx.new(|cx| crate::Flow::new(props, cx));
    let seen = Seen::default();
    let log = seen.clone();
    let _probe = probe(cx, |cx| {
        ValueFlow::observe_nodes_data(&flow, &["a"], cx, move |_, data, _| {
            log.borrow_mut().push(pairs(&data))
        })
    });
    flow.update(cx, |flow, cx| {
        flow.update_node_data("a", |data| data.0 = 3, cx)
    });
    assert!(seen.borrow().is_empty());
}

/// The edges of the app, which it updates with the changes, or does not.
#[gpui::test]
fn the_owner_of_the_edges_decides(cx: &mut TestAppContext) {
    for apply in [true, false] {
        let mut props = values();
        props.edges = props.default_edges.take().unwrap();
        let flow: Entity<ValueFlow> = cx.new(|cx| crate::Flow::new(props, cx));
        if apply {
            cx.update(|cx| {
                cx.subscribe(&flow, |flow, event, cx| {
                    if let FlowEvent::EdgesChange(changes) = event {
                        let changes = EdgeChangeset::new(changes.iter().cloned());
                        flow.update(cx, |flow, cx| {
                            flow.set_edges(apply_edge_changes(flow.edges(), &changes), cx)
                        });
                    }
                })
                .detach();
            });
        }
        let seen = Seen::default();
        let log = seen.clone();
        let _probe = probe(cx, |cx| {
            ValueFlow::observe_edges_data(&flow, &["a-b"], cx, move |_, data, _| {
                log.borrow_mut().push(pairs(&data))
            })
        });
        flow.update(cx, |flow, cx| {
            flow.update_edge_data("a-b", |data| data.0 = 3, cx)
        });
        cx.run_until_parked();
        let value = if apply { 3 } else { 0 };
        flow.read_with(cx, |flow, _| {
            assert_eq!(pairs(&flow.get_edges_data(&["a-b"])), [entry("a-b", value)]);
        });
        let expected = apply.then(|| vec![entry("a-b", 3)]);
        assert_eq!(seen.take(), Vec::from_iter(expected));
    }
}

/// `measurement-race.spec.ts`: the app hands over nodes without measurements after they were
/// measured, with and without declared sizes.
#[gpui::test]
fn recovers_handle_bounds_of_nodes_set_again(cx: &mut TestAppContext) {
    for explicit in [false, true] {
        let fresh = move |hidden| {
            let node = |id, y| {
                let node = Node {
                    hidden: Some(hidden),
                    ..Node::new(id, XYPosition::new(0.0, y), ())
                };
                Arc::new(Node {
                    width: explicit.then_some(100.0),
                    height: explicit.then_some(40.0),
                    ..node
                })
            };
            vec![node("1", 0.0), node("2", 200.0)]
        };
        let props = FlowProps {
            edges: vec![Edge::new("1-2", "1", "2")],
            ..FlowProps::default()
        };
        let mut cx = cx.clone();
        let mut test = Test::new(props, &mut cx);
        let ready = |test: &mut Test| {
            test.read(|flow| {
                flow.node_lookup().values().all(|node| {
                    node.measured.width.is_some() && node.internals.handle_bounds.is_some()
                }) && flow.base_edge(&flow.edges()[0]).is_some()
            })
        };
        for _ in 0..2 {
            test.update(|flow, cx| flow.set_nodes(fresh(false), cx));
            assert!(ready(&mut test), "explicit={explicit}");
        }
        test.update(|flow, cx| flow.set_nodes(fresh(true), cx));
        test.update(|flow, cx| flow.set_nodes(fresh(false), cx));
        assert!(ready(&mut test), "explicit={explicit}");
    }
}

/// The first fit runs while gpui draws.
#[gpui::test]
fn observes_the_viewport(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    let seen = watch(&mut test, |flow| flow.viewport());
    assert_eq!(*seen.borrow(), [Viewport::default()]);
    test.drag(at(700.0, 500.0), at(798.0, 550.0), NONE);
    let zoomed = test.update(|flow, cx| {
        flow.fit_view(
            FitViewOptionsBase::default(),
            TransitionOptions::default(),
            cx,
        )
    });
    zoomed.detach();
    let last = *seen.borrow().last().unwrap();
    assert_eq!(last, test.viewport());
    assert_ne!(last.zoom, 1.0);
}

/// `connection-hooks.spec`: the `ConnectionUpdatesNode` probe of the generic tests.
#[gpui::test]
fn reports_added_and_removed_connections_including_the_last_connection(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            default_edges: Some(vec![Edge::new("ab", "a", "b")]),
            ..abc()
        },
        cx,
    );
    struct Probe(Vec<String>);
    let report = |kind: &'static str| {
        move |probe: &mut Probe, connections: Vec<NodeConnection>, _: &mut Context<Probe>| {
            let edges = connections.iter().map(|c| format!("{kind}:{}", c.edge_id));
            probe.0.extend(edges);
        }
    };
    let flow = test.flow.clone();
    let probe = test.cx.update(|_, cx| {
        cx.new(|cx| {
            let (connect, disconnect) = (report("connect"), report("disconnect"));
            crate::Flow::observe_node_connections(&flow, "a", None, None, cx, connect, disconnect)
                .detach();
            Probe(Vec::new())
        })
    });
    let connections = |test: &mut Test| {
        let list = test.read(|flow| flow.get_node_connections("a", None, None));
        let ids: Vec<_> = list.into_iter().map(|c| c.edge_id).collect();
        ids.join(",")
    };
    let events = |test: &mut Test| probe.read_with(test.cx, |probe, _| probe.0.join(","));
    assert_eq!(connections(&mut test), "ab");
    assert_eq!(events(&mut test), "");

    test.update(|flow, cx| flow.add_edges(vec![Edge::new("ac", "a", "c")], cx));
    assert_eq!(connections(&mut test), "ab,ac");
    assert_eq!(events(&mut test), "connect:ac");

    test.update(|flow, cx| flow.delete_elements(&[], &["ab"], cx));
    assert_eq!(connections(&mut test), "ac");
    assert_eq!(events(&mut test), "connect:ac,disconnect:ab");

    test.update(|flow, cx| flow.set_edges(Vec::new(), cx));
    assert_eq!(connections(&mut test), "");
    assert_eq!(events(&mut test), "connect:ac,disconnect:ab,disconnect:ac");
}
