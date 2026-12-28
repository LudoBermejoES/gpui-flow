//! What is far outside the pane is drawn with less, and still acts as if it were on it.

use super::*;

/// `n0` to `n9` in a row, the pane shows the first two.
fn row() -> FlowProps<()> {
    let nodes = (0..10).map(|i| node(&format!("n{i}"), 100.0 + 400.0 * f64::from(i), 100.0));
    FlowProps {
        default_nodes: Some(nodes.collect()),
        // the view stays, so that the focus goes to nodes outside of it
        auto_pan_on_node_focus: false,
        ..FlowProps::default()
    }
}

fn focused(test: &mut Test) -> Option<String> {
    let flow = test.flow.clone();
    test.cx
        .update(|window, cx| match flow.read(cx).focused_element(window) {
            Some(Target::Node(id) | Target::Edge(id)) => Some(id),
            _ => None,
        })
}

fn press_keys(test: &mut Test, keys: &str) {
    test.cx.simulate_keystrokes(keys);
    test.cx.run_until_parked();
}

#[gpui::test]
fn tab_goes_through_the_nodes_outside_the_view(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    for i in 0..10 {
        press_keys(&mut test, "tab");
        assert_eq!(focused(&mut test), Some(format!("n{i}")));
    }
    for i in (0..9).rev() {
        press_keys(&mut test, "shift-tab");
        assert_eq!(focused(&mut test), Some(format!("n{i}")));
    }
}

#[gpui::test]
fn shift_tab_from_the_flow_goes_to_the_last_node(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    press_keys(&mut test, "shift-tab");
    assert_eq!(focused(&mut test), Some("n9".into()));
}

#[gpui::test]
fn tab_goes_on_from_a_node_outside_the_view(cx: &mut TestAppContext) {
    let mut test = Test::new(row(), cx);
    press_keys(&mut test, "tab tab tab tab tab tab");
    // selected and unselected, the focus goes to the flow
    press_keys(&mut test, "enter escape");
    assert_eq!(focused(&mut test), None);
    press_keys(&mut test, "tab");
    assert_eq!(focused(&mut test), Some("n6".into()));
    press_keys(&mut test, "enter backspace tab");
    assert_eq!(focused(&mut test), Some("n7".into()));
}

#[gpui::test]
fn a_screen_reader_gets_the_nodes_outside_the_view(cx: &mut TestAppContext) {
    let test = Test::new(row(), cx);
    test.cx.simulate_accessibility_activation();
    test.cx.run_until_parked();
    let tree = test.cx.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("a tree");
    assert_eq!(tree.matches("\"role_description\": \"node\"").count(), 10);
}

#[gpui::test]
fn a_painter_of_an_edge_outside_the_view_still_runs(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let seen = painted.clone();
    let paint = move |_: &EdgePaintProps, _: &mut Window, _: &mut App| seen.set(true);
    let renderer: EdgeRenderer<()> =
        Rc::new(move |props: &EdgeProps<()>, _: &crate::Flow<()>| BaseEdge {
            painter: Some(EdgePainter::new(paint.clone())),
            ..BaseEdge::new(get_edge_path(ConnectionLineType::Straight, props.position))
        });
    let mut props = row();
    props.default_edges = Some(vec![Edge {
        r#type: Some("own".into()),
        ..Edge::new("far", "n8", "n9")
    }]);
    props.edge_types.insert("own".into(), renderer);
    Test::new(props, cx);
    assert!(painted.get());
}
