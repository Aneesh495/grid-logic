# ADR-0007: Non-Peeking Local-Proposition Human Tutor and Honest Bifurcation Advice

- Status: Accepted
- Deciders: Grid Logic Architecture Team
- Date: 2026-12-12

## Context
Hint engines that compute a full exact solution first and reveal arbitrary digits mislead learners when complex chains are not actually justified by visible candidates, and cannot calibrate true human solving difficulty.

## Decision
Isolate `gl-tutor` ([engine.rs](file:///Users/aneeshkrishna/.gemini/antigravity/scratch/grid-logic/crates/gl-tutor/src/engine.rs)) strictly to `TutorBoard` local candidate bitsets without ever calling `gl-solver`. Deductions execute in calibrated order from Tier 1 (`NakedSingle`, `HiddenSingle`) through intersections, subsets (`Pair`/`Triple`/`Quad`), variants (`Thermometer`, `Arrow`, `Killer`, `AntiKnight`), fish/wings (`X-Wing`, `Swordfish`, `Jellyfish`, `Sashimi`, `XY-Wing`, `XYZ-Wing`, `W-Wing`), and chains/ALS (`Skyscraper`, `2-String Kite`, `Remote Pairs`, `Simple Coloring`, `X-Chain`, `XY-Chain`, `3D Medusa`, `AIC`, `ALS-XZ`, `Sue de Coq`). When no local rule matches, return `BifurcationAdvice` identifying the minimum-candidate MRV cell honestly.

## Consequences
- Every deduction step carries highlight cells, house labels, and strong/weak `InferenceLink` arcs validated independently by elimination soundness checks.
- Difficulty weights reflect genuine reasoning complexity rather than clue count alone.
