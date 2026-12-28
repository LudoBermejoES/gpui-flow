//! The `useKeyPress` tests of `keyboard.spec.ts`, against the matcher. The expected values are the
//! ones the spec asserts, the key codes those of `KeyPressNode`.

use std::collections::{HashMap, HashSet};

use gpui_flow_core::*;

/// What Playwright's keyboard sends: the key, its code and the modifiers that are down.
#[derive(Default)]
struct Keyboard {
    held: HashSet<String>,
}

fn code_of(key: &str) -> String {
    match key {
        " " | "Space" => "Space".into(),
        "Shift" | "Control" | "Meta" | "Alt" => format!("{key}Left"),
        _ => format!("Key{}", key.to_uppercase()),
    }
}

/// Playwright names the space bar `Space`, its `key` is `' '`.
fn key_of(key: &str) -> &str {
    if key == "Space" { " " } else { key }
}

impl Keyboard {
    fn modifiers(&self) -> ModifierKeyState {
        ModifierKeyState {
            ctrl_key: self.held.contains("ControlLeft"),
            meta_key: self.held.contains("MetaLeft"),
            shift_key: self.held.contains("ShiftLeft"),
            alt_key: self.held.contains("AltLeft"),
        }
    }
}

/// The five `useKeyPress` hooks of `KeyPressNode`.
struct Probe {
    keyboard: Keyboard,
    matchers: HashMap<&'static str, KeyMatcher>,
    combo_count: usize,
}

impl Probe {
    fn new() -> Self {
        let matchers = [
            ("shift", KeyCode::from("Shift")),
            ("combo", KeyCode::from(["Shift+Z", "Control+z"])),
            ("three", KeyCode::from("Control+Shift+Z")),
            ("shift_or_space", KeyCode::from(["Shift", "Space"])),
            ("space", KeyCode::from(" ")),
        ]
        .map(|(name, key_code)| (name, KeyMatcher::new(key_code)));
        Self {
            keyboard: Keyboard::default(),
            matchers: matchers.into(),
            combo_count: 0,
        }
    }

    fn send_down(&mut self, key: &str, code: &str, repeat: bool, modifiers: ModifierKeyState) {
        for (name, matcher) in &mut self.matchers {
            if matcher.key_down(key, code, repeat, modifiers) && *name == "combo" {
                self.combo_count += 1;
            }
        }
    }

    fn down(&mut self, key: &str) {
        let code = code_of(key);
        let repeat = !self.keyboard.held.insert(code.clone());
        self.send_down(key_of(key), &code, repeat, self.keyboard.modifiers());
    }

    fn up(&mut self, key: &str) {
        let code = code_of(key);
        self.keyboard.held.remove(&code);
        let modifiers = self.keyboard.modifiers();
        for (name, matcher) in &mut self.matchers {
            if matcher.key_up(key_of(key), &code, modifiers) && *name == "combo" {
                self.combo_count += 1;
            }
        }
    }

    fn press(&mut self, key: &str) {
        self.down(key);
        self.up(key);
    }

    /// A keydown that the keyboard does not remember, so later events report its modifier as up.
    fn down_without_up(&mut self, key: &str, code: &str, modifiers: ModifierKeyState) {
        self.send_down(key, code, false, modifiers);
    }

    fn click(&mut self) {
        let modifiers = self.keyboard.modifiers();
        for matcher in self.matchers.values_mut() {
            matcher.release_stale(modifiers);
        }
    }

    fn pressed(&self, name: &str) -> bool {
        self.matchers[name].is_pressed()
    }
}

const SHIFT: ModifierKeyState = ModifierKeyState {
    ctrl_key: false,
    meta_key: false,
    shift_key: true,
    alt_key: false,
};
const CTRL: ModifierKeyState = ModifierKeyState {
    ctrl_key: true,
    meta_key: false,
    shift_key: false,
    alt_key: false,
};
const META: ModifierKeyState = ModifierKeyState {
    ctrl_key: false,
    meta_key: true,
    shift_key: false,
    alt_key: false,
};

