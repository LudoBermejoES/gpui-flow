# Proposal

## Why

`gpui-flow-core` ports `@xyflow/system`, but only a few functions are compared with it. 582 rows of `docs/api-ledger.tsv` are in the port without a proof.

## What Changes

- `tools/system.mjs` records what the built `@xyflow/system` 1.0.2 returns for generated inputs.
- Rust tests replay the records; each difference is fixed in the port.
- The ledger rows of the core name their test or case file.

## Capabilities

### New Capabilities
- `core-parity`: the functions without a UI give the results of xyflow.

### Modified Capabilities

## Impact

`crates/gpui-flow-core`, the drag and pan maths in `crates/gpui-flow`, `tools`, `docs/*.tsv`.

## Non-goals

Pointer, wheel and key handling (epic gf-q4a). New API (epics gf-doo, gf-20w, gf-rbm).
