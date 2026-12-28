# Proposal

## Why

11 handlers of `ReactFlowProps` have no `FlowEvent`, connection events lack data, and errors are only dropped.

## What Changes

- Events for errors, selection, init, pane, mouse moves and deletions.
- The whole final state in connection events.
- `is_valid_connection` and a connect handler on one handle.

## Capabilities

### New Capabilities
- `events-errors`: an app learns of everything that React Flow reports.

### Modified Capabilities

## Impact

`crates/gpui-flow/src/{flow,interaction,handle,props}.rs`.

## Non-goals

Errors that only a browser or React can cause (001, 002, 004, 010, 013, 014): they are n/a in the ledger.
