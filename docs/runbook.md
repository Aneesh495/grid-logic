# Operator Runbook

## Prerequisites and Diagnostics
Run the environment check target to inspect Rust, Node, npm, Graphviz, Git, and GitHub CLI versions:
```bash
make doctor
```

## Build and Full Test Suite
```bash
make build
make test
```

## CLI Quick Reference
- Solve and prove uniqueness:
```bash
./target/release/grid-logic solve --input "<81-char-grid-or-spec.json>" --strategy auto --out-cert evidence/cert.json
```
- Verify an exported proof certificate independently:
```bash
./target/release/grid-logic verify-proof --input "<spec>" --cert evidence/cert.json
```
- Render Unicode puzzle board with human tutor trace:
```bash
./target/release/grid-logic render-board --input "<spec.json>" --with-tutor --with-solve
```
- Run integrated Diagonal Killer demo and benchmarks:
```bash
make demo
make bench
```
- Generate and strictly verify the full acceptance bundle:
```bash
make acceptance
make verify
```

## Launching the Web Puzzle Lab
```bash
./target/release/grid-logic serve --bind 127.0.0.1:8787 --static-dir web/dist
```
Then open `http://127.0.0.1:8787` in a browser. API endpoints are served under `/api/v1/*`:
- `GET /api/v1/health`, `GET /api/v1/presets`
- `POST /api/v1/validate`, `POST /api/v1/solve`, `POST /api/v1/cancel`, `POST /api/v1/verify`
- `POST /api/v1/tutor/step`, `POST /api/v1/tutor/solve`, `POST /api/v1/generate`, `POST /api/v1/ocr`
- `GET /api/v1/sessions`, `POST /api/v1/sessions`
