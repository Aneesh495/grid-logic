# ADR-0009: Resource Budgets and Cooperative Atomic Cancellation Tokens

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Large grids (`25x25`, `36x36`, `64x64`) or sparse multi-variant boards can trigger long combinatorial searches in interactive UI or batch HTTP requests. Blocking threads indefinitely degrades UI responsiveness and prevents clean termination.

## Decision
Pass explicit `SolverBudget` (`max_nodes`, `max_conflicts`, `max_time_ms`, `max_solutions`, `memory_cap_bytes`) paired with thread-safe `CancellationToken` (`Arc<AtomicBool>`) through `BudgetGuard` ([budget.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/budget.rs)). Backend HTTP endpoints register active request tokens inside `AppState` so `/api/v1/cancel` immediately interrupts in-flight solver threads.

## Consequences
- Interrupted searches emit structured `UnresolvedReport` artifacts with exact nodes/time elapsed rather than panicking or hanging requests.
- Acceptance tests validate cancellation under zero-latency pre-cancelled tokens and micro-budgets across `DLX`, `SAT`, and `CP`.
