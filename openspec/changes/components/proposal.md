# Proposal

## Why

Edges ignore path options, and the look of edges, background, controls, minimap, resizer and toolbars has not been compared.

## What Changes

- `path_options` on edges.
- Comparison with the e2e tests of each component.
- Fallback for unknown types, optional attribution, and the remaining props.

## Capabilities

### New Capabilities
- `components`: what is drawn around and between the nodes has the place, size and state it has in React Flow.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{edges,components}`, `crates/gpui-flow-core/src/{types,resizer.rs,minimap.rs}`.

## Non-goals

CSS classes and variables: gpui has styles and a theme.
