# Source Registry and License Attribution

Every puzzle artifact, test fixture, and toolchain library used in Grid Logic traces directly to its origin and license.

## Internal Engines and Fixtures
- **Core Solvers, Tutor, Verifier, Generator, and OCR (`crates/`)**: Authored in-repository under the project Apache-2.0 License (`LICENSE`).
- **Curated Holdout Fixtures ([holdouts.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-generator/src/holdouts.rs))**:
  - Original constructed fixtures (`classic_4x4_unique`, `rect_6x6_unique`, `jigsaw_6x6_multi`, `diagonal_killer_9x9`, `unsat_contradictory_killer`, `multi_solution_sparse_9x9`, etc.).
  - Public classic community puzzle reference **AI Escargot** (public mathematical benchmark by Arto Inkala, attributed in holdout metadata for bifurcation stress verification).
- **Seeded Corpus (`gl-generator`)**: Deterministically synthesized per run seed from scratch (`default_5000_corpus_plan` produces 5,015 solver-verified instances), carrying per-record `seed`, `puzzle_hash`, and `uniqueness_cert_hash`.

## Runtime and Build Dependencies
- **Rust Crates** (`Cargo.toml` / `Cargo.lock`): `serde`, `serde_json`, `sha2`, `axum`, `tokio`, `clap`, `tower-http`, `png`, `rayon`. Standard Apache-2.0 / MIT dual-licensed ecosystem crates.
- **Web Frontend** (`web/package.json`): `react`, `react-dom`, `vite`, `typescript`, `vitest`. Built locally into `web/dist/` and served statically by `gl-server`.
- **External CLI Dependencies**: Graphviz `dot` (build-time diagram rendering only). Zero external SAT binary or runtime cloud dependencies required.
