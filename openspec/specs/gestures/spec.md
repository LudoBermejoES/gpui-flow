# gestures Specification

## Purpose

The same pointer, wheel and key input gives the same result as in React Flow.

## Requirements

### Requirement: Same result for a recorded gesture
The flow SHALL give the changes, the order of events and the viewport that React Flow gave for the same input.

#### Scenario: Pan
- **WHEN** the pane is dragged past the threshold
- **THEN** the viewport and the start, move and end events are those of the recording

#### Scenario: Drag a selection
- **WHEN** one of several selected nodes is dragged with snapping on
- **THEN** all of them end at the recorded positions

#### Scenario: Connect
- **WHEN** a connection is dropped inside the connection radius of a valid handle
- **THEN** one edge is added between the recorded handles

### Requirement: Arrow keys move each node by itself
With an arrow key the flow SHALL move, snap and clamp every selected draggable node on its own.

#### Scenario: Two nodes off the grid
- **WHEN** snapping is on and an arrow key is pressed
- **THEN** each node snaps to its own nearest grid point

#### Scenario: Extent
- **WHEN** one node touches the extent and the other does not
- **THEN** only the first one stays
