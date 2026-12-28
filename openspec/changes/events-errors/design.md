# Design

## Decisions

- One `FlowEvent` variant per handler, as today. Mouse move events are only emitted while something subscribes to them, if measuring shows a cost.
- Errors always go to `log::warn!` too, because gpui cannot tell whether anything subscribes.

## Risks / Trade-offs

- [New variants break an exhaustive match] → the enum becomes `#[non_exhaustive]` in the same change.
