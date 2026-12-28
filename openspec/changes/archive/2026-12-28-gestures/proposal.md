# Proposal

## Why

The flow handles pointer, wheel and keys with code written after React Flow, but nothing compares the two. At least one difference is known: arrow keys snap and clamp a selection as one group.

## What Changes

- `tools/gestures.mjs` drives React Flow 13.1.0 in Chromium and records changes, events and the viewport after each step.
- Tests of `crates/gpui-flow` replay the steps on a `Flow` in a `TestAppContext`.
- Each difference is fixed in the port.

## Capabilities

### New Capabilities
- `gestures`: the same pointer, wheel and key input gives the same result as in React Flow.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{interaction,pan_zoom,drag,handle,nodes,edges}.rs`, `tools`, `docs/test-ledger.tsv`.

## Non-goals

Touch (gf-f62), key combinations (gf-doo), new events (gf-rbm).
