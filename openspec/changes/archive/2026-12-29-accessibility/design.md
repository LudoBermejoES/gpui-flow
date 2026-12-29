# Design

## Decisions

- The texts are those of `defaultAriaLabelConfig`. They live in the core as a struct with defaults.
- Tests read the accessibility tree that gpui builds. What VoiceOver says is checked by the owner in gf-egc.4.

## Risks / Trade-offs

- [Only nodes that are drawn can take the focus with `only_render_visible_elements`] → same as in React Flow, noted in the docs.
