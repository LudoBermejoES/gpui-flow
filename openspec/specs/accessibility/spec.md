# accessibility Specification

## Purpose

A flow can be used with the keyboard and a screen reader.

## Requirements

### Requirement: Focus
Focusable nodes and edges SHALL be tab stops, the edges first and then the nodes, each in the order of their list.

#### Scenario: Select with the keyboard
- **WHEN** a focused node gets Enter or Space
- **THEN** it is selected, and Escape unselects it

#### Scenario: Turned off
- **WHEN** `nodes_focusable` is false and one node sets `focusable`
- **THEN** Tab reaches only that node

### Requirement: View follows the focus
A node that takes the focus with the keyboard outside the view SHALL be brought into it.

#### Scenario: Click
- **WHEN** the same node takes the focus by a click
- **THEN** the viewport stays

### Requirement: Accessible names
Nodes, edges, handles, controls and the minimap SHALL have the role, name and description of React Flow, which the app can replace.

#### Scenario: Moved with the keys
- **WHEN** an arrow key moves a selected node
- **THEN** the message with direction and new position is announced

#### Scenario: Edge without a label
- **WHEN** an edge goes from a to b
- **THEN** its name is "Edge from a to b"
