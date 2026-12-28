//! The five key codes of the flow, fed with gpui events.

use gpui::Modifiers;
use gpui_flow_core::{KeyCode, KeyMatcher, ModifierKeyState};

/// The `key` and `code` the browser gives a key that gpui names `key`.
pub(crate) fn dom_key(key: &str, shift: bool) -> (String, String) {
    let same = |name: &str| (name.to_string(), name.to_string());
    match key {
        "space" => (" ".into(), "Space".into()),
        "backspace" => same("Backspace"),
        "delete" => same("Delete"),
        "escape" => same("Escape"),
        "enter" => same("Enter"),
        "tab" => same("Tab"),
        "insert" => same("Insert"),
        "home" => same("Home"),
        "end" => same("End"),
        "pageup" => same("PageUp"),
        "pagedown" => same("PageDown"),
        "up" => same("ArrowUp"),
        "down" => same("ArrowDown"),
        "left" => same("ArrowLeft"),
        "right" => same("ArrowRight"),
        _ => match *key.as_bytes() {
            // shortcut: the code follows the layout, gpui does not report the physical key
            [letter] if letter.is_ascii_alphabetic() => {
                let upper = key.to_ascii_uppercase();
                let code = format!("Key{upper}");
                (if shift { upper } else { key.into() }, code)
            }
            [digit] if digit.is_ascii_digit() => (key.into(), format!("Digit{key}")),
            [b'f', b'1'..=b'9', ..] => same(&key.to_ascii_uppercase()),
            _ => same(key),
        },
    }
}

fn state(modifiers: Modifiers) -> ModifierKeyState {
    ModifierKeyState {
        ctrl_key: modifiers.control,
        meta_key: modifiers.platform,
        shift_key: modifiers.shift,
        alt_key: modifiers.alt,
    }
}

/// One `useKeyPress` for each key prop.
#[derive(Default)]
pub(crate) struct Keys {
    pub delete: KeyMatcher,
    pub selection: KeyMatcher,
    pub multi_selection: KeyMatcher,
    pub pan_activation: KeyMatcher,
    pub zoom_activation: KeyMatcher,
    /// Those of the last event.
    pub modifiers: Modifiers,
}

/// Whether the delete and the pan activation key were pressed by an event.
#[derive(Clone, Copy, Default)]
pub(crate) struct Pressed {
    pub delete: bool,
    pub pan_activation: bool,
}

impl Keys {
    fn all(&mut self) -> [&mut KeyMatcher; 5] {
        [
            &mut self.delete,
            &mut self.pan_activation,
            &mut self.selection,
            &mut self.multi_selection,
            &mut self.zoom_activation,
        ]
    }

    fn each(&mut self, mut event: impl FnMut(&mut KeyMatcher) -> bool) -> Pressed {
        let [delete, pan_activation, ..] = self.all().map(&mut event);
        Pressed {
            delete,
            pan_activation,
        }
    }

    /// The props, in the order of the fields.
    pub fn set_key_codes(&mut self, key_codes: [&KeyCode; 5]) {
        let [
            delete,
            selection,
            multi_selection,
            pan_activation,
            zoom_activation,
        ] = key_codes;
        self.delete.set_key_code(delete);
        self.selection.set_key_code(selection);
        self.multi_selection.set_key_code(multi_selection);
        self.pan_activation.set_key_code(pan_activation);
        self.zoom_activation.set_key_code(zoom_activation);
    }

    /// Takes the modifiers an event reports: what is newly down is pressed, the rest is released.
    /// `keyup` is for the event of the modifier keys themselves, which also releases like a keyup.
    pub fn set_modifiers(&mut self, modifiers: Modifiers, keyup: bool) -> Pressed {
        let (before, now) = (state(self.modifiers), state(modifiers));
        self.modifiers = modifiers;
        // shortcut: gpui does not tell left from right, so only the left codes match
        let changes = [
            ("Shift", "ShiftLeft", before.shift_key, now.shift_key),
            ("Control", "ControlLeft", before.ctrl_key, now.ctrl_key),
            ("Meta", "MetaLeft", before.meta_key, now.meta_key),
            ("Alt", "AltLeft", before.alt_key, now.alt_key),
        ];
        self.each(|matcher| {
            let mut pressed = false;
            for (key, code, was, is) in changes {
                if keyup && was && !is {
                    pressed |= matcher.key_up(key, code, now);
                }
            }
            matcher.release_stale(now);
            for (key, code, was, is) in changes {
                if is && !was {
                    pressed |= matcher.key_down(key, code, false, now);
                }
            }
            pressed
        })
    }

    /// For pointer moves and releases, which in React Flow release nothing: only presses.
    pub fn add_modifiers(&mut self, modifiers: Modifiers) {
        let held = self.modifiers;
        let union = Modifiers {
            control: held.control || modifiers.control,
            alt: held.alt || modifiers.alt,
            shift: held.shift || modifiers.shift,
            platform: held.platform || modifiers.platform,
            function: false,
        };
        self.set_modifiers(union, false);
    }

    pub fn key_down(&mut self, key: &str, repeat: bool, modifiers: Modifiers) -> Pressed {
        let by_modifiers = self.set_modifiers(modifiers, false);
        let (key, code) = dom_key(key, modifiers.shift);
        let by_key = self.each(|matcher| matcher.key_down(&key, &code, repeat, state(modifiers)));
        Pressed {
            delete: by_modifiers.delete || by_key.delete,
            pan_activation: by_modifiers.pan_activation || by_key.pan_activation,
        }
    }

    pub fn key_up(&mut self, key: &str, modifiers: Modifiers) -> Pressed {
        let (key, code) = dom_key(key, modifiers.shift);
        let by_key = self.each(|matcher| matcher.key_up(&key, &code, state(modifiers)));
        let by_modifiers = self.set_modifiers(modifiers, false);
        Pressed {
            delete: by_modifiers.delete || by_key.delete,
            pan_activation: by_modifiers.pan_activation || by_key.pan_activation,
        }
    }

    /// For a lost focus and the context menu.
    pub fn reset(&mut self) {
        for matcher in self.all() {
            matcher.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::dom_key;

    /// The keys of the defaults of React Flow, and what the spec and its pages press.
    #[test]
    fn names_keys_as_the_browser_does() {
        let names = |key, shift| {
            let (key, code) = dom_key(key, shift);
            format!("{key}/{code}")
        };
        assert_eq!(names("backspace", false), "Backspace/Backspace");
        assert_eq!(names("space", false), " /Space");
        assert_eq!(names("delete", false), "Delete/Delete");
        assert_eq!(names("up", false), "ArrowUp/ArrowUp");
        assert_eq!(names("escape", false), "Escape/Escape");
        assert_eq!(names("z", false), "z/KeyZ");
        assert_eq!(names("z", true), "Z/KeyZ");
        assert_eq!(names("1", false), "1/Digit1");
        assert_eq!(names("f12", false), "F12/F12");
        assert_eq!(names("?", false), "?/?");
    }
}
