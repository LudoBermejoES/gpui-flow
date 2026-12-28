# Proposal

## Why

gpui 0.3.0 reports touches and the flow ignores them.

## What Changes

- One finger drags nodes, connects, pans and selects.

## Capabilities

### New Capabilities
- `touch`: a flow can be used on a touch screen.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{interaction,pan_zoom,drag}.rs`.

## Non-goals

Two fingers: gpui 0.3.0 reports one finger at a time and recognizes no pinch of touches (gf-f62.2).

Trackpad gestures, which arrive as wheel and pinch events (gf-q4a.2).
