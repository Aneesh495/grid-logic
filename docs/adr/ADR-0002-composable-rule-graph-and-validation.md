# ADR-0002: Composable Rule-Graph Compilation and Static Validation

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Mixing classic, diagonal, jigsaw, anti-knight, killer, thermometer, and arrow rules can introduce silent contradictions, disconnected irregular regions, or overlapping killer cages before search even starts.

## Decision
Separate specification declaration (`PuzzleSpec`) from compiled constraint topology (`RuleGraph`) in [rule_graph.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/rule_graph.rs) and run `validate_puzzle_spec` in [validator.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/validator.rs) prior to every solve, tutor, or generation step:
- `House`: full-alphabet or distinct pairwise exclusion groups (`Row`, `Column`, `Block`, `JigsawRegion`, `MainDiagonal`, `AntiDiagonal`, `KillerDistinct`).
- `InequalityEdge`: sparse `AntiKnight` pairs and `StrictLess` thermometer arcs.
- `ArithmeticConstraint`: `KillerSum` and `ArrowSum` constraints.
- Static diagnostics produce machine-readable `ValidationCode` variants and exact cell indices.

## Consequences
- Invalid dimensions, disconnected jigsaw components under `Orthogonal4` or `Diagonal8`, impossible arithmetic bounds, and conflicting givens are rejected upfront with actionable UI/CLI diagnostics.
- Solvers only execute against audited `RuleGraph` topologies.
