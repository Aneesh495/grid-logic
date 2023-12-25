# Walkthrough 01: Specification Validation to Dual DLX / SAT / CP Solving

This walkthrough traces how a puzzle specification travels from user input through static validation, rule-graph compilation, backend routing, and multi-certificate emission.

## 1. Canonical Specification Construction
- `PuzzleSpec::new_classic` initializes a row-major `givens` buffer and `ProfileConfig::standard()` in [spec.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/spec.rs).
- Dimensions and region layouts are governed by `GridDims` (`RegionLayout::Rectangular` or `RegionLayout::Jigsaw` with explicit `ConnectivityPolicy`) in [coords.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/coords.rs).

## 2. Static Validation Gate
- Before any solver or tutor invocation runs, `validate_puzzle_spec` ([validator.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/validator.rs)) verifies schema version, profile size limits (`25x25` standard, `64x64` extended), rectangular product invariants, jigsaw connectivity, given conflicts, killer cage sums/distinctness, thermometer bounds, and arrow pill geometry.
- Any structural issue emits typed `ValidationDiagnostic` entries keyed by `ValidationCode` ([error.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/error.rs)).

## 3. Compiled Rule Graph & Strategy Routing
- Valid specs compile into `RuleGraph::from_spec` ([rule_graph.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/rule_graph.rs)):
  - `houses`: rows, columns, blocks or jigsaw regions, diagonals, and distinct killer cages.
  - `inequality_edges`: anti-knight pairs and strict `<` thermometer arcs.
  - `arithmetic_constraints`: killer cage sums and arrow bulb/shaft sums.
- `SolverEngine::choose_backend` ([engine.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/engine.rs)) routes pure exact-cover graphs under `Auto` to `DlxSolver` ([dlx.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/dlx.rs)), while graphs containing inequalities or arithmetic route to CP Trail (`cp.rs`) or CDCL SAT (`sat.rs`).

## 4. Verification Command
Run `grid-logic audit-spec` and `grid-logic solve` against a sample puzzle or run cross-backend verification:
```bash
cargo run -p gl-cli -- cross-check --count 25
```
