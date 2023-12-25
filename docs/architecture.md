# System Architecture

Grid Logic separates constraint specification, solving, proof auditing, tutoring, corpus generation, image import, web serving, and acceptance verification into distinct crates with explicit unidirectional boundaries.

![Workspace Architecture](diagrams/01-system-architecture.png)

## Crate Responsibilities

| Crate | Purpose | Key Boundary |
| --- | --- | --- |
| [gl-core](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-core/src/lib.rs) | Canonical coordinates, bitsets, rule graph, validation, budgets, codecs, SVG rendering, transforms | No dependency on any solver or verifier |
| [gl-solver](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-solver/src/lib.rs) | Reversible trail, propagators, Knuth DLX, built-in CDCL SAT + RUP, CP heuristics, parallel portfolio | Depends strictly on `gl-core` |
| [gl-verifier](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-verifier/src/lib.rs) | Direct solution checker, tiny oracle backtracking solver, RUP verifier, certificate/trace auditor | Explicitly zero dependency on `gl-solver` |
| [gl-tutor](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-tutor/src/lib.rs) | Non-peeking tiered human deduction engine + bifurcation reporting | Depends strictly on `gl-core` |
| [gl-generator](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-generator/src/lib.rs) | Seeded solver-verified corpus synthesis, canonical deduplication, multi-factor calibration | Consumes solver, tutor, and verifier |
| [gl-ocr](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-ocr/src/lib.rs) | PNG/PGM/PPM decode, Sauvola binarization, projection mesh detector, template classifier | Emits editable confidence scores |
| [gl-server](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-server/src/lib.rs) | Axum JSON API, cancellation token registry, static UI asset hosting, atomic session store | Orchestrates interactive Puzzle Lab endpoints |
| [gl-cli](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-cli/src/main.rs) | Command-line interface (`solve`, `count`, `verify-proof`, `generate`, `corpus`, `tutor`, `demo`, `bench`, `ocr-import`, `serve`, `doctor`, `export-svg`, `cost-estimate`, `audit-spec`, `cross-check`, `export-booklet`, `render-board`) | Thin binary wrapper |
| [gl-acceptance](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-acceptance/src/lib.rs) | 6-gate workload runner, real resource benchmarks, independent bundle verifier + 5 semantic negative controls | Isolated end-to-end validation |

## Diagrams and Decision Records
- All 12 Graphviz `.dot` diagrams and rendered `.svg`/`.png` files live in `docs/diagrams/`.
- Architectural Decision Records (`ADR-0001` through `ADR-0012`) live in `docs/adr/`.
- Step-by-step source-linked walkthroughs live in `docs/walkthroughs/`.
