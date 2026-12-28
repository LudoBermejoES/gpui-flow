# touch Specification

## Purpose

A flow can be used on a touch screen.

## Requirements

### Requirement: One finger
A touch SHALL act like the primary button, except where React Flow treats it in another way.

#### Scenario: Pan and selection
- **WHEN** the primary button is reserved for selecting and a finger moves on the pane
- **THEN** the pane pans

#### Scenario: Selection key
- **WHEN** the selection key is down as well
- **THEN** a selection box is drawn
