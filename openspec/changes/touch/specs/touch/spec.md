# Spec Delta

## Purpose

A flow can be used on a touch screen.

## ADDED Requirements

### Requirement: One finger
A touch SHALL act like the primary button, except where React Flow treats it in another way.

#### Scenario: Pan and selection
- **WHEN** the primary button is reserved for selecting and a finger moves on the pane
- **THEN** the pane pans

#### Scenario: Selection key
- **WHEN** the selection key is down as well
- **THEN** a selection box is drawn

### Requirement: Two fingers
Two touches SHALL zoom around the point between them.

#### Scenario: Pinch
- **WHEN** two fingers move apart
- **THEN** the flow position between them stays under it

#### Scenario: Second finger
- **WHEN** a second finger comes down while a node is dragged
- **THEN** the drag ends
