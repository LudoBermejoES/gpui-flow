# Design

## Decisions

- Real React Flow in Chromium, not jsdom, which has no layout. Nodes have a fixed size and declared handles, so fonts do not matter.
- A record is a list of steps (pointer, wheel, key, wait) with what was reported and the viewport after each one. Coordinates are relative to the pane.
- Animations and auto pan depend on time: the recorder controls the clock of the page, the replay that of the test. Where that is not possible, only the direction and the end are compared.
- Recording is manual, the replay runs in `cargo test`. CI needs no browser.

## Risks / Trade-offs

- [Chromium and gpui count wheel deltas and clicks in different ways] → the record holds the values that React Flow received.
