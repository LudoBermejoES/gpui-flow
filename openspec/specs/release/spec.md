# release Specification

## Purpose

What the library supports, how fast it is and where it differs is written down and checked.

## Requirements

### Requirement: Complete ledgers
Every row of both ledgers SHALL name its proof or the reason why it does not apply.

#### Scenario: New gap
- **WHEN** a row is set to pending
- **THEN** `cargo test` fails

### Requirement: Measured speed
The docs SHALL give the time of a frame while dragging, panning and zooming, with the machine it was measured on.

#### Scenario: Large flow
- **WHEN** 5,000 nodes are in the flow and only the visible ones are drawn
- **THEN** the docs give the time with the option on and off

### Requirement: Known differences
README SHALL list every difference in behaviour from React Flow.

#### Scenario: Migration
- **WHEN** a user of React Flow looks for a prop
- **THEN** the guide names its counterpart or says that there is none
