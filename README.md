# Grid Logic

Grid Logic is a general Sudoku constraint engine, exact solver, uniqueness verifier, puzzle generator, human-readable deduction tutor, and interactive puzzle lab.

## Core Capabilities

- **General Layout Engine**: Supports rectangular block layouts (`block_rows x block_cols = N`) producing square symbol grids up to 25x25 in the standard profile, irregular jigsaw regions with explicit connectivity policies (`orthogonal-4`, `diagonal-8`, `unconstrained`), and a configurable higher-size profile (up to 64x64).
- **Variant Plugins**: Classic, Diagonal (Sudoku X), Jigsaw, Anti-Knight, Killer Cages (distinctness and target sums), Thermometers (strict monotonicity and length bounds), and Arrows (bulb and shaft sums), with static compatibility validation.
- **Exact Solver Tiers**: Domain propagation with reversible trail, Exact Cover / Dancing Links (Algorithm X) with formal equivalence mapping, a built-in CDCL SAT solver with CNF encoder, and a parameterized CP search engine supporting MRV, degree, value ordering, restarts, and canonicalization.
- **Certificates and Independent Verifier**: Separate certificates for existence, bounded counting, blocked-solution uniqueness, and unsatisfiability, checked by an independent direct checker and reference tiny solver.
- **Human Deduction Tutor**: Replayable local propositions for singles, hidden singles, subsets, locked candidates, fish, wings, coloring/chains, and killer/thermo/arrow/anti-knight reductions, without peeking at exact solutions.
- **Interactive Puzzle Lab**: Accessible web interface with keyboard, mobile, and screen-reader support, manual rule editor, optional grid image OCR import with editable confidence, branching undo/redo history, incremental hint reveal, and save/restore.

## Quick Start

```bash
make doctor
make bootstrap
make build
make test
make demo
```

See [docs/build-status.md](docs/build-status.md) for current build and gate status.
