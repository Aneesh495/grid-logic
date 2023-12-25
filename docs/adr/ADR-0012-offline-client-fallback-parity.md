# ADR-0012: Offline Client Fallback Engines Pair-Tested Against Server Acceptance Gates

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Users opening the built static bundle (`web/dist`) without running `gl-server` or losing transient local loopback connectivity still expect immediate static validation, preset exploration, hints, and small/medium grid solving.

## Decision
Provide standalone TypeScript mirror engines (`clientSolver.ts`, `clientTutor.ts`, `puzzlePresets.ts`) invoked cleanly inside `catch` handlers in [App.tsx](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/web/src/App.tsx) whenever `/api/v1/*` requests fail, while preserving full certificate-backed Rust execution via `gl-server` whenever the backend is active. Keep both suites tested via `vitest` and real headless Playwright E2E scenarios against `grid-logic serve`.

## Consequences
- Zero degraded blank screens when opening the static HTML bundle offline.
- Heavy proofs (`DLX`, `CDCL SAT + RUP`, large corpus, `OCR`) remain cleanly anchored in verified Rust binaries.
