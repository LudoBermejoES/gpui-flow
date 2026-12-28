# instance-api Specification

## Purpose

An app can control, observe and save a flow as with `useReactFlow` and the hooks.

## Requirements

### Requirement: Viewport calls report their end
A method that changes the viewport SHALL resolve with true when it reached its target and with false when something else stopped it.

#### Scenario: Interrupted
- **WHEN** the wheel is turned during an animated fit view
- **THEN** the call resolves with false

#### Scenario: Finished
- **WHEN** nothing interrupts it
- **THEN** the call resolves with true

### Requirement: Save and restore
The library SHALL write a flow as the JSON of `toObject` and read it back.

#### Scenario: Round trip
- **WHEN** JSON saved by React Flow is read and written
- **THEN** the result is equal to the input, fields unknown to the port and custom data included

### Requirement: Same options
The methods SHALL accept the options of React Flow.

#### Scenario: Snapping
- **WHEN** snapping is on and a screen position is converted
- **THEN** the result lies on the grid

#### Scenario: Intersections
- **WHEN** a node without a size is compared
- **THEN** it intersects with nothing

### Requirement: Observing
An app SHALL be told of changes to nodes, edges, data and the viewport.

#### Scenario: Data of one node
- **WHEN** another node changes, or this one only moves
- **THEN** an observer of its data is not called

### Requirement: Change middleware
A middleware SHALL see changes before they are applied and reported, and may alter or drop them.

#### Scenario: Dropped
- **WHEN** a middleware drops a remove change
- **THEN** the node stays and no event reports it