#[test]
fn a_combination_triggers_again_while_the_modifier_stays_pressed() {
    let mut page = Probe::new();
    page.down("Shift");
    assert!(page.pressed("shift"));

    page.press("Z");
    assert_eq!(page.combo_count, 1);
    page.press("Z");
    assert_eq!(page.combo_count, 2);

    page.up("Shift");
    assert!(!page.pressed("shift"));
    assert!(!page.pressed("combo"));
}

#[test]
fn a_combination_triggers_again_after_pressing_the_modifier_again_while_the_key_is_held() {
    let mut page = Probe::new();
    page.down("Shift");
    page.down("Z");
    assert_eq!(page.combo_count, 1);

    page.up("Shift");
    assert!(!page.pressed("combo"));

    page.down("z");
    page.down("Shift");
    page.down("Z");
    assert_eq!(page.combo_count, 2);

    page.up("Shift");
    page.up("z");
    assert!(!page.pressed("combo"));
}

#[test]
fn a_combination_triggers_again_when_the_keyup_of_the_key_got_lost() {
    let mut page = Probe::new();
    page.down("Control");
    page.down("z");
    assert_eq!(page.combo_count, 1);

    page.down_without_up("z", "KeyZ", CTRL);
    assert_eq!(page.combo_count, 2);

    page.up("z");
    page.up("Control");
    assert!(!page.pressed("combo"));
}

#[test]
fn releasing_another_key_keeps_a_key_pressed() {
    let mut page = Probe::new();
    page.down("Shift");
    page.down("Meta");
    page.up("Meta");
    assert!(page.pressed("shift"));

    page.up("Shift");
    assert!(!page.pressed("shift"));
}

#[test]
fn releasing_another_key_keeps_a_combination_pressed() {
    let mut page = Probe::new();
    page.down("Shift");
    page.down("Z");
    page.press("x");
    assert!(page.pressed("combo"));

    page.up("Z");
    assert!(!page.pressed("combo"));
    page.up("Shift");
}

#[test]
fn releasing_a_key_keeps_another_key_of_the_list_pressed() {
    let mut page = Probe::new();
    page.down("Shift");
    page.press("Space");
    assert!(page.pressed("shift_or_space"));

    page.up("Shift");
    assert!(!page.pressed("shift_or_space"));
}

#[test]
fn releasing_meta_releases_a_key_whose_keyup_got_lost() {
    let mut page = Probe::new();
    page.down("Space");
    page.down("Meta");
    assert!(page.pressed("shift_or_space"));

    page.up("Meta");
    assert!(!page.pressed("shift_or_space"));
    page.up("Space");
}

#[test]
fn the_space_bar_can_be_passed_as_a_key() {
    let mut page = Probe::new();
    page.down("Space");
    assert!(page.pressed("space"));

    page.up("Space");
    assert!(!page.pressed("space"));
}

#[test]
fn the_second_combination_of_a_list_gets_released() {
    let mut page = Probe::new();
    page.down("Control");
    page.down("z");
    assert!(page.pressed("combo"));

    page.up("z");
    assert!(!page.pressed("combo"));
    page.up("Control");
}

#[test]
fn a_combination_with_three_keys_gets_pressed_and_released() {
    let mut page = Probe::new();
    page.down("Control");
    page.down("Shift");
    page.down("Z");
    assert!(page.pressed("three"));

    page.up("Z");
    assert!(!page.pressed("three"));
    page.up("Shift");
    page.up("Control");
}

#[test]
fn a_click_releases_a_single_modifier_key_in_a_list() {
    let mut page = Probe::new();
    page.down_without_up("Shift", "ShiftLeft", SHIFT);
    assert!(page.pressed("shift_or_space"));

    page.click();
    assert!(!page.pressed("shift_or_space"));
}

#[test]
fn a_key_press_releases_a_combination_whose_modifier_keyup_got_lost() {
    let mut page = Probe::new();
    page.down_without_up("Control", "ControlLeft", CTRL);
    page.down_without_up("z", "KeyZ", CTRL);
    assert!(page.pressed("combo"));

    page.press("z");
    assert!(!page.pressed("combo"));
}

#[test]
fn keys_pressed_with_a_lost_meta_keyup_do_not_block_other_keys() {
    let mut page = Probe::new();
    page.down_without_up("Meta", "MetaLeft", META);
    page.down_without_up("x", "KeyX", META);
    page.click();

    page.down("Shift");
    assert!(page.pressed("shift"));
    page.up("Shift");
}

