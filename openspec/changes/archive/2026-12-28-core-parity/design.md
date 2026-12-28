# Design

## Context

The core is a port of `@xyflow/system` with Rust types: `Option` for `undefined`, return values for callbacks, `Arc` for identity.

## Goals / Non-Goals

**Goals:** same numbers and the same elements in the same order as xyflow for the same input.

**Non-Goals:** see proposal.md.

## Decisions

- Cases are JSON files in `crates/gpui-flow-core/tests/recorded/`, one per area, written by one tool with a fixed seed: recording twice gives the same bytes.
- Inputs are generated, with values that break ports: negative halves, zero sizes, infinite extents, missing parents, unmeasured nodes.
- Numbers match within 1e-9 relative, because JavaScript and Rust differ in the last bit of `sin`, `pow` and `hypot`. Rounded and snapped values match exactly.
- Edge paths are compared as commands with numbers, not as text: the port has a path type, and text is only made for display.
- A record holds the call (`fn`, `args`) and the result, so that a failure names both.

## Risks / Trade-offs

- [A generator that never reaches a branch proves nothing about it] → break the port once per function and see a case fail.
