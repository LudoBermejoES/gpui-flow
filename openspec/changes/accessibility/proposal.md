# Proposal

## Why

Nodes and edges cannot take the focus and have no role or label. gpui 0.3.0 has tab stops and AccessKit.

## What Changes

- Focus, tab order and keys for nodes and edges.
- Moving the view to a focused node.
- Roles, labels, descriptions, messages and `aria_label_config`.

## Capabilities

### New Capabilities
- `accessibility`: a flow can be used with the keyboard and a screen reader.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{flow,nodes,edges,interaction,props}.rs`, `components`, `focusable` and `aria_role` in the core types.

## Non-goals

Description elements in the DOM: AccessKit has a property for them.
