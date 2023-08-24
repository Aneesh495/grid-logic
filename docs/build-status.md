# Public Build Status

| Component | Status | Notes |
| --- | --- | --- |
| Workspace Bootstrap | Complete | Cargo workspace and Makefile targets configured |
| Core Kernel (`gl-core`) | Complete | Coordinate contract, rule graph, variant plugins, validator, canonicalizer, codecs |
| Exact Solvers (`gl-solver`) | Complete | Reversible trail, propagators, DLX with equivalence check, CDCL SAT, CP heuristics, typed certificates |
| Human Tutor (`gl-tutor`) | Complete | Singles, locked, subsets, fish, wings, coloring/chains, killer/thermo/arrow/anti-knight, bifurcation |
| Independent Verifier (`gl-verifier`) | Complete | Direct rule checker, independent tiny oracle, certificate and trace verifier |
| Generator (`gl-generator`) | Complete | Seeded variant generation, symmetry carving, difficulty calibrator, corpus builder |
| OCR Importer (`gl-ocr`) | Complete | PNG/PNM grid slicing, normalized template classifier, editable confidence |
| CLI & Server (`gl-cli`, `gl-server`) | Complete | HTTP API, static asset hosting, session storage, CLI targets |
| Interactive Lab (`web/`) | Complete | Accessible grid, rule editor, OCR editable confidence, branching history, tutor & verifier UI |
| Acceptance & Verification Gates | Complete | 10k cross-check, 5k corpus, holdout oracle match, 5 semantic negative controls |
| GitHub Release | Pending | Draft, verify, publish |
