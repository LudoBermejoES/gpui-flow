---
name: verify-ui
description: "Check a change of the gpui view in a real window. Use after merging a change under crates/gpui-flow, or when asked to check the flow on screen. Orchestrator only."
---

# Check the flow on screen

Tests cover events and state; only a window shows layout, painting, trackpad and screen readers.

1. Main checkout only. It opens a window on the computer of a person at work: do it once per merge.
2. `cargo run -p gpui-flow --example <basic|components|edges|...>` in the background.
3. Look at what the change affects (screenshot). Pinch, touch and VoiceOver are checked by hand: ask the owner and list the exact steps.
4. Put what was checked in the bead (`bd update <id> --notes`); file a bead per bug.
5. Stop the example by PID.
