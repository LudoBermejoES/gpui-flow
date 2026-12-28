//! Adding and reconnecting edges, and the paths of edges.

use std::{cell::RefCell, sync::Arc};

use gpui_flow_core::*;

fn edges() -> Vec<Arc<EdgeBase>> {
    vec![
        EdgeBase::new("e1-2", "1", "2").into(),
        EdgeBase::new("e1-3", "1", "3").into(),
        EdgeBase::new("e2-3", "2", "3").into(),
    ]
}

#[test]
fn adds_an_edge() {
    let new_edge: EdgeBase = EdgeBase::new("new-edge-1-4", "1", "4");
    let next_edges = add_edge(new_edge.clone(), &edges(), Default::default());
    assert_eq!(next_edges[..3], edges());
    assert_eq!(*next_edges[3], new_edge);
}

#[test]
fn does_not_add_an_edge_for_an_existing_connection() {
    let new_edge: EdgeBase = EdgeBase::new("new-edge-2-3", "2", "3");
    assert_eq!(add_edge(new_edge, &edges(), Default::default()), edges());
}

#[test]
fn reports_an_error_and_returns_the_edges_unchanged_when_source_or_target_is_missing() {
    let errors = RefCell::new(vec![]);
    let on_error = |id: &str, message: &str| {
        errors
            .borrow_mut()
            .push((id.to_owned(), message.to_owned()));
    };
    let options = AddEdgeOptions {
        on_error: Some(&on_error),
        ..Default::default()
    };
    let invalid_edge: EdgeBase = EdgeBase::new("invalid", "", "3");

    assert_eq!(add_edge(invalid_edge, &edges(), options), edges());
    assert_eq!(
        errors.into_inner(),
        [(
            "006".to_owned(),
            "Can't create edge. An edge needs a source and a target.".to_owned()
        )]
    );
}

#[test]
fn adds_and_reconnects_a_connection() {
    let connection = |target: &str| Connection {
        source: "1".into(),
        target: target.into(),
        source_handle: Some("a".into()),
        target_handle: None,
    };
    let edges = add_edge(connection("4"), &edges(), Default::default());
    assert_eq!(edges[3].id, "xy-edge__1a-4");

    let edges = reconnect_edge(&edges[3], connection("5"), &edges, Default::default());
    assert_eq!(edges.len(), 4);
    assert_eq!(edges[3].id, "xy-edge__1a-5");
    assert_eq!(edges[3].target, "5");
}

/// Letters and numbers of an SVG path, because the fixture separates them differently.
fn tokens(path: &str) -> (String, Vec<f64>) {
    let commands = path.chars().filter(char::is_ascii_uppercase).collect();
    let numbers = path
        .split(|c: char| c.is_ascii_uppercase() || c == ' ' || c == ',')
        .filter(|number| !number.is_empty())
        .map(|number| number.parse().unwrap())
        .collect();
    (commands, numbers)
}

/// Compares with the known good paths in `fixtures/edge_paths.txt`.
#[test]
fn edge_paths_match_the_fixture() {
    let position = |position: &str| match position {
        "left" => Position::Left,
        "top" => Position::Top,
        "right" => Position::Right,
        "bottom" => Position::Bottom,
        _ => panic!("{position}"),
    };
    let fixture = include_str!("fixtures/edge_paths.txt");
    assert!(fixture.lines().count() > 100);

    for line in fixture.lines() {
        let [input, path, label] = line.split('|').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let input: Vec<&str> = input.split(' ').collect();
        let number = |index: usize| input[index].parse::<f64>().unwrap();
        let (source_x, source_y, target_x, target_y) = (0.0, 0.0, number(3), number(4));
        let actual = match input[0] {
            "straight" => get_straight_path(GetStraightPathParams {
                source_x,
                source_y,
                target_x,
                target_y,
            }),
            "bezier" => get_bezier_path(GetBezierPathParams {
                source_x,
                source_y,
                source_position: position(input[1]),
                target_x,
                target_y,
                target_position: position(input[2]),
                ..Default::default()
            }),
            "smoothstep" => get_smooth_step_path(GetSmoothStepPathParams {
                source_x,
                source_y,
                source_position: position(input[1]),
                target_x,
                target_y,
                target_position: position(input[2]),
                step_position: number(5),
                ..Default::default()
            }),
            kind => panic!("{kind}"),
        };

        assert_eq!(tokens(&actual.path.to_string()), tokens(path), "{line}");
        let label: Vec<f64> = label.split(' ').map(|n| n.parse().unwrap()).collect();
        assert_eq!(
            [
                actual.label_x,
                actual.label_y,
                actual.offset_x,
                actual.offset_y
            ],
            label[..],
            "{line}"
        );
    }
}

/// `old-edge` from `a` to `b`, moved to `c`.
fn reconnect_old_edge(options: ReconnectEdgeOptions) -> Vec<Arc<EdgeBase>> {
    let old_edge: Arc<EdgeBase> = EdgeBase::new("old-edge", "a", "b").into();
    let connection = Connection {
        source: "a".into(),
        target: "c".into(),
        ..Default::default()
    };
    reconnect_edge(&old_edge.clone(), connection, &[old_edge], options)
}

fn ids(edges: &[Arc<EdgeBase>]) -> Vec<&str> {
    edges.iter().map(|edge| edge.id.as_str()).collect()
}

#[test]
fn replaces_the_id_when_no_options_are_passed() {
    let edges = reconnect_old_edge(Default::default());
    assert_eq!(ids(&edges), ["xy-edge__a-c"]);
}

#[test]
fn keeps_the_id_when_should_replace_id_is_false() {
    let edges = reconnect_old_edge(ReconnectEdgeOptions {
        should_replace_id: false,
        ..Default::default()
    });
    assert_eq!(ids(&edges), ["old-edge"]);
    assert_eq!((&*edges[0].source, &*edges[0].target), ("a", "c"));
}

#[test]
fn replaces_the_id_with_get_edge_id_when_should_replace_id_is_omitted() {
    let custom =
        |connection: &Connection| format!("custom-{}-{}", connection.source, connection.target);
    let edges = reconnect_old_edge(ReconnectEdgeOptions {
        get_edge_id: Some(&custom),
        ..Default::default()
    });
    assert_eq!(ids(&edges), ["custom-a-c"]);
}

#[test]
fn replaces_the_id_when_only_on_error_is_passed() {
    let edges = reconnect_old_edge(ReconnectEdgeOptions {
        on_error: Some(&|_, _| {}),
        ..Default::default()
    });
    assert_eq!(ids(&edges), ["xy-edge__a-c"]);
}

#[test]
fn reports_007_when_the_old_edge_does_not_exist() {
    let errors = RefCell::new(vec![]);
    let on_error = |id: &str, message: &str| {
        errors
            .borrow_mut()
            .push((id.to_owned(), message.to_owned()));
    };
    let options = ReconnectEdgeOptions {
        on_error: Some(&on_error),
        ..Default::default()
    };
    let connection = Connection {
        source: "1".into(),
        target: "3".into(),
        source_handle: None,
        target_handle: None,
    };
    let old_edge: EdgeBase = EdgeBase::new("gone", "1", "2");

    assert_eq!(
        reconnect_edge(&old_edge, connection, &edges(), options),
        edges()
    );
    assert_eq!(
        errors.into_inner(),
        [(
            "007".to_owned(),
            "The old edge with id=gone does not exist.".to_owned()
        )]
    );
}
