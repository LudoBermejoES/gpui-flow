# key-codes Specification

## Purpose

Keys that activate a behaviour of the flow can be combinations and lists of them.

## Requirements

### Requirement: Combinations and lists
A key prop SHALL accept a key, several keys that are down together, or a list of those of which one is enough.

#### Scenario: Combination
- **WHEN** the prop is `Meta+a` and both keys are down
- **THEN** the behaviour is active until one of them is released

#### Scenario: List
- **WHEN** the prop is `Backspace` or `Delete`
- **THEN** either of them deletes the selection

#### Scenario: None
- **WHEN** the prop is empty
- **THEN** no key triggers the behaviour

### Requirement: Lost releases
The flow SHALL release a key when a later event shows that its modifier is not down.

#### Scenario: Window switch
- **WHEN** a modifier is released while another window has the focus, and the pane is dragged
- **THEN** the drag pans, it does not select
