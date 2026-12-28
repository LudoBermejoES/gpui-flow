# Design

## Decisions

- `Task<bool>` is the promise of gpui. Callers that ignore the result detach it: dropping it must not stop the animation.
- Observing uses gpui events and `cx.observe`. Data observers compare with `Arc::ptr_eq`, as xyflow compares references.
- The serde feature of the core exists and is tested. Unknown fields are kept in a map, and infinite extents, which JSON writes as null, are read as infinite.

## Risks / Trade-offs

- [A changed return type breaks callers that use the value] → the methods returned nothing before, only `#[must_use]` warnings can appear.
