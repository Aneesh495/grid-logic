# ADR-0005: Strict Separation of Solver Execution from Independent Certificate Verification

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Trusting a solver to validate its own uniqueness or UNSAT claims risks circular verification where a subtle propagation bug validates itself.

## Decision
Keep `gl-verifier` completely isolated from `gl-solver` ([Cargo.toml](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/Cargo.toml) declares zero dependency on `gl-solver`). Verification relies on:
- `DirectChecker`: rule-by-rule evaluation against `RuleGraph` invariants.
- `audit_trace_state_machine`: step-monotonicity, terminal state, and SHA-256 `trace_hash` integrity verification.
- `TinyOracleSolver`: minimal independent backtracking checker used for uniqueness oracle cross-replay when feasible within explicit oracle budgets.

## Consequences
- Semantic negative controls tampering with solutions or traces (even when recomputing outer hashes) are rejected independently by `gl-verifier`.
- Solver bugs cannot mask themselves inside verification acceptance gates.
