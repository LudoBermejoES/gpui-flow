# Design

## Decisions

- Where a Playwright test reads CSS, the Rust test reads the numbers before painting: a function returns them and the element uses it.
- Attribution is a request of the xyflow authors, not a term of the MIT licence. README credits xyflow in any case.

## Risks / Trade-offs

- [A correct number can still be painted wrong] → the orchestrator looks at each component with the `verify-ui` skill before closing its bead.
