# Design

## Decisions

- Touches go through the same functions as the mouse, with the kind of pointer as an argument.
- Tests send gpui touch events. Playwright records the rows about touch.

## Risks / Trade-offs

- [No touch screen to try it on] → README says that touch is only tested with simulated input.
