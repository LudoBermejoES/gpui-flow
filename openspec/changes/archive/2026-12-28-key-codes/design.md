# Design

## Decisions

- The matcher works on names of keys and the modifiers of an event, so that the 13 `useKeyPress` tests run in the core without a window.
- gpui reports modifiers with every pointer and key event: that state wins over what was remembered.
- Defaults are those of React Flow, with the platform key on macOS and Control elsewhere.

## Risks / Trade-offs

- [gpui names keys in another way than the browser] → one table converts them, tested for the keys that the defaults use.
