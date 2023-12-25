# ADR-0011: Local Projection OCR Pipeline with Editable Per-Cell Confidence

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Automated Sudoku image import frequently suffers from subtle glyph ambiguities (`3` vs `8`, `1` vs `7`), skewed camera crops, or background lighting variation. Auto-committing low-confidence OCR guesses straight into solver runs causes false UNSAT diagnoses.

## Decision
Implement a pure-Rust image decode (`PNG`, `PGM`, `PPM`) and OCR pipeline in `gl-ocr` ([image_io.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-ocr/src/image_io.rs), [sauvola.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-ocr/src/sauvola.rs), [grid_detector.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-ocr/src/grid_detector.rs), [classifier.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-ocr/src/classifier.rs)) emitting `OcrImportResult` with per-cell candidate scores and confidence values `[0.0, 1.0]`. Highlight cells below `0.70` in `OcrModal.tsx` for mandatory user confirmation before committing givens.

## Consequences
- Users can verify or fix low-confidence digits interactively inside `OcrModal` before running validation or solving.
- Synthetic clean 9x9 PNG fixtures achieve exact cell recovery without external heavyweight ML runtime binaries.
