# Experiment and Acceptance Plan

The `gl-acceptance` suite evaluates correctness, parity, resilience, performance, and anti-spoofing defenses across six deterministic gates before independent bundle verification.

![Acceptance Pipeline](diagrams/12-acceptance-negative-controls.png)

## Acceptance Gates (`gl-acceptance run`)
1. `variant_semantics_and_validation`: Exhaustive small-board variant semantics checks paired with static rejection of incompatible variants, impossible arithmetic bounds, disconnected jigsaw layouts, and oversized grids.
2. `crosscheck_10k_and_large_cancel`: Cross-backend parity across `DlxSolver`, `CdclSolver` (with RUP verification), and CP Trail on `10,000` seeded puzzles plus explicit cooperative cancellation and budget-stop checks on `16x16`, `25x25`, and `36x36` grids.
3. `holdout_oracle_match`: Curated holdout validation matching `SolverEngine` outcomes against `TinyOracleSolver` and `CertificateVerifier` across `Unique`, `Multiple`, `Unsat`, and `BudgetExceeded` expectations.
4. `seeded_verified_corpus`: Seeded generation and independent verification of `5,015` puzzles spanning rectangular grids, Jigsaw connectivity policies, Diagonal, Anti-Knight, Killer, Thermometer, and Arrow rules.
5. `integrated_demo_and_ocr`: Integrated Diagonal Killer 9x9 tutor + uniqueness certification plus PNG OCR roundtrip accuracy check, paired with process RSS/CPU/latency benchmark capture (`perf_metrics.json`).
6. `adversarial_boundaries_and_certificates`: Boundary geometry (`2x2`, `2x3`, `3x4`, `4x4`, `5x5`, `6x6`), tight-budget cancellation tests, and `12` malformed/tampered certificate rejection tests.

## Independent Verification (`gl-acceptance verify`)
- Re-hashes every artifact listed in `bundle_manifest.json` without running generator workloads.
- Replays holdout certificates and sampled + high-size JSONL corpus entries against `DirectChecker` and `CertificateVerifier`.
- Executes `5` semantic negative controls where tampered claims have recomputed file and certificate SHA-256 hashes (`MutatedSolution`, `FlippedMultipleAsUnique`, `UnsoundTutorStep`, `FabricatedUnsat`, `CorruptedCrossCheckSummary`), asserting all 5 are strictly rejected.
