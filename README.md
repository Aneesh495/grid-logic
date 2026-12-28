# Grid Logic

Grid Logic is a general Sudoku constraint engine, exact multi-backend solver, independent uniqueness verifier, seeded puzzle generator, non-peeking human deduction tutor, optional image OCR importer, and interactive web puzzle lab.

![Interactive Puzzle Lab Overview](docs/captures/01-lab-overview.png)

## Core Capabilities

- **General Layout Engine**: Rectangular sub-block layouts (`block_rows x block_cols = N`) up to `25x25` in `Standard25`, irregular Jigsaw partitions with explicit `Orthogonal4`, `Diagonal8`, or `Unconstrained` connectivity policies, and configurable `Extended64` support up to `64x64`.
- **Composable Variant Plugins**: Classic, Diagonal (Sudoku X), Jigsaw, Anti-Knight, Killer Cages (distinctness and target sums), Thermometers (strict monotonicity and length bounds), and Arrows (1-cell bulb and 2-cell pill sums), backed by static compatibility validation and a compiled `RuleGraph`.
- **Exact Solver Suite (`gl-solver`)**: Reversible savepoint trail propagators (`ThermaChain`, `AllDifferentMatching`, `KillerDpExact`), Knuth Dancing Links (`Algorithm X`), built-in two-watched-literal CDCL SAT solver with sequential-counter CNF encoding and 1-UIP / RUP proof verification, plus parameterized CP trail heuristics (`MRV`, `Degree`, `LCV`, `Luby`/`Geometric`/`Glucose EMA` restarts) under resource budgets and cooperative `CancellationToken`s.
- **Typed Certificates & Independent Verifier (`gl-verifier`)**: Separate envelopes for existence, bounded counting, blocked-solution uniqueness, unsatisfiability, and budget exhaustion reports audited by an isolated verifier with zero dependency on `gl-solver`.
- **Non-Peeking Human Deduction Tutor (`gl-tutor`)**: Local proposition steps across singles, intersections, subsets, variant bounds, basic/finned/sashimi fish, wings, Skyscraper, 2-String Kite, Remote Pairs, coloring/chains, AIC/ALS, and explicit `BifurcationRequired` guidance.
- **Interactive Puzzle Lab (`web/` + `gl-server`)**: Accessible keyboard/mobile UI with pointer drag-to-draw constraints, printable SVG booklets, Sukaku/SDK codecs, branching history tree, optional PNG/PGM/PPM OCR confidence editor, atomic session storage, and pure TypeScript offline solver/tutor fallbacks.

![Verified Unique Solver Proof and Tutor Highlight](docs/captures/03-solver-proof-verified.png)

## Quick Start

```bash
make doctor
make bootstrap
make build
make test
make demo
make bench
```

Start the interactive server and open `http://127.0.0.1:8787`:
```bash
./target/release/grid-logic serve --bind 127.0.0.1:8787 --static-dir web/dist
```

For extended boards, the grid scrolls horizontally and vertically. At the default zoom the full candidate lattice is rendered, including numeric candidates 36-64. Use A-Z where available, Alt+N for notes and Alt+H for hints; bare N/H keep their shortcuts only where they are not legal symbols. The full keypad is keyboard reachable, including two-digit symbols.

Run full acceptance and independent verification (6 gates, 10,002 cross-checks, 5,415 verified puzzle records and at least 5,000 distinct D4/symbol classes, and 5 re-hashed negative controls):
```bash
make acceptance
make verify
```

