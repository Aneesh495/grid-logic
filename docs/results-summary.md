# Acceptance Results and Benchmark Summary

Results recorded on macOS (`macos/aarch64`, 8 hardware threads) from release-mode execution at seed `20261212` (`run_id`: `gl-run-20261212`).

## Six-Gate Acceptance Rollup (`gl-acceptance run`)

| Gate | Attempted | Completed | Passed | Failed | Elapsed (ms) | Status |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `variant_semantics_and_validation` | 8 | 8 | 8 | 0 | 25 | **passed** |
| `crosscheck_10k_and_large_cancel` | 10,002 | 10,002 | 10,002 | 0 | 2,475 | **passed** |
| `holdout_oracle_match` | 12 | 12 | 12 | 0 | 2,046 | **passed** |
| `seeded_verified_corpus` | 5,015 | 5,015 | 5,015 | 0 | 136,148 | **passed** |
| `integrated_demo_and_ocr` | 2 | 2 | 2 | 0 | 244 | **passed** |
| `adversarial_boundaries_and_certificates` | 30 | 30 | 30 | 0 | 131 | **passed** |

Total acceptance runtime: `141,122 ms`.

## Cross-Backend Parity & Corpus Breakdown
- **10,000+2 Cross-Check Breakdown** (`agreed: 10002`, `disagreed: 0`, `2471 ms`):
  - `classic_4x4` (1,250), `classic_6x6` (1,250), `classic_9x9` (1,250), `diagonal_6x6` (1,250), `anti_knight_6x6` (1,250), `jigsaw_4x4` (1,250), `killer_thermo_4x4` (1,250), `arrow_4x4` (625), `unsat_4x4` (625).
  - Large grid existence (`25x25`): `unique` in `50 ms` (`459` nodes).
  - Extended profile cancellation (`36x36`): pre-cancelled cooperative stop emitted `cancelled` cleanly in `0 ms`.
- **Verified Corpus Breakdown** (`5,015 / 5,015` verified in `136,072 ms`, `dataset_sha256: 2511b96cb91487bf791212b60ebd60bab432d584f4f041c8222dcfb6cca47c93`):
  - `classic_4x4`: 350 | `classic_6x6`: 500 | `classic_9x9`: 1,400 | `diagonal_9x9`: 550
  - `anti_knight_9x9`: 450 | `jigsaw_6x6`: 450 | `killer_9x9`: 450 | `thermometer_9x9`: 400
  - `arrow_9x9`: 300 | `diagonal_killer_9x9`: 100 | `rect_12x12`: 35 | `hex_16x16`: 20
  - `mega_25x25`: 8 | `extended_36x36`: 2
- **Difficulty Distribution**: Beginner (2,099), Medium (855), Master (779), Expert (611), Easy (435), Hard (236).

## Independent Verification & Semantic Negative Controls (`gl-acceptance verify`)
- Verified `9` declared files, replayed `12` holdouts, and independently checked `619` JSONL corpus records (`accepted: true`, `errors: []`).
- All `5` semantic negative controls with recomputed file and certificate SHA-256 hashes were rejected cleanly:
  - `NC-1-mutated-solution`: rejected (`col_1 has duplicate or invalid symbol 1 at cell 27`).
  - `NC-2-missed-alternative`: rejected (`uniqueness falsified: independent tiny oracle found an alternative solution`).
  - `NC-3-forged-unsat`: rejected (`unsat claim falsified: independent tiny oracle found a valid solution`).
  - `NC-4-false-elimination`: rejected (`demo deduction emitted unsound elimination (0, 9)`).
  - `NC-5-rollup-failure`: rejected (`gate 'variant_semantics_and_validation' not cleanly passed`).

## Integrated Demo, OCR, and Runtime Performance
- **Integrated Diagonal Killer Demo**: 9x9 Diagonal + 26 Killer cages + 21 givens (`gl-9540ff92a299df16`), `2` checked Hidden Single deductions, `solve_status: unique`, `all_verdicts_accepted: true`.
- **OCR Roundtrip**: `81 / 81` exact cell match (`ok: true`) on rendered 9x9 PNG fixture.
- **CLI Benchmark Metrics** (`evidence/benchmarks/benchmark_report.json`, SHA-256 `5cb3d22c4ef52fc64510b98cdc1ec863bb55dccf8c1bc0a7b836c379a3b788b8`):
  - Hard 9x9 solve times: DLX `0 ms` (3,779 nodes), SAT `1 ms` (53 conflicts), CP MRV+Degree+LCV `4 ms` (124 nodes), CP Degree+Ascending `20 ms`.
  - Diagonal Killer 9x9: CP MRV/Degree/LCV `0 ms` (1 node, 153 propagations), SAT `2 ms` (1 node, 6,239 propagations).
  - Size scaling (`cp_trail` existence + verify): `4x4` `0 ms` | `9x9` `0 ms` | `16x16` `9 ms` (`verify 2 ms`) | `25x25` `82 ms` (`verify 3 ms`) | `36x36` `646 ms` (`verify 23 ms`, `1,710,720` peak estimated bytes).
- **Acceptance Runner Process Resources**: RSS `134,320 KB`, user+sys CPU time `3:46.90`.

## Known Scope Boundaries and Limitations
- Independent `TinyOracleSolver` full alternative-search cross-checks run only on tractable instances within `oracle_budget`; large sparse `25x25`/`36x36` grids rely on trace/hash audit and `DirectChecker` witness verification rather than exhaustive oracle enumeration.
- `Extended64` grids above `25x25` disable exhaustive killer tuple enumeration in the UI and use bounds propagation in solvers (`allow_higher_size_arithmetic_bounds_only`).
- Pure-Rust OCR uses normalized projection cutting and 16x16 template matching aimed at clean rasterized or well-lit rectilinear crops rather than heavy neural scene-text OCR.
