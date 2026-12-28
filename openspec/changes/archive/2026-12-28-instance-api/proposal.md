# Proposal

## Why

The methods of `Flow` do not say how a viewport change ended, lack options, and a flow cannot be saved.

## What Changes

- Viewport methods return `Task<bool>`.
- `to_object`, and JSON that React Flow can read.
- The missing options of the `ReactFlowInstance` methods and hooks.
- Middleware for node and edge changes.

## Capabilities

### New Capabilities
- `instance-api`: an app can control, observe and save a flow as with `useReactFlow` and the hooks.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{instance,flow,pan_zoom}.rs`, `crates/gpui-flow-core/src/types`.

## Non-goals

CSS styles in JSON: `style` and `className` are kept as they are, not applied.