The `Full acceptance evidence` Actions workflow runs the full 5,415-row seeded campaign when its gate definition changes, or when explicitly dispatched. Its successful artifact contains the original corpus and retained certificates, the Linux verifier, exact source commit/tree, checksum, and an independently relocated replay report. The original 5,015-row campaign remains readable as a legacy profile. A census of that retained corpus found 4,968 literal puzzles and 4,677 D4/symbol classes; distinct proof hashes include provenance and are not puzzle uniqueness. The expanded campaign adds 400 independently seeded 9x9 requests and requires at least 5,000 distinct D4/symbol classes. A green pilot is not a full campaign: the report distinguishes oracle replay from structural-only verification. A workflow definition or a pending/failed run is not acceptance evidence. The [verified strict full campaign on December 28](https://github.com/Aneesh495/grid-logic/actions/runs/52300347526) replayed all 5,415 retained uniqueness certificates with independent exhaustion (zero structural-only), including all 450 anti-knight and 550 diagonal rows. The current diverse-full verifier requires that entire independent replay denominator; previously reported pilot and legacy profiles are still distinguished explicitly.

## Documentation and Evidence Map
- Architecture & Specification: [docs/architecture.md](docs/architecture.md), [docs/domain-specification.md](docs/domain-specification.md)
- Architectural Decision Records: `docs/adr/ADR-0001` through `ADR-0012`
- Rendered Graphviz Diagrams: `docs/diagrams/*.dot` (`.svg` / `.png`) via `make docs`
- Source-Linked Walkthroughs: [docs/walkthroughs/](docs/walkthroughs/01-variant-validation-to-dlx-sat.md)
- Verified Acceptance & Benchmark Summary: [docs/results-summary.md](docs/results-summary.md), [docs/evidence-index.md](docs/evidence-index.md)
- Operator Runbook & Attribution: [docs/runbook.md](docs/runbook.md), [docs/source-registry.md](docs/source-registry.md)

## Known Scope Boundaries
- Independent tiny-oracle enumeration cross-checks operate within configured `oracle_budget`; high-size grids (`25x25`, `36x36`) use direct rule verification and trace state-machine validation rather than full secondary enumeration.
- Extended profile grids above `25x25` enforce arithmetic bounds propagation rather than exhaustive killer tuple enumeration.
- OCR focuses on aligned rasterized PNG/PGM/PPM inputs paired with mandatory user review below confidence threshold `0.70`.

### Verifying a Linux release package

The release workflow and separate read-only package preflight share the same packaging script. A candidate must build locked Rust and web outputs, repack the identical captured payload twice, verify the SHA-256 manifests, and extract into a new directory before exercising the CLI, independent proof, full retained corpus, local API and real Chromium browser. Source and runtime archives bind their exact source commit and tree; every extracted source blob and file mode is checked against the Git tree. The pending 1.1.0 version is not a published release. Repacking one captured payload does not establish reproducible binaries across toolchains or deterministic measured timing values.

From a supported extracted Linux runtime, run `./grid-logic doctor` and `./grid-logic serve --bind 127.0.0.1:8787 --static-dir web/dist`. Recheck the retained corpus with `./gl-acceptance verify --bundle evidence/acceptance`. A preflight artifact is not a published release; only a verified tag release is listed under Releases.

### Versioned corpus proof retention

New acceptance corpus JSONL rows retain the full typed uniqueness certificate,
its digest and the certified solution (record version 2). The independent bundle
verifier checks the row/certificate binding and replays the proof verifier for
every record. It reports the number of accepted certificates separately from
completed independent tiny-oracle replays and structural-only checks. A bounded
or unavailable oracle replay is not a mathematical proof of uniqueness.
Historical hash-only rows cannot pass this stronger acceptance gate; regenerate
the evidence bundle rather than treat an archived hash as a retained proof.

The cross-check summary distinguishes an absence of contradictory results from
agreement of at least two distinct recorded decisive solver backends. Every
provided certificate from both the fast and deep comparisons is checked, and
bounded or inconclusive comparisons are reported separately. The deep sample
selects complete generator phases (16 indices in each 160) rather than every
tenth index, covering all nine generated categories in the 10,000-board run.
Tiny-oracle attempts are limited to the sampled boards of size at most six;
decisive and inconclusive oracle outcomes have separate counts. The aggregate
verifier reconciles these denominators but does not re-execute all 10,000 boards
or claim independent proof of every bounded search. Older cross-check summaries
lack these observed denominators and must be regenerated for current acceptance.

### Curated holdout evidence

Detached replay reconciles the exact named fixture set, order, puzzle definitions,
expected outcome, recorded checker result and acceptance denominator. Every
outcome needs its appropriate typed certificate or bounded report. The summary
separates independent exhaustive replay, directly checked distinct witnesses,
structural-only uniqueness or UNSAT checks, and bounded reports. A structurally
valid trace or a bounded search is not an independent proof of exhaustion.
Older holdout records without this classification must be regenerated.