#[test]
fn a_plus_can_be_a_key_of_a_combination() {
    assert_eq!(
        parse_key_combination("Control+Shift+z"),
        ["Control", "Shift", "z"]
    );
    assert_eq!(parse_key_combination("a++"), ["a", "+"]);
}

#[test]
fn modifiers_are_recognised_as_keys_and_codes_in_any_case() {
    for key in ["Shift", "ShiftLeft", "controlright", "META", "Alt"] {
        assert!(is_modifier_key(key), "{key}");
    }
    for key in ["a", "ShiftLeftx", "Left", "CapsLock", ""] {
        assert!(!is_modifier_key(key), "{key}");
    }
    assert!(is_released_modifier_key("ShiftLeft", CTRL));
    assert!(!is_released_modifier_key("ShiftLeft", SHIFT));
    assert!(!is_released_modifier_key("a", SHIFT));
}

#[test]
fn a_key_code_is_released_when_each_of_its_combinations_lacks_a_modifier() {
    assert!(is_released_key_code(
        &["Meta+a", "Control + a"].into(),
        SHIFT
    ));
    assert!(!is_released_key_code(&["Meta+a", "Control+a"].into(), CTRL));
    assert!(!is_released_key_code(&["Shift", "Space"].into(), CTRL));
    assert!(!is_released_key_code(&KeyCode::default(), CTRL));
}

#[test]
fn a_combination_is_active_until_one_of_its_keys_is_released() {
    let mut matcher = KeyMatcher::new("Meta+a".into());
    for released in [("Meta", "MetaLeft"), ("a", "KeyA")] {
        matcher.key_down("Meta", "MetaLeft", false, META);
        assert!(!matcher.is_pressed());
        matcher.key_down("a", "KeyA", false, META);
        assert!(matcher.is_pressed());
        matcher.key_up(released.0, released.1, META);
        assert!(!matcher.is_pressed(), "{released:?}");
        matcher.reset();
    }
}

#[test]
fn an_empty_key_code_never_matches() {
    for key_code in [KeyCode::default(), "".into()] {
        let mut matcher = KeyMatcher::new(key_code);
        assert!(!matcher.key_down("", "", false, ModifierKeyState::default()));
        assert!(!matcher.key_down("a", "KeyA", false, ModifierKeyState::default()));
        assert!(!matcher.is_pressed());
    }
}

#[test]
fn reset_forgets_the_pressed_keys() {
    let mut matcher = KeyMatcher::new("a".into());
    matcher.key_down("a", "KeyA", false, ModifierKeyState::default());
    matcher.reset();
    assert!(!matcher.is_pressed());
    assert!(matcher.key_down("a", "KeyA", false, ModifierKeyState::default()));
}

#[test]
fn an_auto_repeated_keydown_is_not_a_new_press() {
    let mut matcher = KeyMatcher::new("a".into());
    assert!(matcher.key_down("a", "KeyA", false, ModifierKeyState::default()));
    assert!(!matcher.key_down("a", "KeyA", true, ModifierKeyState::default()));
    assert!(matcher.is_pressed());
}

#[test]
fn a_release_removes_also_the_key_that_the_code_was_pressed_as() {
    let (mut pressed, mut by_code) = (HashSet::new(), HashMap::new());
    press_key(&mut pressed, &mut by_code, "KeyZ", "Z");
    assert_eq!(release_key(&mut by_code, "KeyZ", "z"), ["z", "Z"]);
    assert_eq!(release_key(&mut by_code, "KeyZ", "z"), ["z"]);
}

/// The props of the flow can change while keys are down.
#[test]
fn another_key_code_applies_to_the_keys_that_are_down() {
    let mut matcher = KeyMatcher::new("x".into());
    matcher.key_down("Shift", "ShiftLeft", false, SHIFT);
    assert!(!matcher.is_pressed());
    matcher.set_key_code(&"Shift".into());
    assert!(matcher.is_pressed());
    matcher.set_key_code(&KeyCode::default());
    assert!(!matcher.is_pressed());
}
