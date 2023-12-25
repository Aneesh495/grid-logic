# ADR-0006: Typed Separate Certificates for Existence, Count, Uniqueness, UNSAT, and Unresolved Budgets

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
A single boolean "solved" flag conflates existence, exact enumeration up to a cap, formal uniqueness, proven unsatisfiability, and partial budget exhaustion.

## Decision
Model every exact claim explicitly as distinct typed envelopes inside `TypedCertificate` ([certificate.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/certificate.rs)):
- `ExistenceCertificate`: concrete witness + `puzzle_hash` + `cert_hash`.
- `CountCertificate`: explicit `limit`, `count`, `exhaustive` flag, deduplicated witnesses, and optional `exhaustion_trace`.
- `UniquenessCertificate`: primary solution + explicit `blocked_search_trace` showing the blocked alternative branch exhausted cleanly (`BranchExhausted`).
- `UnsatisfiabilityCertificate`: full `unsat_trace`.
- `UnresolvedReport`: explicit `TerminationReason` (`MaxNodes`, `MaxConflicts`, `Timeout`, `Cancelled`) when stopping before completion.

## Consequences
- No budget-stopped run can ever masquerade as UNSAT or unique.
- External tooling and CI verification inspect exact claims via tagged JSON schemas.
