# Walkthrough 03: Non-Peeking Human Tutor and Interactive Puzzle Lab

This walkthrough traces human-readable deduction hints and interactive editing inside the React/TypeScript Puzzle Lab.

## 1. Local Candidate State Without Solution Peeking
- `TutorBoard::from_spec` ([model.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-tutor/src/model.rs)) initializes candidate sets strictly from initial givens and direct peer elimination, ignoring any exact solver.
- `HumanTutor::next_step` ([engine.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-tutor/src/engine.rs)) scans techniques in ascending cognitive tier order (`NakedSingle`, `HiddenSingle`, variant bounds, subsets, fish, wings, and chains such as `find_skyscraper` and `find_remote_pairs` in [hidden_fish_wings.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-tutor/src/hidden_fish_wings.rs)).
- If all local proposition passes stabilize before completion, `TutorReport` returns `BifurcationRequired` with minimum-candidate `BifurcationAdvice`.

## 2. Browser UI Workflow and Branching History
- `App.tsx` ([App.tsx](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/web/src/App.tsx)) manages edits through a branching tree (`history.ts`), letting users undo, fork alternative branches, or jump to ancestor states without losing prior exploration paths.
- Pointer drag-to-draw on `GridBoard.tsx` simplifies constructing Killer cages, Thermometers, Arrows, and Jigsaw partitions directly on canvas.
- When offline or running static assets without `gl-server`, `clientSolver.ts` and `clientTutor.ts` mirror validation, deduction stepping, and MRV solving seamlessly.

## 3. Launching the Interactive Server
```bash
make build
./target/release/grid-logic serve --bind 127.0.0.1:8787 --static-dir web/dist
```
