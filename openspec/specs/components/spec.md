# components Specification

## Purpose

What is drawn around and between the nodes has the place, size and state it has in React Flow.

## Requirements

### Requirement: Path options
An edge SHALL draw its path with its own curvature, offset, border radius and step position.

#### Scenario: Smooth step
- **WHEN** an edge sets a border radius and an offset
- **THEN** its path is that of `getSmoothStepPath` with them

### Requirement: Edges
Edges SHALL have the markers, label, z index and clickable width of React Flow.

#### Scenario: Elevation
- **WHEN** a selected edge overlaps another one
- **THEN** it is drawn above and gets the click

### Requirement: Components
Background, controls, minimap, resizer and toolbars SHALL match the numbers that the e2e tests of xyflow check.

#### Scenario: Background
- **WHEN** the background has an offset and the pane is zoomed
- **THEN** the pattern starts at the recorded place

#### Scenario: Resizer
- **WHEN** a child with expandParent is resized past the edge of its parent
- **THEN** the parent grows and the child stays at 0

### Requirement: Attribution
The attribution SHALL be off by default and appear in the chosen corner when turned on.

#### Scenario: Turned on
- **WHEN** the app sets a position
- **THEN** the panel is drawn there
