# ADR-0003: Dual Exact-Cover Dancing Links (DLX) and Reversible CP Trail Architecture

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
No single solving algorithm dominates all generalized Sudoku variants. Pure exact-cover layouts (`Classic`, `Diagonal`, `Jigsaw`) benefit from Knuth Algorithm X with Dancing Links (O(1) cover/uncover), while arithmetic sums (`Killer`, `Arrow`), inequalities (`Thermometer`), and sparse graph edges (`Anti-Knight`) require incremental domain propagation.

## Decision
Maintain both dedicated backends in `gl-solver`:
1. `DlxSolver` ([dlx.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/dlx.rs)) constructing toroidal doubly-linked incidence matrices whenever `RuleGraph` contains no arithmetic or inequality edges, audited by `verify_exact_cover_equivalence`.
2. Reversible `TrailState` ([trail.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/trail.rs)) with savepoint undo logs driving constraint propagators (`propagator.rs`, `thermo_chain.rs`, `killer_dp_exact.rs`, `all_different_matching.rs`) inside `cp.rs`.

## Consequences
- Exact-cover instances run at maximal DLX throughput, while multi-variant puzzles propagate sum bounds and monotonic inequalities seamlessly.
- `SolverStrategy::Auto` selects cleanly between DLX, CP Trail, and CDCL SAT based on the compiled `RuleGraph`.
