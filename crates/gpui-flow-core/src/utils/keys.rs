//! Key codes and the matcher of `useKeyPress`. Keys and codes have the names of the DOM.

use std::collections::{HashMap, HashSet};

/// `KeyCode` of xyflow: a key (`"Shift"`), a combination (`"Meta+a"`) or a list of those of which
/// one is enough. Empty means no key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyCode(Vec<String>);

impl From<&str> for KeyCode {
    fn from(key_code: &str) -> Self {
        [key_code].into()
    }
}

impl<const N: usize> From<[&str; N]> for KeyCode {
    fn from(key_codes: [&str; N]) -> Self {
        Self(
            key_codes
                .iter()
                .filter(|key_code| !key_code.is_empty())
                .map(|key_code| key_code.to_string())
                .collect(),
        )
    }
}

/// The modifiers that are down according to an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModifierKeyState {
    pub ctrl_key: bool,
    pub meta_key: bool,
    pub shift_key: bool,
    pub alt_key: bool,
}

/// `control`, `meta`, `shift` or `alt` for a modifier key or code like `ShiftLeft`.
fn modifier(key: &str) -> Option<&'static str> {
    let key = key.to_ascii_lowercase();
    let name = key
        .strip_suffix("left")
        .or_else(|| key.strip_suffix("right"))
        .unwrap_or(&key);
    ["control", "meta", "shift", "alt"]
        .into_iter()
        .find(|modifier| *modifier == name)
}

/// Splits `Control+Shift+z` into its keys. A `+` can be a key too: `a++` is `a` and `+`.
pub fn parse_key_combination(key_combination: &str) -> Vec<String> {
    key_combination
        .replace('+', "\n")
        .replacen("\n\n", "\n+", 1)
        .split('\n')
        .map(String::from)
        .collect()
}

pub fn is_modifier_key(key: &str) -> bool {
    modifier(key).is_some()
}

/// Whether `key` is a modifier that is not down according to the event.
pub fn is_released_modifier_key(key: &str, event: ModifierKeyState) -> bool {
    match modifier(key) {
        Some("control") => !event.ctrl_key,
        Some("meta") => !event.meta_key,
        Some("shift") => !event.shift_key,
        Some("alt") => !event.alt_key,
        _ => false,
    }
}

/// Removes the modifiers whose keyup got lost. When Meta was one of them, the other keys go too,
/// because macOS sends no keyup for them while Meta is down. Returns whether a modifier was released.
pub fn release_stale_modifier_keys(
    pressed_keys: &mut HashSet<String>,
    event: ModifierKeyState,
) -> bool {
    let mut released = false;
    let mut meta_released = false;
    pressed_keys.retain(|key| {
        let stale = is_released_modifier_key(key, event);
        released |= stale;
        meta_released |= stale && modifier(key) == Some("meta");
        !stale
    });
    if meta_released {
        pressed_keys.retain(|key| is_modifier_key(key));
    }
    released
}

/// Adds the key of a keydown. The key of a physical key can change while it is down (a held `z`
/// repeats as `Z` with Shift), so the last one per code is replaced.
pub fn press_key(
    pressed_keys: &mut HashSet<String>,
    keys_by_code: &mut HashMap<String, String>,
    code: &str,
    key: &str,
) {
    if let Some(previous) = keys_by_code.get(code).filter(|previous| *previous != key) {
        pressed_keys.remove(previous);
    }
    if !code.is_empty() {
        keys_by_code.insert(code.into(), key.into());
    }
    pressed_keys.insert(key.into());
}

/// Forgets the code of a keyup and returns the keys to remove: `Z` was pressed with Shift, but `z`
/// is released after Shift.
pub fn release_key(
    keys_by_code: &mut HashMap<String, String>,
    code: &str,
    key: &str,
) -> Vec<String> {
    match keys_by_code.remove(code) {
        Some(previous) if previous != key => vec![key.into(), previous],
        _ => vec![key.into()],
    }
}

