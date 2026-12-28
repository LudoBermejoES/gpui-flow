---
name: port-xyflow
description: "How to port a function, prop, hook or component of xyflow to Rust and prove it behaves the same: read the reference, record cases from xyflow, replay them in Rust. Use before implementing or changing any behaviour of the flow."
---

# Port a part of xyflow

1. **Find its rows** in `docs/api-ledger.tsv` and `docs/test-ledger.tsv`.
2. **Read the source** in `.ref/xyflow/packages/{system,react}/src` (tag `@xyflow/react@13.1.0`), its unit tests and the specs in `tests/playwright/e2e`. Where React, Svelte and Vue differ, follow React.
3. **Record what xyflow does**, with fixed seeds. Pure functions: a `tools/*.mjs` that imports the built `@xyflow/system`. Gestures: Playwright on the real React Flow, because jsdom has no layout. Give nodes `width`, `height` and `handles`, so that fonts do not change the result.
4. **Replay in Rust** and see it fail. Expected values never come from the port's own output.
5. **Port.** Keep the names of xyflow in `snake_case`. Logic that needs no gpui type goes to `gpui-flow-core`.
6. **Break it once**: change a line of the port and check that a test notices.
7. **Update the ledgers** and, if a behaviour may surprise people, "Good to know" in `README.md`.

Traps: `Math.round` rounds .5 up (use `js_round`); `x || y` skips `0` and `""`; lookups keep the order of insertion; React events fire in capture and bubble order.
