# Proposal

## Why

The five key props take one key or one set of modifiers. xyflow takes a combination or a list, and releases keys whose keyup got lost.

## What Changes

- A `KeyCode` type and a matcher without UI in `gpui-flow-core`.
- **BREAKING** `delete_key_code`, `selection_key_code`, `multi_selection_key_code`, `pan_activation_key_code` and `zoom_activation_key_code` take a `KeyCode`.

## Capabilities

### New Capabilities
- `key-codes`: keys that activate a behaviour of the flow can be combinations and lists of them.

### Modified Capabilities

## Impact

`crates/gpui-flow-core`, `crates/gpui-flow/src/{props,interaction}.rs`, README.

## Non-goals

A public key hook: gpui apps have actions and key bindings.
