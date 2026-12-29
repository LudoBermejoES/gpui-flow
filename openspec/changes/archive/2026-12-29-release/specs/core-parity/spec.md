# Spec Delta

## MODIFIED Requirements

### Requirement: Proof for each part
Each function of the core that ports one of xyflow SHALL have a row in `docs/api-ledger.tsv` that names what proves it.

#### Scenario: Unproven function
- **WHEN** a function has no recorded case, no ported test and no reason why it does not apply
- **THEN** `cargo test` fails
