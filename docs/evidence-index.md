# Evidence and Capture Index

All machine-generated outputs and Playwright browser captures listed below were produced directly by running the released binaries and test scripts in this repository.

## Evidence Artifacts (`evidence/`)
- [acceptance_run_manifest.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance_run_manifest.json): Full 6-gate manifest for run `gl-run-20261212` (`seed: 20261212`) with SHA-256 digests and byte counts for all 9 output files.
- [acceptance_verify_report.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance_verify_report.json): Strict offline verification report (`accepted: true`, `12` holdouts replayed, `619` corpus records checked, `5/5` tampered negative controls rejected).
- [perf_metrics.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance-bundle/perf_metrics.json): Acceptance process RSS (`134,320 KB`), CPU time, and latency measurements.
- [crosscheck_summary.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance-bundle/crosscheck_summary.json): `10,002 / 10,002` multi-backend cross-check and large-grid cancellation summary.
- [corpus/manifest.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance-bundle/corpus/manifest.json): Manifest for the `5,015`-puzzle verified corpus across `14` slices (`dataset_sha256` recorded inside).
- [adversarial_report.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/acceptance-bundle/adversarial_report.json): Results across all `30` boundary-size, cancellation, static validation, and malformed certificate checks.
- [benchmark_report.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/benchmarks/benchmark_report.json): CLI heuristic comparison and size scaling measurements (`4x4` through `36x36`).
- [demo_summary.json](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/evidence/demo-diagonal-killer/demo_summary.json): Integrated 9x9 Diagonal + 26-cage Killer solution, checked deductions, and certificate verdicts (`all_verdicts_accepted: true`).

## Headless Chromium Interactive Captures (`docs/captures/`)
Captured via Playwright against live `grid-logic serve --bind 127.0.0.1:8787 --static-dir web/dist` with zero console or page errors:
- [01-lab-overview.png](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/docs/captures/01-lab-overview.png): Initial Diagonal + Killer 9x9 preset load, interactive cages, and Structural & Formulation Audit panel.
- [02-tutor-deduction.png](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/docs/captures/02-tutor-deduction.png): Non-peeking Human Deduction Tutor highlighting `Hidden Single` in `Col 2` (`R1C2`).
- [03-solver-proof-verified.png](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/docs/captures/03-solver-proof-verified.png): `Verified Unique Solution` banner with 3 independently accepted typed certificates (`Oracle Replayed`).
- [04-ocr-import-modal.png](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/docs/captures/04-ocr-import-modal.png): OCR Image Import modal showing PNG preview and editable per-cell confidence grid with `< 0.70` low-confidence flags.
- [05-mobile-responsive.png](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/docs/captures/05-mobile-responsive.png): Responsive `390x844` mobile viewport layout after session reload with clean horizontal board scroll framing.