/// Whether no combination of `key_code` can be down, because each has a modifier that is not.
pub fn is_released_key_code(key_code: &KeyCode, event: ModifierKeyState) -> bool {
    !key_code.0.is_empty()
        && key_code.0.iter().all(|combination| {
            parse_key_combination(combination)
                .iter()
                .any(|key| is_released_modifier_key(key.trim(), event))
        })
}

/// The state of one `useKeyPress`. `key_down` and `key_up` return true when the press starts, also
/// when it starts again without a release in between.
#[derive(Clone, Debug, Default)]
pub struct KeyMatcher {
    key_code: KeyCode,
    combinations: Vec<Vec<String>>,
    pressed_keys: HashSet<String>,
    keys_by_code: HashMap<String, String>,
    pressed: bool,
}

impl KeyMatcher {
    pub fn new(key_code: KeyCode) -> Self {
        let mut matcher = Self::default();
        matcher.set_key_code(&key_code);
        matcher
    }

    /// Keeps the keys that are down. Does nothing for the same key code.
    pub fn set_key_code(&mut self, key_code: &KeyCode) {
        if self.key_code == *key_code {
            return;
        }
        self.key_code = key_code.clone();
        self.combinations = key_code
            .0
            .iter()
            .map(|combination| parse_key_combination(combination))
            .collect();
        self.pressed = self.matches_pressed();
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    pub fn key_down(
        &mut self,
        key: &str,
        code: &str,
        repeat: bool,
        modifiers: ModifierKeyState,
    ) -> bool {
        self.release_stale(modifiers);
        // The keyup of this key got lost: the combination triggers again.
        let pressed_again = !repeat && self.keys_by_code.contains_key(code);
        let key_or_code = self.key_or_code(key, code);
        press_key(
            &mut self.pressed_keys,
            &mut self.keys_by_code,
            code,
            key_or_code,
        );
        if !self.matches_pressed() {
            return false;
        }
        let was_pressed = std::mem::replace(&mut self.pressed, true);
        pressed_again || !was_pressed
    }

    pub fn key_up(&mut self, key: &str, code: &str, modifiers: ModifierKeyState) -> bool {
        let key_or_code = self.key_or_code(key, code);
        let released = release_key(&mut self.keys_by_code, code, key_or_code);
        let releases_combination = self.combinations.iter().any(|keys| {
            keys.iter().any(|key| released.contains(key))
                && keys.iter().all(|key| self.pressed_keys.contains(key))
        });
        // After a combination or Meta only the modifiers that are still down are kept.
        if releases_combination || key == "Meta" {
            self.pressed_keys.retain(|key| {
                !released.contains(key)
                    && is_modifier_key(key)
                    && !is_released_modifier_key(key, modifiers)
            });
            let now_pressed = self.matches_pressed();
            let was_pressed = std::mem::replace(&mut self.pressed, now_pressed);
            !was_pressed && self.pressed
        } else {
            self.pressed_keys.retain(|key| !released.contains(key));
            false
        }
    }

    /// For events without a key, such as those of the pointer and the wheel: the modifiers they
    /// report win over what was remembered.
    pub fn release_stale(&mut self, modifiers: ModifierKeyState) {
        if release_stale_modifier_keys(&mut self.pressed_keys, modifiers) && !self.matches_pressed()
        {
            self.pressed = false;
        }
    }

    /// For a lost focus and the context menu.
    pub fn reset(&mut self) {
        self.pressed_keys.clear();
        self.keys_by_code.clear();
        self.pressed = false;
    }

    /// Whether the keys that are down are a combination, also for the repeats of a held key. Only
    /// combinations with as many keys as are down count, so that `Meta` is not down in `Meta+r`.
    pub fn matches_pressed(&self) -> bool {
        self.combinations.iter().any(|keys| {
            keys.len() == self.pressed_keys.len()
                && keys.iter().all(|key| self.pressed_keys.contains(key))
        })
    }

    /// The code where a key code names it (`ShiftLeft`), else the key.
    fn key_or_code<'a>(&self, key: &'a str, code: &'a str) -> &'a str {
        if self.combinations.iter().flatten().any(|name| name == code) {
            code
        } else {
            key
        }
    }
}
