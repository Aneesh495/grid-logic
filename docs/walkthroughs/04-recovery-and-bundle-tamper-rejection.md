# Walkthrough 04: Recovery Path for Corrupted State, Cancellation, and Bundle Tampering

This walkthrough covers failure-mode recovery across session persistence, cancelled in-flight solves, and rejected tampered evidence bundles.

## 1. Scenario A: Corrupted Session Recovery
- `PersistentSessionStore` ([session_store.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-server/src/session_store.rs)) wraps saved sessions using `write_atomic_json` (temp sibling + flush + atomic rename) with an embedded SHA-256 checksum inside `IntegrityEnvelope` ([codec.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/codec.rs)).
- When a file is truncated externally, `read_verified_json` rejects the checksum mismatch immediately, preventing half-written JSON from corrupting UI state; `App.tsx` restores gracefully from intact sibling sessions or `localStorage` fallback.

## 2. Scenario B: Cooperative Cancellation of Runaway Solves
- On large empty or pathological boards (`16x16`, `25x25`, `36x36`), hitting Cancel invokes `POST /api/v1/cancel` ([api.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-server/src/api.rs)), tripping `CancellationToken::cancel()`.
- `BudgetGuard` ([budget.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/budget.rs)) exits search cleanly with `TerminationReason::Cancelled` and emits an explicit `UnresolvedReport` instead of deadlocking worker threads.
- Users can adjust puzzle constraints or widen `SolverBudget` and re-run without restarting `gl-server`.

## 3. Scenario C: Detecting Semantic Evidence Tampering
- If an external party mutates a solution witness, flips a `Multiple` status into `Unique`, inserts an unsound deduction, fabricates an `Unsat` certificate, or drops cross-check parity AND recomputes SHA-256 file manifests to bypass naive checksum checks, running independent bundle verification catches every tampering vector:
```bash
cargo run --release -p gl-acceptance -- verify --bundle evidence/acceptance-bundle --negative-controls true
```
- Recover by deleting stale bundle outputs (`rm -rf evidence/acceptance-bundle`) and regenerating from clean source via `make acceptance && make verify`.
