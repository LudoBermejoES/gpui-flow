//! What the recordings cannot show: what gpui does differently from the browser.

use super::*;

/// Presses on the empty pane and moves 100px to the right and down.
fn drag_pane(test: &mut Test, modifiers: Modifiers) -> (f64, f64) {
    test.press(at(600.0, 100.0), modifiers);
    test.move_to(at(700.0, 200.0), modifiers);
    test.cx
        .simulate_mouse_up(at(700.0, 200.0), MouseButton::Left, modifiers);
    let viewport = test.viewport();
    (viewport.x, viewport.y)
}

/// A flow that pans only with the pan activation key.
fn pans_with(key_code: &str) -> FlowProps<()> {
    let mut props = FlowProps {
        pan_activation_key_code: key_code.into(),
        ..abc()
    };
    props.pan_zoom.pan_on_drag = PanOnDrag::Buttons(vec![1]);
    props
}

fn key_down(test: &mut Test, key: &'static str) {
    test.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held: false,
        prefer_character_input: false,
    });
}

/// `Control and primary-button drag pans the pane` of `pane.spec.ts`, which Chromium on macOS
/// cannot record: it opens the context menu there.
#[gpui::test]
fn control_and_primary_button_drag_pans_the_pane(cx: &mut TestAppContext) {
    let mut test = Test::new(pans_with("Control"), cx);
    test.cx.simulate_modifiers_change(Modifiers::control());
    assert_eq!(drag_pane(&mut test, Modifiers::control()), (100.0, 100.0));
}

/// What gpui makes of Control and the left button there.
#[cfg(target_os = "macos")]
#[gpui::test]
fn control_click_on_macos_keeps_the_control_key(cx: &mut TestAppContext) {
    let mut test = Test::new(pans_with("Control"), cx);
    test.cx.simulate_modifiers_change(Modifiers::control());
    test.cx
        .simulate_mouse_down(at(600.0, 100.0), MouseButton::Right, NONE);
    assert!(test.read(|flow| flow.keys.pan_activation.is_pressed() || flow.keys.modifiers.control));
}

#[gpui::test]
fn a_flow_that_loses_the_focus_releases_the_keys(cx: &mut TestAppContext) {
    let mut test = Test::new(pans_with("Space"), cx);
    // gpui reports focus changes of the active window only
    test.cx.update(|window, _| window.activate_window());
    test.cx.run_until_parked();
    key_down(&mut test, "space");
    test.cx.update(|window, cx| window.blur(cx));
    test.cx.run_until_parked();
    assert_eq!(drag_pane(&mut test, NONE), (0.0, 0.0));
}

#[gpui::test]
fn a_window_that_loses_the_focus_releases_the_keys(cx: &mut TestAppContext) {
    let mut test = Test::new(pans_with("Space"), cx);
    test.cx.update(|window, _| window.activate_window());
    test.cx.run_until_parked();
    key_down(&mut test, "space");
    test.cx.deactivate_window();
    assert_eq!(drag_pane(&mut test, NONE), (0.0, 0.0));
}

/// gpui on macOS reports a symbol without the Shift that typed it.
#[gpui::test]
fn a_symbol_keeps_shift_down(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.cx.simulate_modifiers_change(Modifiers::shift());
    key_down(&mut test, "?");
    test.drag(at(50.0, 50.0), at(250.0, 400.0), Modifiers::shift());
    assert_eq!(test.selected(), ["a", "b", "a-b"]);
}

#[gpui::test]
fn a_new_key_code_prop_applies(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.update(|flow, _| flow.props.selection_key_code = "Alt".into());
    test.drag(at(50.0, 50.0), at(250.0, 400.0), Modifiers::alt());
    assert_eq!(test.selected(), ["a", "b", "a-b"]);
}

/// A modifier reaches gpui as a change of modifiers, not as a key down.
#[gpui::test]
fn a_modifier_can_be_the_delete_key(cx: &mut TestAppContext) {
    let mut test = Test::new(
        FlowProps {
            delete_key_code: "Alt".into(),
            ..abc()
        },
        cx,
    );
    test.click(at(150.0, 120.0), NONE);
    test.cx.simulate_modifiers_change(Modifiers::alt());
    assert_eq!(test.read(|flow| flow.nodes().len()), 2);
}
