# events-errors Specification

## Purpose

An app learns of everything that React Flow reports.

## Requirements

### Requirement: Events
The flow SHALL emit an event for each handler of `ReactFlowProps`, in the order of React Flow.

#### Scenario: Deleting
- **WHEN** a selected node with one edge is deleted
- **THEN** the edge and the node are reported as in the recording

#### Scenario: Selection
- **WHEN** a click selects a node
- **THEN** one selection event holds the selected nodes and edges

### Requirement: Errors
The flow SHALL report an error with the id and the text of xyflow.

#### Scenario: Unknown type
- **WHEN** a node has a type that is not registered
- **THEN** error 003 is reported and the default node is drawn

### Requirement: Connection state
The events that end a connection SHALL hold both nodes, handles and positions, and the pointer.

#### Scenario: Dropped on the pane
- **WHEN** a connection ends on the pane
- **THEN** the target is empty and the pointer position is given

### Requirement: Handle validation
A handle that refuses a connection SHALL win over the flow.

#### Scenario: Refused
- **WHEN** the flow allows a connection and the handle does not
- **THEN** no edge is added, by dragging or by clicking
