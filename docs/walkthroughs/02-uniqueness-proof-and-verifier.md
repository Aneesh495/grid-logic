# Walkthrough 02: Uniqueness Certificate Emission and Independent Verification

This walkthrough demonstrates how `gl-solver` constructs non-circular existence, count, and uniqueness certificates and how `gl-verifier` verifies them without importing solver code.

## 1. Blocked-Solution Uniqueness Search
- Inside `SolverEngine::count_with_certificates` ([engine.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/engine.rs)), requesting `limit >= 2` first discovers up to 2 solutions.
- When exactly 1 solution is found exhaustively, the engine executes a second explicit pass blocking that primary solution (`blocked_solutions = &[sol]`).
- If the second pass proves zero alternative completions (`alt_exh && alt_sols.is_empty()`), it seals `UniquenessCertificate` with `solution`, `blocked_search_trace`, and SHA-256 `cert_hash` ([certificate.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/certificate.rs)).

## 2. Independent Verification Checks
`CertificateVerifier::verify` ([proof_checker.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/src/proof_checker.rs)) validates every certificate in isolation:
1. Schema version matches `grid-logic/v1`.
2. Certificate `cert_hash` and `puzzle_hash` match recomputed digests.
3. Direct witness evaluation via `DirectChecker::check_solution` ([direct_checker.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/src/direct_checker.rs)) satisfies every house, diagonal, anti-knight, killer, thermometer, and arrow rule.
4. `ProofTrace` hash, blocked-solution list, checkpoint monotonicity, and terminal `BranchExhausted` state pass `audit_trace_state_machine` ([certificate_diff.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/src/certificate_diff.rs)).
5. For tractable specs within `oracle_budget`, `TinyOracleSolver` ([tiny_solver.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/src/tiny_solver.rs)) independently confirms zero alternative solutions exist.

## 3. Verification Command
```bash
cargo test -p gl-verifier
```
