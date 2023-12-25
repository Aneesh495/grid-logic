# ADR-0001: Canonical Coordinate Contract and Configurable Size Profiles

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
General Sudoku generalizations span multiple sub-block rectangles `(block_rows, block_cols)`, irregular Jigsaw partitions, and larger grid sizes (`16x16`, `25x25`, up to `64x64`). Representing coordinates inconsistently across solver backends, tutors, codecs, and UI overlays causes off-by-one transposition bugs and ambiguous region numbering.

## Decision
Establish a single canonical coordinate contract in [coords.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/coords.rs):
- Zero-based row-major flat indices `idx = row * size + col` (`0 <= row, col < size`).
- One-based symbol alphabet `1..=size` with `0` reserved exclusively for empty cells.
- Explicit `ProfileConfig` profiles: `Standard25` (max size `25`) and `Extended64` (max size `64`), plus `Custom` (clamped at `256`).
- Bitmask `CandidateSet` in [bitset.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/bitset.rs) scaling natively past single-word integers.

## Consequences
- Every crate (`gl-solver`, `gl-tutor`, `gl-verifier`, `gl-generator`, `gl-ocr`, `gl-server`) operates on identical cell indexing without coordinate translation layers.
- Oversized specs under `Standard25` fail deterministically at validation time rather than panicking inside solvers.
