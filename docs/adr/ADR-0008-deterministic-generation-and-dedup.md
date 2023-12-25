# ADR-0008: Deterministic Seeded Generation, Isomorphism Deduplication, and Multi-Factor Calibration

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Unseeded puzzle generators produce non-reproducible corpora, allow rotated/relabeled duplicates into benchmarks, and conflate clue count with human solving difficulty.

## Decision
Use explicit `DeterministicRng` seeds across board completion, Jigsaw region synthesis, symmetric orbit carving (`Rotational180`, `Rotational90`, mirrors, diagonals), and uniqueness checks via `SolverEngine` + `CertificateVerifier`. Apply `CorpusDedupIndex` ([corpus_dedup.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-generator/src/corpus_dedup.rs)) using canonical D4 and band/stack keys, and compute difficulty bands (`difficulty.rs`) from human tutor trace depth, max tier, technique histogram, and branching weights.

## Consequences
- Re-running `generate` or `corpus` with the same seed reproduces identical puzzles, uniqueness certificates, and difficulty scores.
- Corpora exceeding 5,000 instances remain strictly verified and traceable to per-slice manifests.
