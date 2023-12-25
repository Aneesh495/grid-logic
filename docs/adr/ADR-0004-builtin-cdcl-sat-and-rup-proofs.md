# ADR-0004: Built-in Zero-Dependency CDCL SAT Solver and RUP Audit

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Relying on external C/C++ SAT executables introduces fragile system dependencies, build portability risks, and opaque proof handling. Yet CDCL conflict learning excels on combinatorial bottleneck instances where pure lookahead stalls.

## Decision
Implement a self-contained two-watched-literal CDCL SAT solver (`CdclSolver`), CNF translator (`CnfFormula`), sequential-counter cardinality encoder (`cnf_cardinality.rs`), and 1-UIP conflict clause learner with Reverse Unit Propagation (RUP) proof generation and verification (`sat.rs`, `sat_rup.rs`, `cdcl_rup_emitter.rs`).

## Consequences
- Zero external binary runtime dependencies for SAT solving or proof auditing.
- Blocked-solution uniqueness queries and level-0 UNSAT proofs emit explicit RUP lemmas audited independently without re-running external tools.
