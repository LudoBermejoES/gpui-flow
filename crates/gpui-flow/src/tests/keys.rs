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

fn key_event(test: &mut Test, key: &'static str, is_held: bool) {
    test.cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).unwrap(),
        is_held,
        prefer_character_input: false,
    });
}

fn key_down(test: &mut Test, key: &'static str) {
    key_event(test, key, false);
}

fn key_up(test: &mut Test, key: &'static str) {
    test.cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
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

/// gpui names a symbol by what Shift makes of it, so its keyup can have another name.
#[gpui::test]
fn a_symbol_released_after_shift_does_not_stick(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.click(at(150.0, 120.0), NONE);
    test.cx.simulate_modifiers_change(Modifiers::shift());
    key_down(&mut test, "?");
    test.cx.simulate_modifiers_change(NONE);
    key_up(&mut test, "/");
    test.type_keys("backspace");
    assert_eq!(test.read(|flow| flow.nodes().len()), 2);
}

#[gpui::test]
fn a_digit_is_released_while_another_one_is_down(cx: &mut TestAppContext) {
    for key_code in ["1", "Digit1"] {
        let mut test = Test::new(pans_with(key_code), cx);
        key_down(&mut test, "1");
        assert!(test.read(|flow| flow.keys.pan_activation.is_pressed()));
        key_down(&mut test, "2");
        key_up(&mut test, "1");
        assert!(!test.read(|flow| flow.keys.pan_activation.is_pressed()));
    }
}

/// `useKeyPress` prevents the default of the repeats too.
#[gpui::test]
fn repeats_of_the_pan_activation_key_stay_in_the_flow(cx: &mut TestAppContext) {
    for disable_keyboard_a11y in [false, true] {
        let mut props = pans_with("Space");
        props.disable_keyboard_a11y = disable_keyboard_a11y;
        let mut test = Test::new(props, cx);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = heard.clone();
        // called for what nothing in the window stops
        let _subscription = test.cx.update(|_, cx| {
            cx.observe_keystrokes(move |event, _, _| {
                log.borrow_mut().push(event.keystroke.key.clone());
            })
        });
        key_down(&mut test, "space");
        key_event(&mut test, "space", true);
        key_event(&mut test, "x", false);
        assert_eq!(*heard.borrow(), ["x"]);
    }
}

/// The recorded cases release with a pointer or wheel event as well.
#[gpui::test]
fn a_key_press_releases_a_lost_modifier(cx: &mut TestAppContext) {
    let mut test = Test::new(pans_with("Control"), cx);
    test.cx.simulate_modifiers_change(Modifiers::control());
    assert!(test.read(|flow| flow.keys.pan_activation.is_pressed()));
    key_down(&mut test, "a");
    assert!(!test.read(|flow| flow.keys.pan_activation.is_pressed()));
}

/// Unlike in React Flow, also a move releases: an unfocused flow hears no release of a modifier.
#[gpui::test]
fn a_pointer_move_releases_a_modifier(cx: &mut TestAppContext) {
    let mut test = Test::new(abc(), cx);
    test.cx
        .simulate_mouse_move(at(600.0, 100.0), None, Modifiers::shift());
    assert!(test.read(|flow| flow.keys.selection.is_pressed()));
    test.cx.simulate_mouse_move(at(610.0, 100.0), None, NONE);
    assert!(!test.read(|flow| flow.keys.selection.is_pressed()));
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
