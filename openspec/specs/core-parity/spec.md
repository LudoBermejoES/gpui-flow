# core-parity Specification

## Purpose

The functions of the port that need no UI give the results of `@xyflow/system` 1.0.2.

## Requirements

### Requirement: Same results as xyflow
The core SHALL return for every recorded call the result that `@xyflow/system` returned.

#### Scenario: Edge path
- **WHEN** a smooth step path is made between two handles that face each other the wrong way
- **THEN** its commands, label position and offsets are those of xyflow

#### Scenario: Snapping
- **WHEN** a position lies halfway between two grid points, also a negative one
- **THEN** it snaps to the point that `Math.round` gives

#### Scenario: Sub flow
- **WHEN** a child comes before its parent in the list of nodes
- **THEN** its absolute position and z index are those of xyflow

### Requirement: Proof for each part
Each function of the core that ports one of xyflow SHALL have a row in `docs/api-ledger.tsv` that names what proves it.

#### Scenario: Unproven function
- **WHEN** a function has no recorded case and no ported test
- **THEN** its row says `exists` or `pending`, never `ported` or `recorded`
