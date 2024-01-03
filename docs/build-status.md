# Public Build Status

| Component | Status | Notes |
| --- | --- | --- |
| Workspace Bootstrap | Complete | Cargo workspace, React/Vite lab, and Makefile automation targets configured |
| Core Kernel (`gl-core`) | Complete | Coordinate contract, rule graph, variant plugins, validator, canonicalizer, transforms, codecs |
| Exact Solvers (`gl-solver`) | Complete | Reversible trail, propagators, DLX with equivalence check, CDCL SAT + RUP proofs, CP heuristics, typed certificates |
| Human Tutor (`gl-tutor`) | Complete | Singles, locked, subsets, fish, wings, Skyscraper, 2-String Kite, Remote Pairs, AIC/ALS, killer/thermo/arrow/anti-knight, bifurcation |
| Independent Verifier (`gl-verifier`) | Complete | Direct rule checker, independent tiny oracle, certificate/trace state-machine auditor, zero solver dependency |
| Generator (`gl-generator`) | Complete | Seeded variant generation, symmetry carving, canonical isomorphism dedup, difficulty calibrator, 5,015 corpus builder |
| OCR Importer (`gl-ocr`) | Complete | PNG/PNM grid detection, Sauvola/Otsu binarization, projection alignment, normalized template classifier, editable confidence |
| CLI & Server (`gl-cli`, `gl-server`) | Complete | HTTP API, static asset hosting, atomic session store, cancellation registry, Unicode CLI renderer |
| Interactive Lab (`web/`) | Complete | Accessible grid, pointer drag-to-draw constraints, OCR editable confidence, branching history, offline solver/tutor fallback |
| Acceptance & E2E Verification | Complete | 6 gates passed (10,002 cross-check, 5,015 corpus, 12 holdouts, 30 adversarial), 5 negative controls rejected, Playwright E2E clean |
| GitHub Release | Complete | Automated v1.0.0 multi-platform release published via GitHub Actions (`release.yml`) |
