---
name: gpui
description: "Facts and traps of gpui 0.3.0 for the view in crates/gpui-flow: versions, input and IME, drawing, tests, screenshots, accessibility. Use when writing or reviewing the gpui view."
---

# gpui 0.3.0

- Pins: `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"` (`font-kit` for the example). Rust 1.100 or newer. gpui types stay in `crates/gpui-flow`.
- `open_window` returns a `Task`: detach it. It finishes later.
- State of an element that is not drawn is dropped: what must survive is a field of the entity. A refresh asked while drawing is lost: use `window.defer`.
- Nothing draws while a window is hidden or covered; sizes measured by drawing need an explicit draw.
- Enter or Space on a focused element click on key-up: use `on_click` or a key handler, not both.
- No letter-spacing. A plain string is invisible to screen readers.
- `on_drag_move::<T>` fires on every listener of `T`: put the element's identity in the payload.
- The clipboard holds strings, not HTML.

## Tests

- `#[gpui::test]` with `TestAppContext`: `add_window_view`, `simulate_input`, `simulate_keystrokes`, then read the entity. See `crates/gpui-flow/src/tests.rs`.
- Fixed waits flake under load: pump until a condition holds.
- Screenshot: `Window::render_to_image` needs the feature `gpui_platform/test-support`, a `draw` first and an unlocked screen.
