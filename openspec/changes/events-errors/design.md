# Design

## Decisions

- One `FlowEvent` variant per handler, as today. Mouse move events are only emitted while something subscribes to them, if measuring shows a cost.
- Without a subscriber, errors go to `log::warn!`, like the console warning of xyflow in development.

## Risks / Trade-offs

- [New variants break an exhaustive match] → the enum becomes `#[non_exhaustive]` in the same change.
